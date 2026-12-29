//! The guide that connects an AI: get a key, paste it, try it. Nothing is kept
//! when the try fails.

use app_core::api::{ProbeFailureKind, ProviderProtocol, SaveProviderRequest};
use app_core::{AppCore, CoreResult};
use gpui_kit::base::input::InputEvent;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, EventEmitter, FocusHandle, Subscription, Window, div};

use crate::backend::Backend;
use crate::field::Field;
use crate::tokens::*;
use crate::ui::{Look, chip, choice, heading, labelled, note, primary, problem, quiet, say};

const GOOGLE_NAME: &str = "Google AI Studio";
const GOOGLE_PAGE: &str = "https://aistudio.google.com/";
const GOOGLE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai/";
const GOOGLE_MODEL: &str = "gemini-flash-latest";

/// The connection works and is in use.
pub struct Connected;

impl EventEmitter<Connected> for Connect {}

pub struct Connect {
    backend: Backend,
    /// Any service, instead of the one with the guide.
    other: bool,
    protocol: ProviderProtocol,
    url: Field,
    model: Field,
    key: Field,
    key_shown: bool,
    busy: bool,
    problem: Option<String>,
    /// The last try failed in a way that a wrong model name can cause.
    doubt: bool,
    button: FocusHandle,
    _typed: Vec<Subscription>,
}

/// A name no saved connection has, so an attempt never replaces one that works.
fn free_name(wanted: &str, taken: &[String]) -> String {
    let numbered = (2..).map(|n| format!("{wanted} {n}"));
    std::iter::once(wanted.to_owned())
        .chain(numbered)
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

/// Saves, tries, and then uses the connection. `Some` says why it does not work;
/// then it is removed again, key included.
async fn connect(
    core: &AppCore,
    request: SaveProviderRequest,
) -> CoreResult<Option<ProbeFailureKind>> {
    let id = core.save_provider(request).await?.id;
    let failure = match core.test_provider(id).await {
        Ok(report) if report.ok => {
            core.activate_provider(id).await?;
            return Ok(None);
        }
        Ok(report) => Ok(Some(
            report
                .failure
                .map_or(ProbeFailureKind::UnexpectedReply, |failure| failure.kind),
        )),
        Err(error) => Err(error),
    };
    core.delete_provider(id).await?;
    failure
}

impl Connect {
    pub fn new(backend: Backend, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let copy = Look::of(cx).copy;
        let url = Field::line(copy.base_url, "", window, cx);
        let model = Field::line(copy.model, GOOGLE_MODEL, window, cx);
        let key = Field::secret(copy.key, window, cx);
        let typed = [&url, &model, &key].map(|field| {
            field.watch(
                window,
                cx,
                |form: &mut Self, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => form.submit(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            )
        });
        Self {
            backend,
            other: false,
            protocol: ProviderProtocol::OpenAiChat,
            url,
            model,
            key,
            key_shown: false,
            busy: false,
            problem: None,
            doubt: false,
            button: cx.focus_handle(),
            _typed: typed.into(),
        }
    }

    fn switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.other = !self.other;
        self.problem = None;
        self.doubt = false;
        self.protocol = ProviderProtocol::OpenAiChat;
        let model = if self.other { "" } else { GOOGLE_MODEL };
        self.model.set(model, window, cx);
        // The first field of the other form, which may be out of view.
        let first = if self.other { &self.url } else { &self.key };
        first.focus(window, cx);
        cx.notify();
    }

    /// A service on this computer may need no key; the others do.
    fn ready(&self, cx: &Context<Self>) -> bool {
        let filled = |field: &Field| !field.text(cx).trim().is_empty();
        !self.busy
            && filled(&self.model)
            && if self.other {
                filled(&self.url)
            } else {
                filled(&self.key)
            }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready(cx) {
            return;
        }
        let key = self.key.text(cx).trim().to_owned();
        let url = self.url.text(cx).trim().to_owned();
        let (name, base_url) = if self.other {
            let host = url
                .split("://")
                .last()
                .and_then(|rest| rest.split('/').next());
            (host.unwrap_or(&url).to_owned(), url)
        } else {
            (GOOGLE_NAME.to_owned(), GOOGLE_URL.to_owned())
        };
        let saved = self.backend.core().list_providers().providers;
        let taken: Vec<String> = saved.into_iter().map(|p| p.name).collect();
        let request = SaveProviderRequest {
            name: free_name(&name, &taken),
            protocol: self.protocol,
            base_url,
            model: self.model.text(cx).trim().to_owned(),
            api_key: (!key.is_empty()).then(|| key.into()),
            clear_key: None,
            make_active: Some(false),
        };
        self.busy = true;
        self.problem = None;
        cx.notify();
        self.backend.run(
            window,
            cx,
            |core| async move { connect(&core, request).await },
            |form, tried, window, cx| {
                let copy = Look::of(cx).copy;
                form.busy = false;
                match tried {
                    Ok(None) => {
                        form.key.set("", window, cx);
                        cx.emit(Connected);
                    }
                    Ok(Some(kind)) => {
                        form.problem = Some(copy.probe(kind).to_owned());
                        form.doubt = matches!(
                            kind,
                            ProbeFailureKind::ProviderError | ProbeFailureKind::UnexpectedReply
                        );
                    }
                    // Before the try: the address, the model or the key itself.
                    Err(error) => {
                        tracing::warn!(%error, "the connection could not be saved");
                        form.problem = Some(copy.problem(&error));
                    }
                }
                if form.problem.is_some() {
                    // Brings the reason, right above the button, into view.
                    form.button.focus(window, cx);
                }
                cx.notify();
            },
        );
    }

    fn guide(look: Look) -> Div {
        let copy = look.copy;
        let step = |at: usize, text: &'static str| {
            div()
                .flex()
                .gap(SPACE_3)
                .child(
                    div()
                        .flex_none()
                        .w(SPACE_5)
                        .text_color(look.theme.text_muted)
                        .child(at.to_string()),
                )
                .child(div().flex_1().min_w_0().child(say(("step", at), text)))
        };
        div()
            .flex()
            .flex_col()
            .gap(SPACE_3)
            .child(step(1, copy.connect_step1))
            .child(div().flex().pl(SPACE_5 + SPACE_3).child(
                chip("open", copy.connect_open, look).on_click(|_, _, cx| cx.open_url(GOOGLE_PAGE)),
            ))
            .child(step(2, copy.connect_step2))
            .child(step(3, copy.connect_step3))
    }

    fn model_field(&self, look: Look, window: &Window, cx: &Context<Self>) -> Div {
        labelled(look.copy.model, look)
            .child(self.model.draw(None, None, window, cx).h(CONTROL_HEIGHT))
            .when(self.doubt, |field| {
                field.child(note("model-hint", look.copy.model_hint, look))
            })
    }

    fn details(&self, look: Look, window: &Window, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        div()
            .flex()
            .flex_col()
            .gap(SPACE_4)
            .child(choice(
                copy.protocol,
                &[
                    (ProviderProtocol::OpenAiChat, copy.protocol_openai),
                    (ProviderProtocol::AnthropicMessages, copy.protocol_anthropic),
                ],
                self.protocol,
                look,
                cx.listener(|form, protocol: &ProviderProtocol, _, cx| {
                    form.protocol = *protocol;
                    cx.notify();
                }),
            ))
            .child(
                labelled(copy.base_url, look)
                    .child(self.url.draw(None, None, window, cx).h(CONTROL_HEIGHT)),
            )
            .child(self.model_field(look, window, cx))
    }
}

impl Render for Connect {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let key = labelled(copy.key, look)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(SPACE_2)
                    .child(
                        self.key
                            .draw(None, None, window, cx)
                            .h(CONTROL_HEIGHT)
                            .flex_1()
                            .min_w(COLUMN * 0.5),
                    )
                    .child(
                        quiet(
                            "show",
                            if self.key_shown {
                                copy.hide_key
                            } else {
                                copy.show_key
                            },
                            look,
                        )
                        .on_click(cx.listener(|form, _, window, cx| {
                            form.key_shown = !form.key_shown;
                            form.key.mask(!form.key_shown, window, cx);
                            cx.notify();
                        })),
                    ),
            )
            .child(note("key-hint", copy.key_hint, look));
        div()
            .flex()
            .flex_col()
            .gap(SPACE_5)
            .child(heading(copy.connect_title))
            .child(say("why", copy.connect_why))
            .child(if self.other {
                self.details(look, window, cx)
            } else {
                Self::guide(look)
            })
            .when(self.doubt && !self.other, |form| {
                form.child(self.model_field(look, window, cx))
            })
            .child(key)
            .children(self.problem.clone().map(|why| problem(why, look)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(SPACE_3)
                    .child(
                        primary(
                            "connect",
                            if self.busy {
                                copy.connecting
                            } else {
                                copy.connect
                            },
                            look,
                        )
                        .track_focus(&self.button)
                        .disabled(!self.ready(cx))
                        .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                    )
                    .child(
                        quiet(
                            "other",
                            if self.other {
                                copy.simple
                            } else {
                                copy.advanced
                            },
                            look,
                        )
                        .disabled(self.busy)
                        .on_click(cx.listener(|form, _, window, cx| form.switch(window, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(SPACE_3)
                    .pt(SPACE_4)
                    .child(heading(copy.sent_title))
                    .child(say("sent", copy.sent_text))
                    .when(!self.other, |part| part.child(say("free", copy.sent_free)))
                    .child(say("advice", copy.sent_advice)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::free_name;

    #[test]
    fn a_new_connection_never_takes_the_name_of_a_saved_one() {
        let taken = ["AI".to_owned(), "AI 2".to_owned()];
        assert_eq!(free_name("AI", &[]), "AI");
        assert_eq!(free_name("AI", &taken), "AI 3");
    }
}
