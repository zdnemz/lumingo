//! How Lumingo looks, the help in lessons, the AI connections, and the learner's
//! data: the sections on the left, the chosen one on the right.

use std::path::PathBuf;

use app_core::api::{L1HelpMode, ProviderInfo, ProviderSource, Settings as Stored, UiLanguage};
use gpui_kit::base::RadioGroup;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, Subscription, Window, div,
};

use crate::app::{Go, wear};
use crate::backend::Backend;
use crate::connect::{Connect, Connected};
use crate::prefs::{Display, TextSize, ThemeChoice};
use crate::tokens::*;
use crate::ui::{
    List, Look, Panes, chip, choice, entry, heading, note, problem, quiet, say, setting, success,
};
use crate::voice::Setup;

const EXPORT_NAME: &str = "lumingo-export.json";

pub struct Settings {
    backend: Backend,
    part: Part,
    panes: Panes,
    /// What happened last, shown next to what caused it.
    news: Option<(Section, Result<String, String>)>,
    /// The connection that is being tested.
    testing: Option<i64>,
    /// The connection the learner is asked about before it is removed.
    dropping: Option<i64>,
    connect: Option<(Entity<Connect>, Subscription)>,
    /// The question before everything is deleted.
    asking: bool,
    cancel: FocusHandle,
    /// The button that opens the AI guide. The keyboard comes back to it.
    guide: FocusHandle,
    busy: bool,
    /// Made when its part is opened.
    sound: Option<Entity<Setup>>,
}

/// What the list on the left holds.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Display,
    Learning,
    Ai,
    Voice,
    Data,
    About,
}

/// Where news is shown.
#[derive(Clone, Copy, PartialEq)]
enum Section {
    Display,
    Learning,
    Ai,
    Export,
    Erase,
}

impl EventEmitter<Go> for Settings {}

impl Settings {
    pub fn new(backend: Backend, cx: &mut Context<Self>) -> Self {
        Self {
            backend,
            part: Part::Display,
            panes: Panes::default(),
            news: None,
            testing: None,
            dropping: None,
            connect: None,
            asking: false,
            cancel: cx.focus_handle(),
            guide: cx.focus_handle(),
            busy: false,
            sound: None,
        }
    }

    fn tell(&mut self, section: Section, news: Result<String, String>, cx: &mut Context<Self>) {
        self.news = Some((section, news));
        cx.notify();
    }

    /// Changes what the engine keeps. `then` runs once it is stored.
    fn store(
        &mut self,
        section: Section,
        change: impl FnOnce(&mut Stored),
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut settings = self.backend.core().settings();
        change(&mut settings);
        self.news = None;
        self.backend.run(
            window,
            cx,
            |core| async move { core.update_settings(settings).await },
            move |page, stored, window, cx| match stored {
                Ok(_) => {
                    then(page, window, cx);
                    cx.notify();
                }
                Err(error) => {
                    let why = Look::of(cx).copy.problem(&error);
                    page.tell(section, Err(why), cx);
                }
            },
        );
    }

    fn speak(&mut self, language: UiLanguage, window: &mut Window, cx: &mut Context<Self>) {
        self.store(
            Section::Display,
            |settings| settings.ui_language = language,
            move |_, window, cx| {
                wear(language, window, cx);
            },
            window,
            cx,
        );
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let connect = cx.new(|cx| Connect::new(backend, window, cx));
        let done = cx.subscribe_in(&connect, window, |page, _, _: &Connected, window, cx| {
            page.connect = None;
            page.guide.focus(window, cx);
            page.panes.turn();
            let news = Look::of(cx).copy.connected.to_owned();
            page.tell(Section::Ai, Ok(news), cx);
        });
        self.connect = Some((connect, done));
        self.panes.turn();
        self.news = None;
        cx.notify();
    }

    fn test(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.testing = Some(id);
        self.news = None;
        cx.notify();
        self.backend.run(
            window,
            cx,
            move |core| async move { core.test_provider(id).await },
            |page, report, _, cx| {
                let copy = Look::of(cx).copy;
                page.testing = None;
                let news = match report {
                    Ok(report) => match report.failure {
                        None => Ok(copy.ai_works.to_owned()),
                        Some(failure) => Err(copy.probe(failure.kind).to_owned()),
                    },
                    Err(error) => Err(copy.problem(&error)),
                };
                page.tell(Section::Ai, news, cx);
            },
        );
    }

    /// Uses a connection, or disconnects it.
    fn change_ai(&mut self, id: i64, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.news = None;
        self.dropping = None;
        self.backend.run(
            window,
            cx,
            move |core| async move {
                if keep {
                    core.activate_provider(id).await?;
                } else {
                    core.delete_provider(id).await?;
                }
                Ok(())
            },
            |page, changed, _, cx| {
                if let Err(error) = changed {
                    let why = Look::of(cx).copy.problem(&error);
                    page.tell(Section::Ai, Err(why), cx);
                }
                cx.notify();
            },
        );
    }

    /// Asks where the copy goes, then writes it there.
    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = std::env::home_dir().unwrap_or_default();
        let asked = cx.prompt_for_new_path(&start, Some(EXPORT_NAME));
        // Without a file dialog on this system the copy goes to the data folder.
        let otherwise = Display::dir(cx).map(|dir| dir.join(EXPORT_NAME));
        self.busy = true;
        self.news = None;
        cx.notify();
        cx.spawn_in(window, async move |page, cx| {
            let path = match asked.await {
                Ok(Ok(chosen)) => chosen,
                _ => otherwise,
            };
            page.update_in(cx, |page, window, cx| match path {
                Some(path) => page.write_export(path, window, cx),
                None => {
                    page.busy = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn write_export(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let shown = path.display().to_string();
        self.backend.run(
            window,
            cx,
            move |core| async move {
                let bundle = core.export().await?;
                Ok(serde_json::to_vec_pretty(&bundle)
                    .map_err(anyhow::Error::from)
                    .and_then(|json| Ok(std::fs::write(path, json)?)))
            },
            move |page, written: anyhow::Result<anyhow::Result<()>>, _, cx| {
                let copy = Look::of(cx).copy;
                page.busy = false;
                let news = match written.and_then(|done| done) {
                    Ok(()) => Ok(copy.exported(&shown)),
                    Err(error) => Err(copy.problem(&error)),
                };
                page.tell(Section::Export, news, cx);
            },
        );
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        self.backend.run(
            window,
            cx,
            |core| async move { core.delete_all_data().await },
            |page, deleted, _, cx| {
                let copy = Look::of(cx).copy;
                page.busy = false;
                page.asking = false;
                let news = match deleted {
                    Ok(_) => {
                        cx.emit(Go::Erased);
                        Ok(copy.deleted.to_owned())
                    }
                    Err(error) => Err(copy.problem(&error)),
                };
                page.tell(Section::Erase, news, cx);
            },
        );
    }

    fn section(head: &'static str) -> Div {
        div().child(heading(head))
    }

    fn open(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        self.sound = (part == Part::Voice).then(|| {
            let backend = self.backend.clone();
            cx.new(|cx| Setup::new(backend, window, cx))
        });
        self.panes.turn();
        // A question or an answer does not wait in a part that is closed.
        self.connect = None;
        self.dropping = None;
        self.asking = false;
        self.news = None;
        cx.notify();
    }

    fn news(&self, section: Section, look: Look) -> Option<Div> {
        let (_, news) = self.news.as_ref().filter(|(place, _)| *place == section)?;
        Some(match news {
            Ok(text) => success(text.clone(), look),
            Err(text) => problem(text.clone(), look),
        })
    }

    fn display(&self, look: Look, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        let prefs = Display::of(cx);
        Self::section(copy.display)
            .children(self.news(Section::Display, look))
            .child(setting(
                choice(
                    copy.language_label,
                    &[
                        (UiLanguage::Id, "Bahasa Indonesia"),
                        (UiLanguage::En, "English"),
                    ],
                    copy.language,
                    look,
                    cx.listener(|page, language: &UiLanguage, window, cx| {
                        page.speak(*language, window, cx);
                    }),
                ),
                None,
                look,
            ))
            .child(setting(
                choice(
                    copy.theme,
                    &[
                        (ThemeChoice::System, copy.theme_system),
                        (ThemeChoice::Light, copy.theme_light),
                        (ThemeChoice::Dark, copy.theme_dark),
                    ],
                    prefs.theme,
                    look,
                    |theme, window, cx| {
                        let theme = *theme;
                        Display::change(cx, |prefs| prefs.theme = theme);
                        wear(Look::of(cx).copy.language, window, cx);
                    },
                ),
                None,
                look,
            ))
            .child(setting(
                choice(
                    copy.text_size,
                    &[
                        (TextSize::Normal, copy.text_normal),
                        (TextSize::Large, copy.text_large),
                        (TextSize::Largest, copy.text_largest),
                    ],
                    prefs.text,
                    look,
                    |text, window, cx| {
                        let text = *text;
                        Display::change(cx, |prefs| prefs.text = text);
                        wear(Look::of(cx).copy.language, window, cx);
                    },
                ),
                None,
                look,
            ))
    }

    fn learning(&self, look: Look, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        let help = self.backend.core().settings().l1_help_mode;
        Self::section(copy.learning)
            .children(self.news(Section::Learning, look))
            .child(setting(
                choice(
                    copy.l1_help,
                    &[
                        (L1HelpMode::Auto, copy.automatic),
                        (L1HelpMode::On, copy.on),
                        (L1HelpMode::Off, copy.off),
                    ],
                    help,
                    look,
                    cx.listener(|page, help: &L1HelpMode, window, cx| {
                        let help = *help;
                        page.store(
                            Section::Learning,
                            |settings| settings.l1_help_mode = help,
                            |_, _, _| {},
                            window,
                            cx,
                        );
                    }),
                ),
                Some(copy.l1_help_hint),
                look,
            ))
    }

    fn connection(
        &self,
        ai: &ProviderInfo,
        look: Look,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let copy = look.copy;
        let id = ai.id;
        let testing = self.testing == Some(id);
        let from_env = ai.source == ProviderSource::Env;
        let detail = if ai.is_active {
            format!("{} · {}", ai.model, copy.ai_in_use)
        } else {
            ai.model.clone()
        };
        // The buttons of each connection say which one they are for.
        let act = |key: &'static str, label: &'static str| {
            quiet(key, label, look).accessibility_label(format!("{label}: {}", ai.name))
        };
        div()
            .id(("ai", usize::try_from(id).unwrap_or_default()))
            .py(SPACE_4)
            .border_t_1()
            .border_color(look.theme.border)
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(say("name", ai.name.clone())),
            )
            .child(note("model", detail, look))
            .when(from_env, |row| row.child(note("env", copy.ai_env, look)))
            .child(if self.dropping == Some(id) {
                div()
                    .pt(SPACE_2)
                    .child(say("sure", copy.ai_remove_sure))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(SPACE_2)
                            .pt(SPACE_2)
                            .child(
                                chip("keep", copy.cancel, look)
                                    .track_focus(&self.cancel)
                                    .on_click(cx.listener(|page, _, _, cx| {
                                        page.dropping = None;
                                        cx.notify();
                                    })),
                            )
                            .child(chip("drop", copy.ai_remove_yes, look).on_click(cx.listener(
                                move |page, _, window, cx| page.change_ai(id, false, window, cx),
                            ))),
                    )
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .pt(SPACE_2)
                    .ml(-INSET)
                    .when(!ai.is_active, |row| {
                        row.child(act("use", copy.ai_use).on_click(cx.listener(
                            move |page, _, window, cx| page.change_ai(id, true, window, cx),
                        )))
                    })
                    .child(
                        act(
                            "test",
                            if testing {
                                copy.ai_testing
                            } else {
                                copy.ai_test
                            },
                        )
                        .disabled(self.testing.is_some())
                        .on_click(cx.listener(
                            move |page, _, window, cx| {
                                page.test(id, window, cx);
                            },
                        )),
                    )
                    .when(!from_env, |row| {
                        row.child(act("remove", copy.ai_remove).on_click(cx.listener(
                            move |page, _, window, cx| {
                                // One question at a time: both use the same handle.
                                page.asking = false;
                                page.dropping = Some(id);
                                page.cancel.focus(window, cx);
                                cx.notify();
                            },
                        )))
                    })
            })
    }

    fn ai(&self, look: Look, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        let list = self.backend.core().list_providers();
        let none = list.providers.is_empty();
        Self::section(copy.ai)
            .children((!list.problems.is_empty()).then(|| {
                let problems = list.problems.join(" ");
                problem(format!("{} {problems}", copy.ai_file_broken), look)
            }))
            .when(none, |part| part.child(say("none", copy.ai_none)))
            .when(!none, |part| {
                part.child(
                    div().children(
                        list.providers
                            .iter()
                            .map(|ai| self.connection(ai, look, cx)),
                    ),
                )
            })
            .children(self.news(Section::Ai, look))
            .child(
                div().flex().child(
                    chip(
                        "connect",
                        if none { copy.connect_ai } else { copy.ai_other },
                        look,
                    )
                    .track_focus(&self.guide)
                    .on_click(cx.listener(|page, _, window, cx| page.connect(window, cx))),
                ),
            )
    }

    fn data(&self, look: Look, cx: &Context<Self>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let dir = Display::dir(cx);
        let action = |button: gpui_kit::base::Button, hint: gpui_kit::Div| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(SPACE_2)
                .child(button)
                .child(hint)
        };
        let delete = if self.asking {
            div()
                .flex()
                .flex_col()
                .gap(SPACE_3)
                .p(SPACE_5)
                .rounded(RADIUS_CONTROL)
                .bg(t.danger_soft)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(say("sure", copy.delete_question)),
                )
                .child(say("delete-hint", copy.delete_hint))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(SPACE_3)
                        .child(
                            chip("cancel", copy.cancel, look)
                                .track_focus(&self.cancel)
                                .disabled(self.busy)
                                .on_click(cx.listener(|page, _, _, cx| {
                                    page.asking = false;
                                    cx.notify();
                                })),
                        )
                        .child(
                            chip(
                                "yes",
                                if self.busy {
                                    copy.delete_busy
                                } else {
                                    copy.delete_yes
                                },
                                look,
                            )
                            .text_color(t.danger)
                            .border_color(t.danger)
                            .disabled(self.busy)
                            .on_click(cx.listener(|page, _, window, cx| page.delete(window, cx))),
                        ),
                )
        } else {
            action(
                chip("delete", copy.delete, look)
                    .text_color(t.danger)
                    .disabled(self.busy)
                    .on_click(cx.listener(|page, _, window, cx| {
                        page.dropping = None;
                        page.asking = true;
                        page.cancel.focus(window, cx);
                        page.news = None;
                        cx.notify();
                    })),
                note("delete-hint", copy.delete_hint, look),
            )
        };
        Self::section(copy.data)
            .children(dir.map(|dir| {
                let shown = dir.display().to_string();
                action(
                    chip("folder", copy.open_folder, look)
                        .on_click(move |_, _, cx| cx.open_with_system(&dir)),
                    div()
                        .flex()
                        .flex_col()
                        .child(note("where", copy.data_where, look))
                        .child(note("folder-path", shown, look)),
                )
            }))
            .child(action(
                chip(
                    "export",
                    if self.busy && !self.asking {
                        copy.export_busy
                    } else {
                        copy.export
                    },
                    look,
                )
                .disabled(self.busy)
                .on_click(cx.listener(|page, _, window, cx| page.export(window, cx))),
                note("export-hint", copy.export_hint, look),
            ))
            .children(self.news(Section::Export, look))
            .child(delete)
            .children(self.news(Section::Erase, look))
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let parts = [
            (Part::Display, copy.display),
            (Part::Learning, copy.learning),
            (Part::Ai, copy.ai),
            (Part::Voice, copy.voice),
            (Part::Data, copy.data),
            (Part::About, copy.about),
        ];
        let count = parts.len();
        let rows = parts.into_iter().enumerate().map(|(at, (part, name))| {
            entry(
                (at, count),
                part == self.part,
                name,
                look,
                cx.listener(move |page, _: &usize, window, cx| page.open(part, window, cx)),
            )
            .child(name)
        });
        let detail = match (&self.connect, self.part) {
            (Some((connect, _)), _) => div()
                .child(
                    div()
                        .flex()
                        .ml(-INSET)
                        .child(quiet("back", copy.back, look).on_click(cx.listener(
                            |page, _, window, cx| {
                                page.connect = None;
                                page.panes.turn();
                                page.guide.focus(window, cx);
                                cx.notify();
                            },
                        ))),
                )
                .child(connect.clone()),
            (None, Part::Display) => self.display(look, cx),
            (None, Part::Learning) => self.learning(look, cx),
            (None, Part::Ai) => self.ai(look, cx),
            (None, Part::Voice) => Self::section(copy.voice).children(self.sound.clone()),
            (None, Part::Data) => self.data(look, cx),
            (None, Part::About) => Self::section(copy.about)
                .child(say("version", copy.version(env!("CARGO_PKG_VERSION"))))
                .child(say("licences", copy.about_text))
                .child(say("font", copy.about_font)),
        };
        self.panes.draw(
            List {
                head: copy.nav_settings,
                above: None,
                rows: RadioGroup::new("parts").children(rows),
                below: None,
            },
            detail,
            look,
            window,
        )
    }
}
