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

    pub fn remaining(self, available: usize) -> Result<u8> {
        let rest = available
            .checked_sub(self.moved)
            .ok_or("Invalid batch count")?;
        rest.try_into().map_err(|_| "Too many cards")
    }

    pub fn count(self) -> Result<u8> {
        self.moved.try_into().map_err(|_| "Too many cards")
    }
}

/// Runner callbacks can return a single instruction. Corp selections can
/// produce ordered sequences, including later decisions. Only the resulting
/// typed effects and their arguments cross a suspension or save boundary.
pub type Steps = smallvec::SmallVec<[Effect; 2]>;
pub type Continue = fn(Outcome<'_>, usize) -> Result<Steps>;

pub type FollowUp = fn(Outcome<'_>) -> Result<Option<Effect>>;

/// Printed terms for a Corp batch. The effect identifies the mutation and
/// its committed limit. No static function pointers are written to saves.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub prompt: Option<Text>,
    pub hint: Option<Text>,
    pub focus: bool,
    pub gain: Option<fn(PrintId) -> i16>,
    pub verb: Option<&'static str>,
    pub purpose: Option<crate::selection::PickPurpose>,
    /// A reveal can pay credits before the selected copies move. Reactions
    /// wait for the simultaneous reveal and movement to finish.
    pub reveal_credits: Option<fn(Outcome<'_>) -> Result<i16>>,
    pub ice_subtype: Option<&'static str>,
    /// The second argument is the number of copies available before
    /// choosing, capped by the instruction's limit (e.g. a short R&D).
    pub after: Continue,
}

impl Plan {
    pub const DEFAULT: Self = Self {
        prompt: None,
        hint: None,
        focus: true,
        gain: None,
        verb: None,
        purpose: None,
        reveal_credits: None,
        ice_subtype: None,
        after: |_, _| Ok(Steps::new()),
    };
}

/// Resolve the instruction defaults and printed overrides together. The
/// same purpose identifies a pick in a puzzle, bot input and player menu.
#[derive(Clone, Copy, Debug)]
pub struct Terms {
    pub verb: &'static str,
    pub purpose: Option<crate::selection::PickPurpose>,
    pub prompt: Option<Text>,
    pub hint: Option<Text>,
    pub focus: bool,
    gain: Option<fn(PrintId) -> i16>,
    per: Option<i16>,
}

impl Terms {
    pub fn gain_for(&self, target: PrintId) -> Option<i16> {
        self.gain.map(|price| price(target)).or(self.per)
    }
}

impl Batch {
    pub fn terms(self, source: Option<PrintId>) -> Terms {
        let plan = source
            .and_then(crate::definition)
            .map_or(Plan::DEFAULT, |card| card.batch_plan(self));
        let purpose = plan.purpose.unwrap_or_else(|| self.default_purpose());
        Terms {
            verb: plan.verb.unwrap_or_else(|| self.default_verb()),
            purpose: purpose.named(),
            prompt: plan.prompt,
            hint: plan.hint,
            focus: plan.focus && !matches!(self, Self::Advance { focus: false, .. }),
            gain: plan.gain,
            per: match self {
                Self::RunnerTrashKind { per, .. } => Some(per),
                _ => None,
            },
        }
    }
}

impl crate::Definition {
    pub fn batch_plan(&self, batch: Batch) -> Plan {
        self.batch.map_or(Plan::DEFAULT, |plan| plan(batch))
    }
}
