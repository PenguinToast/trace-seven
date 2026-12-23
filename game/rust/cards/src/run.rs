//! Run targets, rewards, approach payments and access counts.
use crate::{Definition, Event};
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;

/// A numbered, localized access menu. The first entry spends no counters.
#[derive(Clone, Copy, Debug)]
pub struct AccessAmounts {
    pub prompt: &'static str,
    pub amounts: &'static [&'static str],
}

/// Interface restrictions inspect the encountered ice. They gate breaks
/// and planned boosts, never the standalone strength ability.
pub trait BreakTarget {
    fn central(&self) -> bool;
    fn outermost(&self) -> bool;
    fn innermost(&self) -> bool;
    fn marked(&self) -> bool;
    fn protects_host_server(&self) -> bool;
    fn on_host(&self) -> bool;
    fn hosts(&self, subtype: &str) -> bool;
    fn printed_cost(&self) -> i16;
    fn virus_counters(&self) -> i16;
    fn subroutine_count(&self) -> usize;
    fn subtype_count(&self) -> usize;
    fn broke_other_ice(&self) -> bool;
}

pub type Restriction = fn(&dyn BreakTarget) -> Option<&'static str>;

/// Presentation and play timing belong to the source, independently of
/// the run's targets, credits and other instructions saved in checkpoints.
#[derive(Clone, Copy, Debug)]
pub struct BypassLimit {
    pub label: &'static str,
    pub threat: i16,
    /// Without a price the bypass is automatic.
    pub click_prompt: Option<(u8, &'static str)>,
}

#[derive(Clone, Copy, Debug)]
pub struct RunNotes {
    pub automatic: Option<BypassAt>,
    pub first_approach: Option<&'static str>,
    /// To end this run for the first time, the Corp must reveal and
    /// trash one random HQ card per card in the attacked root.
    pub first_stop_price: Option<&'static str>,
    pub first_matching_break: Option<crate::Class>,
    pub first_encounter: Option<&'static str>,
    pub bypasses: &'static [BypassLimit],
    pub server_prompt: &'static str,
    /// Choose on resolution, without an immediate run shortcut.
    pub server_menu: bool,
    pub install_before_run: Option<(&'static str, &'static str)>,
    /// A preceding effect reveals information before a server can be chosen.
    pub deferred_target: bool,
    /// Warn before committing this nonrefundable cost when no server is
    /// affordable. Never shortcut the intervening payment or effect.
    pub commitment: Option<crate::ability::Text>,
    pub instead: Option<crate::selection::Instead>,
    /// A run can remember an installed source even if it is trashed along the way.
    pub retain_source: bool,
    pub redirect: Option<&'static Redirect>,
}

#[derive(Clone, Copy, Debug)]
pub enum BypassAt {
    First(u16),
    Innermost,
}

impl RunNotes {
    pub const STANDARD: Self = Self {
        automatic: None,
        first_approach: None,
        first_stop_price: None,
        first_matching_break: None,
        deferred_target: false,
        commitment: None,
        instead: None,
        retain_source: false,
        first_encounter: None,
        bypasses: &[],
        server_prompt: "Choose a server to run",
        server_menu: false,
        install_before_run: None,
        redirect: None,
    };
    pub const CHOOSE: Self = Self {
        server_prompt: "Choose a server",
        ..Self::STANDARD
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub target: Target,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_jack_out: bool,
    /// Once this server is reached, redirect the success and breach together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success_server: Option<Central>,
    /// Cards currently installed in the attacked root have no abilities.
    #[serde(default)]
    pub suppress_root: bool,
    pub rez_tax: i16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub add_printed_rez: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ice_rez_limit: Option<u8>,
    pub credits: i16,
    pub draw_on_success: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up: Option<FollowUp>,
    #[serde(default)]
    pub store_on_success: i16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub power_on_fire: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_first_subroutine: bool,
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
        no_jack_out: false,
        success_server: None,
        suppress_root: false,
        rez_tax: 0,
        add_printed_rez: false,
        ice_rez_limit: None,
        credits: 0,
        draw_on_success: 0,
        store_on_success: 0,
        follow_up: None,
        power_on_fire: false,
        stop_first_subroutine: false,
        gain_after_success: 0,
        gain_after: 0,
        gain_after_per_passed: 0,
        take_on_success: 0,
        extra_access: Access::None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FollowUp {
    RetryWithBypass,
    SuccessfulRemote,
    Remote,
    RepeatRd { gain: i16 },
}

impl FollowUp {
    pub fn target(self) -> Target {
        match self {
            Self::RetryWithBypass => Target::Any,
            Self::SuccessfulRemote | Self::Remote => Target::Remote,
            Self::RepeatRd { .. } => Target::Rd,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Archives,
    Any,
    HqOrRd,
    Central,
    WithUnrezzedIce,
    Protected,
    Hq,
    UnrunCentral,
    Remote,
    Rd,
}

/// A redirect must identify one server. Saved answers retain the existing
/// Target representation even though targeting filters cannot be destinations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Central {
    Archives,
    Hq,
    Rd,
}

/// Breaches replaced by a source other than the initiating run card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlternativeBreach {
    Install(Central),
    Payout,
    Position(u8),
    OrderTop { power: u8, count: u8 },
    ReturnArchive,
    GainFirstChosen(i16),
    DrawFirstChosen(u8),
}

impl Central {
    pub fn id(self) -> &'static str {
        match self {
            Self::Archives => "archives",
            Self::Hq => "hq",
            Self::Rd => "rd",
        }
    }

    pub fn target(self) -> Target {
        match self {
            Self::Archives => Target::Archives,
            Self::Hq => Target::Hq,
            Self::Rd => Target::Rd,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RedirectOption {
    pub destination: Central,
    pub label: &'static str,
    pub mode: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum Redirect {
    Forced {
        from: Central,
        to: Central,
    },
    Optional {
        from: Central,
        only_on_success: bool,
        stealth: i16,
        prompt: &'static str,
        choices: &'static [RedirectOption],
    },
}

impl Redirect {
    pub fn origin(self) -> Central {
        match self {
            Self::Forced { from, .. } | Self::Optional { from, .. } => from,
        }
    }

    pub fn choice(self, target: Target) -> Option<&'static RedirectOption> {
        let Self::Optional { choices, .. } = self else {
            return None;
        };
        choices.iter().find(|c| c.destination.target() == target)
    }

    pub fn stealth(self) -> i16 {
        match self {
            Self::Forced { .. } => 0,
            Self::Optional { stealth, .. } => stealth,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Access {
    None,
    Bottom,
    UnusedMemory(u8),
    Extra(u8),
    Virus,
}

/// One question at the attacked server. The Runner may always choose
/// to end the run. The Corp can only opt in when both costs can be paid.
/// This is a projection of the printed instruction, never checkpoint data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApproachOffer {
    AdvancedIce(i16),
    Runner { credits: i16, clicks: u8 },
    Corp { credits: i16, cards: u8 },
}

impl ApproachOffer {
    pub fn payer(self) -> Side {
        match self {
            Self::Runner { .. } | Self::AdvancedIce(_) => Side::Runner,
            Self::Corp { .. } => Side::Corp,
        }
    }

    pub fn hq_cost(self) -> usize {
        match self {
            Self::Runner { .. } | Self::AdvancedIce(_) => 0,
            Self::Corp { cards, .. } => usize::from(cards),
        }
    }

    pub fn available(self, corp_credits: i16, hq: usize) -> bool {
        match self {
            Self::Runner { .. } | Self::AdvancedIce(_) => true,
            Self::Corp { credits, .. } => corp_credits >= credits && hq >= self.hq_cost(),
        }
    }
}

impl Definition {
    /// Only local access modifiers and explicitly retained reactions keep
    /// their source when a rezzed upgrade is trashed during access. Other
    /// text on the same card stops applying when it leaves play.
    pub fn persists_after_access_trash(&self) -> bool {
        use crate::Modifier::*;
        !self.persistent_events.is_empty()
            || self.modifiers.iter().any(|modifier| {
                matches!(
                    modifier,
                    StealClicksHere(_)
                        | AssetTrashCostHere(_)
                        | StealCreditsHere(_)
                        | StealNetHere(_)
                        | StealGripHere(_)
                        | StealRequiresCopy
                        | LimitOtherAccess
                )
            })
    }

    /// Registration checks that each source has at most one approach offer.
    pub fn approach_offer(&self) -> Option<ApproachOffer> {
        self.triggers
            .iter()
            .find(|trigger| trigger.on == Event::ApproachServer)?
            .effect(None)?
            .approach_offer()
    }
}
