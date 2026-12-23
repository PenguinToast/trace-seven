//! Printed interrupts. Re-evaluate against current resources after each
//! response, including when a game resumes in the middle of a damage batch.
use crate::behavior::Damage;

pub type Rule = fn(Facts) -> Option<Offer>;
#[derive(Clone, Copy)]
pub struct Facts {
    pub kind: Damage,
    pub first: bool,
    pub remaining: usize,
    pub power: i16,
    pub funds: i16,
    pub copies: usize,
    pub access: bool,
    pub during_run: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    Free,
    Trash,
    Credits(i16),
    TrashAndCredits(i16),
    /// Prevention is mandatory. Pay a flat fee to retain the source.
    PayToKeep(i16),
    Power,
    TrashAndMill,
    TrashAndGrip,
    TrashAndReset,
    TrashInstalled,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Automatic,
    Confirm,
    Amount,
    TrashAmount,
}

#[derive(Clone, Copy)]
pub struct Offer {
    pub limit: usize,
    pub cost: Cost,
    pub choice: Choice,
}
impl Offer {
    pub fn amount(limit: usize, cost: Cost) -> Self {
        Self {
            limit,
            cost,
            choice: Choice::Amount,
        }
    }
    pub fn confirm(limit: usize, cost: Cost) -> Self {
        Self {
            limit,
            cost,
            choice: Choice::Confirm,
        }
    }
}
