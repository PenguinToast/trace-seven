//! Production card definitions. Only the card modules know print names.
//! The game owns timing and state, including pending choices. A saved
//! continuation can store an individual effect without a function pointer,
//! static array index or the rest of the card's text.

pub mod ability;
pub use ability::{Ability, AbilityMode, Cost};
pub mod ai;
pub mod behavior;
pub mod bonuses;
mod campaigns;
mod effect;
pub mod eligibility;
pub mod heist;
pub mod ice;
pub mod limits;
pub mod modes;
pub mod orders;
pub mod prevention;
pub mod reactions;
mod reboot;
mod registry;
pub mod rez;
mod run;
pub mod trace;
pub use effect::{CorpEffect, Dividend, Effect, Response, RunnerEffect};
pub use ice::{Breaker, Class, Ice, Pump, Subroutine};
pub use run::{
    Access, AccessAmounts, ApproachOffer, BreakTarget, BypassAt, BypassLimit, Central, FollowUp,
    Redirect, RedirectOption, Run, RunNotes, Target,
};
mod shared;
pub use registry::{
    before_approach_defenses, before_steal_defenses, definition, preventable_damage, purge_defenses,
};
pub mod selection;
pub use orders::{Orders, Origin};
pub use selection::Selection;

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
    effects_on(id, event, None, None)
}

/// Bind the subject while it still identifies the particular copy that
/// caused the event. Queues and checkpoints contain only the resulting data.
pub fn effects_on(
    id: PrintId,
    event: Event,
    subject: Option<u32>,
    print: Option<PrintId>,
) -> impl DoubleEndedIterator<Item = Effect> {
    definition(id)
        .into_iter()
        .flat_map(|rule| rule.triggers)
        .filter(move |trigger| trigger.on == event)
        .filter_map(move |t| match t.body {
            Body::Printed(bind) => print.and_then(bind),
            _ => t.effect(subject),
        })
}

#[derive(Clone, Copy, Debug)]
pub struct Definition {
    pub system: Option<&'static heist::Design>,
    /// A shorter printed name for prompts that use a card alias.
    pub prompt_alias: Option<&'static str>,
    /// Localized by the identity reminder UI. Cost and usage come from
    /// the same printed ability used to construct the action.
    pub identity_caption: Option<&'static str>,
    pub turn_limits: &'static [limits::TurnLimit],
    pub run_notes: RunNotes,
    pub access_amounts: Option<&'static AccessAmounts>,
    pub ai: &'static [ai::Hint],
    pub reactions: &'static [reactions::Reaction],
    pub observes: fn(reactions::Change, &dyn reactions::Facts) -> bool,
    pub timing: eligibility::Timing,
    pub modes: Option<&'static modes::Menu>,
    pub order_rule: Option<&'static orders::Rule>,
    pub amount: Option<&'static orders::Amount>,
    pub requirement: Option<fn(behavior::Stats) -> i16>,
    pub bonuses: bonuses::Bonuses,
    pub prevention: Option<prevention::Rule>,
    pub heap_install: Option<&'static ability::HeapInstall>,
    pub strength: Option<fn(&dyn ice::Strength) -> i16>,
    pub modify_strength: Option<fn(ice::StrengthTarget) -> i16>,
    pub scoring: Option<&'static behavior::Scoring>,
    /// Printed credit cost to steal this agenda, including a winning steal.
    pub steal_fee: i16,
    pub steal_clicks: u8,
    pub steal_net: u8,
    /// Reuse the card's installed target rule for a mandatory trash cost.
    pub steal_trash: Option<(&'static str, &'static str)>,
    /// Paid after credits and before the card becomes active.
    pub pay_extra: &'static [Effect],
    pub extra_play_clicks: u8,
    pub play: &'static [Effect],
    pub archive_play: Option<orders::ArchivePlay>,
    pub requires: &'static [Condition],
    pub warning: Option<Warning>,
    pub triggers: &'static [Trigger],
    pub abilities: &'static [Ability],
    pub modifiers: &'static [Modifier],
    pub ice: Option<Ice>,
    pub trace: Option<&'static trace::Trace>,
    pub breaker: Option<Breaker>,
    pub breaker_target: Option<run::Restriction>,
    pub break_mode: Option<ability::AbilityMode>,
    pub bypass: Option<ice::Bypass>,
    pub assignment: Option<&'static ice::Assignment>,
    pub power_purchase: Option<ice::PowerPurchase>,
    pub alternate_break: Option<ice::Alternate>,
    pub advanceable: bool,
    pub rez_cost: Option<rez::Cost>,
    /// Printed restrictions still apply when another card waives all rez costs.
    pub rez_restriction: Option<fn(behavior::Stats) -> Option<&'static str>>,
    /// The printed row this card can grant to other ice.
    pub granted: Option<ice::Row>,
}

impl Definition {
    /// Printed permission to advance a non-agenda can depend on its rez state.
    pub fn advanceable(&self, rezzed: bool) -> bool {
        let incompatible = if rezzed {
            Modifier::AdvanceUnrezzedOnly
        } else {
            Modifier::AdvanceRezzedOnly
        };
        self.advanceable && !self.modifiers.contains(&incompatible)
    }

    pub const EMPTY: Self = Self {
        system: None,
        prompt_alias: None,
        identity_caption: None,
        turn_limits: &[],
        run_notes: RunNotes::STANDARD,
        access_amounts: None,
        ai: &[],
        reactions: &[],
        observes: |_, _| false,
        timing: eligibility::Timing::DEFAULT,
        modes: None,
        order_rule: None,
        amount: None,
        requirement: None,
        bonuses: bonuses::Bonuses::NONE,
        prevention: None,
        heap_install: None,
        strength: None,
        modify_strength: None,
        scoring: None,
        steal_fee: 0,
        steal_clicks: 0,
        steal_net: 0,
        steal_trash: None,
        pay_extra: &[],
        extra_play_clicks: 0,
        play: &[],
        archive_play: None,
        requires: &[],
        warning: None,
        triggers: &[],
        abilities: &[],
        modifiers: &[],
        ice: None,
        trace: None,
        breaker: None,
        breaker_target: None,
        break_mode: None,
        bypass: None,
        assignment: None,
        power_purchase: None,
        alternate_break: None,
        advanceable: false,
        rez_cost: None,
        rez_restriction: None,
        granted: None,
    };
}

pub fn steal_fee(id: PrintId) -> i16 {
    definition(id).map_or(0, |rule| rule.steal_fee)
}

/// Play restrictions are checked before any cost is paid. A legal card
/// with no useful targets can still be played, subject to a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    BadPublicity,
    AccessedLastTurn,
    ResourceInstalledLastTurn,
    ScoredThisTurn,
    CanForfeit,
    StoleLastTurn(&'static str),
    AllCentrals,
    AnyCentral,
    FirstAction,
    OtherCardInHq,
    CreditsBelow(i16),
    RanLastTurn(&'static str),
    UnsuccessfulLastTurn,
    MinimumTags(u8, &'static str),
    HardwareOrProgramInstalled,
    InstalledKind(trace7_catalog::Kind),
    StoleThisTurn,
    InterferenceLastTurn,
    RunnerTagged,
    SuccessfulLastTurn,
    RunnerPoints(u8),
    Threat(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    NoScoredPoints,
    NoPreviousInstall,
    NoProgramOrHardware,
    NoIceToMark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    BeforeTrace,
    SuccessfulTrace,
    RunnerTagged,
    Purged,
    IceInstalled,
    FullBreakObserved,
    FirstFullBreakObserved,
    Activated,
    AccessedOutsideArchives,
    FullBreak,
    Played,
    CardRezzed,
    FirstRemoteInstall,
    FirstRootInstallHere,
    RemoteCreated,
    CorpInstalled,
    RunnerCreditAction,
    GeneticsDamage,
    TrashedFromRig,
    PaidTrash,
    OpponentTurnStarted,
    FirstRunStarted,
    IceRezzedHere,
    SuccessfulRunEndedHere,
    FailedRunEndedHere,
    FullBreakHere,
    FirstInterference,
    TrashedRezzedByRunner,
    InstalledOutsideHq,
    CorpAction,
    CorpActionPhaseEnded,
    RunnerActionPhaseEnded,
    RunnerTurnEnded,
    FirstOperation,
    InstallationTurnEnded,
    FirstCore,
    FirstGripOrStackTrash,
    FirstTrashedOwn,
    FirstRigTrash,
    FirstEventPlayed,
    FirstRunEventPlayed,
    SuccessfulRunAfterActivation,
    FirstEventTrashed,
    FirstCorpCardTrashedByRunner,
    CorpBasicCreditOrDraw,
    CorpCardTrashedByRunner,
    FirstInstalledCorpTrash,
    InstalledCorpTrashHere,
    TagAvoided,
    RunnerRemovedTag,
    FirstTagRemoved,
    FirstAgendaOpCredit,
    FaceupAgendaAccessed,
    CorpDamageDealt,
    CorpTrashedFromHq,
    InstalledProgramTrashed,
    InstalledCorpTrashed,
    RunnerTrashedCorp,
    FirstFullBreak,
    FirstRdRun,
    RdBreach,
    HqBreach,
    HqAccessCount,
    RdAccessCount,
    RdMultiAccess,
    ArchivesFlipped,
    FirstSuccessfulRun,
    FirstFailedRun,
    TurnEndsWithEqualHands,
    PassedIce,
    Subroutine,
    PassedWithoutDecoder,
    AgendaScored,
    FirstAgenda,
    TurnEnded,
    UpgradeMoved,
    IceRezzed,
    FirstIceRezzed,
    /// A rezzed root card's own server is being attacked.
    ApproachIce,
    RunStarted,
    Installed,
    Rezzed,
    Scored,
    Stolen,
    /// Start of the active player's turn.
    TurnStarted,
    Emptied,
    SuccessfulRun,
    SuccessfulRunElsewhere,
    /// A run's source can react even after leaving play to pay its cost.
    OwnRunSuccessful,
    OwnRunEnded,
    SuccessfulCentral,
    SuccessfulHq,
    SuccessfulRd,
    HostThreshold,
    HostEncountered,
    HostPassed,
    Exposed,
    CleanBreach,
    ExposureFinished,
    ApproachUnrezzedIce,
    HostRezzed,
    HostDerezzed,
    FirstHostBreak,
    DiscardEnded,
    ScoredTurnEnded,
    JackedOut,
    JackOutAttempt,
    ScoredActionPhaseEnded,
    CoreDamageSuffered,
    Forfeited,
    SuccessfulRdEnded,
    SuccessfulRunEnded,
    AccessedInstalled,
    Accessed,
    ApproachServer,
    /// Persists for this run if the upgrade is trashed during access.
    RunEndedWithSteal,
    Encountered,
    EncounteredIce,
    BeforeEncounterAbility,
    EncounterEndedAfterBreak,
    Break,
    EachBreak,
    EachPrintedBreak,
    FirstProgramInstalled,
    FirstCompanion,
    FirstInstalledSpend,
    HeapProgramInstalled,
    SponsoredInstall,
    VirusInstalled,
    FirstVirusInstalled,
    EquipmentInstalled,
    HardwareInstalled,
    RunnerTrashedHardware,
    PowerAdded,
    FirstAccessTrash,
    AccessTrash,
    GripOrDeckTrash,
    NetOrMeatDamageTrash,
    BypassFromHeap,
    FirstHqSuccess,
    FirstArchivesSuccess,
    FirstMarkSuccess,
    FirstMarkRunEnded,
    FirstCentralSuccess,
    CentralAccessEnded,
    ScoredFromServer,
    RezzedAgainstThisServer,
    AdvancedFromZero,
    Advanced,
    EndWithFacedownArchives,
    FirstTag,
    TraceSuccess,
    SuccessfulTraceDuringRun,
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
    PublicQuestion(CorpEffect),
    Subject(fn(u32) -> Effect),
    Printed(fn(PrintId) -> Option<Effect>),
    Callback(behavior::Callback),
}

impl Trigger {
    /// A choice with public terms can also be offered while passing priority.
    /// This declaration is the trigger itself, so the preview and resolution
    /// cannot point at different instructions.
    pub(crate) const fn question(on: Event, effect: CorpEffect) -> Self {
        Self {
            on,
            body: Body::PublicQuestion(effect),
        }
    }

    pub fn public_question(&self) -> Option<CorpEffect> {
        match self.body {
            Body::PublicQuestion(effect) => Some(effect),
            _ => None,
        }
    }

    fn effect(&self, subject: Option<u32>) -> Option<Effect> {
        match self.body {
            Body::Instruction(effect) => Some(effect),
            Body::PublicQuestion(effect) => Some(Effect::Corp(effect)),
            Body::Callback(_) => Some(Effect::Resolve(self.on)),
            Body::Subject(bind) => subject.map(bind),
            Body::Printed(_) => None,
        }
    }
}

impl Definition {
    pub fn recurring_credits(&self) -> Option<bonuses::Balance> {
        if let Some(r) = self.bonuses.recurring {
            return Some(r.amount);
        }
        self.modifiers.iter().find_map(|modifier| match *modifier {
            Modifier::AbilityCredits(n) | Modifier::TrashCredits(n) => {
                Some(bonuses::Balance::Fixed(n))
            }
            _ => None,
        })
    }

    pub fn callback(&self, event: Event) -> Option<behavior::Callback> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::Callback(f) if t.on == event => Some(f),
            _ => None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionSpend {
    ProgramAbilityDuringRun,
    AfterSuccess,
    Event,
    NonConnectionInstall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modifier {
    RunTax {
        hq: i16,
        remote: i16,
    },
    PreventFirstTagEachRun,
    PreventTagsOnOwnRun,
    TraceStrengthHere(i16),
    IceStrengthHere(i16),
    IceRezDiscountHere(i16),
    RootRezDiscountHere(i16),
    RootRezDiscountAtThreat {
        minimum: i16,
        amount: i16,
    },
    AdvancedIceStrengthHere(i16),
    RunTollPerPower {
        credits: i16,
        clicks: u8,
    },
    RootTrashCostHere(i16),
    StealCreditsHere(i16),
    StealClicksHere(u8),
    StealNetHere(u8),
    StealGripHere(u8),
    TrashGrip(u8),
    AdvancementHere(i16),
    NoBypassHere,
    NoExposeHere,
    HqOnly,
    HqOrRdOnly,
    CentralOnly,
    RezDiscountAfterAgenda(i16),
    SuppressSuccess,
    LimitOtherAccess,
    StealTaxPerAdvancement(i16),
    SubroutineTraceBonus(i16),
    InstallFaceup,
    OfferFaceup(trace7_catalog::Kind),
    FirstIceInstallFree,
    IceStrengthOf(&'static str, i16),
    PhysicalResourceTax(i16),
    IgnoreFirstTraceLink,
    IncomePerTraceCredits(i16),
    IceRezDiscountPerAgendaCounter(i16),
    MeatDamageBonus(u8),
    RequirementPerScoredCopy(i16),
    MaxRunnerHand(i16),
    InstalledTrashCost(i16),
    CorpClicks(u8),
    CannotLower,
    NoBypass,
    MemoryWaivedAtLink(i16),
    MemoryPerPower(i16),
    OwnTrashDiscount {
        activation: i16,
        pump: i16,
    },
    BreakDiscountPerHardware(&'static str, i16),
    FilterFirstDraw,
    StealthPump(i16),
    PayForCentralAccess {
        hq: i16,
        rd: i16,
    },
    ExtraWithoutBreaking(u8),
    OtherRootAccess,
    /// Replace a breach after success without changing the attacked server.
    BreachInstead {
        from: Central,
        to: Central,
        extra: u8,
    },
    RecycleTrashed,
    ReplaceSabotage(u8),
    ReplaceRevealTrash(u8),
    TrashBudget,
    RemoteLimit(u8),
    RemoteOnly,
    AbilityCredits(i16),
    RunCredits,
    DiscountAfterHq(i16),
    CompanionReward,
    InstalledSpendReward,
    CompanionCredits {
        spend: CompanionSpend,
        upkeep: i16,
    },
    TrashCredits(i16),
    RevealFromRd,
    NextClickOnClickBreak(u8),
    HqIceDiscount(i16),
    IcebreakerDiscount(i16),
    TrashToAccessTrashDraw(u8),
    RunEventPumpDiscount(i16),
    EventDiscount(i16),
    MaxHand(i16),
    MaxHandWhileTagged(i16),
    ProtectCybernetics,
    Link(i16),
    BasicDraw(u8),
    RepeatGenetics,
    StealTax(i16),
    FirstDoubleDiscount,
    RevealBasicCorpDraw,
    CorpLossReward(i16),
    SharesViruses,
    AdvanceUnrezzedOnly,
    AdvanceRezzedOnly,
    FirstHardwareOrProgramDiscount(i16),
    MemoryPerPoint,
    HandPerPoint,
    HandPerCopy(i16),
    AdvancementAtVirus {
        count: i16,
        bonus: i16,
    },
    Memory(i16),
    FirstBreachHq(u8),
    IceRezTax(i16),
    FirstIceRezTax(i16),
    IceSubtypeRezTax(Class, i16),
    RemoveOnUninstall,
    ExtraBreach(Target, u8),
    RunLongStrength,
    EncounterBoostPerSubroutine(Class),
    FirstProgramDiscount(i16),
    SuccessfulRunDiscount(i16),
    FirstDraw(u8),
    HostIce,
    HostRezzedIce,
    TrashHostAtStrength(i16),
    TrashHostAtViruses(i16),
    CannotHost,
    BreakWithCredits(i16),
    BreakWhileUntagged,
    LimitHqBreaks(u8),
    LimitPrintedBreaks {
        limit: u8,
        advancement: u8,
    },
    LimitExceptSubtype {
        limit: u8,
        subtype: &'static str,
    },
    NoAiBreak(u8),
    BlocksSubSpending {
        threat: i16,
    },
    AgendaPerExcess(i16),
    CannotScoreOnInstallTurn,
    OnlyFracter,
    ImmuneToTrash,
    CannotRunnerTrash,
    SuccessfulBreakDiscount(i16),
    AccessTrashWithGrip(u8),
    AccessTrashWithVirus,
}

const fn on_print(on: Event, bind: fn(PrintId) -> Option<Effect>) -> Trigger {
    Trigger {
        on,
        body: Body::Printed(bind),
    }
}

const fn on_subject(on: Event, bind: fn(u32) -> Effect) -> Trigger {
    Trigger {
        on,
        body: Body::Subject(bind),
    }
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
        let playable = !d.play.is_empty() || d.variable_play_cost();
        if print.card().kind != Kind::Identity {
            assert!(
                d.requirement.is_some()
                    || playable
                    || !d.triggers.is_empty()
                    || !d.abilities.is_empty()
                    || !d.modifiers.is_empty()
                    || d.bonuses.changes.is_some()
                    || d.bonuses.recurring.is_some()
                    || d.prevention.is_some()
                    || d.advanceable
                    || d.ice.is_some()
                    || d.breaker.is_some(),
                "Missing card text for {name}"
            );
        }
        match print.card().kind {
            Kind::Event | Kind::Operation => assert!(
                playable || d.triggers.iter().any(|t| t.on == Event::Played),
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
