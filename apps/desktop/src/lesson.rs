//! One lesson: a task at a time, a check, what was right, and the next one.
//! Scores and accepted answers come from the engine; nothing is judged here.

use app_core::api::{
    ActivityAnswer, ActivityBody, ActivityOutcomeView, ActivityPresentation, ActivityResultView,
    AudioLineView, FeedbackView, ItemOutcomeView, L1HelpMode, NextActivity, QuestionPrompt,
    SessionKind, SpeakRequest, StartSessionRequest, StopRequest, SubmitActivityRequest,
    UnitSummary,
};
use app_core::{AppCore, CoreResult};
use curriculum::{Level, PresentationKind, Unit, VocabItem};
use gpui_kit::base::RadioGroup;
use gpui_kit::base::input::InputEvent;
use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, Role,
    ScrollHandle, Subscription, Window, div, px, relative,
};

use crate::answer::{Draft, shape, supported};
use crate::app::{Go, Place};
use crate::backend::Backend;
use crate::chat::{Chat, Over, Topic};
use crate::field::{Field, Mark};
use crate::lumi::{finished, light};
use crate::tokens::*;
use crate::ui::{
    Icon, Look, Question, bottom_bar, centred, chip, icon, labelled, lead, note, options, passage,
    primary, problem, quiet, say, scroll, title,
};
use crate::voice::{Listen, Sound};

impl EventEmitter<Go> for Lesson {}

pub struct Lesson {
    backend: Backend,
    unit: UnitSummary,
    session: Option<i64>,
    /// What the unit teaches, before its first task.
    pages: Vec<Page>,
    /// The first task, while the pages are read.
    first: Option<NextActivity>,
    /// Conversations that were left out for want of an AI.
    talks: usize,
    step: Step,
    /// The question "leave this lesson?" is on screen.
    leaving: bool,
    /// The light before this lesson.
    light: f32,
    focus: FocusHandle,
    next_button: FocusHandle,
    check_button: FocusHandle,
    stay_button: FocusHandle,
    /// The first word left in a word bank.
    bank: FocusHandle,
    /// Replaced with each task, so every one starts at its top.
    scroll: ScrollHandle,
}

enum Step {
    Loading,
    Failed(String),
    /// A page of what the unit teaches.
    Learn(usize),
    Task(Box<Task>),
    Done {
        passed: bool,
        /// Why tasks were left out, when some were.
        left_out: Option<String>,
        light: f32,
    },
}

struct Task {
    answered: u32,
    total: u32,
    activity: ActivityPresentation,
    draft: Draft,
    fields: Vec<Field>,
    /// A roleplay that has begun.
    chat: Option<Entity<Chat>>,
    /// Plays what a listening task is about.
    listen: Option<Entity<Listen>>,
    /// The row a picked meaning goes to, in a matching task.
    row: usize,
    checking: bool,
    /// Why the last check did not go through.
    problem: Option<String>,
    result: Option<ActivityResultView>,
    _subscriptions: Vec<Subscription>,
}

/// Something to read before the tasks.
enum Page {
    Explain {
        kind: PresentationKind,
        text: String,
        examples: Vec<(String, Option<String>)>,
    },
    Words(Vec<VocabItem>),
    Dialogue {
        title: String,
        context: String,
        turns: Vec<(String, String)>,
    },
}

/// Words on one page: few enough to take in at once.
const WORDS_ON_A_PAGE: usize = 4;

/// What the unit teaches, a page at a time. `translate` adds the Indonesian to
/// the examples.
fn pages(unit: Unit, translate: bool, look: Look) -> Vec<Page> {
    let copy = look.copy;
    let explained = unit.presentation.into_iter().map(|block| Page::Explain {
        kind: block.kind,
        text: copy.pick(&block.text),
        examples: block
            .examples
            .unwrap_or_default()
            .into_iter()
            .map(|example| (example.en, example.id.filter(|_| translate)))
            .collect(),
    });
    let words = unit.targets.vocabulary.chunks(WORDS_ON_A_PAGE);
    let words = words.map(|some| Page::Words(some.to_vec()));
    let dialogues = unit.dialogues.into_iter().map(|dialogue| Page::Dialogue {
        title: dialogue.title,
        context: copy.pick(&dialogue.context),
        turns: dialogue
            .turns
            .into_iter()
            .map(|turn| (turn.speaker, turn.text))
            .collect(),
    });
    explained.chain(words).chain(dialogues).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Verdict {
    Correct,
    Almost,
    Wrong,
    /// Kept, but without a score.
    Saved,
}

impl Verdict {
    fn of(result: &ActivityResultView) -> Self {
        match result.score {
            Some(score) if score >= 0.7 => Self::Correct,
            Some(score) if score >= 0.4 => Self::Almost,
            Some(_) => Self::Wrong,
            None => Self::Saved,
        }
    }
}

/// Starts the lesson and leaves out what this app has no controls for yet. A
/// conversation is left out too while there is no AI to talk to.
async fn begin(core: &AppCore, unit_id: &str) -> CoreResult<(Unit, NextActivity, usize)> {
    let session = core
        .start_session(StartSessionRequest {
            kind: SessionKind::Lesson,
            unit_id: Some(unit_id.to_owned()),
            activity_id: None,
            mode: None,
            topic: None,
            level: None,
            speak: None,
        })
        .await?
        .id;
    let ai = core.list_providers().active_id.is_some();
    let unit = core.unit(unit_id).await?.unit;
    let mut talks = 0;
    for activity in &unit.activities {
        if !supported(activity.activity_type(), ai) {
            talks += usize::from(supported(activity.activity_type(), true));
            core.skip_activity(session, activity.id().to_owned())
                .await?;
        }
    }
    Ok((unit, core.next_activity(session).await?, talks))
}

impl Lesson {
    pub fn new(
        backend: Backend,
        unit: UnitSummary,
        light: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut lesson = Self {
            backend,
            unit,
            session: None,
            pages: Vec::new(),
            first: None,
            talks: 0,
            step: Step::Loading,
            leaving: false,
            light,
            focus: cx.focus_handle(),
            next_button: cx.focus_handle(),
            check_button: cx.focus_handle(),
            stay_button: cx.focus_handle(),
            bank: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        };
        lesson.load(window, cx);
        lesson
    }

    /// The start of the lesson, or the next task of the session that is running.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step = Step::Loading;
        self.focus.focus(window, cx);
        cx.notify();
        if let Some(id) = self.session {
            return self.backend.run(
                window,
                cx,
                move |core| async move { core.next_activity(id).await },
                |lesson, next, window, cx| match next {
                    Ok(next) => lesson.show(next, window, cx),
                    Err(error) => lesson.fail(&error, cx),
                },
            );
        }
        let unit = self.unit.id.clone();
        self.backend.run(
            window,
            cx,
            move |core| async move { begin(&core, &unit).await },
            |lesson, begun, window, cx| match begun {
                Ok((unit, next, talks)) => {
                    lesson.talks = talks;
                    let help = lesson.backend.core().settings().l1_help_mode;
                    let translate = match help {
                        L1HelpMode::Auto => unit.level <= Level::A2,
                        help => help == L1HelpMode::On,
                    };
                    lesson.session = Some(next.session_id);
                    lesson.pages = pages(unit, translate, Look::of(cx));
                    lesson.first = Some(next);
                    lesson.learn(0, window, cx);
                }
                Err(error) => lesson.fail(&error, cx),
            },
        );
    }

    /// Shows a page of what the unit teaches, or the first task after the last.
    fn learn(&mut self, page: usize, window: &mut Window, cx: &mut Context<Self>) {
        if page < self.pages.len() {
            self.scroll = ScrollHandle::new();
            self.step = Step::Learn(page);
            self.next_button.focus(window, cx);
            cx.notify();
        } else if let Some(first) = self.first.take() {
            self.show(first, window, cx);
        }
    }

    fn fail(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        tracing::error!(?error, "the lesson could not go on");
        self.step = Step::Failed(Look::of(cx).copy.problem(error));
        cx.notify();
    }

    fn show(&mut self, next: NextActivity, window: &mut Window, cx: &mut Context<Self>) {
        self.session = Some(next.session_id);
        let total = shown(&next);
        let Some(activity) = next.activity else {
            let mute = next.unavailable.iter().filter(|a| a.needs_speech).count();
            let rest = next.unavailable.len().saturating_sub(mute + self.talks);
            let built = Sound::of(self.backend.core()).built;
            let left_out = Look::of(cx).copy.left_out(self.talks, (mute, built), rest);
            return self.finish(left_out, window, cx);
        };
        let Some(shape) = shape(&activity) else {
            let error = anyhow::anyhow!("no controls for the activity {}", activity.id);
            return self.fail(&error, cx);
        };
        let long = matches!(
            activity.body,
            ActivityBody::Production { .. } | ActivityBody::Mediation { .. }
        );
        let label = Look::of(cx).copy.your_answer;
        let mut subscriptions = Vec::new();
        let mut fields = Vec::new();
        for at in 0..shape.fields {
            let label = if shape.fields > 1 {
                format!("{label} {}", at + 1)
            } else {
                label.to_owned()
            };
            let field = if long {
                Field::area(label, (5, 12), false, window, cx)
            } else {
                Field::line(label, "", window, cx)
            };
            subscriptions.push(field.watch(
                window,
                cx,
                move |lesson: &mut Self, event, window, cx| match event {
                    InputEvent::Change => lesson.typed(at, cx),
                    InputEvent::PressEnter { .. } if !long => lesson.enter(at, window, cx),
                    _ => {}
                },
            ));
            fields.push(field);
        }
        // How often it can be played, when that is limited.
        let plays = match &activity.body {
            ActivityBody::Mcq { audio: Some(_), .. }
            | ActivityBody::Dictation { .. }
            | ActivityBody::MinimalPairsListen { .. }
            | ActivityBody::Shadowing { .. } => Some(None),
            ActivityBody::ListeningSet {
                replays_allowed, ..
            } => Some(Some(replays_allowed.saturating_add(1))),
            _ => None,
        };
        let listen = plays.map(|left| {
            let what = SpeakRequest::Activity {
                session_id: next.session_id,
                activity_id: activity.id.clone(),
                line: None,
            };
            let backend = self.backend.clone();
            let listen = cx.new(|cx| Listen::new(backend, what, left, window, cx));
            // The lines of a text to repeat show which one is playing.
            subscriptions.push(cx.observe(&listen, |_, _, cx| cx.notify()));
            listen
        });
        self.scroll = ScrollHandle::new();
        self.step = Step::Task(Box::new(Task {
            answered: next.answered,
            total,
            activity,
            draft: Draft::empty(shape),
            fields,
            chat: None,
            listen,
            row: 0,
            checking: false,
            problem: None,
            result: None,
            _subscriptions: subscriptions,
        }));
        self.focus_task(window, cx);
        cx.notify();
    }

    /// Puts the keyboard where the learner goes on: the first empty field, the
    /// words to pick from, or the button after a check.
    fn focus_task(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Step::Task(task) = &self.step else { return };
        let typed = task.draft.typed.iter();
        let empty = typed.take_while(|text| !text.trim().is_empty()).count();
        let words = matches!(
            task.activity.body,
            ActivityBody::Reorder { .. } | ActivityBody::Match { .. }
        );
        if task.result.is_some() {
            self.next_button.focus(window, cx);
        } else if let Some(listen) = &task.listen {
            let button = listen.read(cx).focus.clone();
            button.focus(window, cx);
        } else if let Some(field) = task.fields.get(empty).or(task.fields.last()) {
            field.focus(window, cx);
        } else if words && task.draft.answer(&task.activity.body).is_none() {
            self.bank.focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }

    /// The task on screen, while its answer can still change.
    fn open_task(&mut self) -> Option<&mut Task> {
        match &mut self.step {
            Step::Task(task) if !task.checking && task.result.is_none() => Some(task),
            _ => None,
        }
    }

    fn typed(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(task) = self.open_task() else { return };
        if let (Some(field), Some(slot)) = (task.fields.get(at), task.draft.typed.get_mut(at)) {
            *slot = field.text(cx);
            cx.notify();
        }
    }

    fn pick(&mut self, question: usize, choice: usize, cx: &mut Context<Self>) {
        let choice = u32::try_from(choice).ok();
        if let Some(slot) = self
            .open_task()
            .and_then(|t| t.draft.picks.get_mut(question))
        {
            *slot = choice;
            cx.notify();
        }
    }

    /// Puts a meaning on the current row and moves on to the next empty one.
    fn pair(&mut self, choice: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.open_task() else { return };
        if let Some(slot) = task.draft.picks.get_mut(task.row) {
            *slot = u32::try_from(choice).ok();
        }
        let empty = task.draft.picks.iter().position(Option::is_none);
        task.row = empty.unwrap_or(task.row);
        self.focus_bank(empty.is_some(), window, cx);
    }

    fn unpair(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.open_task() else { return };
        if let Some(slot) = task.draft.picks.get_mut(row) {
            *slot = None;
        }
        task.row = row;
        self.focus_bank(true, window, cx);
    }

    /// The pressed word has moved, and the keyboard focus would go with it: on to
    /// the next word, or to the check when none is left.
    fn focus_bank(&self, words_left: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = if words_left {
            &self.bank
        } else {
            &self.check_button
        };
        target.focus(window, cx);
        cx.notify();
    }

    fn place(&mut self, word: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.open_task() else { return };
        match task.draft.order.iter().position(|&w| w == word) {
            Some(at) => {
                task.draft.order.remove(at);
            }
            None => task.draft.order.push(word),
        }
        let words_left = task.draft.answer(&task.activity.body).is_none();
        self.focus_bank(words_left, window, cx);
    }

    /// Enter in a field: on to the next empty field, or check.
    fn enter(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.open_task() else { return };
        let empty = |i: &usize| {
            task.draft
                .typed
                .get(*i)
                .is_some_and(|text| text.trim().is_empty())
        };
        let count = task.fields.len();
        let next = (at + 1..count).chain(0..at).find(empty);
        match next.and_then(|i| task.fields.get(i)) {
            Some(field) => field.focus(window, cx),
            None => self.check(window, cx),
        }
    }

    fn check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.open_task() else { return };
        if let Some(answer) = task.draft.answer(&task.activity.body) {
            self.submit(answer, window, cx);
        }
    }

    /// Opens the conversation of a roleplay. Lumi speaks first.
    fn converse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let copy = Look::of(cx).copy;
        let backend = self.backend.clone();
        let Some(session) = self.session else { return };
        let Some(task) = self.open_task() else { return };
        let ActivityBody::Roleplay {
            goals, max_turns, ..
        } = &task.activity.body
        else {
            return;
        };
        let before = backend.core().snapshot().active_session;
        let topic = Topic {
            session,
            since: before.map_or(0, |now| now.turn),
            intro: std::iter::once(format!("{}:", copy.goals))
                .chain(goals.iter().map(|goal| copy.pick(goal)))
                .collect(),
            limit: usize::try_from(*max_turns).ok(),
            aloud: false,
        };
        let chat = cx.new(|cx| Chat::new(backend, topic, window, cx));
        task._subscriptions.push(cx.subscribe_in(
            &chat,
            window,
            |lesson, _, _: &Over, window, cx| {
                lesson.submit(ActivityAnswer::RoleplayFinish, window, cx);
            },
        ));
        task.chat = Some(chat);
        self.submit(ActivityAnswer::RoleplayStart, window, cx);
    }

    fn submit(&mut self, answer: ActivityAnswer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session_id) = self.session else {
            return;
        };
        let Some(task) = self.open_task() else { return };
        task.checking = true;
        task.problem = None;
        let begins = answer == ActivityAnswer::RoleplayStart;
        let request = SubmitActivityRequest {
            session_id,
            activity_id: task.activity.id.clone(),
            answer,
        };
        cx.notify();
        self.backend.run(
            window,
            cx,
            |core| async move { core.submit_activity(request).await },
            move |lesson, response, window, cx| {
                let Step::Task(task) = &mut lesson.step else {
                    return;
                };
                task.checking = false;
                match response {
                    // Nobody listened, so there is nothing to say about it.
                    Ok(_) if said(&task.activity.body) => lesson.load(window, cx),
                    Ok(response) => {
                        task.result = response.result;
                        if task.result.is_some() {
                            if let Some(chat) = &task.chat {
                                chat.update(cx, Chat::close);
                            }
                            lesson.next_button.focus(window, cx);
                        }
                    }
                    Err(error) => {
                        task.problem = Some(Look::of(cx).copy.problem(&error));
                        if begins {
                            task.chat = None;
                        }
                        lesson.check_button.focus(window, cx);
                    }
                }
                cx.notify();
            },
        );
    }

    fn finish(&mut self, left_out: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.session else { return };
        self.backend.run(
            window,
            cx,
            move |core| async move {
                let ended = core.stop_session(id, StopRequest { cancel: false }).await?;
                Ok((ended.feedback, core.game_state().await?.rank))
            },
            move |lesson, ended, window, cx| match ended {
                Ok((feedback, rank)) => {
                    lesson.session = None;
                    lesson.step = Step::Done {
                        passed: matches!(
                            feedback,
                            Some(FeedbackView::Unit { summary }) if summary.passed
                        ),
                        left_out,
                        light: light(rank),
                    };
                    lesson.next_button.focus(window, cx);
                    cx.notify();
                }
                Err(error) => lesson.fail(&error, cx),
            },
        );
    }

    /// Asks first when there is an answer to walk away from.
    fn ask_to_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.step {
            Step::Task(task) if task.answered > 0 || task.result.is_some() => {
                self.leaving = !self.leaving;
                if self.leaving {
                    self.stay_button.focus(window, cx);
                } else {
                    self.focus_task(window, cx);
                }
                cx.notify();
            }
            _ => self.leave(window, cx),
        }
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.session.take() else {
            return cx.emit(Go::Left(Place::Home));
        };
        self.step = Step::Loading;
        self.leaving = false;
        cx.notify();
        self.backend.run(
            window,
            cx,
            move |core| async move { core.stop_session(id, StopRequest { cancel: true }).await },
            |_, stopped, _, cx| {
                if let Err(error) = stopped {
                    tracing::warn!(%error, "the lesson was not closed cleanly");
                }
                cx.emit(Go::Left(Place::Home));
            },
        );
    }

    /// Enter checks, Escape leaves, a number picks an option. A focused button or
    /// field keeps its own Enter.
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.is_held || event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => self.ask_to_leave(window, cx),
            "enter" if !window.default_prevented() && !self.leaving => match self.step {
                Step::Learn(page) => self.learn(page + 1, window, cx),
                _ => self.check(window, cx),
            },
            key => {
                let Ok(number @ 1..=9) = key.parse::<usize>() else {
                    return;
                };
                if let Step::Task(task) = &self.step
                    && let ActivityBody::Mcq { options, .. } = &task.activity.body
                    && number <= options.len()
                {
                    // Enter checks now, also when the play button had the focus.
                    self.focus.focus(window, cx);
                    self.pick(0, number - 1, cx);
                }
            }
        }
    }

    fn top_bar(&self, look: Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = look.theme;
        // The pages to read count like the tasks: both are steps of the lesson.
        let pages = u32::try_from(self.pages.len()).unwrap_or(u32::MAX);
        let (done, total) = match &self.step {
            Step::Task(task) => (
                pages + task.answered + u32::from(task.result.is_some()),
                Some((pages + task.answered + 1, pages + task.total)),
            ),
            Step::Learn(page) => {
                let page = u32::try_from(*page).unwrap_or(u32::MAX);
                let tasks = self.first.as_ref().map_or(0, shown);
                (page, Some((page + 1, pages + tasks)))
            }
            _ => (0, None),
        };
        let bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(SPACE_5)
            .px(SPACE_5)
            .py(SPACE_4)
            .child(
                quiet("leave", look.copy.leave, look)
                    .on_click(cx.listener(|lesson, _, window, cx| lesson.ask_to_leave(window, cx))),
            );
        let Some((current, total)) = total else {
            return bar;
        };
        #[allow(clippy::cast_precision_loss)]
        let part = done as f32 / total.max(1) as f32;
        let step = look.copy.step(current, total);
        bar.child(
            div()
                .id("progress")
                .role(Role::ProgressIndicator)
                .aria_label(step.clone())
                .aria_min_numeric_value(0.)
                .aria_max_numeric_value(f64::from(total))
                .aria_numeric_value(f64::from(done))
                .flex_1()
                .h(px(10.))
                .rounded(RADIUS_PILL)
                .bg(t.border)
                .child(
                    div()
                        .h_full()
                        .w(relative(part))
                        .rounded(RADIUS_PILL)
                        .bg(t.accent),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_size(TEXT_UI)
                .text_color(t.text_muted)
                .child(say("step", step)),
        )
    }

    /// The buttons under a page to read.
    fn page_bar(&self, page: usize, look: Look, cx: &Context<Self>) -> Div {
        let copy = look.copy;
        let go = |to: usize| {
            cx.listener(move |lesson: &mut Self, _: &ClickEvent, window, cx| {
                lesson.learn(to, window, cx);
            })
        };
        let last = page + 1 == self.pages.len();
        let back = (page > 0)
            .then(|| quiet("page-back", copy.back, look).on_click(go(page.saturating_sub(1))));
        let skip =
            (!last).then(|| quiet("skip", copy.to_exercises, look).on_click(go(self.pages.len())));
        let next = primary("page-next", copy.next, look)
            .track_focus(&self.next_button)
            .on_click(go(page + 1));
        let buttons = skip.into_iter().chain([next]);
        bottom_bar(
            look.theme.background,
            // Lines up with the text above.
            div().flex().child(div().ml(-INSET).children(back)),
            buttons.map(IntoElement::into_any_element).collect(),
            look,
        )
    }

    fn page(page: &Page, look: Look) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let pairs = |rows: Vec<(String, Option<String>)>| {
            div()
                .flex()
                .flex_col()
                .gap(SPACE_4)
                .p(SPACE_5)
                .rounded(RADIUS_CONTROL)
                .bg(t.sunken)
                .children(rows.into_iter().enumerate().map(|(at, (english, under))| {
                    div()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(say(("english", at), english)),
                        )
                        .children(under.map(|under| note(("under", at), under, look)))
                }))
        };
        match page {
            Page::Explain {
                kind,
                text,
                examples,
            } => {
                let head = match kind {
                    PresentationKind::Explanation => copy.explanation,
                    PresentationKind::Tip => copy.tip,
                    PresentationKind::CultureNote => copy.culture_note,
                };
                centred(div())
                    .gap(SPACE_5)
                    .child(title(head))
                    .child(say("explained", text.clone()))
                    .when(!examples.is_empty(), |page| {
                        page.child(pairs(examples.clone()))
                    })
            }
            Page::Words(words) => centred(div())
                .gap(SPACE_5)
                .child(title(copy.new_words))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .children(words.iter().enumerate().map(|(at, word)| {
                            div()
                                .py(SPACE_4)
                                .when(at > 0, |row| row.border_t_1().border_color(t.border))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_baseline()
                                        .gap_x(SPACE_4)
                                        .child(
                                            div()
                                                .text_size(TEXT_LEAD)
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(say(("word", at), word.lemma.clone())),
                                        )
                                        .child(say(("gloss", at), word.gloss.id.clone())),
                                )
                                .child(note(("example", at), word.example.clone(), look))
                        })),
                ),
            Page::Dialogue {
                title: head,
                context,
                turns,
            } => centred(div())
                .gap(SPACE_5)
                .child(title(head.clone()))
                .child(say("context", context.clone()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(SPACE_4)
                        .p(SPACE_5)
                        .rounded(RADIUS_CONTROL)
                        .bg(t.sunken)
                        .children(turns.iter().enumerate().map(|(at, (speaker, text))| {
                            div()
                                .child(note(("speaker", at), speaker.clone(), look))
                                .child(say(("turn", at), text.clone()))
                        })),
                ),
        }
    }

    fn bottom_bar(&self, task: &Task, look: Look, cx: &Context<Self>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let wrap = |tint, message, buttons| bottom_bar(tint, message, buttons, look);
        if self.leaving {
            let message = div()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(say("leave-question", copy.leave_question)),
                )
                .child(say("leave-hint", copy.leave_hint));
            return wrap(
                t.surface,
                message,
                vec![
                    chip("leave-yes", copy.leave_confirm, look)
                        .h(CONTROL_HEIGHT)
                        .on_click(cx.listener(|lesson, _, window, cx| lesson.leave(window, cx)))
                        .into_any_element(),
                    primary("leave-no", copy.stay, look)
                        .track_focus(&self.stay_button)
                        .on_click(
                            cx.listener(|lesson, _, window, cx| lesson.ask_to_leave(window, cx)),
                        )
                        .into_any_element(),
                ],
            );
        }
        let Some(result) = &task.result else {
            let aloud = said(&task.activity.body);
            let label = match (task.checking, aloud) {
                (true, _) => copy.checking,
                (false, true) => copy.said,
                (false, false) => copy.check,
            };
            let ready = !task.checking && task.draft.answer(&task.activity.body).is_some();
            let written = matches!(
                task.activity.body,
                ActivityBody::Production { .. } | ActivityBody::Mediation { .. }
            );
            let message = match &task.problem {
                Some(why) => problem(why.clone(), look),
                None if task.checking && written => div()
                    .text_color(t.text_muted)
                    .child(say("reading", copy.reading)),
                None if aloud => note("said-hint", copy.said_hint, look),
                None => div(),
            };
            if let ActivityBody::Roleplay { .. } = task.activity.body {
                let start = primary("talk", copy.start_talk, look)
                    .track_focus(&self.check_button)
                    .disabled(task.checking)
                    .on_click(cx.listener(|lesson, _, window, cx| lesson.converse(window, cx)));
                return wrap(t.background, message, vec![start.into_any_element()]);
            }
            return wrap(
                t.background,
                message,
                vec![
                    primary("check", label, look)
                        .track_focus(&self.check_button)
                        .disabled(!ready)
                        .on_click(cx.listener(|lesson, _, window, cx| lesson.check(window, cx)))
                        .into_any_element(),
                ],
            );
        };

        let verdict = Verdict::of(result);
        let talked = task.chat.is_some() && verdict == Verdict::Saved;
        let (heading, sign, colour, tint) = match verdict {
            Verdict::Saved if talked => (copy.talk_over, Icon::Check, t.text, t.surface),
            Verdict::Correct => (copy.correct, Icon::Check, t.success, t.success_soft),
            Verdict::Almost => (copy.almost, Icon::Dash, t.accent_text, t.accent_soft),
            Verdict::Wrong => (copy.wrong, Icon::Cross, t.danger, t.danger_soft),
            Verdict::Saved => (copy.saved, Icon::Check, t.text, t.surface),
        };
        let lines = if talked {
            vec![copy.talk_over_hint.to_owned()]
        } else {
            feedback_lines(result, &task.activity.body, look)
        };
        // These mark their answers in place, where only eyes find them.
        let marked = if in_place(&task.activity.body) {
            missed(result)
        } else {
            Vec::new()
        };
        let spoken = std::iter::once(heading.to_owned())
            .chain(lines.iter().cloned())
            .chain(
                (!marked.is_empty()).then(|| format!("{} {}", copy.answer_was, marked.join(", "))),
            )
            .collect::<Vec<_>>()
            .join(". ");
        let message = div()
            .flex()
            .flex_col()
            .gap(SPACE_1)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(SPACE_2)
                    .text_color(colour)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon(sign, px(24.), colour))
                    .child(say("verdict", heading)),
            )
            .children(
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(at, line)| div().child(say(("line", at), line))),
            );
        wrap(
            tint,
            message,
            vec![
                primary("next", copy.next, look)
                    .track_focus(&self.next_button)
                    // The focus lands here after a check, so this is what a screen
                    // reader says about the answer.
                    .aria_description(spoken)
                    .on_click(cx.listener(|lesson, _, window, cx| lesson.load(window, cx)))
                    .into_any_element(),
            ],
        )
    }

    fn done(
        &self,
        passed: bool,
        left_out: Option<&str>,
        now: f32,
        look: Look,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let copy = look.copy;
        let line = if passed {
            copy.finished_passed
        } else {
            copy.finished_open
        };
        let left_out = left_out.map(|why| note("left-out", why.to_owned(), look).text_center());
        finished(
            copy.finished,
            std::iter::once(div().text_center().child(say("line", line)))
                .chain(left_out)
                .map(IntoElement::into_any_element)
                .collect(),
            (self.light, now),
            primary("home", copy.back_home, look)
                .track_focus(&self.next_button)
                .on_click(cx.listener(|lesson, _, window, cx| lesson.leave(window, cx))),
            look,
        )
    }

    fn failed(&self, reason: &str, look: Look, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_start()
            .justify_center()
            .gap(SPACE_4)
            .w_full()
            .max_w(COLUMN)
            .mx_auto()
            .p(SPACE_5)
            .child(title(look.copy.start_failed))
            .child(
                div()
                    .text_color(look.theme.text_muted)
                    .child(say("reason", reason.to_owned())),
            )
            .child(
                primary("again", look.copy.try_again, look)
                    .on_click(cx.listener(|lesson, _, window, cx| lesson.load(window, cx))),
            )
    }
}

/// Said aloud, for the learner alone: this version does not listen in.
fn said(body: &ActivityBody) -> bool {
    matches!(
        body,
        ActivityBody::ReadAloud { .. }
            | ActivityBody::Shadowing { .. }
            | ActivityBody::MinimalPairsSay { .. }
    )
}

/// Several questions, each marked where it stands.
fn in_place(body: &ActivityBody) -> bool {
    matches!(
        body,
        ActivityBody::ReadingSet { .. }
            | ActivityBody::ListeningSet { .. }
            | ActivityBody::MinimalPairsListen { .. }
    )
}

/// How many tasks of the session the learner gets to see.
fn shown(next: &NextActivity) -> u32 {
    let left_out = u32::try_from(next.unavailable.len()).unwrap_or(u32::MAX);
    next.total.saturating_sub(left_out)
}

/// The accepted answers of the items that were not right.
fn missed(result: &ActivityResultView) -> Vec<String> {
    match &result.outcome {
        ActivityOutcomeView::Deterministic { feedback } => feedback
            .items
            .iter()
            .filter(|item| item.outcome != ItemOutcomeView::Correct)
            .map(|item| item.expected.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// The accepted answers for what was not right, then why. A pair says which
/// phrase it is about; a set of questions already marks the answers in place.
fn feedback_lines(result: &ActivityResultView, body: &ActivityBody, look: Look) -> Vec<String> {
    let copy = look.copy;
    match &result.outcome {
        ActivityOutcomeView::Deterministic { feedback } => {
            let missed: Vec<String> = feedback
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.outcome != ItemOutcomeView::Correct)
                .filter_map(|(at, item)| match body {
                    body if in_place(body) => None,
                    ActivityBody::Match { left, .. } => {
                        Some(format!("{} = {}", left.get(at)?, item.expected))
                    }
                    _ => Some(item.expected.clone()),
                })
                .collect();
            let answer =
                (!missed.is_empty()).then(|| format!("{} {}", copy.answer_was, missed.join(", ")));
            let why = feedback.explanation.as_ref().map(|text| copy.pick(text));
            answer.into_iter().chain(why).collect()
        }
        ActivityOutcomeView::Rubric { feedback } => {
            let l1 = copy.language == app_core::api::UiLanguage::Id;
            vec![if l1 && !feedback.feedback_l1.is_empty() {
                feedback.feedback_l1.clone()
            } else {
                feedback.feedback_en.clone()
            }]
        }
        ActivityOutcomeView::Unscored { reason } => vec![reason.clone()],
        ActivityOutcomeView::Queued | ActivityOutcomeView::Pron { .. } => {
            vec![copy.saved_hint.to_owned()]
        }
    }
}

/// Lines that are played, to read along or afterwards.
fn spoken(lines: &[AudioLineView], look: Look) -> Div {
    let text: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    passage(&text.join("\n"), look)
}

impl Task {
    fn open(&self) -> bool {
        !self.checking && self.result.is_none()
    }

    /// What was typed in one field, once it can no longer change.
    fn typed(&self, at: usize) -> Option<&String> {
        self.draft.typed.get(at).filter(|_| !self.open())
    }

    /// What the engine said about one question or gap.
    fn item(&self, at: usize) -> Option<(bool, &str)> {
        match &self.result.as_ref()?.outcome {
            ActivityOutcomeView::Deterministic { feedback } => {
                let item = feedback.items.get(at)?;
                let right = item.outcome == ItemOutcomeView::Correct;
                Some((right, item.expected.as_str()))
            }
            _ => None,
        }
    }

    fn body(&self, bank: &FocusHandle, look: Look, window: &Window, cx: &Context<Lesson>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let page = div()
            .flex()
            .flex_col()
            .gap(SPACE_5)
            .children(self.listen.clone());
        // What was heard can be read once it is answered.
        let heard = |lines: &[AudioLineView]| {
            self.result
                .is_some()
                .then(|| labelled(copy.heard, look).child(spoken(lines, look)))
        };
        match &self.activity.body {
            ActivityBody::Mcq {
                passage: text,
                stem,
                options,
                audio,
            } => page
                .children(text.as_ref().map(|text| passage(text, look)))
                .child(lead(stem, look))
                .child(self.options(0, stem, options, true, look, cx))
                .children(audio.as_ref().and_then(|lines| heard(lines))),
            ActivityBody::ReadingSet {
                passage: text,
                questions,
            } => page
                .child(passage(text, look))
                .children(self.questions(questions, look, cx)),
            ActivityBody::ListeningSet {
                audio, questions, ..
            } => page
                .children(self.questions(questions, look, cx))
                .children(heard(audio)),
            ActivityBody::MinimalPairsListen { items } => {
                let words: Vec<QuestionPrompt> = items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| QuestionPrompt {
                        stem: copy.nth_word(at + 1),
                        options: item.options.clone(),
                    })
                    .collect();
                page.children(self.questions(&words, look, cx))
            }
            ActivityBody::Dictation { .. } => page.children(self.answer_field(look, window, cx)),
            ActivityBody::ReadAloud { text, .. } => page.child(lead(text, look)),
            ActivityBody::Shadowing { title, lines } => page
                .child(lead(title, look))
                .children(self.lines(lines, look, cx)),
            ActivityBody::MinimalPairsSay { pairs } => {
                page.children(pairs.iter().enumerate().map(|(at, pair)| {
                    let word = |id, text: &str| {
                        div()
                            .flex_1()
                            .text_size(TEXT_LEAD)
                            .font_weight(FontWeight::MEDIUM)
                            .child(say((id, at), text.to_owned()))
                    };
                    div()
                        .flex()
                        .py(SPACE_3)
                        .when(at > 0, |row| row.border_t_1().border_color(t.border))
                        .child(word("a", &pair.a))
                        .child(word("b", &pair.b))
                }))
            }
            ActivityBody::GapFill { text, .. } => page.child(self.gaps(text, look, window, cx)),
            ActivityBody::Reorder { tokens } => page.child(self.words(tokens, bank, look, cx)),
            ActivityBody::Match { left, right } => {
                page.child(self.pairs(left, right, bank, look, cx))
            }
            ActivityBody::ErrorCorrection { sentence } => page
                .child(lead(sentence, look))
                .children(self.answer_field(look, window, cx)),
            ActivityBody::Mediation { source_text, task } => page
                .child(lead(&copy.pick(task), look))
                .child(passage(source_text, look))
                .children(self.long_field(look, window, cx)),
            // The content points repeat the prompt in English, for the scorer.
            ActivityBody::Production {
                prompt,
                min_words,
                max_words,
                ..
            } => {
                let typed = self.draft.typed.iter();
                let count = typed.flat_map(|text| text.split_whitespace()).count();
                page.child(lead(&copy.pick(prompt), look))
                    .children(self.long_field(look, window, cx))
                    .child(
                        div()
                            .text_size(TEXT_UI)
                            .text_color(t.text_muted)
                            .child(say("words", copy.words(count, *min_words, *max_words))),
                    )
            }
            ActivityBody::Roleplay {
                scenario,
                learner_role,
                goals,
                // `tutor_role` stays off the page: it holds the answers and
                // the tutor's rules. The scenario names the person.
                ..
            } => page
                .child(lead(&copy.pick(scenario), look))
                .child(
                    labelled(copy.your_role, look)
                        .child(div().child(say("your-role", copy.pick(learner_role)))),
                )
                .child(
                    labelled(copy.goals, look).children(goals.iter().enumerate().map(
                        |(at, goal)| {
                            div()
                                .flex()
                                .items_center()
                                .gap(SPACE_2)
                                .child(icon(Icon::Dash, px(16.), t.text_muted))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(say(("goal", at), copy.pick(goal))),
                                )
                        },
                    )),
                ),
        }
    }

    /// The sign and colour of one checked answer: never the colour alone.
    fn mark(&self, at: usize, look: Look) -> Option<Mark> {
        self.item(at).map(|(right, _)| {
            if right {
                (Icon::Check, look.theme.success)
            } else {
                (Icon::Cross, look.theme.danger)
            }
        })
    }

    fn questions(
        &self,
        questions: &[QuestionPrompt],
        look: Look,
        cx: &Context<Lesson>,
    ) -> Vec<gpui_kit::AnyElement> {
        let questions = questions.iter().enumerate();
        questions
            .map(|(at, QuestionPrompt { stem, options })| {
                div()
                    .id(("question", at))
                    .flex()
                    .flex_col()
                    .gap(SPACE_3)
                    .mt(SPACE_3)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(say("stem", stem.clone())),
                    )
                    .child(self.options(at, stem, options, false, look, cx))
                    .into_any_element()
            })
            .collect()
    }

    /// The field for a sentence.
    fn answer_field(&self, look: Look, window: &Window, cx: &Context<Lesson>) -> Option<Div> {
        let field = self.fields.first()?;
        Some(
            labelled(look.copy.your_answer, look).child(
                field
                    .draw(self.typed(0), self.mark(0, look), window, cx)
                    .h(CONTROL_HEIGHT),
            ),
        )
    }

    fn long_field(&self, look: Look, window: &Window, cx: &Context<Lesson>) -> Option<Div> {
        let field = self.fields.first()?;
        Some(
            labelled(look.copy.your_answer, look)
                .child(field.draw(self.typed(0), None, window, cx).py(SPACE_3)),
        )
    }

    fn options(
        &self,
        at: usize,
        stem: &str,
        list: &[String],
        numbered: bool,
        look: Look,
        cx: &Context<Lesson>,
    ) -> RadioGroup {
        let picked = self.draft.picks.get(at).copied().flatten();
        let question = Question {
            at,
            stem,
            options: list,
            picked: picked.and_then(|pick| usize::try_from(pick).ok()),
            open: self.open(),
            verdict: self.item(at).map(|(right, expected)| {
                let place = list.iter().position(|option| option == expected);
                (right, place.unwrap_or(usize::MAX))
            }),
            numbered,
        };
        options(
            &question,
            look,
            cx.listener(move |lesson, choice: &usize, _, cx| lesson.pick(at, *choice, cx)),
        )
    }

    /// A text to repeat: each line can be heard on its own.
    fn lines(&self, lines: &[AudioLineView], look: Look, cx: &Context<Lesson>) -> Option<Div> {
        let listen = self.listen.as_ref()?;
        let rows = lines.iter().enumerate().map(|(at, line)| {
            let playing = listen.read(cx).playing(at);
            let (sign, does) = if playing {
                (Icon::Stop, look.copy.play_stop)
            } else {
                (Icon::Play, look.copy.play)
            };
            let listen = listen.clone();
            chip(("line", at), line.text.clone(), look)
                .accessibility_label(format!("{does}: {}", line.text))
                .w_full()
                .gap(SPACE_3)
                .flex_row_reverse()
                .justify_start()
                .when(playing, |row| row.bg(look.theme.accent_soft))
                .child(icon(sign, px(20.), look.theme.text_muted))
                .on_click(move |_, window, cx| {
                    listen.update(cx, |listen, cx| listen.play(Some(at), window, cx));
                })
        });
        Some(div().flex().flex_col().gap(SPACE_2).children(rows))
    }

    /// The text with a field in the place of every `___`, line by line, so that
    /// a talk between two people reads as one.
    fn gaps(&self, text: &str, look: Look, window: &Window, cx: &Context<Lesson>) -> Div {
        let (mut word, mut gap) = (0_usize, 0_usize);
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        let lines = lines.map(|text| {
            let mut line = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(SPACE_2)
                .gap_y(SPACE_3);
            for (at, piece) in text.split("___").enumerate() {
                if at > 0 {
                    if let Some(field) = self.fields.get(gap) {
                        line = line.child(
                            field
                                .draw(self.typed(gap), self.mark(gap, look), window, cx)
                                .w(px(210.))
                                .h(CONTROL_HEIGHT),
                        );
                    }
                    gap += 1;
                }
                for part in piece.split_whitespace() {
                    line = line.child(say(("word", word), part.to_owned()));
                    word += 1;
                }
            }
            line
        });
        div()
            .flex()
            .flex_col()
            .gap(SPACE_3)
            .text_size(TEXT_LEAD)
            .children(lines.collect::<Vec<_>>())
    }

    /// The learner's sentence on a line, and the words that are left below it.
    fn words(
        &self,
        tokens: &[String],
        bank: &FocusHandle,
        look: Look,
        cx: &Context<Lesson>,
    ) -> Div {
        let open = self.open();
        let word = |at: usize| {
            tokens.get(at).map(|text| {
                chip(("word", at), text.clone(), look)
                    .disabled(!open)
                    // Part of the learner's answer: as clear once checked as before.
                    .styles(|s| s.disabled(|s| s.opacity(1.)))
                    .on_click(
                        cx.listener(move |lesson, _, window, cx| lesson.place(at, window, cx)),
                    )
            })
        };
        let left = (0..tokens.len()).filter(|at| !self.draft.order.contains(at));
        div()
            .flex()
            .flex_col()
            .gap(SPACE_6)
            .child(
                labelled(look.copy.your_answer, look).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(SPACE_2)
                        .min_h(SPACE_8)
                        .p(SPACE_3)
                        .rounded(RADIUS_CONTROL)
                        .bg(look.theme.sunken)
                        .children(self.draft.order.iter().filter_map(|&at| word(at))),
                ),
            )
            .children(open.then(|| {
                labelled(look.copy.word_bank, look).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(SPACE_2)
                        .min_h(CONTROL_HEIGHT_SMALL)
                        .children(left.filter_map(word).enumerate().map(|(at, word)| {
                            if at == 0 {
                                word.track_focus(bank)
                            } else {
                                word
                            }
                        })),
                )
            }))
    }

    /// Phrases with a place for each meaning, and the meanings that are left.
    fn pairs(
        &self,
        left: &[String],
        right: &[String],
        bank: &FocusHandle,
        look: Look,
        cx: &Context<Lesson>,
    ) -> Div {
        let t = look.theme;
        let open = self.open();
        let picked = |at: usize| {
            let pick = self.draft.picks.get(at).copied().flatten()?;
            usize::try_from(pick).ok()
        };
        let rows = left.iter().enumerate().map(|(at, phrase)| {
            let meaning = picked(at).and_then(|pick| right.get(pick));
            let current = open && at == self.row;
            let mark = self.mark(at, look);
            let edge = match mark {
                Some((_, colour)) => colour,
                None if current => t.accent_text,
                None => t.control,
            };
            let place = chip(("place", at), meaning.cloned().unwrap_or_default(), look)
                .accessibility_label(match meaning {
                    Some(meaning) => format!("{phrase}: {meaning}"),
                    None => format!("{phrase}: ?"),
                })
                .selected(current)
                .disabled(!open)
                .styles(|s| s.disabled(|s| s.opacity(1.)))
                .flex_1()
                .min_w_0()
                .border_color(edge)
                .when(current, |place| place.bg(t.accent_soft))
                .gap(SPACE_2)
                .children(mark.map(|(sign, colour)| icon(sign, px(24.), colour)))
                .on_click(cx.listener(move |lesson, _, window, cx| lesson.unpair(at, window, cx)));
            div()
                .flex()
                .items_center()
                .gap(SPACE_4)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(say(("phrase", at), phrase.clone())),
                )
                .child(place)
        });
        let used: Vec<usize> = (0..left.len()).filter_map(picked).collect();
        let words = right
            .iter()
            .enumerate()
            .filter(|(at, _)| !used.contains(at))
            .enumerate()
            .map(|(nth, (at, meaning))| {
                let word = chip(("meaning", at), meaning.clone(), look)
                    .disabled(!open)
                    .on_click(
                        cx.listener(move |lesson, _, window, cx| lesson.pair(at, window, cx)),
                    );
                if nth == 0 {
                    word.track_focus(bank)
                } else {
                    word
                }
            });
        div()
            .flex()
            .flex_col()
            .gap(SPACE_6)
            .child(div().flex().flex_col().gap(SPACE_3).children(rows))
            .children(open.then(|| {
                labelled(look.copy.word_bank, look).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(SPACE_2)
                        .min_h(CONTROL_HEIGHT_SMALL)
                        .children(words),
                )
            }))
    }
}

impl Render for Lesson {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let (t, copy) = (look.theme, look.copy);
        let page = div()
            .id("lesson")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col();
        match &self.step {
            Step::Loading => page.child(self.top_bar(look, cx)).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(t.text_muted)
                    .child(say("loading", copy.starting)),
            ),
            Step::Failed(reason) => page
                .child(self.top_bar(look, cx))
                .child(self.failed(reason, look, cx)),
            Step::Done {
                passed,
                left_out,
                light,
            } => page.child(self.done(*passed, left_out.as_deref(), *light, look, cx)),
            Step::Learn(at) => page
                .child(self.top_bar(look, cx))
                .children(
                    self.pages
                        .get(*at)
                        .map(|page| scroll("learn", &self.scroll, look, Self::page(page, look))),
                )
                .child(self.page_bar(*at, look, cx)),
            Step::Task(task) if task.chat.is_some() => page
                .child(self.top_bar(look, cx))
                .child(div().flex_1().min_h_0().children(task.chat.clone()))
                // Until then the conversation has its own bar.
                .when(self.leaving || task.result.is_some(), |page| {
                    page.child(self.bottom_bar(task, look, cx))
                })
                .children(
                    task.problem
                        .as_ref()
                        .map(|why| problem(why.clone(), look).p(SPACE_4)),
                ),
            Step::Task(task) => page
                .child(self.top_bar(look, cx))
                .child(scroll(
                    "task",
                    &self.scroll,
                    look,
                    centred(div())
                        .child({
                            let text = copy.pick(&task.activity.instructions);
                            div()
                                .id("instruction")
                                .role(Role::Heading)
                                .aria_level(1)
                                .aria_label(text.clone())
                                .text_color(t.text_muted)
                                .child(text)
                        })
                        .child(task.body(&self.bank, look, window, cx)),
                ))
                .child(self.bottom_bar(task, look, cx)),
        }
    }
}
