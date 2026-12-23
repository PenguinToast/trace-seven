//! Selections with physical targets and their captured locations.
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// A grip install offered by an event. Other discounts use their own
/// continuation and keep the default equipment selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GripInstall {
    Resources,
    Equipment,
    Any,
    ProgramsDuringRun,
}

impl GripInstall {
    pub fn optional(self, pool_version: u8) -> bool {
        self == Self::Equipment && pool_version < 6
    }
}

/// Resolve one access outside a run, followed by an optional second
/// access. Follow-up instructions are saved alongside ordinary effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aside {
    FromTop(u8),
    Pick,
    Access,
    Grip,
    Resume,
    Finish,
}

/// Preserve the printed order and disclosure rules for a Runner pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunnerPile {
    /// Optionally put one of the top N cards on the bottom.
    Look(u8),
    RecoverOne,
    BottomProgram,
    RecycleDifferent(u8),
}

/// Distinct zones imply distinct visibility, ordering and shuffle rules.
/// The optional heap pair is committed together after the second answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToGrip {
    Heap { first_virus: Option<u32> },
    Top { count: u8, max: u8 },
    Breaker,
    Installed { max: u8, optional: bool },
}

impl ToGrip {
    pub fn group(self) -> Option<(usize, &'static str)> {
        match self {
            Self::Top { max, .. } if max > 1 => Some((max.into(), "Select")),
            Self::Installed { max, .. } if max > 1 => Some((max.into(), "Return")),
            _ => None,
        }
    }

    pub fn optional(self) -> bool {
        matches!(
            self,
            Self::Heap { .. } | Self::Breaker | Self::Installed { optional: true, .. }
        )
    }
}

/// A printed predicate receives only the card being evaluated and the
/// public terms of the choice. The winning margin is captured in the task.
pub struct Candidate<'a> {
    pub card: &'a trace7_catalog::Card,
    pub rezzed: bool,
    pub attacked: bool,
    pub source: bool,
    pub same_print: bool,
    pub advanceable: bool,
    pub can_score: bool,
    pub power: i16,
    pub faceup: bool,
    pub runner_faction: &'a str,
    pub margin: i32,
    pub tags: u8,
}

#[derive(Debug, Clone, Copy)]
pub enum Destination {
    Trash,
    TrashFor(i16),
    TrashForCost,
    /// Trash a card, then constrain the second selection by its printed cost.
    MatchTrashCost,
    Score,
    GrantSubroutine,
    /// Amount derived from the source's advancement at resolution.
    Advance(fn(i16) -> u8),
    PayToAdvance(u8),
    TrashForStrength(i16),
    OfferCounters(crate::orders::Counter, u8),
    AdvancementCredits {
        per: i16,
        trash: bool,
    },
    TrashUnlessTag,
    Grip,
    Stack,
    Removed,
}

#[derive(Debug)]
pub struct Target {
    pub prompt: &'static str,
    /// Optional second localized phrase joined to the target prompt.
    pub detail: Option<&'static str>,
    pub purpose: &'static str,
    pub focus: bool,
    pub owner: Option<trace7_catalog::Side>,
    pub optional: bool,
    pub remote_root: bool,
    pub eligible: fn(Candidate<'_>) -> bool,
    pub destination: Destination,
}

impl Target {
    pub const RETURN_TO_GRIP: Self = Self {
        prompt: "Return an installed card to the grip",
        purpose: "",
        destination: Destination::Grip,
        ..Self::trash(|_| true)
    };

    pub const fn trash(eligible: fn(Candidate<'_>) -> bool) -> Self {
        Self {
            prompt: "Trash",
            detail: None,
            purpose: "trash",
            focus: true,
            owner: Some(trace7_catalog::Side::Runner),
            optional: false,
            remote_root: false,
            eligible,
            destination: Destination::Trash,
        }
    }
}

#[derive(Debug)]
pub struct Swap {
    pub outgoing: &'static str,
    pub outgoing_hint: &'static str,
    pub incoming: &'static str,
    pub incoming_hint: &'static str,
    pub after: Option<FollowUp>,
}

impl crate::Definition {
    pub fn target(&self) -> Option<&Target> {
        match self.order_rule {
            Some(
                crate::orders::Rule::Target(rule)
                | crate::orders::Rule::TargetThenInstall { target: rule, .. },
            ) => Some(rule),
            _ => None,
        }
    }

    pub fn swap(&self) -> Option<&Swap> {
        match self.order_rule {
            Some(crate::orders::Rule::Swap(rule)) => Some(rule),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct FollowUp {
    pub prompt: &'static str,
    pub effect: fn(Slot) -> Effect,
}

/// A placement can open other decisions before its originating ability
/// resumes. Bind the location once, before either card leaves its zone.
pub struct Slot {
    pub site: Site,
    pub ice: bool,
    pub position: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Site {
    Hq,
    Rd,
    Archives,
    Remote(u16),
}

impl Site {
    pub fn id(self) -> Cow<'static, str> {
        match self {
            Self::Hq => "hq".into(),
            Self::Rd => "rd".into(),
            Self::Archives => "archives".into(),
            Self::Remote(n) => format!("remote{n}").into(),
        }
    }
}

impl FollowUp {
    pub fn bind(&self, server: &str, ice: bool, position: usize) -> Result<Effect, &'static str> {
        let site = match server {
            "hq" => Site::Hq,
            "rd" => Site::Rd,
            "archives" => Site::Archives,
            id => id
                .strip_prefix("remote")
                .and_then(|s| s.parse().ok())
                .map(Site::Remote)
                .ok_or("Unknown swap server")?,
        };
        Ok((self.effect)(Slot {
            site,
            ice,
            position,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    /// Each chosen copy moves immediately. Shuffle only after all picks.
    RecycleAgendas {
        limit: u8,
        moved: u8,
    },
    SearchSubtype(u8),
    PayTrash,
    OfferFaceup,
    FilterRd(u8),
    InstallInOtherRemote(u32),
    Swap,
    SwapIn(u32),
    SwapApproached,
    JackOut {
        ice: bool,
        position: usize,
        site: Site,
    },
    TrashFromHq,
    TrashOrReveal,
    TrashRunnerUpTo(i16),
    /// Commit both targets together, including when the first type is absent.
    TrashKinds {
        kind: trace7_catalog::Kind,
        next: Option<trace7_catalog::Kind>,
    },
    AdvanceRoot,
    AdvanceProtectingIce,
    OfferFirstAdvancement,
    TopOfDeck,
    ReturnTop,
    Installed {
        margin: i32,
    },
    TagToPreventTrash,
}

pub(crate) const fn selection(effect: Selection) -> Effect {
    Effect::Corp(CorpEffect::SelectCards(effect))
}
