//! Home: the next lesson, one button to start it, and Lumi.

use std::collections::HashMap;

use app_core::api::{UnitStatus, UnitSummary};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, EventEmitter, FocusHandle, FontWeight, Role, Window, div, px, relative,
};

use crate::app::Go;
use crate::backend::Backend;
use crate::lumi::lumi;
use crate::practice::Kind;
use crate::tokens::*;
use crate::ui::{Look, below, chip, icon, note, primary, problem, say, title};

pub struct Home {
    /// `None` until it is read.
    next: Option<Result<Next, String>>,
    light: f32,
    start: FocusHandle,
}

impl EventEmitter<Go> for Home {}

#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// No unit file could be read.
    NoLessons,
    AllDone,
    Unit {
        unit: UnitSummary,
        begun: bool,
    },
}

/// The unit in progress, or the first one that is open and not done yet.
pub fn next_unit(units: Vec<UnitSummary>, status: &HashMap<String, UnitStatus>) -> Next {
    if units.is_empty() {
        return Next::NoLessons;
    }
    let is = |id: &str, wanted: &[UnitStatus]| status.get(id).is_some_and(|s| wanted.contains(s));
    let done = |id: &str| is(id, &[UnitStatus::Passed, UnitStatus::Skipped]);
    let begun = units
        .iter()
        .position(|u| is(&u.id, &[UnitStatus::InProgress]));
    let found = begun.or_else(|| {
        units
            .iter()
            .position(|u| !done(&u.id) && u.prerequisites.iter().all(|p| done(p)))
    });
    match found.and_then(|at| units.into_iter().nth(at)) {
        Some(unit) => Next::Unit {
            unit,
            begun: begun.is_some(),
        },
        None => Next::AllDone,
    }
}

impl Home {
    pub fn new(backend: Backend, light: f32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let units = backend.core().list_units().units;
        backend.run(
            window,
            cx,
            |core| async move { core.progress().await },
            |home: &mut Self, progress, window, cx| {
                home.next = Some(match progress {
                    Ok(progress) => {
                        let status = progress.units.into_iter();
                        let status = status.map(|u| (u.unit_id, u.status)).collect();
                        Ok(next_unit(units, &status))
                    }
                    Err(error) => Err(Look::of(cx).copy.problem(&error)),
                });
                // Not away from the navigation, when the keyboard is there.
                if window.focused(cx).is_none() {
                    home.start.focus(window, cx);
                }
                cx.notify();
            },
        );
        Self {
            next: None,
            light,
            start: cx.focus_handle(),
        }
    }
}

impl Home {
    /// Practice without a lesson, below the one main action.
    fn practice(look: Look, cx: &Context<Self>) -> Div {
        let kinds = Kind::ALL.map(|kind| {
            let name = kind.name(look.copy).0;
            chip(name, name, look)
                .gap(SPACE_2)
                .flex_row_reverse()
                .child(icon(kind.icon(), px(18.), look.theme.text_muted))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Go::Choose(kind))))
        });
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(SPACE_3)
            .pt(SPACE_5)
            .border_t_1()
            .border_color(look.theme.border)
            .child(note("or", look.copy.or_practise, look).pr(SPACE_2))
            .children(kinds)
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let (t, copy) = (look.theme, look.copy);
        let narrow = below(NARROW, window);

        let text = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(SPACE_4)
            .flex_1()
            .min_w_0()
            .max_w(px(520.));
        let text = match &self.next {
            None => text,
            Some(Err(error)) => text.child(problem(error.clone(), look)),
            Some(Ok(next)) => match next {
                Next::Unit { unit, begun } => {
                    let label = if *begun {
                        copy.continue_lesson
                    } else {
                        copy.start_lesson
                    };
                    let chosen = unit.clone();
                    text.child(title(copy.pick(&unit.title)))
                        .child(div().text_color(t.text_muted).child(say(
                            "meta",
                            copy.lesson_meta(unit.level.as_str(), unit.sequence),
                        )))
                        .child(
                            primary("start", label, look)
                                .track_focus(&self.start)
                                .mt(SPACE_4)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(Go::Lesson(Box::new(chosen.clone())));
                                })),
                        )
                }
                Next::AllDone => text
                    .child(title(copy.all_done))
                    .child(say("hint", copy.all_done_hint)),
                Next::NoLessons => text
                    .child(title(copy.no_lessons))
                    .child(say("hint", copy.no_lessons_hint)),
            },
        };

        let line = if self.light > 0. {
            copy.light_some
        } else {
            copy.light_none
        };
        let lantern = div()
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .gap(SPACE_5)
            .w(px(if narrow { 200. } else { 300. }))
            .child(lumi(
                px(if narrow { 150. } else { 230. }),
                self.light,
                self.light,
                look,
            ))
            .child(
                div()
                    .text_center()
                    .text_color(t.text_muted)
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(LEADING_BODY))
                    .child(say("light", line)),
            );

        div()
            .id("home")
            .role(Role::Main)
            .size_full()
            .overflow_y_scroll()
            .bg(t.surface)
            .child(
                div()
                    .min_h_full()
                    .flex()
                    .flex_col()
                    .px(if narrow { SPACE_6 } else { SPACE_7 })
                    .py(SPACE_6)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(SPACE_6)
                            .pb(SPACE_5)
                            .child(text)
                            .child(lantern),
                    )
                    .child(Self::practice(look, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: &str, prerequisites: &[&str]) -> UnitSummary {
        UnitSummary {
            id: id.to_owned(),
            level: curriculum::Level::A1,
            sequence: 1,
            title: curriculum::Localized {
                en: id.to_owned(),
                id: None,
            },
            theme: String::new(),
            estimated_minutes: 20,
            skill_counts: Default::default(),
            objective_count: 1,
            prerequisites: prerequisites.iter().map(|p| (*p).to_owned()).collect(),
        }
    }

    #[test]
    fn home_offers_the_unit_in_progress_then_the_first_open_one() {
        let units = || vec![unit("u1", &[]), unit("u2", &["u1"]), unit("u3", &[])];
        let offered = |rows: &[(&str, UnitStatus)]| {
            let status = rows.iter().map(|(id, s)| ((*id).to_owned(), *s)).collect();
            match next_unit(units(), &status) {
                Next::Unit { unit, begun } => (unit.id, begun),
                other => (format!("{other:?}"), false),
            }
        };
        use UnitStatus::{InProgress, Passed, Skipped};
        assert_eq!(offered(&[]), ("u1".to_owned(), false));
        assert_eq!(offered(&[("u1", Passed)]), ("u2".to_owned(), false));
        assert_eq!(offered(&[("u3", InProgress)]), ("u3".to_owned(), true));
        let all = [("u1", Passed), ("u2", Skipped), ("u3", Passed)];
        assert_eq!(offered(&all).0, "AllDone");
        assert_eq!(next_unit(Vec::new(), &HashMap::new()), Next::NoLessons);
    }
}
