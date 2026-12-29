//! A free chat with Lumi, and what came out of it.

use app_core::CoreError;
use app_core::api::{
    ConversationSummaryView, ErrorCode, FeedbackView, SessionKind, StartSessionRequest,
    StopRequest, TopicChoice,
};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, FocusHandle, FontWeight, Subscription, Window, div};

use crate::app::{Go, Place};
use crate::backend::Backend;
use crate::chat::{Chat, Over, Topic};
use crate::lumi::{finished, light};
use crate::practice::Plan;
use crate::tokens::*;
use crate::ui::{Look, centred, chip, heading, note, primary, problem, quiet, say};

pub struct Talk {
    backend: Backend,
    plan: Plan,
    light: f32,
    session: Option<i64>,
    step: Step,
    on: FocusHandle,
}

enum Step {
    Waiting,
    Failed(String),
    Chat(Entity<Chat>, #[allow(dead_code)] Subscription),
    Done(Box<ConversationSummaryView>, f32),
}

impl EventEmitter<Go> for Talk {}

impl Talk {
    pub fn new(
        backend: Backend,
        plan: Plan,
        light: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut talk = Self {
            backend,
            plan,
            light,
            session: None,
            step: Step::Waiting,
            on: cx.focus_handle(),
        };
        talk.start(window, cx);
        talk
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step = Step::Waiting;
        cx.notify();
        let request = StartSessionRequest {
            kind: if self.plan.aloud {
                SessionKind::Conversation
            } else {
                SessionKind::TextChat
            },
            unit_id: None,
            activity_id: None,
            mode: Some(self.plan.mode),
            topic: Some(TopicChoice::Typed {
                text: self.plan.topic.clone(),
            }),
            level: Some(self.plan.level),
            speak: self.plan.aloud.then_some(true),
        };
        self.backend.run(
            window,
            cx,
            |core| async move { core.start_session(request).await },
            |talk, started, window, cx| {
                match started {
                    Ok(session) => talk.open(session.id, window, cx),
                    Err(error) => {
                        let copy = Look::of(cx).copy;
                        tracing::warn!(%error, "the conversation could not start");
                        talk.step = Step::Failed(match error.downcast_ref::<CoreError>() {
                            Some(error)
                                if talk.plan.aloud && error.code() == ErrorCode::NotAvailable =>
                            {
                                copy.voice_failed.to_owned()
                            }
                            _ => copy.problem(&error),
                        });
                    }
                }
                cx.notify();
            },
        );
    }

    /// The same conversation, typed.
    fn type_instead(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.plan.aloud = false;
        self.start(window, cx);
    }

    fn open(&mut self, session: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.session = Some(session);
        let topic = Topic {
            session,
            since: 0,
            intro: Vec::new(),
            limit: None,
            aloud: self.plan.aloud,
        };
        let backend = self.backend.clone();
        let chat = cx.new(|cx| Chat::new(backend, topic, window, cx));
        let over = cx.subscribe_in(&chat, window, |talk, _, _: &Over, window, cx| {
            talk.finish(window, cx);
        });
        self.step = Step::Chat(chat, over);
    }

    /// Ends the chat. One without a word from the learner is just left.
    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.session.take() else {
            return self.leave(cx);
        };
        self.step = Step::Waiting;
        cx.notify();
        self.backend.run(
            window,
            cx,
            move |core| async move {
                let ended = core.stop_session(id, StopRequest { cancel: false }).await?;
                Ok((ended.feedback, core.game_state().await?.rank))
            },
            |talk, ended, window, cx| match ended {
                Ok((Some(FeedbackView::Conversation { summary }), rank))
                    if summary.learner_turns > 0 =>
                {
                    talk.step = Step::Done(Box::new(summary), light(rank));
                    talk.on.focus(window, cx);
                    cx.notify();
                }
                Ok(_) => talk.leave(cx),
                Err(error) => {
                    talk.step = Step::Failed(Look::of(cx).copy.problem(&error));
                    cx.notify();
                }
            },
        );
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        cx.emit(Go::Left(Place::Practice));
    }

    fn summary(
        summary: &ConversationSummaryView,
        aloud: bool,
        look: Look,
    ) -> Vec<gpui_kit::AnyElement> {
        let copy = look.copy;
        let counted = say("turns", copy.messages(summary.learner_turns, aloud));
        let mut lines = vec![div().text_center().child(counted).into_any_element()];
        if !summary.top_errors.is_empty() {
            lines.push(heading(copy.to_fix).mt(SPACE_4).into_any_element());
        }
        for (at, error) in summary.top_errors.iter().enumerate() {
            lines.push(
                fix(at, &error.category, &error.quote, &error.correction, look).into_any_element(),
            );
        }
        lines
    }
}

/// One mistake: what was written, and what is better.
pub fn fix(at: usize, category: &str, quote: &str, correction: &str, look: Look) -> gpui_kit::Div {
    let copy = look.copy;
    div()
        .py(SPACE_3)
        .border_t_1()
        .border_color(look.theme.border)
        .child(note(("category", at), copy.category(category), look))
        .child(
            div()
                .line_through()
                .text_color(look.theme.text_muted)
                .child(say(("quote", at), quote.to_owned())),
        )
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(say(("better", at), format!("{} {correction}", copy.better))),
        )
}

/// The screen of a practice that has nothing to show yet, or cannot go on.
pub fn waiting(text: &'static str, look: Look) -> gpui_kit::Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .p(SPACE_6)
        .text_color(look.theme.text_muted)
        .child(say("waiting", text))
}

impl Render for Talk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let page = div().size_full().flex().flex_col();
        match &self.step {
            Step::Waiting => page.child(waiting(
                if self.plan.aloud && self.session.is_none() {
                    copy.voice_loading
                } else {
                    copy.loading
                },
                look,
            )),
            Step::Failed(why) => {
                page.child(
                    centred(div()).child(problem(why.clone(), look)).child(
                        div()
                            .flex()
                            .gap(SPACE_3)
                            .child(primary("again", copy.try_again, look).on_click(
                                cx.listener(|talk, _, window, cx| talk.start(window, cx)),
                            ))
                            .when(self.plan.aloud, |row| {
                                row.child(
                                    chip("type", copy.how_type_instead, look)
                                        .h(CONTROL_HEIGHT)
                                        .on_click(cx.listener(|talk, _, window, cx| {
                                            talk.type_instead(window, cx);
                                        })),
                                )
                            })
                            .child(
                                quiet("back", copy.back, look)
                                    .on_click(cx.listener(|talk, _, _, cx| talk.leave(cx))),
                            ),
                    ),
                )
            }
            Step::Chat(chat, _) => page
                .child(
                    div()
                        .flex_none()
                        .px(SPACE_5)
                        .py(SPACE_4)
                        .text_center()
                        .child(note("topic", self.plan.topic.clone(), look)),
                )
                .child(div().flex_1().min_h_0().child(chat.clone())),
            Step::Done(summary, now) => page.child(finished(
                copy.talk_over,
                Self::summary(summary, self.plan.aloud, look),
                (self.light, *now),
                primary("on", copy.back_practice, look)
                    .track_focus(&self.on)
                    .on_click(cx.listener(|talk, _, _, cx| talk.leave(cx))),
                look,
            )),
        }
    }
}
