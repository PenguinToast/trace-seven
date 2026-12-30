//! Production card definitions. Only the card modules know print names.
//! The game owns timing and state, including pending choices. A saved
//! continuation can store an individual effect without a function pointer,
//! static array index or the rest of the card's text.

pub mod ability;
pub use ability::{Ability, AbilityMode, Cost};
pub mod ai;
pub mod batches;
pub mod behavior;
pub mod bonuses;
mod campaigns;
pub mod combat;
pub mod condition;
pub mod economy;
mod effect;
pub mod eligibility;
pub mod forfeit;
pub use forfeit::Forfeit;
pub mod heist;
pub mod ice;
pub mod limits;
pub mod modes;
pub mod orders;
pub mod payment;
pub mod prevention;
pub mod psi;
pub mod reactions;
mod reboot;
pub use reboot::{deck_print, rule_print};
mod registry;
mod requirements;
pub mod rez;
mod run;
pub mod trace;
pub use effect::{CorpEffect, Dividend, Effect, Response, RunnerEffect};
pub use ice::{Breaker, Class, Ice, Pump, Subroutine};
pub use run::{
    Access, AccessAmounts, AlternativeBreach, ApproachOffer, BreakTarget, BypassAt, BypassLimit,
    Central, FollowUp, Initiation, NextServer, PowerChoice, Redirect, RedirectOption, Run,
    RunNotes, RunOutcome, RunStep, RunSteps, ServerStealTax, StealFee, Target,
};
mod shared;
pub use registry::{
    after_discard_defenses, before_approach_defenses, before_steal_defenses, damage_operations,
    definition, encounter_defenses, preventable_damage, purge_defenses,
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
/// Convert a tag count only at the boundary of signed prices and stats.
/// Damage, tag changes and other counts retain the full unsigned value.
pub fn tag_amount(tags: u16) -> i16 {
    i16::try_from(tags).unwrap_or(i16::MAX)
}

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
    effects_with_designation(id, event, subject, print, || None)
}

/// Bind the chosen server before any instruction can remove its source.
/// Only a trigger that uses this choice needs to look it up.
pub fn effects_with_designation(
    id: PrintId,
    event: Event,
    subject: Option<u32>,
    print: Option<PrintId>,
    designation: impl Fn() -> Option<selection::Site>,
) -> impl DoubleEndedIterator<Item = Effect> {
    definition(id)
        .into_iter()
        .flat_map(|rule| rule.triggers)
        .filter(move |trigger| trigger.on == event)
        .filter_map(move |t| match t.body {
            Body::Printed(bind) => print.and_then(bind),
            Body::PrintedSubject(bind) => bind(subject?, print?),
            Body::Designated(bind) => designation().map(bind),
            _ => t.effect(subject),
        })
}

/// Why a card left the game. An explicit instruction owns its own
/// resolution. A cleanup shares the effect that already resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Removal {
    Cleanup,
    LeaveGame,
    RemoveTarget,
    /// Replaces the destination of a specific trash or damage loss.
    ReplaceTrash,
}

/// Caption preferences only. The journal and its audience are independent
/// of whether a particular line repeats its source's title.
#[derive(Clone, Copy, Debug)]
pub struct TranscriptStyle {
    pub look_separator: &'static str,
    pub plain_purge: bool,
    /// The two sides of a reserve payout are atomic, but their order in
    /// the player's resource ledger follows the printed instruction.
    pub pool_first: bool,
}

impl TranscriptStyle {
    pub const STANDARD: Self = Self {
        look_separator: ", ",
        plain_purge: false,
        pool_first: false,
    };
    pub const POOL_FIRST: Self = Self {
        pool_first: true,
        ..Self::STANDARD
    };
}

#[derive(Clone, Copy, Debug)]
pub struct Definition {
    pub transcript: &'static TranscriptStyle,
    pub system: Option<&'static heist::Design>,
    /// A shorter printed name for prompts that use a card alias.
    pub prompt_alias: Option<&'static str>,
    /// Localized by the identity reminder UI. Cost and usage come from
    /// the same printed ability used to construct the action.
    pub identity_caption: Option<&'static str>,
    pub turn_limits: &'static [limits::TurnLimit],
    pub run_notes: RunNotes,
    pub board_target: Option<&'static selection::BoardTarget>,
    pub ice_exchange: Option<&'static selection::IceExchange>,
    pub alternative_breach: Option<AlternativeBreach>,
    pub power_choice: PowerChoice,
    pub access_amounts: Option<&'static AccessAmounts>,
    pub ai: &'static [ai::Hint],
    pub reactions: &'static [reactions::Reaction],
    pub split_start: Option<&'static reactions::Split>,
    pub observes: fn(reactions::Change, &dyn reactions::Facts) -> bool,
    pub timing: eligibility::Timing,
    /// Copies of this printed ability can decline all remaining faceup
    /// Archives targets without selecting those cards individually.
    pub decline_archives: bool,
    /// Declining this program's encounter trigger has no side effects.
    /// A single explicit decline may cover matching copies on this ice.
    pub decline_encounter: bool,
    /// Once per turn, pay this fee to add this breaker's class to the ice.
    pub encounter_subtype_fee: Option<i16>,
    /// A negative answer is inert across identical simultaneous copies,
    /// including when the subject of this event is itself a source.
    pub decline_window: Option<reactions::Decline>,
    pub modes: Option<&'static modes::Menu>,
    pub order_rule: Option<&'static orders::Rule>,
    pub batch: Option<fn(orders::Batch) -> batches::Plan>,
    pub amount: Option<&'static orders::Amount>,
    pub requirement: Option<fn(behavior::Stats) -> i16>,
    pub bonuses: bonuses::Bonuses,
    /// Spend an existing hosted balance without a recurring refill.
    pub rewards: Option<selection::Rewards>,
    pub trade: Option<&'static selection::trade::Trade>,
    pub hosted_credits: Option<fn(bonuses::Spend) -> bool>,
    pub credit_scope: bonuses::CreditScope,
    pub prevention: Option<prevention::Rule>,
    pub heap_install: Option<&'static ability::HeapInstall>,
    pub protection: Option<ice::Protection>,
    pub strength: Option<fn(&dyn ice::Strength) -> i16>,
    pub modify_strength: Option<fn(ice::StrengthTarget) -> i16>,
    pub scoring: Option<&'static behavior::Scoring>,
    /// Printed credit cost to steal this agenda, including a winning steal.
    pub steal_fee: i16,
    pub steal_clicks: u8,
    pub steal_net: u8,
    /// Reuse the card's installed target rule for a mandatory trash cost.
    pub steal_trash: Option<(&'static str, &'static str)>,
    pub steal_shuffle: Option<(u8, &'static str)>,
    /// Paid after credits and before the card becomes active.
    pub pay_extra: &'static [Effect],
    /// Resolve the payment-dependent instruction before the static play body.
    pub after_payment: Option<payment::AfterPayment>,
    /// Completing this event removes it from the game instead of trashing it.
    pub remove_after_play: Option<Removal>,
    pub extra_play_clicks: u8,
    pub play: &'static [Effect],
    /// Additional instructions after the ordinary play effects, regardless
    /// of which ability granted the play or where the card ends up.
    pub played_outside_hand: &'static [Effect],
    pub archive_play: Option<orders::ArchivePlay>,
    pub(crate) requires: &'static [Condition],
    /// Eligibility for additional costs only. A granted play may waive those
    /// costs without waiving the card's printed play conditions.
    pub(crate) pay_requires: &'static [Condition],
    pub warning: Option<Warning>,
    pub triggers: &'static [Trigger],
    /// This event observes only while the copy is in Archives.
    pub archives_event: Option<Event>,
    /// Observes these events only while this physical copy remains in HQ.
    pub hand_events: &'static [Event],
    /// Local reactions still active in the original server after the Runner
    /// trashes a rezzed copy during access. Expire when that run ends.
    pub persistent_events: &'static [Event],
    pub opening_stack: bool,
    /// Selection stays with the event. The engine additionally checks install legality.
    pub stack_target: Option<fn(trace7_catalog::PrintId) -> bool>,
    pub starting_rig: &'static [&'static str],
    pub starting_upgrade: Option<&'static str>,
    pub identity_faces: &'static [(ability::Text, Effect)],
    pub event_supply: Option<&'static selection::EventSupply>,
    /// Split these instructions into two non-empty groups in the printed order.
    pub partition: Option<orders::Partition>,
    pub abilities: &'static [Ability],
    /// The host pays and activates these abilities while this attachment is face up.
    pub grants_host: &'static [Ability],
    pub agenda_requirement: Option<fn(&trace7_catalog::Card) -> i16>,
    pub block_fast_score: Option<fn(&trace7_catalog::Card) -> bool>,
    /// Quote the benefit before the forfeited card leaves the score area.
    pub forfeit_reward: Option<fn(i16) -> Option<Effect>>,
    /// Follow the card's own selection after any forfeiture reactions.
    pub after_forfeit: fn(forfeit::Outcome) -> Option<Effect>,
    pub modifiers: &'static [Modifier],
    pub ice: Option<Ice>,
    pub trace: Option<&'static trace::Trace>,
    pub psi: Option<&'static psi::Psi>,
    pub breaker: Option<Breaker>,
    pub breaker_target: Option<run::Restriction>,
    pub host_move: Option<fn(ice::HostMove) -> bool>,
    pub program_host: Option<selection::ProgramHost>,
    pub storage: Option<selection::Storage>,
    /// Receives the settled copies from a Runner group selection.
    pub after_runner_batch: Option<batches::FollowUp>,
    pub break_mode: Option<ability::AbilityMode>,
    /// Order of a printed boost among this card's other activated modes.
    pub pump_order: Option<u8>,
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
    /// Restrictions on a Runner paying during a row belong to the ice
    /// firing it, even when another ice initiated the encounter.
    pub fn blocks_sub_spending(&self, threat: i16) -> bool {
        self.modifiers.iter().any(
            |m| matches!(m, Modifier::BlocksSubSpending { threat: minimum } if threat >= *minimum),
        )
    }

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
        transcript: &TranscriptStyle::STANDARD,
        system: None,
        prompt_alias: None,
        identity_caption: None,
        turn_limits: &[],
        run_notes: RunNotes::STANDARD,
        board_target: None,
        ice_exchange: None,
        alternative_breach: None,
        power_choice: PowerChoice::ConfirmOne,
        access_amounts: None,
        ai: &[],
        reactions: &[],
        split_start: None,
        observes: |_, _| false,
        timing: eligibility::Timing::DEFAULT,
        decline_archives: false,
        decline_encounter: false,
        encounter_subtype_fee: None,
        decline_window: None,
        modes: None,
        order_rule: None,
        batch: None,
        amount: None,
        requirement: None,
        bonuses: bonuses::Bonuses::NONE,
        rewards: None,
        trade: None,
        hosted_credits: None,
        credit_scope: bonuses::CreditScope::Unspecified,
        prevention: None,
        heap_install: None,
        protection: None,
        strength: None,
        modify_strength: None,
        scoring: None,
        steal_fee: 0,
        steal_clicks: 0,
        steal_net: 0,
        steal_trash: None,
        steal_shuffle: None,
        pay_extra: &[],
        after_payment: None,
        remove_after_play: None,
        extra_play_clicks: 0,
        play: &[],
        played_outside_hand: &[],
        archive_play: None,
        requires: &[],
        pay_requires: &[],
        warning: None,
        triggers: &[],
        archives_event: None,
        hand_events: &[],
        persistent_events: &[],
        opening_stack: false,
        stack_target: None,
        starting_rig: &[],
        starting_upgrade: None,
        identity_faces: &[],
        event_supply: None,
        partition: None,
        abilities: &[],
        grants_host: &[],
        agenda_requirement: None,
        block_fast_score: None,
        forfeit_reward: None,
        after_forfeit: |_| None,
        modifiers: &[],
        ice: None,
        trace: None,
        psi: None,
        breaker: None,
        breaker_target: None,
        host_move: None,
        program_host: None,
        storage: None,
        after_runner_batch: None,
        break_mode: None,
        pump_order: None,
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
    ScoredOlderAgenda,
    CardInRd,
    RezzedIce,
    NoScoreLastTurn,
    InstalledSubtype(&'static str, &'static str),
    CanForfeit,
    CanForfeitOrReplace,
    FacedownAgenda,
    NoLockdown,
    StoleLastTurn(&'static str),
    AllCentrals,
    EachCentral,
    AnyCentral(&'static str),
    FirstAction,
    OtherCardInHq,
    OtherCardsInHq(u8, &'static str),
    AfterFirstTurn,
    NoSuccessLastTurn,
    OtherCardsInGrip(u8, &'static str),
    SuccessfulHq,
    SuccessfulRun,
    ProgramGainedVirus,
    TrashInstalled(trace7_catalog::Kind, &'static str),
    DamageCostAllowed,
    TrashInstalledCards(u8),
    CreditsBelow(i16),
    RunnerCreditsAtLeast(i16, &'static str),
    RunnerHadTurn(&'static str),
    NoSuccessfulHqLastTurn(&'static str),
    RunnerScored,
    RunnerCreditsBelow(i16, &'static str),
    TrashedCorpLastTurn,
    TargetAvailable,
    TrashedDuringAccessLastTurn,
    RemovableTag,
    RanLastTurn(&'static str),
    UnsuccessfulLastTurn,
    MinimumLink(i16, &'static str),
    MinimumTags(u8, &'static str),
    HardwareOrProgramInstalled,
    InstalledKind(trace7_catalog::Kind),
    StoleThisTurn,
    InterferenceLastTurn,
    RunnerTagged,
    RunnerUntagged,
    SuccessfulLastTurn,
    RunnerPoints(u8),
    Threat(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    NoScoredPoints,
    NoPreviousInstall,
    NoInstallFromHq,
    NoProgramOrHardware,
    NoIceToMark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Event {
    Setup,
    NameAgenda,
    TrashedOwnRezzed,
    OpeningStack,
    MatchingRunnerCard,
    FirstMatchingIcePassed,
    FirstPassOfSubtype,
    OperationOrExpend,
    FirstOwnRdTrash,
    FirstFactionTrash,
    SearchedStack,
    TaggedFromZero,
    BeforeTrace,
    WouldEndRun,
    SuccessfulTrace,
    RunnerTagged,
    MemoryFull,
    OwnTagApplied,
    WhileTagged,
    Purged,
    BeforeArchivesAccess,
    IceInstalled,
    FullBreakObserved,
    FirstFullBreakObserved,
    Activated,
    AccessedOutsideArchives,
    TrashedDuringAccess,
    TrashedRezzed,
    RemoteRootInstalled,
    ForeignCorpCard,
    FirstArchivesRun,
    AfterMandatoryDraw,
    FirstCorpDraw,
    EncounterFinished,
    AccessedFromRd,
    TechnologyInstalled,
    SecretBid,
    FullBreak,
    Played,
    /// After the last granted run and all its nested decisions have completed.
    PlayEnded,
    FirstMandate,
    FirstPlayOfTitle,
    RunRefused,
    CardRezzed,
    OtherRezzedHere,
    FirstRemoteInstall,
    FirstRootInstallHere,
    BrokenIceEncounterEndedHere,
    FirstRunClickLost,
    SuccessfulTraceHere,
    RemoteCreated,
    CorpInstalled,
    FirstCorpInstall,
    FirstRunnerDraw,
    FirstBadPublicity,
    BeforeBadPublicity,
    OutsideSpent,
    FirstAdvancedEncounterEnded,
    FirstAdvanceHere,
    FurtherCorpDraw,
    RunnerCardDrawn,
    HostedCardInstalled,
    HostedAiAfterInstall,
    GeneticsSuccess,
    CorpCardDrawn,
    BasicCorpCardDrawn,
    RunnerCardInstalled,
    FirstRunnerInstall,
    NonzeroCostInstall,
    ZeroCreditInstall,
    GripHardwareInstalled,
    AgendaStolen,
    FirstRunOrBreaker,
    FirstNewRemote,
    FirstAdvertisementRez,
    TransactionPlayed,
    RunnerCreditAction,
    GeneticsDamage,
    TrashedFromRig,
    Uninstalled,
    RootRezzed,
    PaidTrash,
    OpponentTurnStarted,
    FirstRunStarted,
    IceRezzedHere,
    SuccessfulRunEndedHere,
    FailedRunEndedHere,
    FullBreakHere,
    FirstInterference,
    FirstRunHardwareUse,
    TrashedRezzedByRunner,
    /// Once per simultaneous instruction. Other trash observers can
    /// instead use the per-card event below.
    #[serde(alias = "RunnerTrashedHere")]
    RunnerTrashBatchHere,
    RunnerTrashedContentHere,
    JackOutPayment,
    InstalledTrashedByRunner,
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
    FirstEquipmentTrashed,
    AddedToRunnerScore,
    ThreeSuccessesFromHeap,
    GripEmptied,
    DiscardedOperation,
    ReportOperation,
    FirstEventPlayed,
    AfterFirstEvent,
    FirstRunEventPlayed,
    RunEventPlayed,
    FirstCorpIncome,
    SuccessfulRunAfterActivation,
    DelayedSuccess,
    NextEncounterUnbroken,
    EncounterEnded,
    EncounterNotBroken,
    NativeRowBrokenAtEnd,
    FirstEventTrashed,
    FirstCorpCardTrashedByRunner,
    CorpBasicCreditOrDraw,
    CorpCardTrashedByRunner,
    FirstInstalledCorpTrash,
    InstalledCorpTrashHere,
    BeforeTag,
    OwnExposure,
    OwnFirstEncounter,
    ChosenIceRezzed,
    DelayedTurnEnd,
    DelayedAgendaAccess,
    TagAvoided,
    BadPublicity,
    RunnerRemovedTag,
    FirstTagRemoved,
    FirstAgendaOpCredit,
    OtherCardIncome,
    FaceupAgendaAccessed,
    AgendaAccessed,
    IceInstalledHere,
    EncounteredHere,
    CorpDamageDealt,
    CorpTrashedFromHq,
    InstalledProgramTrashed,
    InstalledCorpTrashed,
    RunnerTrashedCorp,
    CorpTrashedDuringCentralRun,
    FirstCentralAccessTrash,
    TurnEndedAfterTrash,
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
    PassedIce,
    PassedFullyBroken,
    Subroutine,
    PassedWithoutDecoder,
    AgendaScored,
    FirstScoredTitle,
    ScoredWithoutInstallOrAdvance,
    FirstAgenda,
    TurnEnded,
    UpgradeMoved,
    IceRezzed,
    FirstIceRezzed,
    FirstRunnerDerezIce,
    ApproachHq,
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
    OwnRunStarted,
    OwnTargetSuccessful,
    OwnFirstMatchingBreak,
    OwnPassInReach,
    OwnHqAccessCount,
    OwnFirstNonAgenda,
    OwnFirstRemoteNonAgenda,
    #[serde(rename = "AccessFromHeap")]
    DelayedCardAccess,
    OwnRunEnded,
    OwnEncounter,
    SuccessfulCentral,
    SuccessfulHq,
    SuccessfulRd,
    AfterReveal,
    HostThreshold,
    HostAccessed,
    HostEncountered,
    HostPassed,
    FirstBrokenOuterPassed,
    PassedUnrezzed,
    PassedWithRezzedCopy,
    PassedRezzedAtCentralDepth,
    Exposed,
    CleanBreach,
    AfterAttackedBreach,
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
    DamageSuffered,
    NetDamageSuffered,
    MeatDamageSuffered,
    BeforeNetDamage,
    FundDeposit,
    FundInterest,
    FirstNetDamageHere,
    Forfeited,
    SuccessfulRunAfterBreak,
    SuccessfulRdEnded,
    SuccessfulRunEnded,
    FirstRemoteBreachEndedWithoutSteal,
    SuccessfulCentralEnded,
    AccessedInstalled,
    AccessedUninstalled,
    PassedAllIceHere,
    PassedIceHere,
    Accessed,
    ApproachServer,
    FirstApproachHere,
    AfterJackOut,
    WonApproachContest,
    ServerReached,
    /// Persists for this run if the upgrade is trashed during access.
    RunEndedWithSteal,
    Encountered,
    EncounteredIce,
    FirstEncounterThisRun,
    EncounterFromHeap,
    BeforeEncounterAbility,
    EncounterEndedAfterBreak,
    Break,
    EachBreak,
    EachPrintedBreak,
    FirstGripProgramInstalled,
    UnsuccessfulRunEnded,
    RunnerPoolEmptied,
    FirstProgramInstalled,
    FirstHardwareInstalled,
    FirstWeakBreak,
    PartialBreak,
    FirstIcePassed,
    PassedHere,
    FirstSuccessfulHqOrRdEnded,
    FirstCompanion,
    FirstStealthSpend,
    FirstInstalledSpend,
    #[serde(alias = "HeapProgramInstalled")]
    HeapInstalled,
    InstalledSelfFromHeap,
    SponsoredInstall,
    VirusInstalled,
    FirstVirusInstalled,
    PaidInstalledViruses,
    EquipmentInstalled,
    BreakerInstalled,
    NonAiBreakerInstalled,
    MobileProgramInstalled,
    HostedProgramInstalled,
    HostedMemoryExceeded,
    CreditSpentTurnEnded,
    HardwareInstalled,
    RunnerTrashedHardware,
    PowerAdded,
    FirstAccessTrash,
    FirstPricedAccessTrash,
    AccessTrash,
    GripOrDeckTrash,
    NetOrMeatDamageTrash,
    BypassFromHeap,
    ScoreFromHeap,
    BrokeAtStartFromHeap,
    StartFromHeap,
    BypassedRezzedIce,
    FirstFullOuterBreak,
    ApproachRezzedIce,
    IceBypassed,
    FirstHqSuccess,
    FirstHqOrRdSuccess,
    FirstOperationAccess,
    EncounterAfterRez,
    PredictedAccess,
    FirstTrashableAccess,
    LeftOutsideArchives,
    LeftTrashableCard,
    LeftRdCard,
    PredictionMatched,
    FirstArchivesSuccess,
    HqOrRdEndedWithoutSteal,
    SuccessfulArchives,
    FirstTagEscape,
    FirstResourceAction,
    FirstRootInstall,
    FirstMarkSuccess,
    FirstMarkRunEnded,
    FirstCentralSuccess,
    FirstRdAccessEnded,
    CentralAccessEnded,
    ScoredFromServer,
    StolenFromServer,
    RezzedAgainstThisServer,
    AdvancedFromZero,
    Advanced,
    FirstTag,
    TraceSuccess,
    SuccessfulTraceDuringRun,
    /// First successful run this turn in which a subroutine resolved.
    FirstMatchingSuccess,
    /// The last decision owed by a firing instruction has settled.
    OwnSubroutineResolved,
    /// Score declared, before paying any additional costs or awarding points.
    BeforeScore,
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
    Instruction(Effect, Option<&'static reactions::Reaction>),
    SecretBid(fn(psi::Bids) -> Option<Effect>),
    PublicQuestion(Effect),
    PublicCallback(
        TurnQuestion,
        TriggerCallback,
        Option<fn(&behavior::Context) -> bool>,
    ),
    Site(fn(selection::Site) -> Effect),
    Designated(fn(selection::Site) -> Effect),
    Subject(fn(u32) -> Effect),
    PrintedSubject(fn(u32, PrintId) -> Option<Effect>),
    Printed(fn(PrintId) -> Option<Effect>),
    Callback(TriggerCallback),
}

#[derive(Clone, Copy, Debug)]
enum TriggerCallback {
    ActivateModifiers,
    Dynamic(behavior::Callback),
    RetainForVirus(behavior::Callback),
    Ordered(&'static reactions::Reaction, behavior::Callback),
    Ice(ice::Instruction),
    IfTagged(behavior::Handler),
    Optional(fn() -> behavior::Choice),
    PublicOptional {
        offer: fn() -> behavior::Choice,
        preview: Option<&'static str>,
    },
    Conditional(fn(reactions::ChoiceFacts) -> Option<behavior::Choice>),
    Queue(behavior::BuildSteps),
    OnFace(u8, behavior::BuildSteps),
    TagPayoff(combat::TagPayoff),
    Combat(combat::Instruction),
    Access(combat::Access),
    AddCorpAgendaCounters(i16, behavior::Handler),
    RunnerStartLoss(u8, behavior::Handler),
    Income(economy::Income),
}

impl Body {
    fn callback(self) -> Option<TriggerCallback> {
        match self {
            Self::Callback(callback) => Some(callback),
            Self::PublicCallback(_, callback, _) => Some(callback),
            _ => None,
        }
    }
}

/// Stable semantic identity for a card-owned question that is safe to
/// preview before both seats have passed. No arbitrary trigger is probed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnQuestion {
    AssignServer,
    Draw(u8),
    ReturnToHand,
    TrashForOperation,
    TrashForNetDamage(u8),
    TrashForMeatPerAdvancement,
    TrashForCreditSwing,
    SpendAdvancementForCreditsAndDraw(u8, i16, u8),
    EqualCreditsReward(i16),
    EqualHandsDraw(u8),
    Reward,
    Instruction(Effect),
    SpendPowerToFilterRd(u8, u8),
    HostBadPublicityForCreditsAndDraw(i16, u8),
    SpendVirusForContestedDraw(u8, u8),
    TrashForCreditLoss(i16),
    ScoreAsAssassination,
    RandomTrashToKeep,
    PayToKeep(i16),
    SpendPowerToSabotage(u8, u8),
    RevealTopToGrip,
    RequestExposure,
    SpendPowerForDraw(u8, u8),
    ClicksForDelayedTag(u8, u16),
    FlipForCreditOrDraw,
    TrashForCreditsAndSwap(i16),
}

impl Trigger {
    /// Continuous text can start as an orderable instruction. Consuming the
    /// instruction enables the modifiers without copying them onto a target.
    pub(crate) const fn activate_modifiers(on: Event) -> Self {
        Self::bound(on, TriggerCallback::ActivateModifiers)
    }

    pub fn activates_modifiers(&self) -> bool {
        matches!(
            self.body.callback(),
            Some(TriggerCallback::ActivateModifiers)
        )
    }

    pub(crate) const fn preview(on: Event, key: TurnQuestion, resolve: behavior::Callback) -> Self {
        Self {
            on,
            body: Body::PublicCallback(key, TriggerCallback::Dynamic(resolve), None),
        }
    }

    pub(crate) const fn preview_if(
        on: Event,
        key: TurnQuestion,
        available: fn(&behavior::Context) -> bool,
        resolve: behavior::Callback,
    ) -> Self {
        Self {
            on,
            body: Body::PublicCallback(key, TriggerCallback::Dynamic(resolve), Some(available)),
        }
    }

    /// A conditional benefit can be previewed and declined before it becomes
    /// available. Resolution checks the reaction again after any siblings.
    pub(crate) const fn optional_preview(
        on: Event,
        key: TurnQuestion,
        preview: Option<&'static str>,
        offer: fn() -> behavior::Choice,
    ) -> Self {
        Self {
            on,
            body: Body::PublicCallback(
                key,
                TriggerCallback::PublicOptional { offer, preview },
                None,
            ),
        }
    }

    pub fn preview_guard(&self) -> Option<fn(&behavior::Context) -> bool> {
        match self.body {
            Body::PublicCallback(_, _, guard) => guard,
            _ => None,
        }
    }

    pub fn preview_key(&self) -> Option<TurnQuestion> {
        match self.body {
            Body::PublicCallback(key, _, _) => Some(key),
            Body::PublicQuestion(effect) => Some(TurnQuestion::Instruction(effect)),
            _ => None,
        }
    }

    const fn secret_bid(bind: fn(psi::Bids) -> Option<Effect>) -> Self {
        Self {
            on: Event::SecretBid,
            body: Body::SecretBid(bind),
        }
    }

    /// A choice with public terms can also be offered while passing priority.
    /// This declaration is the trigger itself, so the preview and resolution
    /// cannot point at different instructions.
    pub(crate) const fn question(on: Event, effect: CorpEffect) -> Self {
        Self::question_effect(on, Effect::Corp(effect))
    }

    pub(crate) const fn question_effect(on: Event, effect: Effect) -> Self {
        Self {
            on,
            body: Body::PublicQuestion(effect),
        }
    }

    pub fn at_site(&self, site: selection::Site) -> Option<Effect> {
        match self.body {
            Body::Site(bind) => Some(bind(site)),
            _ => None,
        }
    }

    fn effect(&self, subject: Option<u32>) -> Option<Effect> {
        match self.body {
            Body::Instruction(effect, _) => Some(effect),
            Body::PublicQuestion(effect) => Some(effect),
            Body::Callback(_) | Body::PublicCallback(..) => Some(Effect::Resolve(self.on)),
            Body::Subject(bind) => subject.map(bind),
            Body::Site(_)
            | Body::Designated(_)
            | Body::Printed(_)
            | Body::PrintedSubject(_)
            | Body::SecretBid(_) => None,
        }
    }
}

impl Definition {
    pub fn secret_bid_response(&self, bids: psi::Bids) -> Option<Effect> {
        self.triggers.iter().find_map(|t| match t.body {
            Body::SecretBid(bind) => bind(bids),
            _ => None,
        })
    }

    pub fn recurring_credits(&self) -> Option<bonuses::Balance> {
        self.bonuses.recurring.map(|r| r.amount)
    }

    /// Only the wording can differ. The options and their consequences come
    /// from the same public declaration even when only No is available.
    pub fn preview_choice(&self, event: Event) -> Option<behavior::Choice> {
        let TriggerCallback::PublicOptional { offer, preview } = self.binding(event)? else {
            return None;
        };
        let mut choice = offer();
        if let Some(text) = preview {
            choice.prompt = behavior::Prompt::Message(ability::Text::Key(text));
        }
        Some(choice)
    }

    pub fn callback(
        &self,
        event: Event,
    ) -> Option<impl Fn(&behavior::Context) -> behavior::Decision + use<>> {
        let callback = self.binding(event)?;
        Some(move |ctx: &behavior::Context| match callback {
            TriggerCallback::ActivateModifiers => behavior::Decision::Done,
            TriggerCallback::Dynamic(f)
            | TriggerCallback::RetainForVirus(f)
            | TriggerCallback::Ordered(_, f) => f(ctx),
            TriggerCallback::IfTagged(f) if ctx.stats.tagged => behavior::Decision::Apply(f),
            TriggerCallback::IfTagged(_) => behavior::Decision::Done,
            TriggerCallback::Optional(choose) => behavior::Decision::Choose(choose()),
            TriggerCallback::PublicOptional { offer, .. } if ctx.available => {
                behavior::Decision::Choose(offer())
            }
            TriggerCallback::PublicOptional { .. } => behavior::Decision::Done,
            TriggerCallback::Conditional(choose) => choose(reactions::ChoiceFacts {
                available: ctx.available,
                removable_tags: ctx.stats.removable_tags,
                bad_pub: ctx.stats.bad_pub,
                runner_installed: ctx.stats.runner_installed,
            })
            .map_or(behavior::Decision::Done, behavior::Decision::Choose),
            TriggerCallback::OnFace(face, steps) if ctx.face == face => {
                behavior::Decision::Queue(steps)
            }
            TriggerCallback::OnFace(..) => behavior::Decision::Done,
            TriggerCallback::Queue(steps) => behavior::Decision::Queue(steps),
            TriggerCallback::TagPayoff(rule) => rule.decision(ctx),
            TriggerCallback::Combat(instruction) => instruction.decision(ctx),
            TriggerCallback::Ice(rule) => behavior::Decision::Ice(rule),
            TriggerCallback::Access(instruction) => instruction.decision(ctx),
            TriggerCallback::AddCorpAgendaCounters(_, apply)
            | TriggerCallback::RunnerStartLoss(_, apply) => behavior::Decision::Apply(apply),
            TriggerCallback::Income(rule) => behavior::Decision::Income(rule),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    /// Refund the first action type on which this copy observes the threshold.
    RepeatActionRefund {
        threshold: u8,
        clicks: u8,
    },
    HeldAsHand,
    TrashForDiscount(i16),
    HostsIdentity,
    /// Bad publicity moved from the Corp returns to its pool when the
    /// active host leaves play. Printed bad publicity counters stay inert.
    HostsBadPublicity,
    BuyPower {
        per_credit: u8,
        prefer_draw: bool,
    },
    HostAssets {
        limit: u8,
        allow_restricted: bool,
        allow_agendas: bool,
        discount: i16,
    },
    AccessTrashForPrintedCostInViruses,
    RemoveForTrashPrice,
    DemandIncome(i16),
    RevealIncome(i16),
    NamedTypeIncome(i16),
    TemporaryRezSubtype(&'static str),
    FirstPassOf(&'static [&'static str]),
    PassRezDiscount {
        subtype: &'static str,
        amount: i16,
    },
    ShowGrip,
    /// Trash the declared title outside Archives and earn power for doing so.
    TrashNamedOnAccess(i16),
    NamedRunnerTax(i16),
    NamedRunnerIncome(i16),
    MarkedServerToll(i16),

    OtherAdvanceDiscount {
        threshold: i16,
        discount: i16,
    },
    InstalledTurnStart,
    BreakerStrengthAfterIceDerez(i16),
    PreventFlatlineOnReverse,
    OutermostEncounterTags(u8),
    RemoteAccessCost(i16),
    BlockInstallSubtype(&'static str),
    HeapProgramFaction(&'static str),
    HeapInstallTaxPerPower,
    ResourceTrashTax {
        subtype: &'static str,
        amount: i16,
    },
    RunTax {
        hq: i16,
        remote: i16,
    },
    PreventFirstTagEachRun,
    BlockCorpPointWin,
    AlwaysTagged,
    PreventTagsOnOwnRun,
    TraceStrengthHere(i16),
    IceStrengthHere(i16),
    IceRezDiscountHere(i16),
    IceDiscountPerClick(&'static str),
    RepeatEventTax(i16),
    RevealAccessKind(trace7_catalog::Kind),
    RememberArchivedCopies,
    LockRunnerPool,
    RandomTrashForRootRez,
    HostedCondition,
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
    AssetTrashCostHere(i16),
    TrashPerHosted(i16),
    StealCreditsHere(i16),
    StealClicksHere(u8),
    StealNetHere(u8),
    StealGripHere(u8),
    TrashGrip(u8),
    AdvancementHere(i16),
    NoBypassHere,
    PrefixOnIce(&'static str),
    PrefixOnHost,
    /// Intrinsic to the firing ice. Copying an instruction does not copy this limit.
    SingleRigTrashPerEncounter,
    HostStrength(i16),
    HostStrengthPerPower(i16),
    HostSubtype(&'static str),
    HostedTags(u8),
    RunnerHostedActions,
    BlankMarked,
    PreventBreakMarked,
    NoExposeHere,
    HqOnly,
    RdOnly,
    HqOrRdOnly,
    ExtraAccessForIncome {
        extra: u8,
        per_access: i16,
    },
    VirtualIceAdvancement(i16),
    FirstRootAdvanceIncome(i16),
    BreakFeeHere(i16),
    TaggedBreakIncomeHere(i16),
    AssetSubtype(&'static str),
    TrashRequired,
    ClickRunToll(u8),
    CreditRunToll(i16),
    NoRunHere,
    LoseCreditsOnRunClick,
    StealRequiresCopy,
    CentralOnly,
    RezDiscountAfterAgenda(i16),
    SuppressSuccess,
    LimitOtherAccess,
    StealTaxPerAdvancement(i16),
    SubroutineTraceBonus(i16),
    InstallFaceup,
    AdvanceAtPoints(i16),
    OfferFaceup(trace7_catalog::Kind),
    FirstIceInstallFree,
    IceStrengthOf(&'static str, i16),
    IceStrengthPerVirus(i16),
    BreakerStrengthOf(&'static str, i16),
    PhysicalResourceTax(i16),
    IgnoreFirstTraceLink,
    ReverseTraceDuringRun,
    PsiIncome(i16),
    NoSecretTwo,
    NoRootRezDuringRunnerTurn,
    NoFurtherIceInstalls,
    FirstCoreBonus(u8),
    ResourceInstallTax(i16),
    FirstBasicRunClicks(u8),
    FirstRunnerTurnRunTax(i16),
    ExtraBadPublicity(u8),
    CorpHandPerBadPublicity(i16),
    AllIceStrength(i16),
    IcebreakersOnly,
    ChosenServerReminder(&'static str),
    FirstEncounterStrength(i16),
    RequirementPerCorpCopy(i16),
    IncomePerTraceCredits(i16),
    IceRezDiscountPerAgendaCounter(i16),
    AgendaCounterIncome(i16),
    MeatDamageBonus(u8),
    RequirementPerScoredCopy(i16),
    MaxRunnerHand(i16),
    MaxCorpHand(i16),
    MaxRunnerHandPerPower(i16),
    InstalledTrashCost(i16),
    TrashCostPerFacedownArchive(i16),
    BaseHandFromCredits,
    SharedGoal(i16),
    GoalPerPower(i16),
    CentralRunBeforeRemote,
    OneStealPerTurn,
    OneNonArchivesStealPerTurn,
    InstallDiscarded([trace7_catalog::Kind; 2]),
    CorpClicks(u8),
    RunnerClicks(i16),
    BlockRunnerCurrent,
    TechnologyInstallTax(i16),
    FirstInstallPerPower(i16),
    RunnerDrawLimit(u8),
    LockHeap,
    RunnerPointTax(i16),
    /// Additive to the value of a scored host while attached.
    HostPoints(i16),
    ExtraFirstCorpDraw,
    LockNonBreakerAbilities,
    FirstRunCentralOnly,
    TrashScoreUnlessSuccessfulHq,
    PreventExposure(i16),
    ProtectBreakHere(&'static str),
    HostIceSubtype(&'static str),
    FirstActionRun,
    FirstClickIncome(i16),
    FirstIceDiscountPerTag(i16),
    IceStrengthPerCredits {
        minimum: i16,
        step: i16,
    },
    CannotLower,
    NoBypass,
    MemoryWaivedAtLink(i16),
    MemoryPerPower(i16),
    VirusMemory(i16),
    CaissaMemory(i16),
    UtilityMemory(i16),
    OwnTrashDiscount {
        activation: i16,
        pump: i16,
    },
    BreakDiscountPerHardware(&'static str, i16),
    FilterFirstDraw,
    StealthPump(i16),
    /// Spend one stealth credit followed by the balance from ability funds.
    /// A variable offer buys one strength per credit chosen.
    MixedStealthPump {
        fixed: Option<(i16, i16)>,
    },
    PayForCentralAccess {
        hq: i16,
        rd: i16,
    },
    OtherRootAccess,
    /// Replace a breach after success without changing the attacked server.
    BreachInstead {
        from: Central,
        to: Central,
        extra: u8,
    },
    RecycleTrashed,
    ReplaceSabotage(u8),
    TrashOnSabotage,
    ReplaceRevealTrash(u8),
    TrashBudget,
    RemoteLimit(u8),
    RemoteOnly,
    RunCredits,
    DiscountAfterHq(i16),
    CompanionReward,
    InstalledSpendReward,
    RunHardwareSpendReward,
    CompanionCredits {
        spend: CompanionSpend,
        upkeep: i16,
    },
    RevealFromRd,
    NextClickOnClickBreak(u8),
    HqIceDiscount(i16),
    LinkDiscount(i16),
    IcebreakerDiscount(i16),
    TrashToAccessTrashDraw(u8),
    RunEventPumpDiscount(i16),
    EventDiscount(i16),
    MaxHand(i16),
    ChooseFiringOrder,
    MaxHandWhileTagged(i16),
    ProtectCybernetics,
    Link(i16),
    BasicDraw(u8),
    RepeatGenetics,
    StealTax(i16),
    FirstDoubleDiscount,
    DoubleEventDiscount,
    BlankOpponentIdentity,
    BlankIdentitiesWhileResolving,
    BlankUniqueNonRegion,
    PlayTax(i16),
    ResourceTrashCredits(i16),
    SelfTrashTaxAtThreat {
        threat: i16,
        amount: i16,
    },
    AgendaRequirement(i16),
    RefundLostClicks(u8),
    PoolEmptyReward(i16),
    LastResourceOnly,
    ProtectEquipment,
    ProtectOtherResources,
    AttachToBreaker,
    AttachToNonAiBreaker,
    GrantsAi,
    HostRetainsBoost,
    HostTurnPump,
    PrefixOnFirstEncounter,
    ProtectFromGrip,
    ProtectHardwareFor(i16),
    CorpLossReward(i16),
    SharesViruses,
    AdvanceUnrezzedOnly,
    AdvanceRezzedOnly,
    FirstHardwareOrProgramDiscount(i16),
    MemoryPerPoint,
    HandPerPoint,
    HandPerTag,
    OpenGripWhileTagged,
    HandPerCopy(i16),
    AdvancementAtVirus {
        count: i16,
        bonus: i16,
    },
    Memory(i16),
    FirstBreachHq(u8),
    /// Host the non-agenda being accessed faceup, only when empty.
    HostAccess(i16),
    IceRezTax(i16),
    IceFeePerSub {
        at_least: i16,
    },
    OuterIceTax(i16),
    FirstIceRezTax(i16),
    IceSubtypeRezTax(Class, i16),
    RemoveOnUninstall,
    TurnDownOnTrash,
    ExtraBreach(Target, u8),
    RunLongStrength,
    RetainFirstBoost,
    PreventDamageCosts,
    PreventNetDamageCosts,
    ChooseDamage,
    ChooseFirstNet,
    RemoveBeforeHeap,
    ProgramDiscount(i16),
    FromHeapDiscount(i16),
    InstallForVirus(i16),
    FirstActionRunTrashDiscount(i16),
    FirstProgramDiscount(i16),
    SuccessfulRunDiscount(i16),
    FirstDraw(u8),
    HostIce,
    CopyHostedBreakers,
    SuppressHost,
    SuppressHosted,
    FrontPrint(&'static str),
    ReplacesForfeit,
    HostGrantsSubtype(Class),
    HostServerRezTax(i16),
    BreakAtDesignation(&'static str),
    HostRezzedIce,
    TrashHostAtStrength(i16),
    TrashHostAtViruses(i16),
    CannotHost,
    BreakWithCredits(i16),
    BreakWithGrip,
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
    /// Place agenda counters when scoring. A fixed threshold is distinct
    /// from the modified advancement requirement used for dividends.
    AgendaPerExcess {
        rate: i16,
        threshold: Option<i16>,
    },
    CannotScoreOnInstallTurn,
    BlockFastScore,
    DesignatedInstallTax(i16),
    OneRunPerServer,
    OnlyFracter,
    /// Printed subtypes switch while effective advancement is odd.
    MirrorIceSubtypes,
    OddSubtype {
        from: &'static str,
        to: &'static str,
    },
    BreakRequiresInstalled(&'static str),
    ImmuneToTrash,
    /// Remains faceup and installed, and cannot be accessed.
    FixedInstallation,
    VirtualResourcesOnly,
    FirstEncounterSubtype(Class),
    TagActionCosts {
        remove_surcharge: i16,
        reverse_trash_discount: i16,
    },
    CannotRunnerTrash,
    SuccessfulBreakDiscount(i16),
    AccessTrashWithGrip(u8),
    /// The optional grip cost remains payable even if the accessed card
    /// cannot be trashed. It never removes the prohibition itself.
    PayUnderTrashProhibition,
    AccessTrashWithVirus,
    StealthTrashForPower,
    ManualPump(crate::ice::Interface),
    ManualBreak(crate::ice::Interface),
    BoostAndBreak {
        fixed: Option<(i16, i16)>,
    },
    PumpWithHostedCopy,
    MandatoryTrashFirstRd,
    FreeAccessTrash {
        first_hq: bool,
    },
    TrackProgramUse,
}

const fn on_print(on: Event, bind: fn(PrintId) -> Option<Effect>) -> Trigger {
    Trigger {
        on,
        body: Body::Printed(bind),
    }
}

const fn on_printed_subject(on: Event, bind: fn(u32, PrintId) -> Option<Effect>) -> Trigger {
    Trigger {
        on,
        body: Body::PrintedSubject(bind),
    }
}

/// Capture the source's server when an instruction is earned. It can
/// already have left the installed area by the time it resolves.
const fn on_site(on: Event, bind: fn(selection::Site) -> Effect) -> Trigger {
    Trigger {
        on,
        body: Body::Site(bind),
    }
}

/// The server chosen by this source can differ from where it is installed.
const fn on_designated(on: Event, bind: fn(selection::Site) -> Effect) -> Trigger {
    Trigger {
        on,
        body: Body::Designated(bind),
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
        body: Body::Instruction(effect, None),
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
        let playable = !d.play.is_empty() || d.after_payment.is_some() || d.variable_play_cost();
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
