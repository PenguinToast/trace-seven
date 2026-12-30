//! Interpret one authorized access action against its parent. The command
//! keeps its existing wire shape. Only a steal has a live agenda quote.
//! A tool's cost and an additional random return from grip are cumulative.
use super::*;

pub enum AccessDecision {
    Leave,
    Steal(StealQuote),
    Host {
        source: Uid,
        credits: i16,
    },
    Remove {
        source: Uid,
        credits: i16,
    },
    DiscardOnly {
        source: Uid,
        count: u8,
    },
    Trash {
        method: TrashMethod,
        return_grip: u8,
    },
}

#[derive(Clone, Copy)]
pub enum TrashMethod {
    Basic(i16),
    Free(Uid),
    PowerAndStealth { source: Uid, credits: i16 },
    Virus { source: Uid, count: u8 },
    Grip { source: Uid, count: u8 },
    Sacrifice { source: Uid, draw: u8 },
}

impl Game {
    /// Installed tools spend one of their own counters. The identity
    /// instead spends the target's printed cost from across the board.
    pub(super) fn trash_virus_cost(&self, source: Uid, target: &Piece) -> Option<u8> {
        if source == self.runner.identity.uid {
            u8::try_from(target.id.card().cost.unwrap_or_default()).ok()
        } else {
            Some(1)
        }
    }

    pub fn access_quote(&self, choice: Choice) -> Option<AccessDecision> {
        use AccessDecision as D;
        use TrashMethod as T;
        let card = || self.piece(self.accessed_card()?);
        let method = match choice {
            Choice::Leave => return Some(D::Leave),
            Choice::Steal => return Some(D::Steal(self.steal_quote(card()?))),
            Choice::HostAccess {
                uid: source,
                cost: credits,
            } => return Some(D::Host { source, credits }),
            Choice::RemoveAccess {
                uid: source,
                cost: credits,
            } => return Some(D::Remove { source, credits }),
            Choice::Trash(credits) => T::Basic(credits),
            Choice::FreeTrash(source) => T::Free(source),
            Choice::TrashWithStealth {
                uid: source,
                cost: credits,
            } => T::PowerAndStealth { source, credits },
            Choice::TrashWithVirus(source) => T::Virus {
                source,
                count: self.trash_virus_cost(source, card()?)?,
            },
            Choice::TrashWithGrip { uid: source, count } => {
                if self.runner_trash_blocked(card()?) {
                    return Some(D::DiscardOnly { source, count });
                }
                T::Grip { source, count }
            }
            Choice::TrashToDraw {
                uid: source,
                count: draw,
            } => T::Sacrifice { source, draw },
            _ => return None,
        };
        Some(D::Trash {
            method,
            return_grip: self.trash_grip(card()?),
        })
    }
}

impl AccessDecision {
    pub fn category(&self) -> crate::terms::AccessKind {
        use crate::terms::AccessKind;
        match self {
            Self::Leave => AccessKind::Leave,
            Self::Steal(_) => AccessKind::Steal,
            Self::Trash { .. } => AccessKind::Trash,
            Self::Host { .. } | Self::Remove { .. } | Self::DiscardOnly { .. } => {
                AccessKind::Ability
            }
        }
    }

    pub fn kind(&self) -> &'static str {
        self.category().key()
    }

    pub fn credits(&self) -> Option<i16> {
        match self {
            Self::Steal(q) => Some(q.due.fee()),
            Self::Remove { credits, .. }
            | Self::Host { credits, .. }
            | Self::Trash {
                method: TrashMethod::Basic(credits) | TrashMethod::PowerAndStealth { credits, .. },
                ..
            } => Some(*credits),
            _ => None,
        }
    }

    pub fn source(&self) -> Option<Uid> {
        use TrashMethod::*;
        match self {
            Self::Leave
            | Self::Steal(_)
            | Self::Trash {
                method: Basic(_), ..
            } => None,
            Self::Host { source, .. }
            | Self::Remove { source, .. }
            | Self::DiscardOnly { source, .. }
            | Self::Trash {
                method:
                    Free(source)
                    | PowerAndStealth { source, .. }
                    | Virus { source, .. }
                    | Grip { source, .. }
                    | Sacrifice { source, .. },
                ..
            } => Some(*source),
        }
    }
}
