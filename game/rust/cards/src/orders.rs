//! Printed terms for shared Corp selections. Checkpoints store the source
//! and selected copies. The definitions own the text and follow-up rules.
use crate::{CorpEffect, Effect, ability::Text};
use serde::{Deserialize, Serialize};
use trace7_catalog::Kind;

/// Which installed cards can receive a printed advancement effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    Installed,
    Advanceable,
    PreviouslyInstalled,
    AdvanceableIce,
}

#[derive(Debug)]
pub enum Rule {
    AdvanceLocal {
        cost: i16,
        counters: fn(bool) -> i16,
        prompt: &'static str,
    },
    Swap(crate::selection::Swap),
    Target(crate::selection::Target),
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
    pub bad_pub: i16,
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
    pub confirm_zero: bool,
    /// Expose an explicit numeric value for amount pickers.
    pub numeric: bool,
    pub prompt: fn(Budget) -> Option<Text>,
    pub purpose: &'static str,
    pub limit: fn(Budget) -> i16,
    pub preferred: fn(Budget, &mut dyn Iterator<Item = Scored>) -> i16,
    pub quote: fn(Budget, i16) -> Quote,
}

impl Amount {
    pub(crate) const fn confirm_zero(mut self) -> Self {
        self.confirm_zero = true;
        self
    }

    pub(crate) const fn remove_publicity<const N: i16>(prompt: fn(Budget) -> Option<Text>) -> Self {
        Self {
            play_cost: false,
            confirm_zero: false,
            numeric: true,
            prompt,
            purpose: "",
            limit: |b| b.bad_pub.min(N),
            preferred: |b, _| b.bad_pub.min(N),
            quote: |_, n| Quote {
                label: None,
                pay: None,
                remove_tags: 0,
                then: smallvec::smallvec![Effect::RemoveBadPublicity(n as u8)],
            },
        }
    }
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
    PlaceOn {
        count: u8,
        target: Placement,
    },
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

/// Searches have different disclosure and failure rules even when they
/// choose from the same pile. Every R&D search finishes with a shuffle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Search {
    Archives,
    Recover,
    OptionalArchives,
    Deck,
    Agenda,
    Reveal,
    Any,
    Unrestricted,
    Many {
        count: u8,
        optional: bool,
        reveal: bool,
    },
}

impl Search {
    pub fn from_archives(self) -> bool {
        matches!(
            self,
            Self::Archives | Self::OptionalArchives | Self::Recover
        )
    }

    pub fn optional(self, pool_version: u8) -> bool {
        matches!(
            self,
            Self::Agenda | Self::OptionalArchives | Self::Many { optional: true, .. }
        ) || (self == Self::Any && pool_version < 5)
    }
}

pub(crate) const fn order(effect: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(effect))
}
