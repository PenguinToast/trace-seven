//! Card-owned stakes. Save only the source row and committed bids, never
//! labels, executable handlers, or derived link and payment balances.
use crate::{Effect, ability::Text};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub enum Consequence {
    TagPerPoint,
    LoseClicksOrEnd(u8),
    ByMargin(fn(i32) -> Result<Effect, &'static str>),
}

impl Consequence {
    pub fn effect(self, margin: i32) -> Result<Effect, &'static str> {
        match self {
            Self::TagPerPoint => Ok(Effect::Tag(u16::try_from(margin).map_err(|_| "Tag limit")?)),
            // The existing saved instruction and signed choice call both
            // alternatives Spend. The trace owns the actual consequence.
            Self::LoseClicksOrEnd(clicks) => Ok(Effect::SpendOr {
                clicks,
                penalty: crate::ice::Penalty::EndRun,
            }),
            Self::ByMargin(resolve) => resolve(margin),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Trace {
    pub base: i16,
    /// ICE quotes its current base when the trace starts, before either bid.
    pub ice_base: Option<fn(&dyn crate::ice::Strength) -> i16>,
    /// Some ICE checks the board again only after a successful contest.
    pub ice_success: Option<fn(&dyn crate::ice::Strength) -> Effect>,
    pub consequence: Text,
    pub success: &'static [Effect],
    /// Additional consequence depending on the amount by which the trace won.
    pub on_success: Option<Consequence>,
    /// The margin determines which cards can be trashed.
    pub margin_trash: bool,
    pub failure: &'static [Effect],
    /// At this final trace strength, apply the effect once in addition to
    /// the ordinary success. The extra application also occurs on a tie.
    pub repeat_at: Option<i16>,
}

impl Trace {
    pub fn tags_per_point(&self) -> bool {
        matches!(self.on_success, Some(Consequence::TagPerPoint))
    }

    /// Only a plain, preventable tag has the same stakes as a basic
    /// clear-tag action. Margin, threshold and failure effects add stakes.
    pub fn single_tag(&self) -> bool {
        self.only_stake(Effect::Tag(1))
    }

    pub fn only_stake(&self, effect: Effect) -> bool {
        self.success == [effect]
            && self.ice_success.is_none()
            && self.on_success.is_none()
            && !self.margin_trash
            && self.repeat_at.is_none()
            && self.failure.is_empty()
    }

    pub const fn new(base: i16, consequence: Text, success: &'static [Effect]) -> Self {
        Self {
            base,
            ice_base: None,
            ice_success: None,
            consequence,
            success,
            on_success: None,
            margin_trash: false,
            failure: &[],
            repeat_at: None,
        }
    }
}

impl Trace {
    pub const fn repeated(base: i16, label: &'static Text, effects: &'static [Effect]) -> Self {
        Self {
            repeat_at: Some(5),
            ..Self::new(
                base,
                Text::Join(label, &Text::Key("Extra effect at trace strength 5")),
                effects,
            )
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Bid {
    /// Fixed when the instruction fires, including a donor's granted rows.
    pub row: Option<crate::ice::Template>,
    pub corp: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<i16>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub runner_first: bool,
    pub base: i16,
    pub ignore_link: bool,
}

impl Bid {
    pub const ABILITY: Self = Self {
        row: None,
        base: 0,
        ignore_link: false,
        corp: None,
        runner: None,
        runner_first: false,
    };
}
