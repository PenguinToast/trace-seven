//! A branch has two clocks. The wire revision always increases. The head
//! follows the parent chain and can move backwards across gaps. Produce a
//! proposed fork without changing the current branch until recovery succeeds.
use serde::{Deserialize, Serialize};
pub(crate) mod append;
pub(crate) mod command;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Corp,
    Runner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Window {
    by: Side,
    to: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    branch: u32,
    head: u32,
    revision: u32,
    free: Option<Window>,
    by: Side,
    to: u32,
    vote: bool,
    finished: bool,
    heist: bool,
    multiplayer: bool,
    puzzle: Option<Puzzle>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Puzzle {
    through: Option<u32>,
    restarts: Option<u32>,
    rewinds: Option<u32>,
    line: Option<u32>,
    lines: Option<u32>,
    restart: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Transition {
    Invalid,
    Locked,
    Vote,
    Fork {
        head: u32,
        revision: u32,
        branch: u32,
        free: Option<Window>,
        puzzle: Option<Puzzle>,
    },
}

impl Timeline {
    fn transition(self) -> Transition {
        if self.to >= self.head || self.head > self.revision {
            return Transition::Invalid;
        }
        let permitted = self
            .free
            .filter(|w| !self.finished && self.by == w.by && self.to >= w.to);
        if self.heist && (self.by != Side::Runner || permitted.is_none()) {
            return Transition::Locked;
        }
        if self.multiplayer && !self.vote && permitted.is_none() {
            return Transition::Vote;
        }
        let Some(revision) = self.revision.checked_add(1) else {
            return Transition::Invalid;
        };
        let Some(branch) = self.branch.checked_add(1) else {
            return Transition::Invalid;
        };
        let mut puzzle = self.puzzle;
        if let Some(p) = &mut puzzle {
            p.through = p.through.map(|r| r.min(self.to));
            if p.restart && self.to == 0 {
                p.restarts = p.restarts.unwrap_or_default().checked_add(1);
                if p.restarts.is_none() {
                    return Transition::Invalid;
                }
                if let (Some(line), Some(lines)) = (p.line, p.lines) {
                    if lines == 0 {
                        return Transition::Invalid;
                    }
                    p.line = Some((line % lines + 1) % lines);
                }
            } else {
                p.rewinds = p.rewinds.unwrap_or_default().checked_add(1);
                if p.rewinds.is_none() {
                    return Transition::Invalid;
                }
            }
        }
        Transition::Fork {
            head: self.to,
            revision,
            branch,
            // Approval exposes the opposing choice, even if it lands on
            // another position that was freely reversible at the time.
            free: permitted.filter(|w| !self.vote && self.to != w.to),
            puzzle,
        }
    }
}

pub(super) fn plan(input: &[u8]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&serde_json::from_slice::<Timeline>(input)?.transition())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Timeline {
        Timeline {
            head: 9,
            revision: 14,
            branch: 2,
            by: Side::Runner,
            to: 4,
            free: Some(Window {
                by: Side::Runner,
                to: 3,
            }),
            vote: false,
            finished: false,
            heist: false,
            multiplayer: true,
            puzzle: None,
        }
    }

    #[test]
    fn forks_across_abandoned_revisions_never_reuse_their_keys() {
        assert!(matches!(
            request().transition(),
            Transition::Fork {
                revision: 15,
                branch: 3,
                head: 4,
                free: Some(Window { to: 3, .. }),
                ..
            }
        ));
        assert!(matches!(
            Timeline { to: 3, ..request() }.transition(),
            Transition::Fork { free: None, .. }
        ));
        assert!(matches!(
            Timeline {
                finished: true,
                ..request()
            }
            .transition(),
            Transition::Vote
        ));
        assert!(matches!(
            Timeline {
                by: Side::Corp,
                ..request()
            }
            .transition(),
            Transition::Vote
        ));
        assert!(matches!(
            Timeline {
                vote: true,
                ..request()
            }
            .transition(),
            Transition::Fork { free: None, .. }
        ));
        assert!(matches!(
            Timeline {
                heist: true,
                to: 2,
                ..request()
            }
            .transition(),
            Transition::Locked
        ));
    }

    #[test]
    fn restart_rotates_tied_replies_without_incrementing_rewinds() {
        let puzzle = Puzzle {
            through: Some(2),
            restarts: None,
            rewinds: Some(5),
            line: Some(2),
            lines: Some(3),
            restart: true,
        };
        let t = Timeline {
            multiplayer: false,
            to: 0,
            puzzle: Some(puzzle),
            ..request()
        };
        assert!(matches!(
            t.transition(),
            Transition::Fork {
                puzzle: Some(Puzzle {
                    through: Some(0),
                    restarts: Some(1),
                    rewinds: Some(5),
                    line: Some(0),
                    ..
                }),
                ..
            }
        ));
    }
}
