//! What the learner's scored work shows: an overview, and for each skill the
//! answers behind its estimate.

use std::collections::HashMap;

use app_core::CoreResult;
use app_core::api::{
    AttemptRowView, EvidenceKind, EvidenceView, ProgressOverview, SessionStatus, UnitStatus,
};
use gpui_kit::base::RadioGroup;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, EventEmitter, FontWeight, Window, div};

use crate::app::Go;
use crate::backend::Backend;
use crate::copy::Copy;
use crate::tokens::*;
use crate::ui::{List, Look, Panes, entry, heading, note, problem, say};

const SKILLS: [&str; 4] = ["listening", "speaking", "reading", "writing"];
/// How many repeated mistakes and recent sessions are listed.
const SHORT_LIST: usize = 8;

type Work = Vec<(AttemptRowView, Vec<EvidenceView>)>;

pub struct Progress {
    backend: Backend,
    overview: Option<ProgressOverview>,
    /// Titles of the units, for the recent lessons.
    units: HashMap<String, String>,
    /// The skill whose answers are shown, and the answers once they are read.
    /// `None` is the overview.
    open: Option<(&'static str, Option<Work>)>,
    panes: Panes,
    problem: Option<String>,
}

impl EventEmitter<Go> for Progress {}

impl Progress {
    pub fn new(backend: Backend, window: &mut Window, cx: &mut Context<Self>) -> Self {
        backend.run(
            window,
            cx,
            |core| async move { core.progress().await },
            |page: &mut Self, overview, _, cx| {
                match overview {
                    Ok(overview) => page.overview = Some(overview),
                    Err(error) => page.problem = Some(Look::of(cx).copy.problem(&error)),
                }
                cx.notify();
            },
        );
        let copy = Look::of(cx).copy;
        let units = backend.core().list_units().units.into_iter();
        Self {
            units: units
                .map(|unit| (unit.id, copy.pick(&unit.title)))
                .collect(),
            backend,
            overview: None,
            open: None,
            panes: Panes::default(),
            problem: None,
        }
    }

    fn open(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.panes.turn();
        self.problem = None;
        let Some(skill) = at.checked_sub(1).and_then(|at| SKILLS.get(at).copied()) else {
            self.open = None;
            return;
        };
        self.open = Some((skill, None));
        self.backend.run(
            window,
            cx,
            move |core| async move {
                let mut work = Work::new();
                for attempt in core.skill_attempts(skill).await?.attempts {
                    let evidence = core.attempt_evidence(attempt.id).await?.evidence;
                    work.push((attempt, evidence));
                }
                CoreResult::Ok(work)
            },
            move |page, work, _, cx| {
                match work {
                    // Another skill may have been opened in the meantime.
                    Ok(work) if page.open.as_ref().is_some_and(|(open, _)| *open == skill) => {
                        page.open = Some((skill, Some(work)));
                    }
                    Ok(_) => {}
                    Err(error) => {
                        page.open = None;
                        page.problem = Some(Look::of(cx).copy.problem(&error));
                    }
                }
                cx.notify();
            },
        );
    }

    fn skill(&self, skill: &str, work: Option<&Work>, look: Look) -> Div {
        let (t, copy) = (look.theme, look.copy);
        let estimates = self.overview.iter().flat_map(|o| &o.estimates);
        let estimate = estimates.into_iter().find(|e| e.skill == skill);
        let (level, line) = copy.estimate(estimate);
        let page = div()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(SPACE_1)
                    .child(heading(skill_name(skill, copy)))
                    .children(level.map(|level| {
                        div()
                            .text_size(TEXT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(say("level", level))
                    }))
                    .child(say("estimate", line)),
            )
            .child(note("limits", copy.progress_limits, look));
        if !estimate.is_some_and(|e| e.evidence_count > 0) {
            return page;
        }
        page.child(
            div()
                .pt(SPACE_3)
                .font_weight(FontWeight::SEMIBOLD)
                .child(say("work", copy.work_title)),
        )
        .child(match work {
            None => note("wait", copy.loading, look),
            Some(work) if work.is_empty() => note("no-work", copy.no_work, look),
            Some(work) => div().children(work.iter().map(|(attempt, evidence)| {
                Self::attempt(attempt, evidence, look)
                    .py(SPACE_3)
                    .border_t_1()
                    .border_color(t.border)
            })),
        })
    }

    fn attempt(attempt: &AttemptRowView, evidence: &[EvidenceView], look: Look) -> Div {
        let copy = look.copy;
        let id = usize::try_from(attempt.id).unwrap_or_default();
        let mut head = copy.date(&attempt.created_at);
        // A task with one score has no part worth naming.
        if attempt.dimension != "overall" {
            head.push_str(&format!(" · {}", copy.category(&attempt.dimension)));
        }
        if let Some(score) = attempt.normalized {
            head.push_str(&format!(" · {:.0}%", score * 100.));
        }
        let lines = evidence.iter().filter_map(|piece| {
            let label = match piece.kind {
                EvidenceKind::ResponseText => copy.answer_given,
                EvidenceKind::Quote => copy.quoted,
                EvidenceKind::ScorerReason => copy.scorer_said,
                // Numbers for the engine, not for a reader.
                EvidenceKind::Metric => return None,
            };
            let text = piece.content.as_ref()?;
            let id = usize::try_from(piece.id).unwrap_or_default();
            Some(div().child(say(("evidence", id), format!("{label} {text}"))))
        });
        div()
            .child(note(("attempt", id), head, look))
            .children(lines)
    }

    fn list(rows: Vec<(String, String)>, look: Look) -> Div {
        div().children(rows.into_iter().enumerate().map(|(at, (what, right))| {
            div()
                .flex()
                .flex_wrap()
                .justify_between()
                .gap_x(SPACE_4)
                .py(SPACE_3)
                .border_t_1()
                .border_color(look.theme.border)
                .child(say(("what", at), what))
                .child(note(("detail", at), right, look))
        }))
    }
}

impl Progress {
    fn overview(&self, overview: &ProgressOverview, look: Look) -> Div {
        let copy = look.copy;
        let section = |id: &'static str, head: &'static str| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .gap(SPACE_2)
                .pt(SPACE_3)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(say("head", head)),
                )
        };
        let passed = overview.units.iter();
        let passed = passed.filter(|unit| unit.status == UnitStatus::Passed);
        let mut errors: Vec<_> = overview.errors.iter().collect();
        errors.sort_by_key(|error| std::cmp::Reverse(error.count));
        let errors: Vec<_> = errors
            .into_iter()
            .take(SHORT_LIST)
            .map(|error| (copy.category(&error.category), copy.times(error.count)))
            .collect();
        let recent = overview.recent_sessions.iter();
        let recent: Vec<_> = recent
            .filter(|session| session.status != SessionStatus::Active)
            .take(SHORT_LIST)
            .map(|session| {
                let unit = session.unit_id.as_ref().and_then(|id| self.units.get(id));
                let mut what = copy.session_kind(session.kind).to_owned();
                if let Some(unit) = unit {
                    what.push_str(&format!(": {unit}"));
                }
                if session.status == SessionStatus::Aborted {
                    what.push_str(&format!(" ({})", copy.stopped_early));
                }
                (what, copy.date(&session.started_at))
            })
            .collect();
        div()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(SPACE_1)
                    .child(heading(copy.lessons_title))
                    .child(say(
                        "passed",
                        copy.passed_of(passed.count(), self.units.len()),
                    )),
            )
            .child(
                section("recent", copy.recent_title).child(if recent.is_empty() {
                    note("no-recent", copy.recent_empty, look)
                } else {
                    Self::list(recent, look)
                }),
            )
            .child(
                section("errors", copy.errors_title).child(if errors.is_empty() {
                    note("no-errors", copy.errors_empty, look)
                } else {
                    Self::list(errors, look)
                }),
            )
    }
}

fn skill_name(skill: &str, copy: &Copy) -> &'static str {
    match skill {
        "listening" => copy.listening,
        "speaking" => copy.speaking,
        "reading" => copy.reading_skill,
        _ => copy.writing_skill,
    }
}

impl Render for Progress {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let copy = look.copy;
        let count = SKILLS.len() + 1;
        let pick = |at: usize, chosen: bool, name: &'static str, level: Option<String>| {
            let spoken = match &level {
                Some(level) => format!("{name}. {level}"),
                None => name.to_owned(),
            };
            entry(
                (at, count),
                chosen,
                spoken,
                look,
                cx.listener(|page, at: &usize, window, cx| page.open(*at, window, cx)),
            )
            .child(div().flex_1().min_w_0().child(name))
            .children(level.map(|level| div().text_color(look.theme.text_muted).child(level)))
        };
        let mut rows = vec![pick(0, self.open.is_none(), copy.overview, None)];
        for (at, skill) in SKILLS.into_iter().enumerate() {
            let estimates = self.overview.iter().flat_map(|o| &o.estimates);
            let (level, _) = copy.estimate(estimates.into_iter().find(|e| e.skill == skill));
            let chosen = self.open.as_ref().is_some_and(|(open, _)| *open == skill);
            rows.push(pick(at + 1, chosen, skill_name(skill, copy), level));
        }
        let detail = match (&self.open, &self.overview) {
            (Some((skill, work)), _) => self.skill(skill, work.as_ref(), look),
            (None, Some(overview)) => self.overview(overview, look),
            (None, None) => div(),
        };
        let detail = detail.children(self.problem.clone().map(|why| problem(why, look)));
        self.panes.draw(
            List {
                head: copy.nav_progress,
                above: None,
                rows: RadioGroup::new("skills").children(rows),
                below: None,
            },
            detail,
            look,
            window,
        )
    }
}
