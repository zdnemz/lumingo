//! Free writing: a draft, what to fix in it, and the next draft of the same text.

use app_core::api::{
    DraftAccepted, DraftFeedbackView, DraftResolution, DraftStatusView, FeedbackView,
    RubricFeedbackView, ServerEvent, SessionKind, StartSessionRequest, StopRequest, TopicChoice,
    UiLanguage,
};
use gpui_kit::base::input::InputEvent;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, EventEmitter, FocusHandle, FontWeight, ScrollAnchor, ScrollHandle, Subscription,
    Window, div,
};

use crate::app::{Go, Place};
use crate::backend::Backend;
use crate::field::Field;
use crate::lumi::{finished, light};
use crate::practice::Plan;
use crate::talk::fix;
use crate::tokens::*;
use crate::ui::{
    Look, below, beside, bottom_bar, chip, heading, labelled, lead, note, primary, problem, say,
    success, wide_bar,
};

pub struct Write {
    backend: Backend,
    plan: Plan,
    light: f32,
    session: Option<i64>,
    field: Field,
    /// The text of the last draft that was handed in.
    handed: String,
    /// The question before a text that was never handed in is lost.
    leaving: bool,
    state: State,
    /// Something the learner has to know before the next check.
    problem: Option<String>,
    /// The light after the end.
    done: Option<f32>,
    scroll: ScrollHandle,
    /// Where the feedback next to the draft is scrolled to.
    beside: ScrollHandle,
    /// Where the feedback starts.
    result: ScrollAnchor,
    on: FocusHandle,
    _typed: Subscription,
}

enum State {
    /// Nothing handed in yet.
    Blank,
    /// Handed in, and with the AI.
    Checking(Option<DraftAccepted>),
    Checked(DraftAccepted, Box<DraftFeedbackView>),
}

impl EventEmitter<Go> for Write {}

impl Write {
    pub fn new(
        backend: Backend,
        plan: Plan,
        light: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = Field::area(Look::of(cx).copy.draft, (6, 14), false, window, cx);
        let typed = field.watch(window, cx, |_: &mut Self, event, _, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        field.focus(window, cx);
        backend.listen(window, cx, Self::heard);
        let scroll = ScrollHandle::new();
        Self {
            backend,
            plan,
            light,
            session: None,
            field,
            handed: String::new(),
            leaving: false,
            state: State::Blank,
            problem: None,
            done: None,
            result: ScrollAnchor::for_handle(scroll.clone()),

            scroll,
            beside: ScrollHandle::new(),
            on: cx.focus_handle(),
            _typed: typed,
        }
    }

    fn heard(&mut self, event: ServerEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ServerEvent::FeedbackReady {
                session_id,
                feedback: FeedbackView::Draft { feedback },
                ..
            } if Some(session_id) == self.session => {
                let accepted = match &self.state {
                    State::Checking(Some(accepted)) | State::Checked(accepted, _) => accepted,
                    // It came before the answer to the hand-in, which reads it again.
                    _ => return,
                };
                if accepted.turn_seq != feedback.turn_seq {
                    return;
                }
                self.state = State::Checked(accepted.clone(), Box::new(feedback));
                self.beside = ScrollHandle::new();
                // In a short window the feedback would start out of sight. It has
                // no place to scroll to until it was drawn once.
                if below(WIDE, window) && window.viewport_size().height < window.rem_size() * 40. {
                    cx.on_next_frame(window, |write, window, cx| {
                        write.result.scroll_to(window, cx);
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    });
                }
            }
            ServerEvent::Error {
                session_id: Some(id),
                ..
            } if Some(id) == self.session => {
                self.problem = Some(Look::of(cx).copy.draft_failed.to_owned());
                self.state = State::Blank;
            }
            _ => return,
        }
        cx.notify();
    }

    /// Hands in the draft. The session starts with the first one, so a learner
    /// who only looks around leaves nothing behind.
    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.text(cx).trim().to_owned();
        if text.is_empty() || matches!(self.state, State::Checking(_)) {
            return;
        }
        self.problem = None;
        self.state = State::Checking(None);
        cx.notify();
        let Some(id) = self.session else {
            let request = StartSessionRequest {
                kind: SessionKind::Writing,
                unit_id: None,
                activity_id: None,
                mode: None,
                topic: Some(TopicChoice::Typed {
                    text: self.plan.topic.clone(),
                }),
                level: Some(self.plan.level),
                speak: None,
            };
            return self.backend.run(
                window,
                cx,
                |core| async move { core.start_session(request).await },
                |write, started, window, cx| match started {
                    Ok(session) => {
                        write.session = Some(session.id);
                        write.hand_in(session.id, text, window, cx);
                    }
                    Err(error) => write.refuse(&error, cx),
                },
            );
        };
        self.hand_in(id, text, window, cx);
    }

    fn hand_in(&mut self, id: i64, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let sent = text.clone();
        self.backend.run(
            window,
            cx,
            move |core| async move { core.submit_draft(id, sent).await },
            move |write, accepted, _, cx| match accepted {
                Ok(accepted) => {
                    write.handed = text;
                    write.state = State::Checking(Some(accepted));
                    cx.notify();
                }
                Err(error) => write.refuse(&error, cx),
            },
        );
    }

    fn refuse(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        self.problem = Some(Look::of(cx).copy.problem(error));
        self.state = State::Blank;
        cx.notify();
    }

    /// Finishes, or asks first when that would lose a text.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.text(cx);
        if text.trim().is_empty() || text.trim() == self.handed {
            return self.finish(window, cx);
        }
        self.leaving = true;
        self.on.focus(window, cx);
        cx.notify();
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.session.take() else {
            return self.leave(cx);
        };
        self.backend.run(
            window,
            cx,
            move |core| async move {
                core.stop_session(id, StopRequest { cancel: false }).await?;
                Ok(core.game_state().await?.rank)
            },
            |write, ended, window, cx| match ended {
                Ok(rank) => {
                    write.done = Some(light(rank));
                    write.on.focus(window, cx);
                    cx.notify();
                }
                Err(error) => {
                    tracing::warn!(%error, "the writing session did not end cleanly");
                    write.leave(cx);
                }
            },
        );
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        cx.emit(Go::Left(Place::Practice));
    }

    fn question(&self, look: Look, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        bottom_bar(
            look.theme.surface,
            div().child(say("leave", copy.draft_leave)),
            vec![
                chip("leave-yes", copy.leave_confirm, look)
                    .h(CONTROL_HEIGHT)
                    .on_click(cx.listener(|write, _, window, cx| {
                        write.leaving = false;
                        write.finish(window, cx);
                    }))
                    .into_any_element(),
                primary("leave-no", copy.draft_stay, look)
                    .track_focus(&self.on)
                    .on_click(cx.listener(|write, _, window, cx| {
                        write.leaving = false;
                        write.field.focus(window, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
            ],
            look,
        )
    }

    fn feedback(feedback: &DraftFeedbackView, look: Look) -> Div {
        let copy = look.copy;
        let page = div().flex().flex_col().gap(SPACE_4);
        let Some(analysis) = &feedback.analysis else {
            return page.child(say("kept", copy.draft_kept));
        };
        let page = page.children(feedback.comparison.as_ref().map(|compared| {
            let fixed = compared.earlier.iter();
            let fixed = fixed.filter(|e| e.resolution == DraftResolution::Fixed);
            let fixed = fixed.count();
            let left = compared.earlier.len() - fixed;
            say("compared", copy.compared(fixed, left, compared.new.len()))
        }));
        let page = if analysis.errors.is_empty() {
            page.child(success(copy.nothing_to_fix, look))
        } else {
            page.child(heading(copy.to_fix))
                .child(
                    div().children(
                        analysis
                            .errors
                            .iter()
                            .enumerate()
                            .map(|(at, e)| fix(at, &e.category, &e.quote, &e.correction, look)),
                    ),
                )
                .child(note("revise", copy.revise, look))
        };
        page.children(feedback.rubric.as_ref().map(|r| Self::rubric(r, look)))
            .when(feedback.status == DraftStatusView::RubricPending, |page| {
                page.child(note("rubric-waits", copy.parts_wait, look))
            })
    }

    fn rubric(rubric: &RubricFeedbackView, look: Look) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let l1 = copy.language == UiLanguage::Id && !rubric.feedback_l1.is_empty();
        let comment = if l1 {
            &rubric.feedback_l1
        } else {
            &rubric.feedback_en
        };
        div()
            .flex()
            .flex_col()
            .gap(SPACE_3)
            .pt(SPACE_4)
            .child(heading(copy.parts))
            .when(!rubric.on_task, |part| {
                part.child(problem(copy.off_task, look))
            })
            .child(say("comment", comment.clone()))
            .child(
                div().children(rubric.dimensions.iter().enumerate().map(|(at, part)| {
                    let band = match part.band {
                        Some(band) => copy.band(band),
                        None => copy.band_review.to_owned(),
                    };
                    div()
                        .flex()
                        .justify_between()
                        .gap(SPACE_4)
                        .py(SPACE_3)
                        .border_t_1()
                        .border_color(t.border)
                        .child(say(("part", at), copy.category(&part.dimension)))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(say(("band", at), band)),
                        )
                })),
            )
    }
}

impl Render for Write {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let page = div().size_full().flex().flex_col();
        if let Some(now) = self.done {
            return page.child(finished(
                copy.practice_over,
                vec![
                    div()
                        .text_center()
                        .child(say("brighter", copy.light_some))
                        .into_any_element(),
                ],
                (self.light, now),
                primary("on", copy.back_practice, look)
                    .track_focus(&self.on)
                    .on_click(cx.listener(|write, _, _, cx| write.leave(cx))),
                look,
            ));
        }
        let text = self.field.text(cx);
        let words = text.split_whitespace().count();
        let checking = matches!(self.state, State::Checking(_));
        let message = match (&self.problem, checking) {
            (Some(why), _) => problem(why.clone(), look),
            (None, true) => note("reading", copy.draft_reading, look),
            (None, false) => note("words", copy.word_count(words), look),
        };
        let draft = div().child(lead(&self.plan.topic, look)).child(
            labelled(copy.draft, look).child(self.field.draw(None, None, window, cx).py(SPACE_3)),
        );
        // Next to the draft it is in sight anyway.
        let anchor = below(WIDE, window).then(|| self.result.clone());
        let feedback = match &self.state {
            State::Checked(_, feedback) => Some(
                div().child(
                    Self::feedback(feedback, look)
                        .id("feedback")
                        .anchor_scroll(anchor),
                ),
            ),
            _ => None,
        };
        let bar = if feedback.is_some() && !below(WIDE, window) {
            wide_bar
        } else {
            bottom_bar
        };
        page.child(beside(
            "write",
            (&self.scroll, &self.beside),
            draft,
            feedback,
            look,
            window,
        ))
        .child(if self.leaving {
            self.question(look, cx)
        } else {
            bar(
                look.theme.background,
                message,
                vec![
                    chip("finish", copy.finish, look)
                        .h(CONTROL_HEIGHT)
                        .on_click(cx.listener(|write, _, window, cx| write.ask(window, cx)))
                        .into_any_element(),
                    primary("check", copy.check_draft, look)
                        .disabled(words == 0 || checking)
                        .on_click(cx.listener(|write, _, window, cx| write.check(window, cx)))
                        .into_any_element(),
                ],
                look,
            )
        })
    }
}
