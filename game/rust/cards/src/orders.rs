//! Printed terms for shared Corp selections. Checkpoints store the source
//! and selected copies. The definitions own the text and follow-up rules.
pub mod modes;
use crate::{CorpEffect, Effect, ability::Text};
use serde::{Deserialize, Serialize};
use trace7_catalog::Kind;

/// A second play from Archives refunds the click after resolving the
/// printed gain. The resolving copy leaves the game only after reactions.
#[derive(Clone, Copy, Debug)]
pub struct ArchivePlay {
    pub gain: i16,
    pub refund: u8,
}

/// Which installed cards can receive a printed advancement effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    Installed,
    Advanceable,
    PreviouslyInstalled,
    AdvanceableIce,
}

#[derive(Debug)]
pub enum LocalCards {
    IceAndRoot,
    OtherRoot,
    AdvanceableRoot,
}

#[derive(Debug)]
pub enum Rule {
    SecretCentral {
        prompt: &'static str,
        hint: &'static str,
    },
    SearchSubtypes(&'static [&'static str]),
    TrashFromGrip,
    CardType {
        effect: &'static str,
    },
    Modes(modes::Menu),
    BreakRestriction(&'static [crate::Class]),
    TrashOrReveal {
        trash: &'static [Effect],
        reveal: &'static [Effect],
        trash_hint: &'static str,
        reveal_hint: &'static str,
    },
    TrashFromHq {
        optional: bool,
        prompt: &'static str,
        effects: &'static [Effect],
    },
    AdvanceLocal {
        targets: LocalCards,
        trash: bool,
        cost: i16,
        counters: fn(bool) -> i16,
        prompt: &'static str,
    },
    Swap(crate::selection::Swap),
    Target(crate::selection::Target),
    TargetThenInstall {
        target: crate::selection::Target,
        hint: &'static str,
        install: Install,
    },
    ReplaceIce {
        archives: bool,
        prompt: &'static str,
        hint: &'static str,
        verb: &'static str,
        decline: &'static str,
    },
    Install(Install),
    InstallOrExpend {
        install: Install,
        expend: Install,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallPrice {
    Standard,
    Free,
    /// Pay any additional costs and wait for the site before quoting ice.
    WaiveCredits,
    /// The effect asks for a normal site choice, then waives the price.
    FreeAfterSelection,
    /// Divide the allowance between installation and rez.
    Split(i16),
}

impl InstallPrice {
    pub fn fee(self, full: i16) -> i16 {
        match self {
            Self::Standard => full,
            Self::Split(n) => (full - n).max(0),
            _ => 0,
        }
    }

    pub fn quote(self, full: i16) -> i16 {
        if self == Self::FreeAfterSelection {
            full
        } else {
            self.fee(full)
        }
    }
}

/// Printed Corp installation terms. The staged choice carries only the
/// source and zone, so saved decisions never store card closures.
#[derive(Debug, Clone, Copy)]
pub struct Install {
    pub prompt: &'static str,
    pub destination: Option<&'static str>,
    pub reveal: bool,
    pub filter: Filter,
    pub remote: bool,
    pub except_attacked: bool,
    pub price: InstallPrice,
    pub optional: bool,
    pub focus: bool,
    pub purpose: bool,
    pub quote: bool,
    pub decline: Option<&'static str>,
    pub empty_hint: Option<&'static str>,
    pub hint: Option<fn(Installed) -> Option<&'static str>>,
    pub after: Option<fn(Installed) -> Option<Benefit>>,
    pub after_rez: Option<fn(trace7_catalog::PrintId) -> &'static [Effect]>,
}

impl Install {
    pub const DEFAULT: Self = Self {
        prompt: "Choose a card to install",
        filter: Filter::Any,
        destination: None,
        reveal: false,
        remote: false,
        except_attacked: false,
        price: InstallPrice::Standard,
        optional: true,
        focus: true,
        purpose: true,
        quote: false,
        decline: None,
        hint: None,
        empty_hint: None,
        after: None,
        after_rez: None,
    };
}

impl crate::Definition {
    pub fn install_order(&self, expended: bool) -> Option<&'static Install> {
        match self.order_rule? {
            Rule::Install(install) | Rule::TargetThenInstall { install, .. } => Some(install),
            Rule::Modes(menu) => menu.install.as_ref(),
            Rule::InstallOrExpend { install, expend } => {
                Some(if expended { expend } else { install })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Any,
    NonAgenda,
    AssetOrUpgrade,
    Facedown,
    Barrier,
    Ice,
    Root,
}

pub struct Installed {
    pub tags: u8,
}

pub enum Benefit {
    RezFree,
    WaiveRezCredits,
    OfferTagForAdvancement,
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
    pub power: i16,
    /// The currently attacked location can have several contributing fees.
    pub run_fee: i16,
    pub run_fee_per_power: i16,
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
    Modes(modes::Progress),
    ShuffleOneFromHq,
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
    Move {
        optional: bool,
    },
    ChooseUpgrade,
    MoveUpgrade,
    ChooseCentral,
    BlockBreaks,
    RevealAgenda(Origin),
    PlaceRevealed,
    AdvanceLocal,
    Predict(i16),
    SecretCentral,
    RevealCentral,
    TrashTopToRecover,
    ChooseCardType,
    TrashRevealedType,
    DistinctReward {
        actions: u8,
        credits: i16,
    },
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
    PlaceCounters(Counter, u8),
    AddAgenda(AgendaSource),
    InstallSeveral {
        origin: Origin,
        left: u8,
    },
    KeepHidden,
    AdvanceForTag {
        target: u32,
    },
    OfferRez,
    DivideDiscount {
        total: i16,
        full: i16,
    },
    DiscountedRez(i16),
    ConfirmAdditionalRez(i16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgendaSource {
    Hand { max_points: i16 },
    FacedownArchives { unchanged: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Counter {
    Advancement,
    Power,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Hand,
    Top(u8),
    HandOrArchives,
    Score,
    Archives,
    /// A mandatory search, including the selected copy in the shuffle.
    Deck,
    /// A voluntary search sets the copy aside before shuffling.
    Search,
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
    /// Move up to this many unrevealed copies to HQ before shuffling R&D.
    UpTo(u8),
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
            Self::Agenda
                | Self::OptionalArchives
                | Self::UpTo(_)
                | Self::Many { optional: true, .. }
        ) || (self == Self::Any && pool_version < 5)
    }
}

pub(crate) const fn order(effect: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(effect))
}
