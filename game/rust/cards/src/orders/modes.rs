//! Printed choices. The continuation stores only taken slots,
//! never a callback or a localized label.
use super::Install;
use serde::{Deserialize, Serialize};

#[derive(Debug)]
pub struct Menu {
    /// A public activation is still identifiable after a benefit removes
    /// its source from play. The hidden card's new handle remains private.
    pub public_trigger: Option<crate::Event>,
    pub count: Count,
    pub rows: &'static [(&'static str, Benefit)],
    pub install: Option<Install>,
}

#[derive(Debug, Clone, Copy)]
pub enum Count {
    /// A single untitled card choice, with or without terms on each offer.
    One,
    TwoDifferent,
    /// One mandatory choice with another rezzed asset, several optional
    /// choices otherwise. Fix the limit before resolving the first benefit.
    MoreIfOnlyAsset {
        maximum: u8,
        one: &'static str,
        many: &'static str,
    },
    RepeatPerDefendedRemote(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub enum Benefit {
    /// Labeled choices omit the richer payment and benefit ribbons.
    Labeled(crate::ability::Text, &'static [crate::Effect]),
    Credits(i16),
    Draw(u8),
    Clicks(u8),
    Install {
        label: &'static str,
        empty: &'static str,
    },
    Advance(&'static str),
    AdvanceIce(&'static str),
    ReturnSource,
    DrawThenShuffle(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    First,
    AfterFirst(u8),
    Different {
        taken: u8,
        total: u8,
    },
    /// The two repeatable effects can be chosen in any combination.
    Repeating {
        taken: [u16; 2],
        total: u16,
    },
}

impl Progress {
    pub fn taken(self, i: usize) -> u16 {
        match self {
            Self::First => 0,
            Self::AfterFirst(slot) => u16::from(usize::from(slot) == i),
            Self::Different { taken, .. } => u16::from(taken & (1 << i) != 0),
            Self::Repeating { taken, .. } => taken[i],
        }
    }
    pub fn step(self) -> usize {
        match self {
            Self::First => 1,
            Self::AfterFirst(_) => 2,
            Self::Different { taken, .. } => taken.count_ones() as usize + 1,
            Self::Repeating { taken: [a, b], .. } => usize::from(a) + usize::from(b) + 1,
        }
    }
    pub fn available(self, i: usize) -> bool {
        matches!(self, Self::Repeating { .. }) || self.taken(i) == 0
    }
}
