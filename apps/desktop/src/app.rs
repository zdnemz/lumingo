//! The window: which screen is on, the way between them, and the look of all.

use app_core::api::{UiLanguage, UnitSummary};
use gpui_kit::base::{Tab, Tabs, Theme as BaseTheme, ThemeAppearance};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Axis, Context, Entity, EventEmitter, FontWeight, KeystrokeEvent, Role,
    Subscription, Window, WindowAppearance, div, px, relative,
};
use tokio::runtime::Handle;

use crate::backend::{Args, Backend};
use crate::copy::Copy;
use crate::home::Home;
use crate::lesson::Lesson;
use crate::lessons::Lessons;
use crate::lumi::{light, lumi};
use crate::practice::{Kind, Plan, Practice};
use crate::prefs::{Display, Frame, TextSize, ThemeChoice};
use crate::progress::Progress;
use crate::read::Read;
use crate::settings::Settings;
use crate::talk::Talk;
use crate::tokens::*;
use crate::ui::{Icon, Look, below, icon, place, primary, say, tip, title};
use crate::write::Write;

/// The places in the navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Home,
    Lessons,
    Practice,
    Progress,
    Settings,
}

impl Place {
    const ALL: [Self; 5] = [
        Self::Home,
        Self::Lessons,
        Self::Practice,
        Self::Progress,
        Self::Settings,
    ];

    fn name(self, copy: &Copy) -> &'static str {
        match self {
            Self::Home => copy.nav_home,
            Self::Lessons => copy.nav_lessons,
            Self::Practice => copy.nav_practice,
            Self::Progress => copy.nav_progress,
            Self::Settings => copy.nav_settings,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::Home,
            Self::Lessons => Icon::Book,
            Self::Practice => Icon::Pencil,
            Self::Progress => Icon::Bars,
            Self::Settings => Icon::Sliders,
        }
    }
}

/// What a screen asks of the window.
#[derive(Debug, Clone)]
pub enum Go {
    Lesson(Box<UnitSummary>),
    /// To the practice place, with this kind chosen.
    Choose(Kind),
    Practise(Kind, Plan),
    /// Out of a lesson or a practice, which is closed by now.
    Left(Place),
    /// Everything the learner did is deleted.
    Erased,
}

pub struct Lumingo {
    args: Args,
    runtime: Handle,
    backend: Option<Backend>,
    /// How bright Lumi is.
    light: f32,
    /// The kind the practice place opens on.
    kind: Kind,
    screen: Screen,
    _subscriptions: Vec<Subscription>,
}

enum Screen {
    Starting,
    Failed(String),
    /// A place, with the navigation next to it.
    Page(Place, AnyView, #[allow(dead_code)] Subscription),
    /// A lesson or a practice, which has the whole window.
    Session(AnyView, #[allow(dead_code)] Subscription),
}

/// Makes one look current everywhere, the text fields included.
pub fn wear(language: UiLanguage, window: &mut Window, cx: &mut App) {
    let prefs = Display::of(cx);
    let dark = match prefs.theme {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    };
    let theme = if dark { Theme::dark() } else { Theme::light() };
    cx.set_global(Look {
        theme,
        copy: Copy::of(language),
    });
    let base = BaseTheme::global_mut(cx);
    base.appearance = if dark {
        ThemeAppearance::Dark
    } else {
        ThemeAppearance::Light
    };
    let colors = &mut base.tokens.colors;
    colors.background = theme.surface;
    colors.foreground = theme.text;
    colors.primary = theme.text;
    colors.muted_foreground = theme.text_muted;
    colors.ring = theme.focus;
    colors.selection = theme.focus.opacity(0.3);
    window.set_rem_size(REM * prefs.text.scale());
    cx.refresh_windows();
}

impl Lumingo {
    pub fn new(args: Args, runtime: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Display::open(args.data_dir(), cx);
        // Indonesian is also what a new profile is set to.
        wear(UiLanguage::Id, window, cx);
        let subscriptions = vec![
            cx.observe_window_appearance(window, |_, window, cx| {
                wear(Look::of(cx).copy.language, window, cx);
            }),
            cx.observe_keystrokes(Self::shortcut),
        ];
        // Not `on_app_quit`: this view is gone by the time that runs.
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let frame = Frame::of(window.window_bounds());
            Display::change(cx, |prefs| prefs.window = Some(frame));
            if let Some(app) = this.upgrade()
                && let Some(backend) = &app.read(cx).backend
            {
                backend.close();
            }
            true
        });
        let mut app = Self {
            args,
            runtime,
            backend: None,
            light: 0.,
            kind: Kind::default(),
            screen: Screen::Starting,
            _subscriptions: subscriptions,
        };
        app.start(window, cx);
        app
    }

    /// Opens the learning engine, or goes straight home when it is open.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Screen::Starting;
        cx.notify();
        if self.backend.is_some() {
            return self.welcome(window, cx);
        }
        let open = Backend::open(self.args.clone(), self.runtime.clone());
        cx.spawn_in(window, async move |app, cx| {
            let opened = open.await;
            app.update_in(cx, |app, window, cx| match opened {
                Ok(backend) => {
                    app.backend = Some(backend);
                    app.welcome(window, cx);
                }
                Err(error) => app.fail(&error, cx),
            })
            .ok();
        })
        .detach();
    }

    fn welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else { return };
        wear(backend.core().settings().ui_language, window, cx);
        self.arrive(Place::Home, window, cx);
    }

    /// Reads how bright Lumi is by now, then shows the place.
    fn arrive(&self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else { return };
        backend.run(
            window,
            cx,
            |core| async move { core.game_state().await },
            move |app, state, window, cx| match state {
                Ok(state) => {
                    app.light = light(state.rank);
                    app.show(place, window, cx);
                }
                Err(error) => app.fail(&error, cx),
            },
        );
    }

    fn fail(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        tracing::error!(?error, "the app could not start or read its data");
        self.screen = Screen::Failed(format!("{error:#}"));
        cx.notify();
    }

    fn show(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let light = self.light;
        let (view, go) = match place {
            Place::Home => self.follow(
                cx.new(|cx| Home::new(backend, light, window, cx)),
                window,
                cx,
            ),
            Place::Lessons => {
                self.follow(cx.new(|cx| Lessons::new(backend, window, cx)), window, cx)
            }
            Place::Practice => {
                let kind = std::mem::take(&mut self.kind);
                self.follow(
                    cx.new(|cx| Practice::new(backend, kind, window, cx)),
                    window,
                    cx,
                )
            }
            Place::Progress => {
                self.follow(cx.new(|cx| Progress::new(backend, window, cx)), window, cx)
            }
            Place::Settings => self.follow(cx.new(|cx| Settings::new(backend, cx)), window, cx),
        };
        self.screen = Screen::Page(place, view, go);
        cx.notify();
    }

    /// Does what the screen asks for as long as it is on.
    fn follow<V: Render + EventEmitter<Go>>(
        &self,
        view: Entity<V>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (AnyView, Subscription) {
        let go = cx.subscribe_in(&view, window, |app, _, go: &Go, window, cx| {
            app.go(go.clone(), window, cx);
        });
        (view.into(), go)
    }

    fn go(&mut self, go: Go, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let light = self.light;
        if let Go::Practise(kind, _) = &go {
            // The practice place opens on it again afterwards.
            self.kind = *kind;
        }
        let (view, go) = match go {
            Go::Left(place) => return self.arrive(place, window, cx),
            Go::Choose(kind) => {
                self.kind = kind;
                return self.show(Place::Practice, window, cx);
            }
            Go::Erased => {
                self.light = 0.;
                return cx.notify();
            }
            Go::Lesson(unit) => self.follow(
                cx.new(|cx| Lesson::new(backend, *unit, light, window, cx)),
                window,
                cx,
            ),
            Go::Practise(Kind::Talk, plan) => self.follow(
                cx.new(|cx| Talk::new(backend, plan, light, window, cx)),
                window,
                cx,
            ),
            Go::Practise(Kind::Write, plan) => self.follow(
                cx.new(|cx| Write::new(backend, plan, light, window, cx)),
                window,
                cx,
            ),
            Go::Practise(Kind::Read, plan) => self.follow(
                cx.new(|cx| Read::new(backend, plan, light, window, cx)),
                window,
                cx,
            ),
        };
        self.screen = Screen::Session(view, go);
        cx.notify();
    }

    /// Keys that work wherever the learner is, as in any desktop program.
    fn shortcut(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let held = event.keystroke.modifiers;
        if key == "f11" && !held.modified() {
            return window.toggle_fullscreen();
        }
        if !held.control || held.alt || held.platform {
            return;
        }
        let text = Display::of(cx).text;
        let text = match key {
            "=" | "+" => text.bigger(),
            "-" => text.smaller(),
            "0" => TextSize::Normal,
            // Never out of a lesson: leaving one is asked about first.
            _ if !matches!(self.screen, Screen::Page(..)) => return,
            "," => return self.show(Place::Settings, window, cx),
            _ => {
                let at = key.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                if let Some(place) = at.and_then(|at| Place::ALL.get(at)) {
                    self.show(*place, window, cx);
                }
                return;
            }
        };
        Display::change(cx, |prefs| prefs.text = text);
        wear(Look::of(cx).copy.language, window, cx);
    }

    fn navigation(
        &self,
        here: Place,
        look: Look,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = look.theme;
        let small = below(NARROW, window);
        let count = Place::ALL.len();
        let entry = |(at, to): (usize, Place)| {
            let (name, keys) = (to.name(look.copy), format!("Ctrl+{}", at + 1));
            let chosen = to == here;
            let tab = Tab::new(name)
                .selected(chosen)
                .accessibility_label(name)
                .aria_keyshortcuts(keys.clone())
                .set_position(at + 1, count);
            place(tab, chosen, look)
                .h(CONTROL_HEIGHT_SMALL)
                .when(small, |tab| tab.justify_center().px(px(0.)))
                .map(|tab| {
                    if chosen {
                        tab.bg(t.surface)
                    } else {
                        tab.text_color(t.text_muted)
                    }
                })
                .child(icon(
                    to.icon(),
                    px(18.),
                    if chosen { t.text } else { t.text_muted },
                ))
                .when(small, |tab| tab.tooltip(tip(format!("{name}  {keys}"))))
                .when(!small, |tab| {
                    tab.group(name).child(div().flex_1().child(name)).child(
                        div()
                            .invisible()
                            .group_hover(name, |keys| keys.visible())
                            .text_color(t.text_muted)
                            .child(keys),
                    )
                })
                .on_click(cx.listener(move |app, _, window, cx| app.show(to, window, cx)))
        };
        let mut entries = Place::ALL.into_iter().enumerate().map(entry);
        // The settings are at the bottom, apart from the places to learn.
        let last = entries.next_back();
        div()
            .id("navigation")
            .role(Role::Navigation)
            .flex_none()
            .h_full()
            .w(if small {
                SIDEBAR_SMALL.into()
            } else {
                gpui_kit::DefiniteLength::from(SIDEBAR)
            })
            .p(SPACE_3)
            .flex()
            .flex_col()
            .gap(SPACE_5)
            .bg(t.sunken)
            .border_r_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(SPACE_2)
                    .pt(SPACE_2)
                    .when(small, |brand| brand.justify_center())
                    .when(!small, |brand| brand.px(SPACE_2))
                    .child(lumi(px(30.), self.light, self.light, look))
                    .when(!small, |brand| {
                        brand.child(
                            div()
                                .text_size(TEXT_LEAD)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(say("name", "Lumingo")),
                        )
                    }),
            )
            .child(
                Tabs::new("places")
                    .axis(Axis::Vertical)
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(entries.collect::<Vec<_>>())
                    .child(div().flex_1())
                    .children(last),
            )
    }

    fn message(&self, look: Look, cx: &Context<Self>) -> gpui_kit::Div {
        let (t, copy) = (look.theme, look.copy);
        let page = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(SPACE_4)
            .max_w(COLUMN);
        match &self.screen {
            Screen::Failed(reason) => page
                .child(title(copy.start_failed))
                .child(say("hint", copy.start_failed_hint))
                .child(
                    div()
                        .text_color(t.text_muted)
                        .child(say("reason", reason.clone())),
                )
                .child(
                    primary("again", copy.try_again, look)
                        .on_click(cx.listener(|app, _, window, cx| app.start(window, cx))),
                ),
            _ => page
                .text_color(t.text_muted)
                .child(say("starting", copy.starting)),
        }
    }
}

impl Render for Lumingo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let t = look.theme;
        let page = div()
            .size_full()
            .flex()
            .bg(t.background)
            .text_color(t.text)
            .font_family(FONT)
            .text_size(TEXT_BODY)
            .line_height(relative(LEADING_BODY));
        match &self.screen {
            Screen::Session(view, _) => page.child(view.clone()),
            Screen::Page(place, view, _) => page
                .text_size(TEXT_UI)
                .child(self.navigation(*place, look, window, cx))
                .child(div().flex_1().min_w_0().h_full().child(view.clone())),
            Screen::Starting | Screen::Failed(_) => page
                .items_center()
                .justify_center()
                .p(SPACE_6)
                .child(self.message(look, cx)),
        }
    }
}
