//! Production card definitions. Only the card modules know print names.
//! The game owns timing and state, including pending choices. A saved
//! continuation can store an individual effect without a function pointer,
//! static array index or the rest of the card's text.

pub mod ai;
pub mod behavior;
mod effect;
pub mod eligibility;
mod ice;
pub mod modes;
mod registry;
mod run;
pub use effect::{CorpEffect, Dividend, Effect, Response, RunnerEffect};
pub use ice::{Breaker, Class, Ice, Pump, Subroutine};
pub use run::{Access, ApproachOffer, Run, Target};
mod shared;
pub use registry::definition;
pub use shared::{CampaignEffect, Income, Orders, Origin};

mod ashes;
mod borealis;
mod elevation;
mod historical;
mod liberation;
mod system_gateway;
mod vantage_point;

use serde::{Deserialize, Serialize};
use trace7_catalog::PrintId;
type Definitions = &'static [(&'static str, &'static Definition)];

/// Preserve declaration order for related instructions such as trashing
/// an empty campaign before drawing. A resolver stacking work uses rev().
pub fn effects(id: PrintId, event: Event) -> impl DoubleEndedIterator<Item = Effect> {
    definition(id)
        .into_iter()
        .flat_map(|rule| rule.triggers)
        .filter(move |trigger| trigger.on == event)
        .map(Trigger::effect)
}

#[derive(Clone, Copy, Debug)]
pub struct Definition {
    pub ai: &'static [ai::Hint],
    pub turn_income: Option<Income>,
    pub paid: Option<eligibility::Paid>,
    pub timing: eligibility::Timing,
    pub modes: Option<&'static modes::Menu>,
    pub requirement: Option<fn(behavior::Stats) -> i16>,
    pub play: &'static [Effect],
    pub requires: &'static [Condition],
    pub warning: Option<Warning>,
    pub triggers: &'static [Trigger],
    pub abilities: &'static [Ability],
    pub modifiers: &'static [Modifier],
    pub ice: Option<Ice>,
    pub breaker: Option<Breaker>,
    pub advanceable: bool,
}

impl Definition {
    pub const EMPTY: Self = Self {
        ai: &[],
        turn_income: None,
        paid: None,
        timing: eligibility::Timing::DEFAULT,
        modes: None,
        requirement: None,
        play: &[],
        requires: &[],
        warning: None,
        triggers: &[],
        abilities: &[],
        modifiers: &[],
        ice: None,
        breaker: None,
        advanceable: false,
    };
}

/// Play restrictions are checked before any cost is paid. A legal card
/// with no useful targets can still be played, subject to a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    MinimumTags(u8),
    HardwareOrProgramInstalled,
    StoleThisTurn,
    InterferenceLastTurn,
    RunnerTagged,
    SuccessfulLastTurn,
    RunnerPoints(u8),
    Threat(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    NoPreviousInstall,
    NoProgramOrHardware,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Played,
    CardRezzed,
    FirstInterference,
    TrashedRezzedByRunner,
    InstalledOutsideHq,
    ThirdAction,
    InstallationTurnEnded,
    FirstCore,
    FirstGripOrStackTrash,
    FirstFullBreak,
    FirstRdRun,
    RdBreach,
    RdMultiAccess,
    FirstSuccessfulRun,
    TurnEndsWithEqualHands,
    PassedWithoutDecoder,
    AgendaScored,
    IceRezzed,
    RunStarted,
    Installed,
    Rezzed,
    Scored,
    Stolen,
    /// Start of the controller's own turn.
    TurnStarted,
    Emptied,
    SuccessfulRun,
    SuccessfulCentral,
    DiscardEnded,
    Forfeited,
    SuccessfulRdEnded,
    AccessedInstalled,
    Accessed,
    ApproachServer,
    /// Persists for this run if the upgrade is trashed during access.
    RunEndedWithSteal,
    Encountered,
    VirusInstalled,
    FirstAccessTrash,
    GripOrDeckTrash,
    FirstHqSuccess,
    CentralAccessEnded,
    ScoredFromServer,
    RezzedAgainstThisServer,
    AdvancedFromZero,
    EndWithFacedownArchives,
    FirstTag,
}

/// Both ordinary instructions and callbacks participate in the same
/// ordered trigger list. A paused callback is saved by source and event.
#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    pub on: Event,
    body: Body,
}

#[derive(Clone, Copy, Debug)]
enum Body {
    Instruction(Effect),
    Callback(behavior::Callback),
}

impl Trigger {
    pub fn effect(&self) -> Effect {
        match self.body {
            Body::Instruction(effect) => effect,
            Body::Callback(_) => Effect::Resolve(self.on),
        }
    }
}

impl Definition {
    pub fn callback(&self, event: Event) -> Option<behavior::Callback> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::Callback(f) if t.on == event => Some(f),
            _ => None,
        })
    }
}

/// Stable protocol identity for a printed ability with multiple choices.
/// Its display order is independent of trigger resolution and translations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityMode {
    pub id: &'static str,
    pub order: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ability {
    pub mode: Option<AbilityMode>,
    pub cost: Cost,
    pub once: bool,
    pub effects: &'static [Effect],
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modifier {
    FilterFirstDraw,
    StealthPump(i16),
    OptionalBypassSentry(i16),
    PayForCentralAccess { hq: i16, rd: i16 },
    ExtraWithoutBreaking(u8),
    RedirectArchivesToHq,
    RedirectArchivesWithStealth(i16),
    OtherRootAccess,
    SecondRemoteInstall,
    CoreStrength,
    RecycleTrashed,
    ReplaceSabotage(u8),
    ReplaceRevealTrash(u8),
    TrashBudget,
    RemoteLimit(u8),
    RemoteOnly,
    ThreatEndRunPerTag(u8),
    AbilityCredits(i16),
    RunCredits,
    DiscountAfterHq(i16),
    CompanionCredits,
    TrashCredits(i16),
    StrengthOnInstall(i16),
    StrengthPerPower,
    RevealFromRd,
    StrengthWhenAlone(i16),
    NextClickOnClickBreak(u8),
    HqIceDiscount(i16),
    IcebreakerDiscount(i16),
    TrashToAccessTrashDraw(u8),
    RunEventPumpDiscount(i16),
    HeapFracterStrength,
    MaxHand(i16),
    Link(i16),
    BasicDraw(u8),
    FirstHardwareOrProgramDiscount(i16),
    MemoryPerPoint,
    HandPerPoint,
    Memory(i16),
    FirstBreachHq(u8),
    IceRezTax(i16),
    ExtraBreach(Target, u8),
    RunLongStrength,
    FirstProgramDiscount(i16),
    SuccessfulRunDiscount(i16),
    FirstDraw(u8),
    HostIce,
    BreakWithCredits(i16),
    LoseStrengthPerVirus,
    EndRunPerPower,
    LimitHqBreaks(u8),
    StrengthPerAdvancement,
    AgendaPerExcess(i16),
    CannotScoreOnInstallTurn,
    OnlyFracter,
    CannotRunnerTrash,
    SuccessfulBreakDiscount(i16),
    IcebreakerStrength,
    AccessTrashWithGrip(u8),
    StrengthWhenAdvanced { minimum: i16, bonus: i16 },
}

const fn on(on: Event, effect: Effect) -> Trigger {
    Trigger {
        on,
        body: Body::Instruction(effect),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use trace7_catalog::{Kind, id};

    fn check_print(name: &str) {
        let print = id(name).unwrap();
        let d = definition(print).unwrap_or_else(|| panic!("Missing rules for {name}"));
        if print.card().kind != Kind::Identity {
            assert!(
                d.requirement.is_some()
                    || !d.play.is_empty()
                    || !d.triggers.is_empty()
                    || !d.abilities.is_empty()
                    || !d.modifiers.is_empty()
                    || d.advanceable
                    || d.ice.is_some()
                    || d.breaker.is_some(),
                "Missing card text for {name}"
            );
        }
        match print.card().kind {
            Kind::Event | Kind::Operation => assert!(
                !d.play.is_empty() || d.triggers.iter().any(|t| t.on == Event::Played),
                "{name}"
            ),
            Kind::Ice => assert_eq!(
                d.ice.unwrap().subs.len(),
                // A quoted symbol inside a continuous ability describes a
                // generated subroutine, not a printed one (Envelopment).
                print
                    .card()
                    .text
                    .lines()
                    .filter(|line| line.starts_with("[subroutine]"))
                    .count(),
                "{name}"
            ),
            _ => {}
        }
    }

    fn check_list(list: &Value) {
        check_print(list["identity"].as_str().unwrap());
        for name in list["cards"].as_object().unwrap().keys() {
            check_print(name);
        }
    }

    #[test]
    fn gateway_and_core_lists_have_rules_and_all_printed_subroutines() {
        for card in trace7_catalog::all()
            .iter()
            .filter(|c| c.set == "system_gateway")
        {
            check_print(&card.id);
        }
        let lists: Value = serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        for list in lists.as_object().unwrap().values() {
            check_list(list);
        }
    }

    #[test]
    fn faction_sparring_and_story_corp_decks_cover_every_print() {
        let sparring: Value =
            serde_json::from_str(include_str!("../../../data/sparringCorp.json")).unwrap();
        for list in sparring.as_object().unwrap().values() {
            check_list(list);
        }
        let challengers: Value =
            serde_json::from_str(include_str!("../../../data/challengers.json")).unwrap();
        check_list(&challengers["switchyard"]);
        let worlds: Value =
            serde_json::from_str(include_str!("../../../data/worlds.json")).unwrap();
        check_list(&worlds["nrdb92415"]);
        let story: Value =
            serde_json::from_str(include_str!("../../../data/archetypes.json")).unwrap();
        for key in ["blackout", "undertow", "doubleblind"] {
            check_list(&story[key]);
        }
    }

    #[test]
    fn emptied_campaign_continues_after_its_source_leaves_play() {
        let campaign = id("nico_campaign").unwrap();
        let mut stack: Vec<_> = effects(campaign, Event::Emptied).rev().collect();
        assert_eq!(stack.pop(), Some(Effect::TrashSelf));
        assert_eq!(stack.pop(), Some(Effect::Draw(1)));
        assert!(stack.is_empty());
    }
}
