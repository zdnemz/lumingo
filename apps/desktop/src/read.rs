//! Free reading: a text at the chosen level, its new words, and its questions.

use app_core::api::{
    AnswerReadingRequest, GenerateReadingRequest, ReadingFallbackReasonView, ReadingOutcomeView,
    ReadingScoreView, ReadingTarget, ReadingTextView, SessionKind, SpeakRequest,
    StartSessionRequest, StopRequest, TopicChoice, UiLanguage,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, ScrollHandle, Window,
    div,
};

use crate::app::{Go, Place};
use crate::backend::Backend;
use crate::lumi::{finished, light};
use crate::practice::Plan;
use crate::talk::waiting;
use crate::tokens::*;
use crate::ui::{
    Look, Question, below, beside, bottom_bar, centred, chip, heading, note, options, passage,
    primary, problem, say, title, wide_bar,
};
use crate::voice::{Listen, Sound};

pub struct Read {
    backend: Backend,
    plan: Plan,
    light: f32,
    session: Option<i64>,
    step: Step,
    /// Texts from the lessons that were not read yet.
    waiting: Vec<(ReadingTarget, ReadingTextView)>,
    /// Why the text comes from the lessons.
    reason: Option<&'static str>,
    /// The learner answered the questions of a text.
    answered: bool,
    scroll: ScrollHandle,
    /// Where the questions are scrolled to.
    asked: ScrollHandle,
    on: FocusHandle,
}

enum Step {
    Waiting,
    Failed(String),
    /// Nothing to read at this level.
    Nothing,
    Text(Box<Text>),
    Done(f32),
}

struct Text {
    target: ReadingTarget,
    text: ReadingTextView,
    picks: Vec<Option<u32>>,
    checking: bool,
    problem: Option<String>,
    score: Option<ReadingScoreView>,
    /// Reads the text aloud.
    listen: Option<Entity<Listen>>,
}

impl EventEmitter<Go> for Read {}

impl Read {
    pub fn new(
        backend: Backend,
        plan: Plan,
        light: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut read = Self {
            backend,
            plan,
            light,
            session: None,
            step: Step::Waiting,
            waiting: Vec::new(),
            reason: None,
            answered: false,
            scroll: ScrollHandle::new(),
            asked: ScrollHandle::new(),
            on: cx.focus_handle(),
        };
        read.fetch(window, cx);
        read
    }

    /// The next text: one that waits, or a new one from the AI.
    fn fetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((target, text)) = self.waiting.pop() {
            return self.open(target, text, window, cx);
        }
        self.step = Step::Waiting;
        cx.notify();
        let session = self.session;
        let start = StartSessionRequest {
            kind: SessionKind::Reading,
            unit_id: None,
            activity_id: None,
            mode: None,
            topic: None,
            level: Some(self.plan.level),
            speak: None,
        };
        let topic = TopicChoice::Typed {
            // The engine wants a topic even when there is no AI to write about it.
            text: if self.plan.topic.is_empty() {
                "Reading".to_owned()
            } else {
                self.plan.topic.clone()
            },
        };
        self.backend.run(
            window,
            cx,
            move |core| async move {
                let session_id = match session {
                    Some(id) => id,
                    None => core.start_session(start).await?.id,
                };
                let outcome = core
                    .generate_reading(GenerateReadingRequest { session_id, topic })
                    .await;
                Ok((session_id, outcome))
            },
            |read, fetched, window, cx| match fetched.and_then(|(id, outcome)| {
                read.session = Some(id);
                Ok(outcome?)
            }) {
                Ok(ReadingOutcomeView::Generated {
                    content_id, text, ..
                }) => {
                    read.reason = None;
                    read.open(ReadingTarget::Generated { content_id }, text, window, cx);
                }
                Ok(ReadingOutcomeView::Fallback { reason, sets }) => {
                    let copy = Look::of(cx).copy;
                    read.reason = Some(match reason {
                        _ if read.plan.topic.is_empty() => copy.no_ai_read,
                        ReadingFallbackReasonView::ProviderUnavailable => copy.text_unreachable,
                        ReadingFallbackReasonView::Unusable => copy.text_unusable,
                    });
                    read.waiting = sets
                        .into_iter()
                        .rev()
                        .map(|set| {
                            let target = ReadingTarget::Authored {
                                unit_id: set.unit_id,
                                activity_id: set.activity_id,
                            };
                            (target, set.text)
                        })
                        .collect();
                    match read.waiting.pop() {
                        Some((target, text)) => read.open(target, text, window, cx),
                        None => {
                            read.step = Step::Nothing;
                            cx.notify();
                        }
                    }
                }
                Err(error) => {
                    read.step = Step::Failed(Look::of(cx).copy.problem(&error));
                    cx.notify();
                }
            },
        );
    }

    fn open(
        &mut self,
        target: ReadingTarget,
        text: ReadingTextView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The engine can only speak what it stored: a text from the AI.
        let listen = match (&target, self.session) {
            (ReadingTarget::Generated { content_id }, Some(session_id))
                if Sound::of(self.backend.core()).speaks =>
            {
                let what = SpeakRequest::Reading {
                    session_id,
                    content_id: *content_id,
                };
                let backend = self.backend.clone();
                Some(cx.new(|cx| Listen::new(backend, what, None, window, cx)))
            }
            _ => None,
        };
        self.scroll = ScrollHandle::new();
        self.asked = ScrollHandle::new();
        self.step = Step::Text(Box::new(Text {
            target,
            picks: vec![None; text.questions.len()],
            text,
            checking: false,
            problem: None,
            score: None,
            listen,
        }));
        cx.notify();
    }

    fn pick(&mut self, question: usize, option: usize, cx: &mut Context<Self>) {
        if let Step::Text(text) = &mut self.step
            && text.score.is_none()
            && !text.checking
            && let Some(slot) = text.picks.get_mut(question)
        {
            *slot = u32::try_from(option).ok();
            cx.notify();
        }
    }

    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), Step::Text(text)) = (self.session, &mut self.step) else {
            return;
        };
        text.checking = true;
        text.problem = None;
        let request = AnswerReadingRequest {
            target: text.target.clone(),
            answers: text.picks.clone(),
        };
        cx.notify();
        self.backend.run(
            window,
            cx,
            move |core| async move { core.answer_reading(id, request).await },
            |read, answered, window, cx| {
                let Step::Text(text) = &mut read.step else {
                    return;
                };
                text.checking = false;
                match answered {
                    Ok(answered) => {
                        text.score = Some(answered.score);
                        read.answered = true;
                        read.on.focus(window, cx);
                    }
                    Err(error) => text.problem = Some(Look::of(cx).copy.problem(&error)),
                }
                cx.notify();
            },
        );
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.session.take() else {
            return self.leave(cx);
        };
        let answered = self.answered;
        self.step = Step::Waiting;
        cx.notify();
        self.backend.run(
            window,
            cx,
            move |core| async move {
                core.stop_session(id, StopRequest { cancel: !answered })
                    .await?;
                Ok(core.game_state().await?.rank)
            },
            move |read, ended, window, cx| match ended {
                Ok(rank) if answered => {
                    read.step = Step::Done(light(rank));
                    read.on.focus(window, cx);
                    cx.notify();
                }
                Ok(_) => read.leave(cx),
                Err(error) => {
                    tracing::warn!(%error, "the reading did not end cleanly");
                    read.leave(cx);
                }
            },
        );
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        cx.emit(Go::Left(Place::Practice));
    }

    /// The text on the left and the questions about it on the right.
    fn text(&self, text: &Text, look: Look, window: &Window, cx: &Context<Self>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let questions = text.text.questions.iter().enumerate().map(|(at, asked)| {
            let result = text.score.as_ref().and_then(|s| s.questions.get(at));
            let picked = text.picks.get(at).copied().flatten();
            let question = Question {
                at,
                stem: &asked.stem,
                options: &asked.options,
                picked: picked.and_then(|pick| usize::try_from(pick).ok()),
                open: text.score.is_none() && !text.checking,
                verdict: result.map(|result| {
                    let right = usize::try_from(result.correct_index);
                    (result.correct, right.unwrap_or(usize::MAX))
                }),
                numbered: false,
            };
            let why = result.map(|result| {
                if copy.language == UiLanguage::Id && !result.explanation_l1.is_empty() {
                    result.explanation_l1.clone()
                } else {
                    result.explanation_en.clone()
                }
            });
            div()
                .id(("question", at))
                .when(at > 0, |question| question.pt(SPACE_4))
                .flex()
                .flex_col()
                .gap(SPACE_3)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(say("stem", asked.stem.clone())),
                )
                .child(options(
                    &question,
                    look,
                    cx.listener(move |read, option: &usize, _, cx| read.pick(at, *option, cx)),
                ))
                .children(
                    why.filter(|why| !why.is_empty())
                        .map(|why| note("why", why, look)),
                )
        });
        let words = text.text.glossary.iter().enumerate();
        let left = div()
            .child(title(text.text.title.clone()))
            .children(self.reason.map(|reason| note("reason", reason, look)))
            .children(text.listen.clone())
            .child(passage(&text.text.passage, look))
            .when(!text.text.glossary.is_empty(), |page| {
                page.child(heading(copy.glossary))
                    .child(div().children(words.map(|(at, word)| {
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(SPACE_4)
                            .py(SPACE_2)
                            .when(at > 0, |row| row.border_t_1().border_color(t.border))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(say(("word", at), word.word.clone())),
                            )
                            .child(say(("gloss", at), word.gloss_l1.clone()))
                    })))
            });
        let right = div()
            .flex()
            .flex_col()
            .gap(SPACE_4)
            .child(heading(copy.questions))
            .children(questions);
        beside(
            "read",
            (&self.scroll, &self.asked),
            left,
            Some(right),
            look,
            window,
        )
    }

    fn bar(&self, text: &Text, look: Look, window: &Window, cx: &Context<Self>) -> Div {
        let bar = if below(WIDE, window) {
            bottom_bar
        } else {
            wide_bar
        };
        let copy = look.copy;
        let finish = chip("finish", copy.finish, look)
            .h(CONTROL_HEIGHT)
            .on_click(cx.listener(|read, _, window, cx| read.finish(window, cx)));
        if let Some(score) = &text.score {
            let result = copy.right_count(score.correct, score.total);
            // Without an AI there is nothing after the last text of the lessons.
            let more = !self.waiting.is_empty() || !self.plan.topic.is_empty();
            let mut buttons: Vec<AnyElement> = Vec::new();
            if more {
                buttons.push(finish.into_any_element());
                buttons.push(
                    primary("another", copy.another_text, look)
                        .track_focus(&self.on)
                        .aria_description(result.clone())
                        .on_click(cx.listener(|read, _, window, cx| read.fetch(window, cx)))
                        .into_any_element(),
                );
            } else {
                buttons.push(
                    primary("finish", copy.finish, look)
                        .track_focus(&self.on)
                        .aria_description(result.clone())
                        .on_click(cx.listener(|read, _, window, cx| read.finish(window, cx)))
                        .into_any_element(),
                );
            }
            let message = div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(say("score", result));
            return bar(look.theme.surface, message, buttons, look);
        }
        let message = match &text.problem {
            Some(why) => problem(why.clone(), look),
            None => div(),
        };
        let ready = !text.checking && text.picks.iter().all(Option::is_some);
        bar(
            look.theme.background,
            message,
            vec![
                finish.into_any_element(),
                primary("check", copy.check, look)
                    .disabled(!ready)
                    .on_click(cx.listener(|read, _, window, cx| read.check(window, cx)))
                    .into_any_element(),
            ],
            look,
        )
    }
}

impl Render for Read {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let page = div().size_full().flex().flex_col();
        let back = || {
            chip("back", copy.back, look)
                .h(CONTROL_HEIGHT)
                .on_click(cx.listener(|read, _, window, cx| read.finish(window, cx)))
        };
        match &self.step {
            Step::Waiting => page.child(waiting(
                if self.plan.topic.is_empty() || self.answered {
                    copy.loading
                } else {
                    copy.making_text
                },
                look,
            )),
            Step::Nothing => page.child(
                centred(div())
                    .child(title(copy.no_text))
                    .child(say("hint", copy.no_text_hint))
                    .child(div().flex().child(back())),
            ),
            Step::Failed(why) => {
                page.child(
                    centred(div()).child(problem(why.clone(), look)).child(
                        div()
                            .flex()
                            .gap(SPACE_3)
                            .child(primary("again", copy.try_again, look).on_click(
                                cx.listener(|read, _, window, cx| read.fetch(window, cx)),
                            ))
                            .child(back()),
                    ),
                )
            }
            Step::Text(text) => page
                .child(self.text(text, look, window, cx))
                .child(self.bar(text, look, window, cx)),
            Step::Done(now) => page.child(finished(
                copy.practice_over,
                vec![
                    div()
                        .text_center()
                        .child(say("brighter", copy.light_some))
                        .into_any_element(),
                ],
                (self.light, *now),
                primary("on", copy.back_practice, look)
                    .track_focus(&self.on)
                    .on_click(cx.listener(|read, _, _, cx| read.leave(cx))),
                look,
            )),
        }
    }
}
