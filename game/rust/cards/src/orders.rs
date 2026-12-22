//! Printed terms for shared Corp selections. Checkpoints store the source
//! and selected copies. The definitions own the text and follow-up rules.
use crate::{CorpEffect, Effect, ability::Text};
use serde::{Deserialize, Serialize};
use trace7_catalog::Kind;

#[derive(Debug)]
pub enum Rule {
    AdvanceLocal {
        cost: i16,
        counters: fn(bool) -> i16,
        prompt: &'static str,
    },
    Swap(crate::selection::Swap),
    ReplaceIce {
        archives: bool,
        prompt: &'static str,
        hint: &'static str,
        verb: &'static str,
        decline: &'static str,
    },
    Install {
        prompt: &'static str,
        free: bool,
        after: Option<fn(Installed) -> Option<Benefit>>,
    },
    Reorder(fn(Reordered) -> Option<Orders>),
    Prediction {
        kinds: &'static [Kind],
        prompt: &'static str,
    },
    Distribution {
        total: u8,
        prompt: &'static str,
        hint: &'static str,
    },
}

pub struct Installed {
    pub tags: u8,
}

pub enum Benefit {
    PreventScore,
    Advance(i16),
}

pub struct Reordered {
    pub looked: bool,
    pub protected: bool,
}

/// Public facts available when quoting a Corp amount. The menu and the
/// payment use the same quote, rebuilt when a choice is committed.
#[derive(Clone, Copy)]
pub struct Budget {
    pub credits: i16,
    pub tags: i16,
    pub runner_credits: i16,
}

pub struct Scored {
    pub printed: i16,
    pub value: i16,
}

#[derive(Debug)]
pub struct Amount {
    /// Variable costs are chosen before the operation leaves HQ. Other
    /// amounts are instructions on an already resolving card.
    pub play_cost: bool,
    pub prompt: &'static str,
    pub purpose: &'static str,
    pub limit: fn(Budget) -> i16,
    pub preferred: fn(Budget, &mut dyn Iterator<Item = Scored>) -> i16,
    pub quote: fn(Budget, i16) -> Quote,
}

impl crate::Definition {
    pub fn variable_play_cost(&self) -> bool {
        self.amount.is_some_and(|a| a.play_cost)
    }
}

pub struct Quote {
    /// Unlabelled quantities appear as plain decimal numbers.
    pub label: Option<Text>,
    pub pay: Option<i16>,
    pub remove_tags: u8,
    pub then: smallvec::SmallVec<[Effect; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orders {
    DerezWithSource,
    Place(u8),
    Distribute(u8),
    Recover(i16),
    InstallFrom(Origin),
    ReturnResource,
    Move,
    AdvanceLocal,
    Predict(i16),
    Reveal(i16),
    Look(u8),
    Arrange(u8),
    DrawIfBare(bool),
    /// Keep the selected copy as the focus while retaining the ability
    /// that quoted its installation costs.
    DestinationFor {
        source: u32,
    },
    AfterInstall {
        target: u32,
    },
    ChooseAmount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Hand,
    Top(u8),
    HandOrArchives,
    Score,
}

pub(crate) const fn order(effect: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(effect))
}
