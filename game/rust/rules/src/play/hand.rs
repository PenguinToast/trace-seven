//! Explain an ordinary action from a particular copy in hand. A live
//! offer still owns the choice. No funding accounts or modifier sources
//! cross the boundary to the disabled control.
use crate::{Game, Kind, Piece, Side, cards::Condition, definition};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandBlock {
    Requirement(Condition),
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
        if let Some(condition) =
            definition(p.id).and_then(|d| self.play_restriction_for(d, false, Some(p.uid)))
        {
            quote.blocker = Some(HandBlock::Requirement(condition));
        }
        quote
    }
}
