//! From what the learner chose and typed to the answer the core takes. Pure
//! rules, no drawing: a task is ready to check only when nothing is missing, and
//! nothing is ever filled in for the learner.

use app_core::api::{ActivityAnswer, ActivityBody, ActivityPresentation};
use curriculum::ActivityType;

/// The kinds of activity this app has controls for. What needs sound that is not
/// there is left out by the engine. A roleplay is typed, and needs an AI.
pub fn supported(kind: ActivityType, ai: bool) -> bool {
    (ai && kind == ActivityType::Roleplay)
        || matches!(
            kind,
            ActivityType::Mcq
                | ActivityType::GapFill
                | ActivityType::Reorder
                | ActivityType::Match
                | ActivityType::ReadingSet
                | ActivityType::ErrorCorrection
                | ActivityType::GuidedWriting
                | ActivityType::Mediation
                | ActivityType::Dictation
                | ActivityType::MinimalPairs
                | ActivityType::ListeningSet
                | ActivityType::ReadAloud
                | ActivityType::Shadowing
        )
}

/// What the learner has put into the task on screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    /// One pick per question. A single multiple-choice question has one.
    pub picks: Vec<Option<u32>>,
    /// Positions in the word bank, in the order the learner placed them.
    pub order: Vec<usize>,
    /// One entry per text field.
    pub typed: Vec<String>,
}

/// The controls a task needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub picks: usize,
    pub fields: usize,
}

/// `None` for a task this app has no control for: see [`supported`].
pub fn shape(activity: &ActivityPresentation) -> Option<Shape> {
    let picks = |picks| Some(Shape { picks, fields: 0 });
    let fields = |fields| Some(Shape { picks: 0, fields });
    match &activity.body {
        ActivityBody::Mcq { .. } => picks(1),
        ActivityBody::Match { left, .. } => picks(left.len()),
        ActivityBody::ReadingSet { questions, .. }
        | ActivityBody::ListeningSet { questions, .. } => picks(questions.len()),
        ActivityBody::MinimalPairsListen { items } => picks(items.len()),
        ActivityBody::Reorder { .. }
        | ActivityBody::ReadAloud { .. }
        | ActivityBody::Shadowing { .. }
        | ActivityBody::MinimalPairsSay { .. } => fields(0),
        ActivityBody::GapFill { gaps, .. } => fields(usize::try_from(*gaps).ok()?),
        ActivityBody::Roleplay { .. } => fields(0),
        ActivityBody::ErrorCorrection { .. }
        | ActivityBody::Mediation { .. }
        | ActivityBody::Dictation { .. } => fields(1),
        ActivityBody::Production { .. } => (activity.activity_type != ActivityType::GuidedSpeaking)
            .then_some(Shape {
                picks: 0,
                fields: 1,
            }),
    }
}

impl Draft {
    pub fn empty(shape: Shape) -> Self {
        Self {
            picks: vec![None; shape.picks],
            order: Vec::new(),
            typed: vec![String::new(); shape.fields],
        }
    }

    /// The answer to hand in, or `None` while something is missing.
    pub fn answer(&self, body: &ActivityBody) -> Option<ActivityAnswer> {
        match body {
            ActivityBody::Mcq { .. } => Some(ActivityAnswer::Choice {
                index: (*self.picks.first()?)?,
            }),
            ActivityBody::Reorder { tokens } => {
                if self.order.len() != tokens.len() {
                    return None;
                }
                let tokens = self.order.iter().map(|&at| tokens.get(at).cloned());
                Some(ActivityAnswer::Order {
                    tokens: tokens.collect::<Option<_>>()?,
                })
            }
            ActivityBody::GapFill { .. } => self.all_typed().then(|| ActivityAnswer::Gaps {
                answers: self.typed.iter().map(|t| t.trim().to_owned()).collect(),
            }),
            ActivityBody::ErrorCorrection { .. }
            | ActivityBody::Mediation { .. }
            | ActivityBody::Dictation { .. }
            | ActivityBody::Production { .. } => self.all_typed().then(|| ActivityAnswer::Text {
                text: self.typed.concat(),
            }),
            // Said aloud, and nobody listens in: the learner says when it is done.
            ActivityBody::ReadAloud { .. }
            | ActivityBody::Shadowing { .. }
            | ActivityBody::MinimalPairsSay { .. } => Some(ActivityAnswer::Done),
            ActivityBody::Match { .. }
            | ActivityBody::ReadingSet { .. }
            | ActivityBody::ListeningSet { .. }
            | ActivityBody::MinimalPairsListen { .. } => (!self.picks.is_empty()
                && self.picks.iter().all(Option::is_some))
            .then(|| ActivityAnswer::Picks {
                picks: self.picks.clone(),
            }),
            ActivityBody::Roleplay { .. } => None,
        }
    }

    fn all_typed(&self) -> bool {
        !self.typed.is_empty() && self.typed.iter().all(|t| !t.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn an_answer_exists_only_when_nothing_is_missing() {
        let gaps = ActivityBody::GapFill {
            text: "I ___ Arif. I am ___ Makassar.".to_owned(),
            gaps: 2,
        };
        let mut draft = Draft::empty(Shape {
            picks: 0,
            fields: 2,
        });
        draft.typed[0] = " am ".to_owned();
        assert_eq!(draft.answer(&gaps), None);
        draft.typed[1] = "from".to_owned();
        assert_eq!(
            draft.answer(&gaps),
            Some(ActivityAnswer::Gaps {
                answers: words(&["am", "from"])
            })
        );

        let order = ActivityBody::Reorder {
            tokens: words(&["name", "My", "Dewi", "is"]),
        };
        let mut draft = Draft {
            order: vec![1, 0, 3],
            ..Draft::default()
        };
        assert_eq!(draft.answer(&order), None);
        draft.order.push(2);
        assert_eq!(
            draft.answer(&order),
            Some(ActivityAnswer::Order {
                tokens: words(&["My", "name", "is", "Dewi"])
            })
        );

        let pairs = ActivityBody::Match {
            left: words(&["Thank you", "See you"]),
            right: words(&["Sampai jumpa", "Terima kasih"]),
        };
        let mut draft = Draft::empty(Shape {
            picks: 2,
            fields: 0,
        });
        draft.picks[0] = Some(1);
        assert_eq!(draft.answer(&pairs), None);
        draft.picks[1] = Some(0);
        assert_eq!(
            draft.answer(&pairs),
            Some(ActivityAnswer::Picks {
                picks: vec![Some(1), Some(0)]
            })
        );
    }
}
