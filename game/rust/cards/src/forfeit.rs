//! A grouped forfeiture commits together. Only the selecting side, amount
//! and consent travel with the prompt. The source owns both outcomes.
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Forfeit {
    /// Review the payment, even if there is a single legal target.
    One(Side),
    /// A mandatory additional cost. Its consequences cannot resolve unpaid.
    Cost(Side),
    /// The player has already opted into the cost.
    Committed(Side),
    Optional(Side),
    /// Select as many as possible up to the printed count.
    Group(Side, u8),
}

impl Forfeit {
    pub fn actor(self) -> Side {
        match self {
            Self::One(side)
            | Self::Cost(side)
            | Self::Committed(side)
            | Self::Optional(side)
            | Self::Group(side, _) => side,
        }
    }

    pub fn count(self) -> usize {
        match self {
            Self::Group(_, n) => usize::from(n),
            _ => 1,
        }
    }

    pub fn may_decline(self) -> bool {
        matches!(self, Self::Optional(_))
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Outcome {
    pub request: Forfeit,
    pub paid: usize,
}

impl Outcome {
    pub fn complete(self) -> bool {
        self.paid == self.request.count()
    }
}
