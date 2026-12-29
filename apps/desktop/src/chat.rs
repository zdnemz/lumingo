//! A conversation with Lumi, typed or spoken: the lines, a place to answer, and
//! what to do when the AI or a part of the voice is gone. Free chat and the
//! roleplay of a lesson both use it.
//!
//! The engine keeps the conversation. This view reads it again whenever an event
//! says it changed, so a lost event never leaves a gap in the text.

use app_core::api::{EngineFaultView, LineRole, ServerEvent, SessionLife, TurnPhase};
use gpui_kit::base::input::InputEvent;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, EventEmitter, FocusHandle, FontWeight, ScrollHandle, Subscription, Window, div,
    relative, rems,
};

use crate::backend::Backend;
use crate::field::Field;
use crate::tokens::*;
use crate::ui::{
    Look, bar_row, below, bottom_bar, centred, chip, note, primary, problem, quiet, say, scroll,
};
use crate::voice::meter;

/// The learner ends the conversation.
pub struct Over;

impl EventEmitter<Over> for Chat {}

/// What a conversation is about.
pub struct Topic {
    pub session: i64,
    /// The last turn before it: what came earlier in the session is not shown.
    pub since: u64,
    /// Lines above the conversation.
    pub intro: Vec<String>,
    /// How many messages the learner can write, when that is limited.
    pub limit: Option<usize>,
    /// The learner speaks, and hears Lumi.
    pub aloud: bool,
}

pub struct Chat {
    backend: Backend,
    topic: Topic,
    lines: Vec<Line>,
    /// Lumi is thinking or writing.
    busy: bool,
    trouble: Option<Trouble>,
    /// The conversation can only be read now.
    over: bool,
    /// What the engine does with a spoken turn. `None` while it is on hold.
    phase: Option<TurnPhase>,
    /// The loudness of the microphone.
    level: f32,
    /// The learner thinks aloud: silence does not end the turn.
    holding: bool,
    /// What the field is for in a spoken conversation.
    writing: Writing,
    /// The main button of a spoken conversation.
    main: FocusHandle,
    field: Field,
    scroll: ScrollHandle,
    _typed: Subscription,
}

#[derive(Debug, Clone, PartialEq)]
struct Line {
    turn: u64,
    learner: bool,
    text: String,
    /// The learner corrected it here.
    fixed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Writing {
    No,
    /// A message, in place of a spoken one.
    Message,
    /// What was heard wrong, in this turn.
    Fix(u64),
}

enum Trouble {
    /// The AI cannot be reached; the conversation is on hold.
    Gone,
    /// A part of the voice stopped working.
    Broken(Option<EngineFaultView>),
    Refused(String),
}

/// Puts a line where it belongs: turns in order, the learner before the tutor.
/// The engine shortens long lines of the learner, so the longer text stays, and
/// so does one that was corrected.
fn put(lines: &mut Vec<Line>, line: Line) {
    // Nothing was heard: Lumi's answer says so.
    if line.text.trim().is_empty() {
        return;
    }
    let place = |l: &Line| (l.turn, !l.learner);
    match lines.binary_search_by_key(&place(&line), place) {
        Ok(at) => {
            if let Some(old) = lines.get_mut(at)
                && !old.fixed
                && (!line.learner || line.text.len() > old.text.len())
            {
                *old = line;
            }
        }
        Err(at) => lines.insert(at, line),
    }
}

impl Chat {
    pub fn new(
        backend: Backend,
        topic: Topic,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        backend.listen(window, cx, Self::heard);
        let field = Field::area(Look::of(cx).copy.message, (1, 5), true, window, cx);
        let typed = field.watch(
            window,
            cx,
            |chat: &mut Self, event, window, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => chat.enter(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        );
        let main = cx.focus_handle();
        if topic.aloud {
            main.focus(window, cx);
        } else {
            field.focus(window, cx);
        }
        let mut chat = Self {
            backend,
            topic,
            lines: Vec::new(),
            busy: true,
            trouble: None,
            over: false,
            phase: None,
            level: 0.,
            holding: false,
            writing: Writing::No,
            main,
            field,
            scroll: ScrollHandle::new(),
            _typed: typed,
        };
        chat.read(cx);
        chat
    }

    /// Leaves the conversation on screen, without a place to write.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.over = true;
        cx.notify();
    }

    fn full(&self) -> bool {
        let wrote = self.lines.iter().filter(|line| line.learner).count();
        self.topic.limit.is_some_and(|limit| wrote >= limit)
    }

    fn heard(&mut self, event: ServerEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            ServerEvent::TranscriptFinal {
                session_id,
                turn,
                text,
                ..
            } if session_id == self.topic.session => put(
                &mut self.lines,
                Line {
                    turn,
                    learner: true,
                    text,
                    fixed: false,
                },
            ),
            ServerEvent::Error {
                session_id: Some(id),
                code,
                ..
            } if id == self.topic.session => {
                self.trouble = Some(Trouble::Refused(Look::of(cx).copy.code(code).to_owned()));
            }
            ServerEvent::MicLevel { level, .. } if self.topic.aloud => {
                self.level = level;
                return cx.notify();
            }
            ServerEvent::TutorTextDelta { session_id, .. }
            | ServerEvent::TutorSentenceSpoken { session_id, .. }
            | ServerEvent::TurnState { session_id, .. }
            | ServerEvent::SessionState { session_id, .. }
                if session_id == self.topic.session => {}
            _ => return,
        }
        self.read(cx);
    }

    /// Takes over what the engine has now.
    fn read(&mut self, cx: &mut Context<Self>) {
        let now = self.backend.core().snapshot().active_session;
        let Some(now) = now.filter(|now| now.id == self.topic.session) else {
            return;
        };
        let known = self.lines.len();
        for line in now.recent.into_iter().filter(|l| l.turn > self.topic.since) {
            put(
                &mut self.lines,
                Line {
                    turn: line.turn,
                    learner: line.role == LineRole::Learner,
                    text: line.text,
                    fixed: false,
                },
            );
        }
        if let Some(text) = now.pending_reply
            && now.turn > self.topic.since
        {
            put(
                &mut self.lines,
                Line {
                    turn: now.turn,
                    learner: false,
                    text,
                    fixed: false,
                },
            );
        }
        self.busy = matches!(
            now.turn_state,
            Some(TurnPhase::Thinking | TurnPhase::Replying)
        );
        self.phase = now.turn_state;
        if self.phase != Some(TurnPhase::Listening) {
            self.holding = false;
            self.level = 0.;
        }
        match now.life {
            SessionLife::ProviderUnavailable => self.trouble = Some(Trouble::Gone),
            SessionLife::EngineError => self.trouble = Some(Trouble::Broken(now.fault)),
            _ if matches!(self.trouble, Some(Trouble::Gone | Trouble::Broken(_))) => {
                self.trouble = None;
            }
            _ => {}
        }
        if self.busy || self.lines.len() != known {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    /// Enter in the field, or its main button.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.writing {
            Writing::Fix(turn) => self.fix(turn, window, cx),
            Writing::Message if self.phase != Some(TurnPhase::Listening) => {}
            _ => self.send(window, cx),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.text(cx).trim().to_owned();
        let gone = matches!(self.trouble, Some(Trouble::Gone | Trouble::Broken(_)));
        if text.is_empty() || self.busy || self.over || gone {
            return;
        }
        self.busy = true;
        self.trouble = None;
        self.field.set("", window, cx);
        cx.notify();
        let (id, sent) = (self.topic.session, text.clone());
        self.backend.run(
            window,
            cx,
            move |core| async move { core.send_text(id, sent).await },
            move |chat, accepted, window, cx| {
                if let Err(error) = accepted {
                    // Nothing was taken, so the learner gets the text back.
                    chat.busy = false;
                    chat.field.set(text, window, cx);
                    chat.trouble = Some(Trouble::Refused(Look::of(cx).copy.problem(&error)));
                    cx.notify();
                }
            },
        );
    }

    /// Puts right what was heard wrong. Lumi's reply stays as it is.
    fn fix(&mut self, turn: u64, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.text(cx).trim().to_owned();
        if text.is_empty() {
            return;
        }
        let (id, sent) = (self.topic.session, text.clone());
        self.backend.run(
            window,
            cx,
            move |core| async move { core.edit_turn(id, turn, sent).await },
            move |chat, fixed, window, cx| {
                match fixed {
                    Ok(_) => {
                        let line = chat.lines.iter_mut().find(|l| l.learner && l.turn == turn);
                        if let Some(line) = line {
                            line.text = text;
                            line.fixed = true;
                        }
                        chat.trouble = None;
                        chat.write(Writing::No, window, cx);
                    }
                    Err(error) => {
                        chat.trouble = Some(Trouble::Refused(Look::of(cx).copy.problem(&error)));
                    }
                }
                cx.notify();
            },
        );
    }

    /// Opens the field for `writing`, or goes back to speaking.
    fn write(&mut self, writing: Writing, window: &mut Window, cx: &mut Context<Self>) {
        self.writing = writing;
        let text = match writing {
            Writing::Fix(turn) => {
                let line = self.lines.iter().find(|l| l.learner && l.turn == turn);
                line.map_or_else(String::new, |line| line.text.clone())
            }
            _ => String::new(),
        };
        self.field.set(&text, window, cx);
        if writing == Writing::No {
            self.main.focus(window, cx);
        } else {
            self.field.focus(window, cx);
        }
        cx.notify();
    }

    /// Runs a command of a spoken conversation; the events say what came of it.
    fn tell<F>(
        &self,
        work: impl FnOnce(std::sync::Arc<app_core::AppCore>, i64) -> F + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        F: Future<Output = app_core::CoreResult<()>> + Send + 'static,
    {
        let id = self.topic.session;
        self.backend.run(
            window,
            cx,
            move |core| work(core, id),
            |chat, done, _, cx| {
                if let Err(error) = done {
                    tracing::warn!(%error, "the conversation did not take a command");
                    chat.trouble = Some(Trouble::Refused(Look::of(cx).copy.problem(&error)));
                }
                chat.read(cx);
            },
        );
    }

    /// The main button of a spoken conversation: what helps most at this moment.
    fn act(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.trouble = None;
        match self.phase {
            None => self.resume(window, cx),
            Some(TurnPhase::Listening) => {
                self.holding = !self.holding;
                let pressed = self.holding;
                let work = move |core: std::sync::Arc<app_core::AppCore>, id| async move {
                    core.push_to_talk(id, pressed).await.map(|_| ())
                };
                self.tell(work, window, cx);
            }
            Some(_) => self.tell(
                |core, _| async move { core.stop_speaking().await.map(|_| ()) },
                window,
                cx,
            ),
        }
        cx.notify();
    }

    fn pause(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.main.focus(window, cx);
        self.tell(
            |core, id| async move { core.pause_session(id).await.map(|_| ()) },
            window,
            cx,
        );
    }

    fn resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.topic.session;
        if self.topic.aloud {
            self.main.focus(window, cx);
        } else {
            self.field.focus(window, cx);
        }
        self.backend.run(
            window,
            cx,
            move |core| async move { core.resume_session(id).await },
            |chat, resumed, _, cx| {
                if let Err(error) = resumed {
                    tracing::warn!(%error, "the conversation could not go on");
                }
                chat.read(cx);
            },
        );
    }

    /// `fix` goes under a line the learner can still correct.
    fn line(line: &Line, fix: Option<gpui_kit::AnyElement>, look: Look) -> gpui_kit::Div {
        let (t, copy) = (look.theme, look.copy);
        let id = usize::try_from(line.turn).unwrap_or_default() * 2 + usize::from(line.learner);
        let who = div()
            .text_size(TEXT_UI)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if line.learner {
                t.text_muted
            } else {
                t.accent_text
            })
            .child(say(
                ("who", id),
                if line.learner { copy.you } else { copy.tutor },
            ));
        let said = div().child(say(("said", id), line.text.clone()));
        let block = div().flex().flex_col().gap(SPACE_1).max_w(relative(0.85));
        if line.learner {
            block
                .self_end()
                .child(who.text_right())
                .child(
                    said.px(SPACE_4)
                        .py(SPACE_3)
                        .rounded(RADIUS_CONTROL)
                        .bg(t.sunken),
                )
                .children(fix.map(|fix| div().flex().justify_end().child(fix)))
        } else {
            block.self_start().child(who).child(said)
        }
    }

    /// Where the learner speaks: whose turn it is, and what can be done about it.
    fn speaking_place(&self, look: Look, cx: &Context<Self>) -> gpui_kit::Div {
        let copy = look.copy;
        let (state, main) = match self.phase {
            None => (copy.voice_paused, copy.voice_resume),
            Some(TurnPhase::Listening) if self.holding => (copy.voice_holding, copy.voice_done),
            Some(TurnPhase::Listening) => (copy.voice_listening, copy.voice_hold),
            Some(TurnPhase::Transcribing) => (copy.voice_transcribing, copy.voice_skip),
            Some(TurnPhase::Thinking) => (copy.voice_thinking, copy.voice_skip),
            Some(_) => (copy.voice_speaking, copy.voice_skip),
        };
        let listening = self.phase == Some(TurnPhase::Listening);
        let refused = match &self.trouble {
            Some(Trouble::Refused(why)) => Some(problem(why.clone(), look)),
            _ => None,
        };
        let message = div()
            .flex()
            .flex_col()
            .gap(SPACE_2)
            .children(refused)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(SPACE_4)
                    .gap_y(SPACE_2)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(say("state", state)),
                    )
                    .when(listening, |row| row.child(meter(self.level, look))),
            );
        let quiet_ones = [
            quiet("type", copy.voice_type, look)
                .disabled(self.phase.is_none())
                .on_click(cx.listener(|chat, _, window, cx| {
                    chat.write(Writing::Message, window, cx);
                })),
            quiet("pause", copy.voice_pause, look)
                .disabled(self.phase.is_none())
                .on_click(cx.listener(|chat, _, window, cx| chat.pause(window, cx))),
        ];
        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(SPACE_4)
            .child(div().flex().flex_1().ml(-INSET).children(quiet_ones))
            .child(
                chip("end", copy.end_talk, look)
                    .h(CONTROL_HEIGHT)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Over))),
            )
            .child(
                // As wide in every state, so the buttons beside it stay in place.
                primary("main", main, look)
                    .min_w(rems(12.5))
                    .track_focus(&self.main)
                    .on_click(cx.listener(|chat, _, window, cx| chat.act(window, cx))),
            );
        div()
            .flex_none()
            .p(SPACE_5)
            .border_t_1()
            .border_color(look.theme.border)
            .child(
                div()
                    .w_full()
                    .max_w(COLUMN)
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap(SPACE_3)
                    .child(message)
                    .child(buttons),
            )
    }

    fn answering_place(&self, look: Look, window: &Window, cx: &Context<Self>) -> gpui_kit::Div {
        let copy = look.copy;
        let trouble = match &self.trouble {
            Some(Trouble::Gone) => Some(copy.ai_gone),
            Some(Trouble::Broken(part)) => Some(copy.fault(*part)),
            _ => None,
        };
        let end = chip("end", copy.end_talk, look)
            .h(CONTROL_HEIGHT)
            .disabled(self.busy && !self.topic.aloud)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Over)))
            .into_any_element();
        if self.topic.aloud && self.writing == Writing::No {
            return self.speaking_place(look, cx);
        }
        if let Some(trouble) = trouble {
            return bottom_bar(
                look.theme.surface,
                problem(trouble, look),
                vec![
                    end,
                    primary("resume", copy.try_again, look)
                        .on_click(cx.listener(|chat, _, window, cx| chat.resume(window, cx)))
                        .into_any_element(),
                ],
                look,
            );
        }
        if self.full() {
            let message = note("full", copy.chat_full, look);
            return bottom_bar(look.theme.background, message, vec![end], look);
        }
        let refused = match &self.trouble {
            Some(Trouble::Refused(why)) => Some(problem(why.clone(), look)),
            _ => None,
        };
        let empty = self.field.text(cx).trim().is_empty();
        let fixing = matches!(self.writing, Writing::Fix(_));
        let waits = match self.writing {
            Writing::No => self.busy,
            Writing::Message => self.phase != Some(TurnPhase::Listening),
            Writing::Fix(_) => false,
        };
        let send = primary("send", if fixing { copy.save } else { copy.send }, look)
            .disabled(waits || empty)
            .on_click(cx.listener(|chat, _, window, cx| {
                chat.enter(window, cx);
                chat.field.focus(window, cx);
            }))
            .into_any_element();
        // A spoken conversation goes back to speaking; a typed one can only end.
        let (hint, end) = if self.topic.aloud {
            let back = if fixing {
                copy.cancel
            } else {
                copy.voice_speak
            };
            let back = chip("speak", back, look)
                .h(CONTROL_HEIGHT)
                .on_click(cx.listener(|chat, _, window, cx| chat.write(Writing::No, window, cx)));
            let hint = if fixing {
                copy.fix_hint
            } else {
                copy.voice_type_hint
            };
            (hint, back.into_any_element())
        } else {
            (copy.message_hint, end)
        };
        let field = self
            .field
            .draw(None, None, window, cx)
            .min_h(CONTROL_HEIGHT)
            .py(SPACE_2);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(SPACE_3)
            .p(SPACE_5)
            .border_t_1()
            .border_color(look.theme.border)
            .child(
                div()
                    .w_full()
                    .max_w(COLUMN)
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap(SPACE_2)
                    .children(refused)
                    .child(field),
            )
            .child(if below(NARROW, window) {
                // The hint would push the buttons over the conversation.
                div()
                    .flex()
                    .justify_end()
                    .gap(SPACE_4)
                    .children([end, send])
            } else {
                let hint = note("message-hint", hint, look);
                bar_row(hint, vec![end, send]).max_w(COLUMN)
            })
    }
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let writing = self.lines.last().is_some_and(|line| !line.learner);
        // The newest spoken line can be put right.
        let last = self.lines.iter().rfind(|line| line.learner);
        let last = last.map(|line| line.turn).filter(|_| {
            self.topic.aloud && !self.over && self.writing == Writing::No && self.phase.is_some()
        });
        let lines = self.lines.iter().map(|line| {
            let fix = (line.learner && last == Some(line.turn)).then(|| {
                let turn = line.turn;
                quiet("fix", look.copy.fix, look)
                    .on_click(cx.listener(move |chat, _, window, cx| {
                        chat.write(Writing::Fix(turn), window, cx);
                    }))
                    .into_any_element()
            });
            Self::line(line, fix, look)
        });
        let intro = self.topic.intro.iter().enumerate();
        let intro = intro.map(|(at, line)| note(("intro", at), line.clone(), look));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(scroll(
                "chat",
                &self.scroll,
                look,
                centred(div())
                    .gap(SPACE_5)
                    .children(
                        (!self.topic.intro.is_empty())
                            .then(|| div().flex().flex_col().gap(SPACE_1).children(intro)),
                    )
                    .children(lines)
                    .when(
                        self.busy && !writing && !self.over && !self.topic.aloud,
                        |page| page.child(note("typing", look.copy.typing, look)),
                    )
                    // Lumi speaks first, unless the AI was away at that moment.
                    .when(
                        self.lines.is_empty()
                            && !self.busy
                            && (!self.topic.aloud || self.phase == Some(TurnPhase::Listening))
                            && self.trouble.is_none(),
                        |page| {
                            let start = if self.topic.aloud {
                                look.copy.voice_empty
                            } else {
                                look.copy.chat_empty
                            };
                            page.child(note("empty", start, look))
                        },
                    ),
            ))
            .children((!self.over).then(|| self.answering_place(look, window, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_order_and_a_shortened_line_never_replaces_the_full_one() {
        let line = |turn, learner, text: &str| Line {
            turn,
            learner,
            text: text.to_owned(),
            fixed: false,
        };
        let mut lines = Vec::new();
        put(&mut lines, line(2, false, "Nice"));
        put(&mut lines, line(1, false, "Hello!"));
        put(&mut lines, line(2, true, "I am Dewi."));
        put(&mut lines, line(2, true, "I am"));
        put(&mut lines, line(3, true, ""));
        put(&mut lines, line(2, false, "Nice to meet you."));
        let shown: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(shown, ["Hello!", "I am Dewi.", "Nice to meet you."]);

        // What was heard wrong and put right does not come back.
        lines[1] = Line {
            fixed: true,
            ..line(2, true, "I'm Dewi.")
        };
        put(&mut lines, line(2, true, "I am the Dewi."));
        assert_eq!(lines[1].text, "I'm Dewi.");
    }
}
