//! Run targets, rewards, approach payments and access counts.
use crate::{Definition, Event};
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub target: Target,
    pub rez_tax: i16,
    pub credits: i16,
    pub draw_on_success: u8,
    #[serde(default)]
    pub gain_after_success: i16,
    #[serde(default)]
    pub gain_after: u8,
    #[serde(default)]
    pub gain_after_per_passed: u8,
    pub take_on_success: i16,
    pub extra_access: Access,
}

impl Run {
    pub const ANY: Self = Self {
        target: Target::Any,
        rez_tax: 0,
        credits: 0,
        draw_on_success: 0,
        gain_after_success: 0,
        gain_after: 0,
        gain_after_per_passed: 0,
        take_on_success: 0,
        extra_access: Access::None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Archives,
    Any,
    HqOrRd,
    Protected,
    Hq,
    UnrunCentral,
    Rd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Access {
    None,
    Extra(u8),
    Virus,
}

/// One question at the attacked server. The Runner may always choose
/// to end the run. The Corp can only opt in when both costs can be paid.
/// This is a projection of the printed instruction, never checkpoint data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApproachOffer {
    Runner { credits: i16, clicks: u8 },
    Corp { credits: i16, cards: u8 },
}

impl ApproachOffer {
    pub fn payer(self) -> Side {
        match self {
            Self::Runner { .. } => Side::Runner,
            Self::Corp { .. } => Side::Corp,
        }
    }

    pub fn hq_cost(self) -> usize {
        match self {
            Self::Runner { .. } => 0,
            Self::Corp { cards, .. } => usize::from(cards),
        }
    }

    pub fn available(self, corp_credits: i16, hq: usize) -> bool {
        match self {
            Self::Runner { .. } => true,
            Self::Corp { credits, .. } => corp_credits >= credits && hq >= self.hq_cost(),
        }
    }
}

impl Definition {
    /// Registration checks that each source has at most one approach offer.
    pub fn approach_offer(&self) -> Option<ApproachOffer> {
        self.triggers
            .iter()
            .find(|trigger| trigger.on == Event::ApproachServer)?
            .effect()
            .approach_offer()
    }
}
