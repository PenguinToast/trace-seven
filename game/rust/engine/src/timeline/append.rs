//! Commit the next point on a branch. A wire revision can skip positions
//! after votes and rewinds. Visibility is evaluated only from new events
//! on the human seat's board, even while the opponent runs automatically.
use super::{Side, Window};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    revision: u32,
    parent: i32,
    actor: Option<Side>,
    reversible: bool,
    finished: bool,
    free: Option<Window>,
    puzzle: bool,
    through: Option<u32>,
    bot_action: bool,
    previous: Option<Boundary>,
    human_view: Option<HumanView>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
struct Boundary {
    from: u32,
    at: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pending: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HumanView {
    bot_next: bool,
    preference: bool,
    mulligan: bool,
    choice: bool,
    events: Vec<(String, Option<String>)>,
}

impl HumanView {
    fn played(&self) -> bool {
        self.events
            .iter()
            .any(|(kind, detail)| match kind.as_str() {
                "order" | "look" | "mulligan" | "turn" | "resolve" => false,
                "draw" => detail.as_deref() != Some("turn"),
                "effect" => !matches!(
                    detail.as_deref(),
                    Some("system" | "audit" | "handLimit" | "funding")
                ),
                _ => true,
            })
    }
}

#[derive(Debug, PartialEq, Serialize)]
struct Head {
    head: u32,
    free: Option<Window>,
    through: Option<u32>,
    opponent: Option<Boundary>,
}

impl Step {
    fn boundary(&self, parent: u32) -> Option<Boundary> {
        let Some(view) = &self.human_view else {
            return self.previous;
        };
        if self.finished || !view.bot_next {
            return None;
        }
        let at = self.revision;
        let prior = self.previous.filter(|b| b.at.checked_add(1) == Some(at));
        if view.preference {
            return prior.map(|b| Boundary { at, ..b });
        }
        if !self.bot_action || view.mulligan {
            return None;
        }
        let from = if let Some(last) = prior.filter(|b| b.pending) {
            last.from
        } else if view.played() {
            parent
        } else {
            return None;
        };
        Some(Boundary {
            from,
            at,
            pending: view.choice,
        })
    }

    fn apply(self) -> Option<Head> {
        let head = self.revision;
        if self.parent == -1 && self.actor.is_none() && head == 0 {
            return Some(Head {
                head,
                free: None,
                through: self.through,
                opponent: self.previous,
            });
        }
        let parent = u32::try_from(self.parent).ok().filter(|p| *p < head)?;
        let by = self.actor?;
        // The responding seat, including an opposing pass, closes the
        // previous window. A reveal or a terminal result closes both.
        let free = if self.reversible && !self.finished {
            Some(
                self.free
                    .filter(|w| w.by == by)
                    .unwrap_or(Window { by, to: parent }),
            )
        } else {
            None
        };
        let through =
            if self.puzzle && self.bot_action && self.through.unwrap_or_default() == parent {
                Some(head)
            } else {
                self.through
            };
        Some(Head {
            head,
            free,
            through,
            opponent: self.boundary(parent),
        })
    }
}

pub(crate) fn plan(input: &[u8]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&serde_json::from_slice::<Step>(input)?.apply())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn step() -> Step {
        Step {
            revision: 11,
            parent: 8,
            actor: Some(Side::Corp),
            reversible: true,
            finished: false,
            free: Some(Window {
                by: Side::Runner,
                to: 3,
            }),
            puzzle: true,
            through: Some(8),
            bot_action: true,
            previous: None,
            human_view: Some(HumanView {
                bot_next: true,
                preference: false,
                mulligan: false,
                choice: false,
                events: vec![("look".into(), None), ("draw".into(), Some("turn".into()))],
            }),
        }
    }
    #[test]
    fn hidden_bot_steps_do_not_invite_a_pause_or_reopen_the_old_window() {
        let h = step().apply().unwrap();
        assert_eq!(
            h.free,
            Some(Window {
                by: Side::Corp,
                to: 8
            })
        );
        assert_eq!(h.through, Some(11));
        assert_eq!(h.opponent, None);
        assert!(
            Step {
                parent: 11,
                ..step()
            }
            .apply()
            .is_none()
        );
    }
    #[test]
    fn visible_bot_play_waits_for_nested_decisions_and_preserves_its_start() {
        let mut s = step();
        let v = s.human_view.as_mut().unwrap();
        v.events.push(("install".into(), None));
        v.choice = true;
        let first = s.apply().unwrap();
        assert_eq!(
            first.opponent,
            Some(Boundary {
                from: 8,
                at: 11,
                pending: true
            })
        );
        let next = Step {
            revision: 12,
            parent: 11,
            free: first.free,
            previous: first.opponent,
            ..step()
        }
        .apply()
        .unwrap();
        assert_eq!(
            next.opponent,
            Some(Boundary {
                from: 8,
                at: 12,
                pending: false
            })
        );
        assert_eq!(next.free, first.free);
    }
}
