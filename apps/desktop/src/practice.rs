//! Free practice: what to do on the left, a topic and how hard it is on the right.

use app_core::api::FeedbackMode;
use curriculum::Level;
use gpui_kit::base::RadioGroup;
use gpui_kit::base::input::InputEvent;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, Context, Div, Entity, EventEmitter, Subscription, Window, div, px};

use crate::app::Go;
use crate::backend::Backend;
use crate::connect::{Connect, Connected};
use crate::copy::Copy;
use crate::field::Field;
use crate::prefs::Display;
use crate::tokens::*;
use crate::ui::{
    Icon, List, Look, Panes, chip, choice, entry, heading, icon, labelled, note, primary, quiet,
    say,
};
use crate::voice::{Setup, Sound};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Talk,
    Write,
    Read,
}

/// What a practice starts from.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Empty when the text comes from the lessons.
    pub topic: String,
    pub level: Level,
    pub mode: FeedbackMode,
    /// Said aloud, not typed.
    pub aloud: bool,
}

/// Topics to pick from, sent to the AI in English like any typed topic.
const TALK_TOPICS: [&str; 6] = [
    "Food I like",
    "My family",
    "My daily routine",
    "Weekend plans",
    "My city",
    "Films and music",
];
const WRITE_TOPICS: [&str; 5] = [
    "Introduce yourself",
    "Describe your morning",
    "A message to a friend",
    "My favourite place",
    "Something I learned this week",
];
const READ_TOPICS: [&str; 6] = [
    "A day at the market",
    "Travelling by train",
    "Animals of Indonesia",
    "A new job",
    "Healthy habits",
    "The history of coffee",
];

const LEVELS: [(Level, &str); 6] = [
    (Level::A1, "A1"),
    (Level::A2, "A2"),
    (Level::B1, "B1"),
    (Level::B2, "B2"),
    (Level::C1, "C1"),
    (Level::C2, "C2"),
];

impl Kind {
    pub const ALL: [Self; 3] = [Self::Talk, Self::Write, Self::Read];

    /// What it is called, and what the learner does.
    pub fn name(self, copy: &Copy) -> (&'static str, &'static str) {
        match self {
            Self::Talk => (copy.talk_name, copy.talk_about),
            Self::Write => (copy.write_name, copy.write_about),
            Self::Read => (copy.read_name, copy.read_about),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Talk => Icon::Bubble,
            Self::Write => Icon::Pencil,
            Self::Read => Icon::Book,
        }
    }

    fn topics(self, copy: &Copy) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Talk => (copy.talk_topic, &TALK_TOPICS),
            Self::Write => (copy.write_topic, &WRITE_TOPICS),
            Self::Read => (copy.read_topic, &READ_TOPICS),
        }
    }
}

pub struct Practice {
    backend: Backend,
    kind: Kind,
    topic: Field,
    mode: FeedbackMode,
    /// An AI is connected.
    ai: bool,
    /// The AI guide, shown in place of the setup.
    connect: Option<(Entity<Connect>, Subscription)>,
    sound: Sound,
    /// The learner wants to speak. Only a chat can be spoken.
    aloud: bool,
    /// Getting the voice ready, shown in place of the setup.
    voice: Option<Entity<Setup>>,
    panes: Panes,
    _typed: Subscription,
}

impl EventEmitter<Go> for Practice {}

impl Practice {
    pub fn new(backend: Backend, kind: Kind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (topic, typed) = Self::topic(kind, window, cx);
        let sound = Sound::of(backend.core());
        Self {
            sound,
            aloud: sound.ready(),
            voice: None,
            ai: backend.core().list_providers().active_id.is_some(),
            backend,
            kind,
            topic,
            mode: FeedbackMode::Fluency,
            connect: None,
            panes: Panes::default(),
            _typed: typed,
        }
    }

    /// The field for the topic. Its label is the question the kind asks.
    fn topic(kind: Kind, window: &mut Window, cx: &mut Context<Self>) -> (Field, Subscription) {
        let label = kind.topics(Look::of(cx).copy).0;
        let topic = Field::line(label, "", window, cx);
        let typed = topic.watch(
            window,
            cx,
            |practice: &mut Self, event, _, cx| match event {
                InputEvent::PressEnter { .. } => practice.start(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        );
        (topic, typed)
    }

    fn open(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        (self.topic, self._typed) = Self::topic(kind, window, cx);
        self.connect = None;
        self.voice = None;
        self.sound = Sound::of(self.backend.core());
        self.ai = self.backend.core().list_providers().active_id.is_some();
        self.panes.turn();
        cx.notify();
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let connect = cx.new(|cx| Connect::new(backend, window, cx));
        let done = cx.subscribe_in(
            &connect,
            window,
            |practice, _, _: &Connected, window, cx| {
                practice.open(practice.kind, window, cx);
                practice.topic.focus(window, cx);
            },
        );
        self.connect = Some((connect, done));
        self.panes.turn();
        cx.notify();
    }

    fn voice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        self.voice = Some(cx.new(|cx| Setup::new(backend, window, cx)));
        self.panes.turn();
        cx.notify();
    }

    /// The learner wants to speak, and the voice is not here yet.
    fn silent(&self) -> bool {
        self.kind == Kind::Talk && self.aloud && !self.sound.ready()
    }

    /// Chatting is the one kind there is nothing of without an AI.
    fn possible(&self) -> bool {
        self.ai || self.kind != Kind::Talk
    }

    /// Without an AI a reading comes from the lessons, whatever the topic.
    fn needs_topic(&self) -> bool {
        self.ai || self.kind != Kind::Read
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let topic = self.topic.text(cx).trim().to_owned();
        if !self.possible() || self.silent() || (topic.is_empty() && self.needs_topic()) {
            return;
        }
        let plan = Plan {
            topic,
            level: Display::of(cx).level,
            mode: self.mode,
            aloud: self.kind == Kind::Talk && self.aloud,
        };
        cx.emit(Go::Practise(self.kind, plan));
    }

    fn setup(&self, look: Look, window: &Window, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        let (name, about) = self.kind.name(copy);
        let (question, topics) = self.kind.topics(copy);
        let empty = self.topic.text(cx).trim().is_empty();
        let without_ai = match self.kind {
            _ if self.ai => None,
            Kind::Talk => Some(copy.no_ai_talk),
            Kind::Write => Some(copy.no_ai_write),
            Kind::Read => Some(copy.no_ai_read),
        };
        let page = div()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(SPACE_1)
                    .child(heading(name))
                    .child(note("about", about, look)),
            )
            .children(without_ai.map(|text| {
                let connect = if self.possible() {
                    chip("connect", copy.connect_ai, look)
                } else {
                    primary("connect", copy.connect_ai, look)
                };
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(SPACE_3)
                    .p(SPACE_4)
                    .rounded(RADIUS_CONTROL)
                    .bg(look.theme.sunken)
                    .child(say("without-ai", text))
                    .child(connect.on_click(
                        cx.listener(|practice, _, window, cx| practice.connect(window, cx)),
                    ))
            }));
        if !self.possible() {
            return page;
        }
        page.when(self.kind == Kind::Talk && self.sound.built, |page| {
            page.child(choice(
                copy.how_question,
                &[(true, copy.how_aloud), (false, copy.how_typed)],
                self.aloud,
                look,
                cx.listener(|practice, aloud: &bool, _, cx| {
                    practice.aloud = *aloud;
                    cx.notify();
                }),
            ))
        })
        .when(self.silent(), |page| {
            page.child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(SPACE_3)
                    .p(SPACE_4)
                    .rounded(RADIUS_CONTROL)
                    .bg(look.theme.sunken)
                    .child(say("without-voice", copy.voice_needed))
                    .child(primary("voice", copy.voice_get, look).on_click(
                        cx.listener(|practice, _, window, cx| practice.voice(window, cx)),
                    )),
            )
        })
        .when(self.needs_topic(), |page| {
            page.child(
                labelled(question, look)
                    .child(self.topic.draw(None, None, window, cx).h(CONTROL_HEIGHT)),
            )
            .child(
                labelled(copy.suggestions, look).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(SPACE_2)
                        .children(topics.iter().enumerate().map(|(at, &topic)| {
                            chip(("topic", at), topic, look).on_click(cx.listener(
                                move |practice, _, window, cx| {
                                    practice.topic.set(topic, window, cx);
                                    cx.notify();
                                },
                            ))
                        })),
                ),
            )
        })
        .child(
            choice(
                copy.level_question,
                &LEVELS,
                Display::of(cx).level,
                look,
                cx.listener(|_, level: &Level, _, cx| {
                    let level = *level;
                    Display::change(cx, |prefs| prefs.level = level);
                    cx.notify();
                }),
            )
            .child(note("level-hint", copy.level_hint, look)),
        )
        .when(self.kind == Kind::Talk, |page| {
            page.child(choice(
                copy.mode_question,
                &[
                    (FeedbackMode::Fluency, copy.mode_fluency),
                    (FeedbackMode::Accuracy, copy.mode_accuracy),
                ],
                self.mode,
                look,
                cx.listener(|practice, mode: &FeedbackMode, _, cx| {
                    practice.mode = *mode;
                    cx.notify();
                }),
            ))
        })
        .child(
            div().flex().child(
                primary("begin", copy.begin, look)
                    .disabled(self.silent() || (empty && self.needs_topic()))
                    .on_click(cx.listener(|practice, _, _, cx| practice.start(cx))),
            ),
        )
    }
}

impl Render for Practice {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let count = Kind::ALL.len();
        let rows = Kind::ALL.into_iter().enumerate().map(|(at, kind)| {
            let name = kind.name(copy).0;
            entry(
                (at, count),
                kind == self.kind,
                name,
                look,
                cx.listener(move |practice, _: &usize, window, cx| practice.open(kind, window, cx)),
            )
            .child(icon(kind.icon(), px(18.), look.theme.text_muted))
            .child(div().flex_1().min_w_0().child(name))
        });
        let guide: Option<AnyView> = match (&self.connect, &self.voice) {
            (Some((connect, _)), _) => Some(connect.clone().into()),
            (None, voice) => voice.clone().map(Into::into),
        };
        let detail = match guide {
            Some(guide) => div()
                .flex()
                .flex_col()
                .gap(SPACE_4)
                .child(
                    div()
                        .flex()
                        .ml(-INSET)
                        .child(quiet("back", copy.back, look).on_click(cx.listener(
                            |practice, _, window, cx| {
                                practice.open(practice.kind, window, cx);
                            },
                        ))),
                )
                .when(self.voice.is_some(), |page| {
                    page.child(heading(copy.voice_get))
                })
                .child(guide),
            None => self.setup(look, window, cx),
        };
        self.panes.draw(
            List {
                head: copy.nav_practice,
                above: None,
                rows: RadioGroup::new("kinds").children(rows),
                below: Some(note("practice-note", copy.practice_note, look).into_any_element()),
            },
            detail,
            look,
            window,
        )
    }
}
