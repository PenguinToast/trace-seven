//! Printed interrupts. Re-evaluate against current resources after each
//! response, including when a game resumes in the middle of a damage batch.
use crate::{Effect, behavior::Damage};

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

/// The printed order within one trash payment also determines heap order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrashPart {
    Source,
    Grip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cost {
    Free,
    Trash,
    Credits(i16),
    TrashAndCredits(i16),
    /// Prevention is mandatory. Pay a flat fee to retain the source.
    PayToKeep(i16),
    Power,
    TrashAndMill,
    TrashBatch(&'static [TrashPart]),
    TrashInstalled,
    TrashProgram,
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
    /// Printed consequences resolve after the payment and its reactions.
    pub effects: &'static [Effect],
    pub detail: Option<&'static str>,
}
impl Offer {
    pub fn new(limit: usize, cost: Cost, choice: Choice) -> Self {
        Self {
            limit,
            cost,
            choice,
            effects: &[],
            detail: None,
        }
    }
    pub fn automatic(limit: usize) -> Self {
        Self::new(limit, Cost::Free, Choice::Automatic)
    }
    pub fn amount(limit: usize, cost: Cost) -> Self {
        Self::new(limit, cost, Choice::Amount)
    }
    pub fn confirm(limit: usize, cost: Cost) -> Self {
        Self::new(limit, cost, Choice::Confirm)
    }
    pub fn then(self, detail: &'static str, effects: &'static [Effect]) -> Self {
        Self {
            detail: Some(detail),
            effects,
            ..self
        }
    }
}
