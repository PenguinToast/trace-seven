//! Printed terms for shared Corp selections. Checkpoints store the source
//! and selected copies. The definitions own the text and follow-up rules.
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};
use trace7_catalog::Kind;

#[derive(Debug)]
pub enum Rule {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orders {
    Place(u8),
    Distribute(u8),
    RevealAndAdvance(i16),
    ThreatTag(u8),
    ChooseTagOrTake(i16),
    RemoveTags(i16),
    PayForRecovery,
    Recover(i16),
    AfterRecovery,
    InstallFrom(Origin),
    Destination(Origin),
    PairDerez,
    ReturnResource,
    Move,
    AdvanceLocal {
        base: u8,
        bonus: u8,
    },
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
