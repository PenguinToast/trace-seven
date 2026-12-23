//! Facts supplied to a card once one multi-card instruction commits.
//! Card text can price the outcome or schedule another effect without
//! receiving a mutable game, the menu, or any projected card handles.
use crate::{Effect, ability::Text, behavior::Result, orders::Batch};
use serde::{Deserialize, Serialize};
use trace7_catalog::PrintId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub uid: u32,
    pub id: PrintId,
    pub faceup: bool,
    /// A different copy of this print was installed when the batch began.
    pub installed_copy: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome<'a> {
    pub selected: usize,
    /// Direct results only. Collateral host losses do not count.
    pub moved: usize,
    /// Successfully affected cards in chosen order, with their pre-move facts.
    pub targets: &'a [Target],
}

impl Outcome<'_> {
    pub fn credits_per_card(self, rate: i16) -> Result<i16> {
        let count = i16::try_from(self.moved).map_err(|_| "Too many cards")?;
        count.checked_mul(rate).ok_or("Batch credit overflow")
    }

    pub fn count(self) -> Result<u8> {
        self.moved.try_into().map_err(|_| "Too many cards")
    }
}

pub type FollowUp = fn(Outcome<'_>) -> Result<Option<Effect>>;

/// Printed terms for a Corp batch. The effect identifies the mutation and
/// its committed limit. No static function pointers are written to saves.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub prompt: Option<Text>,
    pub hint: Option<Text>,
    pub focus: bool,
    pub gain: Option<i16>,
    pub ice_subtype: Option<&'static str>,
    pub after: Option<FollowUp>,
}

impl Plan {
    pub const DEFAULT: Self = Self {
        prompt: None,
        hint: None,
        focus: true,
        gain: None,
        ice_subtype: None,
        after: None,
    };
}

impl crate::Definition {
    pub fn batch_plan(&self, batch: Batch) -> Plan {
        self.batch.map_or(Plan::DEFAULT, |plan| plan(batch))
    }
}
