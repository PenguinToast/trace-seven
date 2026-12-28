//! Explain an ordinary action from a particular copy in hand. A live
//! offer still owns the choice. A public prohibition may name its print.
//! Funding accounts and the physical sources of fees stay private.
use crate::{Game, Kind, Piece, Side, cards::Condition, definition};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandBlock {
    Requirement(Condition),
    CurrentLock(crate::PrintId),
    Ice,
    Attachment,
    Memory,
    Credits { required: i16, available: i16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandQuote {
    /// Only a price common to all possible destinations can be advertised
    /// before the player chooses one. A cheaper route can still explain
    /// how much more money the player needs to start.
    pub cost: Option<i16>,
    pub blocker: Option<HandBlock>,
}

impl HandQuote {
    pub(crate) fn fixed(cost: i16, required: i16, available: i16) -> Self {
        Self {
            cost: Some(cost),
            blocker: (required > available).then_some(HandBlock::Credits {
                required,
                available,
            }),
        }
    }

    fn shortfall(self) -> (i32, i16) {
        match self.blocker {
            Some(HandBlock::Credits {
                required,
                available,
            }) => (i32::from(required) - i32::from(available), required),
            _ => (0, 0),
        }
    }

    /// Compare complete alternatives. One server's discount must never
    /// combine with a balance that can only be spent at another.
    pub(crate) fn alternative(self, other: Self) -> Self {
        Self {
            cost: self.cost.filter(|cost| Some(*cost) == other.cost),
            blocker: if self.shortfall() <= other.shortfall() {
                self.blocker
            } else {
                other.blocker
            },
        }
    }
}

impl Game {
    pub(crate) fn current_lock(&self) -> Option<crate::PrintId> {
        self.corp_sources().find_map(|p| {
            let print = self.ability_print(p);
            definition(print)?
                .modifiers
                .contains(&crate::cards::Modifier::BlockRunnerCurrent)
                .then_some(print)
        })
    }

    /// A waiver only applies to additional costs. A continuous prohibition
    /// still applies to a play granted by another card, from any zone.
    pub(crate) fn play_block(
        &self,
        id: crate::PrintId,
        d: &crate::cards::Definition,
        incoming: Option<crate::Uid>,
        waive_additional: bool,
    ) -> Option<HandBlock> {
        current_block(id, || self.current_lock()).or_else(|| {
            self.play_restriction_for(d, waive_additional, incoming)
                .map(HandBlock::Requirement)
        })
    }

    pub fn hand_quote(&self, p: &Piece) -> HandQuote {
        let mut quote = if p.id.card().side == Side::Runner {
            self.runner_hand_quote(p)
        } else if p.id.card().kind == Kind::Operation {
            let cost = self.operation_cost(p.id);
            HandQuote::fixed(cost, cost, self.corp.credits)
        } else {
            return self
                .install_destinations(p)
                .map(|(site, fee)| self.site_quote(p.id, &site, fee))
                .reduce(HandQuote::alternative)
                .unwrap_or(HandQuote {
                    cost: None,
                    blocker: None,
                });
        };
        quote.blocker = definition(p.id)
            .and_then(|d| self.play_block(p.id, d, Some(p.uid), false))
            .or(quote.blocker);
        quote
    }
}

pub(crate) fn current_block(
    id: crate::PrintId,
    lock: impl FnOnce() -> Option<crate::PrintId>,
) -> Option<HandBlock> {
    if id.card().side == Side::Runner && id.card().has_subtype("current") {
        lock().map(HandBlock::CurrentLock)
    } else {
        None
    }
}
