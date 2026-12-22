//! Static abilities belong to the printing. An activation resolves either a
//! sequence of ordinary effects or an interaction with the encountered ice.
//! Neither the legality check nor the renderer reconstructs an ability from
//! the number or order of instructions in that sequence.
use crate::{Effect, Target};
use serde::{Deserialize, Serialize};

/// Stable protocol identity for a printed ability with multiple choices.
/// Its display order is independent of trigger resolution and translations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityMode {
    pub id: &'static str,
    pub order: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cost {
    ClickPower(u8),
    ClickCredits(i16),
    Agenda(u8),
    ClickAndTrash(u8),
    Pay(i16),
    Power(u8),
    TakeTags(u8),
    TrashAndPay(i16),
    RemoveTag,
    Click(u8),
    Virus(u8),
    RemoveSelf,
    Expend { clicks: u8, credits: i16 },
}

impl Cost {
    pub fn clicks(self) -> Option<u8> {
        match self {
            Self::Click(n) | Self::ClickAndTrash(n) | Self::Expend { clicks: n, .. } => Some(n),
            Self::ClickPower(_) | Self::ClickCredits(_) => Some(1),
            _ => None,
        }
    }
}

/// Checks happen again when paying. A predicate applies to a mode, even
/// if several modes use the same price or share part of their effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requirement {
    Untagged,
    OtherServer,
    Heap,
    Stack,
    CanCharge,
    CanSwap,
}

#[derive(Clone, Copy, Debug)]
pub enum Encounter {
    Break { count: u8, host_only: bool },
    Weaken(i16),
    TrashIce { maximum: i16 },
}

#[derive(Clone, Copy, Debug)]
enum Activation {
    Resolve(&'static [Effect]),
    Encounter(Encounter),
}

#[derive(Clone, Copy, Debug)]
pub struct Ability {
    pub mode: Option<AbilityMode>,
    pub cost: Cost,
    pub once: bool,
    pub requirement: Option<Requirement>,
    activation: Activation,
    pub quote: fn(Counters) -> Offer,
}

impl Ability {
    pub(crate) const fn once(mut self) -> Self {
        self.once = true;
        self
    }

    pub(crate) const fn mode(mut self, id: &'static str, order: u8) -> Self {
        self.mode = Some(AbilityMode { id, order });
        self
    }

    pub(crate) const fn requires(mut self, requirement: Requirement) -> Self {
        self.requirement = Some(requirement);
        self
    }

    pub fn encounter(&self) -> Option<Encounter> {
        match self.activation {
            Activation::Encounter(interaction) => Some(interaction),
            Activation::Resolve(_) => None,
        }
    }

    pub fn effects(&self) -> &'static [Effect] {
        match self.activation {
            Activation::Resolve(effects) => effects,
            Activation::Encounter(_) => &[],
        }
    }

    pub fn run_target(&self) -> Option<Target> {
        self.effects().iter().find_map(|effect| match effect {
            Effect::StartRun(run) => Some(run.target),
            _ => None,
        })
    }
}

pub(crate) const fn action(
    cost: Cost,
    effects: &'static [Effect],
    quote: fn(Counters) -> Offer,
) -> Ability {
    Ability {
        cost,
        quote,
        activation: Activation::Resolve(effects),
        mode: None,
        once: false,
        requirement: None,
    }
}

pub(crate) const fn encounter(
    cost: Cost,
    interaction: Encounter,
    quote: fn(Counters) -> Offer,
) -> Ability {
    Ability {
        activation: Activation::Encounter(interaction),
        ..action(cost, &[], quote)
    }
}

pub(crate) const fn click(effects: &'static [Effect], quote: fn(Counters) -> Offer) -> Ability {
    action(Cost::Click(1), effects, quote)
}

/// Only facts that can be shown to the player inspecting this ability.
#[derive(Clone, Copy, Debug)]
pub struct Counters {
    pub credits: i16,
    pub viruses: i16,
    pub installed_hq: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Text {
    Key(&'static str),
    Number(&'static str, i32),
    Signed(&'static str, i32),
    Numbers(&'static str, i32, i32),
    Source(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Label {
    Full,
    Brief,
    Custom(Text),
}

#[derive(Clone, Copy, Debug)]
pub enum Badge {
    Effect,
    Hidden,
    Verb(Text),
}

#[derive(Clone, Copy, Debug)]
pub enum Quick {
    Pay,
    Spend,
    Trash,
}

/// Public terms shared by selectable and disabled actions. Keep translation
/// keys here and build the protocol messages only at the view boundary.
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    pub effect: Text,
    pub detail: Option<Text>,
    pub note: Option<&'static str>,
    pub cost: Option<Text>,
    pub label: Label,
    pub badge: Badge,
    pub cue: Option<&'static str>,
    pub credit_gain: bool,
    pub stores: Option<&'static str>,
    pub quick: Option<Quick>,
    pub dynamic: Option<&'static str>,
}

impl Offer {
    pub const fn new(effect: Text) -> Self {
        Self {
            effect,
            detail: None,
            note: None,
            cost: None,
            label: Label::Full,
            badge: Badge::Effect,
            cue: None,
            credit_gain: false,
            stores: None,
            quick: None,
            dynamic: None,
        }
    }

    pub const fn gain(amount: i32) -> Self {
        Self {
            credit_gain: true,
            ..Self::new(Text::Number("Gain {0}₡", amount))
        }
    }
}

/// Click to take up to the printed amount. These cards trash on empty.
pub(crate) const fn collect<const N: i16>() -> Ability {
    click(const { &[Effect::Take(N)] }, |p| Offer {
        detail: Some(Text::Key("Trashed when empty")),
        credit_gain: true,
        ..Offer::new(Text::Number("Take {0}₡", p.credits.min(N) as i32))
    })
}
