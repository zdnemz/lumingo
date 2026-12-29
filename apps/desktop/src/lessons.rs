//! Every lesson, one level at a time: the list on the left, the chosen lesson on
//! the right.

use std::collections::HashMap;

use app_core::api::{UnitStatus, UnitSummary};
use curriculum::Level;
use gpui_kit::base::{Radio, RadioGroup};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, EventEmitter, FontWeight, Window, div, px};

use crate::app::Go;
use crate::backend::Backend;
use crate::home::{Next, next_unit};
use crate::tokens::*;
use crate::ui::{
    Icon, List, Look, Panes, choice, entry, heading, icon, note, primary, problem, say,
};

pub struct Lessons {
    backend: Backend,
    units: Vec<UnitSummary>,
    status: HashMap<String, UnitStatus>,
    /// The lesson home offers.
    next: Option<String>,
    level: Level,
    /// The lesson on the right, and what it teaches once that is read.
    open: Option<UnitSummary>,
    goals: Vec<String>,
    panes: Panes,
    ready: bool,
    problem: Option<String>,
}

impl EventEmitter<Go> for Lessons {}

impl Lessons {
    pub fn new(backend: Backend, window: &mut Window, cx: &mut Context<Self>) -> Self {
        backend.run(
            window,
            cx,
            |core| async move { core.progress().await },
            |list: &mut Self, progress, window, cx| {
                match progress {
                    Ok(progress) => {
                        let rows = progress.units.into_iter();
                        list.status = rows.map(|u| (u.unit_id, u.status)).collect();
                        if let Next::Unit { unit, .. } = next_unit(list.units.clone(), &list.status)
                        {
                            list.level = unit.level;
                            list.next = Some(unit.id);
                        }
                    }
                    Err(error) => list.problem = Some(Look::of(cx).copy.problem(&error)),
                }
                list.ready = true;
                list.turn_to(list.level, window, cx);
            },
        );
        let units = backend.core().list_units().units;
        Self {
            backend,
            level: units.first().map_or(Level::A1, |unit| unit.level),
            units,
            status: HashMap::new(),
            next: None,
            open: None,
            goals: Vec::new(),
            panes: Panes::default(),
            ready: false,
            problem: None,
        }
    }

    fn shown(&self) -> impl Iterator<Item = &UnitSummary> {
        self.units.iter().filter(|unit| unit.level == self.level)
    }

    /// Shows a level, open at the next lesson or at its first.
    fn turn_to(&mut self, level: Level, window: &mut Window, cx: &mut Context<Self>) {
        self.level = level;
        let next = self
            .shown()
            .position(|unit| self.next.as_ref() == Some(&unit.id));
        self.open(next.unwrap_or(0), window, cx);
    }

    fn open(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let unit = self.shown().nth(at).cloned();
        self.panes.turn();
        self.goals.clear();
        self.open = unit;
        cx.notify();
        let Some(id) = self.open.as_ref().map(|unit| unit.id.clone()) else {
            return;
        };
        self.backend.run(
            window,
            cx,
            {
                let id = id.clone();
                |core| async move { core.unit(&id).await }
            },
            move |list, unit, _, cx| match unit {
                // Another lesson may have been chosen in the meantime.
                Ok(detail) if list.open.as_ref().is_some_and(|open| open.id == id) => {
                    let copy = Look::of(cx).copy;
                    let goals = detail.unit.objectives.iter();
                    list.goals = goals.map(|goal| copy.pick(&goal.can_do)).collect();
                    cx.notify();
                }
                Ok(_) => {}
                // The lesson itself says what is wrong when it is started.
                Err(error) => tracing::warn!(%error, "the goals of a lesson could not be read"),
            },
        );
    }

    /// How far the learner is with a lesson, in a sign and in words.
    fn state(&self, unit: &UnitSummary, look: Look) -> (Option<Icon>, Option<&'static str>) {
        let copy = look.copy;
        let next = self.next.as_ref() == Some(&unit.id);
        match self.status.get(&unit.id) {
            Some(UnitStatus::Passed) => (Some(Icon::Check), Some(copy.unit_done)),
            Some(UnitStatus::Skipped) => (Some(Icon::Dash), Some(copy.unit_skipped)),
            Some(UnitStatus::InProgress) => (None, Some(copy.unit_begun)),
            _ => (None, next.then_some(copy.unit_next)),
        }
    }

    fn unit(
        &self,
        place: (usize, usize),
        unit: &UnitSummary,
        look: Look,
        cx: &Context<Self>,
    ) -> Radio {
        let t = look.theme;
        let (sign, state) = self.state(unit, look);
        let name = look.copy.pick(&unit.title);
        let spoken = match state {
            Some(state) => format!("{}. {name}. {state}", unit.sequence),
            None => format!("{}. {name}", unit.sequence),
        };
        let chosen = self.open.as_ref().is_some_and(|open| open.id == unit.id);
        entry(
            place,
            chosen,
            spoken,
            look,
            cx.listener(|list, at: &usize, window, cx| list.open(*at, window, cx)),
        )
        .child(
            div()
                .flex_none()
                .w(SPACE_5)
                .text_color(t.text_muted)
                .child(unit.sequence.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(name)
                .children(state.map(|state| div().text_color(t.text_muted).child(state))),
        )
        .children(sign.map(|sign| icon(sign, px(18.), t.success)))
    }

    fn detail(&self, unit: &UnitSummary, look: Look, cx: &Context<Self>) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let (_, state) = self.state(unit, look);
        let mut meta = copy.lesson_meta(unit.level.as_str(), unit.sequence);
        if let Some(state) = state {
            meta.push_str(&format!(" · {state}"));
        }
        let begun = !matches!(
            self.status.get(&unit.id),
            None | Some(UnitStatus::Available | UnitStatus::Locked)
        );
        let chosen = unit.clone();
        div()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(SPACE_1)
                    .child(heading(copy.pick(&unit.title)).text_size(TEXT_TITLE))
                    .child(note("meta", meta, look)),
            )
            .child(
                div().flex().child(
                    primary(
                        "start",
                        if begun {
                            copy.continue_lesson
                        } else {
                            copy.start_lesson
                        },
                        look,
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Go::Lesson(Box::new(chosen.clone())));
                    })),
                ),
            )
            .when(!self.goals.is_empty(), |page| {
                page.child(
                    div()
                        .pt(SPACE_3)
                        .child(
                            div()
                                .pb(SPACE_2)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(say("goals", copy.lesson_goals)),
                        )
                        .children(self.goals.iter().enumerate().map(|(at, goal)| {
                            div()
                                .py(SPACE_3)
                                .border_t_1()
                                .border_color(t.border)
                                .child(say(("goal", at), goal.clone()))
                        })),
                )
            })
    }
}

impl Render for Lessons {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let mut levels: Vec<Level> = self.units.iter().map(|unit| unit.level).collect();
        levels.sort_unstable();
        levels.dedup();
        let levels: Vec<_> = levels.into_iter().map(|l| (l, l.as_str())).collect();
        let above = (levels.len() > 1).then(|| {
            choice(
                copy.level,
                &levels,
                self.level,
                look,
                cx.listener(|list, level: &Level, window, cx| list.turn_to(*level, window, cx)),
            )
            .into_any_element()
        });
        let count = self.shown().count();
        let rows = self.shown().enumerate();
        let rows = rows.map(|(at, unit)| self.unit((at, count), unit, look, cx));
        // Nothing jumps: the list waits for how far the learner is.
        let list = RadioGroup::new("units").when(self.ready, |list| list.children(rows));
        let detail = match &self.open {
            _ if self.units.is_empty() => div()
                .child(heading(copy.no_lessons))
                .child(say("none", copy.no_lessons_hint)),
            Some(unit) => self.detail(unit, look, cx),
            None => div(),
        };
        let detail = detail.children(self.problem.clone().map(|why| problem(why, look)));
        let list = List {
            head: copy.nav_lessons,
            above,
            rows: list,
            below: None,
        };
        self.panes.draw(list, detail, look, window)
    }
}
