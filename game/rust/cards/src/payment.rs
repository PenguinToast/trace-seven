//! Additional play costs resolve before announcement. Only the facts of
//! this payment cross that boundary, including when a reaction interrupts it.
use crate::{Effect, selection::Site};
use serde::{Deserialize, Serialize};

/// Values immediately before an agenda leaves the score area.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Forfeited {
    pub points: i16,
    pub requirement: i16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Payment {
    Waived,
    Forfeit(Forfeited),
    Substitute,
    Trash {
        printed: i16,
    },
    Return {
        printed: i16,
    },
    Vacated {
        site: Site,
        index: u16,
    },
    /// Paid in full, but hosted ice occupies no position (CR 6.2.1a).
    TrashedHostedIce,
}

/// The card selects the printed quantity it uses. These discriminants
/// are part of the private signed terms and do not depend on captions.
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Value {
    ReturnedPrice,
    TrashedPrice,
    HalfTrashedPrice,
    ForfeitedPoints,
    ForfeitedRequirement,
}

/// Apply a paid value to the card's first instruction, or use its original
/// installation slot. A waived cost has no value and vacates no slot.
#[derive(Clone, Copy, Debug)]
pub enum AfterPayment {
    Amount(Value, fn(i16) -> Effect),
    Vacated(fn(Option<(Site, u16)>) -> Effect),
}

impl AfterPayment {
    pub fn bind(self, paid: Payment) -> Result<Effect, &'static str> {
        use Value::*;
        match self {
            Self::Amount(value, apply) => {
                let amount = match (value, paid) {
                    (_, Payment::Waived) => 0,
                    (ReturnedPrice, Payment::Return { printed }) => printed,
                    (TrashedPrice, Payment::Trash { printed }) => printed,
                    (HalfTrashedPrice, Payment::Trash { printed }) => printed / 2,
                    (ForfeitedPoints, Payment::Forfeit(a)) => a.points,
                    (ForfeitedRequirement, Payment::Forfeit(a)) => a.requirement,
                    (ForfeitedPoints | ForfeitedRequirement, Payment::Substitute) => 0,
                    _ => return Err("Payment does not match the play"),
                };
                Ok(apply(amount))
            }
            Self::Vacated(apply) => match paid {
                Payment::Vacated { site, index } => Ok(apply(Some((site, index)))),
                Payment::TrashedHostedIce | Payment::Waived => Ok(apply(None)),
                _ => Err("No installation slot for this play"),
            },
        }
    }

    /// Funding has committed to the kind of payment, but the physical
    /// target is still unchosen. The later offer binds the actual value.
    pub fn contract(self) -> (Option<Value>, Effect) {
        match self {
            Self::Amount(value, apply) => (Some(value), apply(0)),
            Self::Vacated(apply) => (None, apply(None)),
        }
    }
}
