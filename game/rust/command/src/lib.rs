//! A decision is scoped to its branch. A delayed concession can advance
//! across moves, but can never concede a replacement branch. A vote is
//! scoped to the exact result and the shape of the other seat's offer.
use serde::{Deserialize, Serialize};
pub mod board_move;
pub mod replay;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Corp,
    Runner,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Self::Corp => "corp",
            Self::Runner => "runner",
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Corp => Self::Runner,
            Self::Runner => Self::Corp,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Move,
    Concede,
    Undo,
    Rewind,
    Answer,
    Share,
    Rematch,
    SwapRematch,
    DismissOffer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub branch: u64,
    pub revision: u64,
    pub requested_branch: Option<u64>,
    pub requested_revision: Option<u64>,
    pub multiplayer: bool,
    pub finished: bool,
    pub puzzle: bool,
}

impl Board {
    fn matches(&self, allow_advance: bool) -> bool {
        self.requested_branch == Some(self.branch)
            && self
                .requested_revision
                .is_some_and(|r| r == self.revision || (allow_advance && r < self.revision))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    pub op: Operation,
    pub board: Board,
    pub approve: Option<bool>,
    pub result: Option<ResultAction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultAction {
    pub reconnect: bool,
    pub actor: Side,
    pub pending: bool,
    pub accept: Option<Acceptance>,
    pub grant: bool,
    pub offer: Option<Offer>,
    pub by: Option<Side>,
    pub shares: Vec<Side>,
    pub votes: Vec<Side>,
    pub swap: bool,
    pub granted: Option<Side>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Acceptance {
    Yes,
    No,
    Invalid,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Offer {
    Share,
    Rematch,
    SwapRematch,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Effect {
    // None leaves cancellation and concession available at the quota.
    Decide {
        reserve: Option<u8>,
        reopen: bool,
        recheck: bool,
    },
    Solo,
    Rematch {
        votes: Vec<Side>,
        swap: bool,
    },
    Share {
        shares: Vec<Side>,
        granted: Option<Side>,
    },
    DismissRematch,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Block {
    Stale,
    Finished,
    Missing,
    Unfinished,
    Pending,
    Invalid,
    Changed,
    Duplicate,
    Puzzle,
    Sides,
    AlreadyShared,
    Withdrawn,
}

fn agree(votes: &mut Vec<Side>, actor: Side, accept: Option<Acceptance>) -> Result<(), Block> {
    let offered = votes.iter().any(|s| *s != actor);
    match accept {
        None => {}
        Some(Acceptance::No) if !offered => {}
        Some(Acceptance::Yes) if offered => {}
        _ => return Err(Block::Changed),
    }
    if votes.contains(&actor) {
        return Err(Block::Duplicate);
    }
    votes.push(actor);
    Ok(())
}

impl Command {
    pub fn decide(self) -> Result<Effect, Block> {
        use Operation::*;
        let b = self.board;
        if matches!(self.op, Share | Rematch | SwapRematch | DismissOffer) {
            return self.result.ok_or(Block::Invalid)?.apply(b, self.op);
        }
        if !b.matches(matches!(self.op, Concede)) {
            return Err(Block::Stale);
        }
        if !b.finished {
            return Ok(Effect::Decide {
                reserve: (!matches!(self.op, Concede | Answer)).then_some(0),
                reopen: false,
                recheck: false,
            });
        }
        if matches!(self.op, Move | Concede) || (matches!(self.op, Undo) && !b.puzzle) {
            return Err(Block::Finished);
        }
        // Declining a stale proposal is still allowed after the reopen
        // deadline. A request at a table needs room for the subsequent
        // acceptance and one playable decision.
        let recheck = !matches!(self.op, Answer) || self.approve == Some(true);
        let proposing = matches!(self.op, Rewind) && b.multiplayer;
        Ok(Effect::Decide {
            reserve: recheck.then_some(if proposing { 2 } else { 1 }),
            reopen: recheck && !proposing,
            recheck,
        })
    }
}

impl ResultAction {
    fn apply(mut self, b: Board, op: Operation) -> Result<Effect, Block> {
        use Operation::*;
        if matches!(op, Rematch | SwapRematch) && self.reconnect {
            if b.multiplayer {
                return Err(Block::Missing);
            }
            if !b.matches(false) {
                return Err(Block::Stale);
            }
        }
        if !b.finished {
            return Err(Block::Unfinished);
        }
        if b.multiplayer && !b.matches(false) {
            return Err(Block::Stale);
        }
        if self.pending {
            return Err(Block::Pending);
        }
        match op {
            Share if b.multiplayer => {
                agree(&mut self.shares, self.actor, self.accept)?;
                let granted = if self.shares.len() == 2 {
                    None
                } else if self.grant {
                    Some(self.actor)
                } else {
                    self.granted
                };
                Ok(Effect::Share {
                    shares: self.shares,
                    granted,
                })
            }
            Rematch | SwapRematch => {
                if b.puzzle {
                    return Err(Block::Puzzle);
                }
                let swap = matches!(op, SwapRematch);
                if !b.multiplayer {
                    return if swap {
                        Err(Block::Invalid)
                    } else {
                        Ok(Effect::Solo)
                    };
                }
                if !self.votes.is_empty() && self.swap != swap {
                    return Err(Block::Sides);
                }
                agree(&mut self.votes, self.actor, self.accept)?;
                Ok(Effect::Rematch {
                    votes: self.votes,
                    swap,
                })
            }
            DismissOffer if b.multiplayer => {
                let share = self.offer == Some(Offer::Share);
                if !share
                    && self.offer
                        != Some(if self.swap {
                            Offer::SwapRematch
                        } else {
                            Offer::Rematch
                        })
                {
                    return Err(Block::Invalid);
                }
                if share && self.granted.is_some() {
                    return Err(Block::AlreadyShared);
                }
                let votes = if share { &self.shares } else { &self.votes };
                if votes.len() != 1 || Some(votes[0]) != self.by {
                    return Err(Block::Withdrawn);
                }
                if share {
                    Ok(Effect::Share {
                        shares: vec![],
                        granted: None,
                    })
                } else {
                    Ok(Effect::DismissRematch)
                }
            }
            _ => Err(Block::Invalid),
        }
    }
}

pub fn plan(input: &[u8]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&serde_json::from_slice::<Command>(input)?.decide())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> Board {
        Board {
            branch: 1,
            revision: 11,
            requested_branch: Some(1),
            requested_revision: Some(11),
            finished: true,
            multiplayer: true,
            puzzle: false,
        }
    }
    fn offer() -> ResultAction {
        ResultAction {
            actor: Side::Runner,
            reconnect: false,
            pending: false,
            accept: Some(Acceptance::Yes),
            grant: false,
            offer: Some(Offer::Share),
            by: Some(Side::Corp),
            votes: vec![],
            shares: vec![Side::Corp],
            swap: false,
            granted: Some(Side::Corp),
        }
    }

    #[test]
    fn a_grant_cannot_be_withdrawn_and_full_consent_supersedes_it() {
        assert_eq!(
            offer().apply(table(), Operation::DismissOffer),
            Err(Block::AlreadyShared)
        );
        assert_eq!(
            offer().apply(table(), Operation::Share),
            Ok(Effect::Share {
                shares: vec![Side::Corp, Side::Runner],
                granted: None
            })
        );
        let withdrawn = ResultAction {
            shares: vec![],
            granted: None,
            ..offer()
        };
        assert_eq!(
            withdrawn.apply(table(), Operation::Share),
            Err(Block::Changed)
        );
        let fork = Board {
            requested_branch: Some(0),
            ..table()
        };
        assert_eq!(offer().apply(fork, Operation::Share), Err(Block::Stale));
    }

    #[test]
    fn concession_is_forward_only_and_cannot_cross_a_fork() {
        let concede = |branch, rev| {
            Command {
                op: Operation::Concede,
                approve: None,
                result: None,
                board: Board {
                    finished: false,
                    requested_branch: Some(branch),
                    requested_revision: Some(rev),
                    ..table()
                },
            }
            .decide()
        };
        assert!(matches!(
            concede(1, 9),
            Ok(Effect::Decide { reserve: None, .. })
        ));
        assert_eq!(concede(1, 12), Err(Block::Stale));
        assert_eq!(concede(0, 10), Err(Block::Stale));
    }

    #[test]
    fn both_seats_need_capacity_when_reopening_but_may_always_decline() {
        let decide = |op, approve| {
            Command {
                op,
                board: table(),
                approve,
                result: None,
            }
            .decide()
            .unwrap()
        };
        assert_eq!(
            decide(Operation::Rewind, None),
            Effect::Decide {
                reserve: Some(2),
                recheck: true,
                reopen: false
            }
        );
        assert_eq!(
            decide(Operation::Answer, Some(true)),
            Effect::Decide {
                reserve: Some(1),
                recheck: true,
                reopen: true
            }
        );
        assert_eq!(
            decide(Operation::Answer, Some(false)),
            Effect::Decide {
                reserve: None,
                recheck: false,
                reopen: false
            }
        );
    }
}
