//! Public timing for a simultaneous order. Many card instructions can share
//! a window even when their eligibility or individual consequences differ.
use crate::Event;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrderWindow {
    TurnStart,
    AfterMandatoryDraw,
    ApproachIce,
    Encounter,
    EncounterEnd,
    PassIce,
    PassAllIce,
    Break,
    FullBreak,
    BeforeDamage,
    Damage,
    TurnEnd,
    RunStart,
    WouldEndRun,
    Action,
    ActionEnd,
    RunEnd,
    NoCredits,
    NoGrip,
    FirstCorpIncome,
    MemoryFull,
    BeforeTag,
    Tag,
    BadPub,
    Purge,
    AccessTrash,
    RemoveTag,
    Trash,
    Played,
    Install,
    Advance,
    Score,
    Steal,
    Rez,
    Derez,
    Breach,
    CleanBreach,
    UsedHardware,
    SpendStealth,
    SpendOutside,
    SpendInstalled,
    Empty,
    AccessCount,
    ArchivesFlipped,
    AccessEnd,
    BeforeArchivesAccess,
    Access,
    AvoidedTag,
    Forfeit,
    Success,
    SuccessfulTrace,
    SecretBid,
    Draw,
    CardDrawn,
}

impl OrderWindow {
    /// Stable protocol identifier, independent of language or prompt wording.
    pub const fn key(self) -> &'static str {
        match self {
            Self::TurnStart => "turnStart",
            Self::AfterMandatoryDraw => "afterMandatoryDraw",
            Self::ApproachIce => "approachIce",
            Self::Encounter => "encounter",
            Self::EncounterEnd => "encounterEnd",
            Self::PassIce => "passIce",
            Self::PassAllIce => "passAllIce",
            Self::Break => "break",
            Self::FullBreak => "fullBreak",
            Self::BeforeDamage => "beforeDamage",
            Self::Damage => "damage",
            Self::TurnEnd => "turnEnd",
            Self::RunStart => "runStart",
            Self::WouldEndRun => "wouldEndRun",
            Self::Action => "action",
            Self::ActionEnd => "actionEnd",
            Self::RunEnd => "runEnd",
            Self::NoCredits => "noCredits",
            Self::NoGrip => "noGrip",
            Self::FirstCorpIncome => "firstCorpIncome",
            Self::MemoryFull => "memoryFull",
            Self::BeforeTag => "beforeTag",
            Self::Tag => "tag",
            Self::BadPub => "badPub",
            Self::Purge => "purge",
            Self::AccessTrash => "accessTrash",
            Self::RemoveTag => "removeTag",
            Self::Trash => "trash",
            Self::Played => "played",
            Self::Install => "install",
            Self::Advance => "advance",
            Self::Score => "score",
            Self::Steal => "steal",
            Self::Rez => "rez",
            Self::Derez => "derez",
            Self::Breach => "breach",
            Self::CleanBreach => "cleanBreach",
            Self::UsedHardware => "usedHardware",
            Self::SpendStealth => "spendStealth",
            Self::SpendOutside => "spendOutside",
            Self::SpendInstalled => "spendInstalled",
            Self::Empty => "empty",
            Self::AccessCount => "accessCount",
            Self::ArchivesFlipped => "archivesFlipped",
            Self::AccessEnd => "accessEnd",
            Self::BeforeArchivesAccess => "beforeArchivesAccess",
            Self::Access => "access",
            Self::AvoidedTag => "avoidedTag",
            Self::Forfeit => "forfeit",
            Self::Success => "success",
            Self::SuccessfulTrace => "successfulTrace",
            Self::SecretBid => "secretBid",
            Self::Draw => "draw",
            Self::CardDrawn => "cardDrawn",
        }
    }

    pub(crate) fn runner(event: Event, window: Event) -> Option<Self> {
        use Event::*;
        if matches!(event, CorpCardDrawn | RunnerCardDrawn) {
            return Some(Self::CardDrawn);
        }
        Some(match window {
            TurnStarted | OpponentTurnStarted => Self::TurnStart,
            ApproachRezzedIce | ApproachUnrezzedIce => Self::ApproachIce,
            EncounterFromHeap
            | EncounteredIce
            | OwnEncounter
            | OwnFirstEncounter
            | FirstEncounterThisRun
            | EncounterAfterRez
            | HostEncountered => Self::Encounter,
            PassedIce => Self::PassIce,
            FirstHostBreak => Self::Break,
            FullBreak
            | FirstFullBreak
            | FullBreakObserved
            | FirstFullBreakObserved
            | FirstFullOuterBreak
            | OwnFirstMatchingBreak => Self::FullBreak,
            BeforeNetDamage => Self::BeforeDamage,
            FirstCore | GeneticsDamage => Self::Damage,
            DiscardEnded
            | DelayedTurnEnd
            | InstallationTurnEnded
            | CreditSpentTurnEnded
            | ThreeSuccessesFromHeap
            | TurnEndedAfterTrash => Self::TurnEnd,
            RunStarted | FirstRunStarted | FirstRdRun => Self::RunStart,
            WouldEndRun => Self::WouldEndRun,
            FirstResourceAction => Self::Action,
            RunnerActionPhaseEnded => Self::ActionEnd,
            UnsuccessfulRunEnded => Self::RunEnd,
            RunnerPoolEmptied => Self::NoCredits,
            GripEmptied => Self::NoGrip,
            FirstCorpIncome => Self::FirstCorpIncome,
            MemoryFull => Self::MemoryFull,
            BeforeTag => Self::BeforeTag,
            RunnerTagged | WhileTagged => Self::Tag,
            BadPublicity => Self::BadPub,
            Purged => Self::Purge,
            AccessTrash | FirstAccessTrash | FirstPricedAccessTrash => Self::AccessTrash,
            RunnerRemovedTag | FirstTagEscape => Self::RemoveTag,
            GripOrDeckTrash
            | NetOrMeatDamageTrash
            | FirstGripOrStackTrash
            | PaidTrash
            | FirstEquipmentTrashed
            | FirstRigTrash
            | FirstTrashedOwn
            | FirstEventTrashed
            | RunnerTrashedHardware
            | RunnerTrashedCorp
            | CorpTrashedDuringCentralRun
            | InstalledCorpTrashed
            | FirstCentralAccessTrash
            | FirstCorpCardTrashedByRunner
            | InstalledProgramTrashed => Self::Trash,
            FirstEventPlayed | FirstRunEventPlayed => Self::Played,
            Installed
            | InstalledSelfFromHeap
            | RunnerCardInstalled
            | NonzeroCostInstall
            | ZeroCreditInstall
            | SponsoredInstall
            | VirusInstalled
            | FirstRunnerInstall
            | FirstVirusInstalled
            | HostedProgramInstalled
            | HostedCardInstalled
            | HostedAiAfterInstall
            | EquipmentInstalled
            | MobileProgramInstalled
            | BreakerInstalled
            | NonAiBreakerInstalled
            | FirstHardwareInstalled
            | HardwareInstalled
            | GripHardwareInstalled
            | FirstGripProgramInstalled
            | FirstProgramInstalled
            | HeapInstalled
            | RemoteCreated
            | FirstRootInstall => Self::Install,
            Scored | ScoreFromHeap => Self::Score,
            Stolen => Self::Steal,
            IceRezzed | FirstIceRezzed | ChosenIceRezzed | HostRezzed | RootRezzed => Self::Rez,
            HostDerezzed => Self::Derez,
            RdBreach | HqBreach => Self::Breach,
            CleanBreach => Self::CleanBreach,
            FirstRunHardwareUse => Self::UsedHardware,
            FirstStealthSpend => Self::SpendStealth,
            FirstInstalledSpend | FirstCompanion => Self::SpendInstalled,
            Emptied => Self::Empty,
            HqAccessCount | RdAccessCount | RdMultiAccess => Self::AccessCount,
            ArchivesFlipped => Self::ArchivesFlipped,
            LeftOutsideArchives | LeftTrashableCard | LeftRdCard => Self::AccessEnd,
            BeforeArchivesAccess => Self::BeforeArchivesAccess,
            AgendaAccessed | DelayedAgendaAccess => Self::Access,
            _ => return None,
        })
    }

    pub fn corp(event: Event, window: Event) -> Option<Self> {
        use Event::*;
        // Each per-card reaction addresses its own copy. A batch reaction
        // instead addresses the draw itself, even when ordered together.
        if matches!(event, CorpCardDrawn | RunnerCardDrawn) {
            return Some(Self::CardDrawn);
        }
        Some(match window {
            TurnStarted | OpponentTurnStarted => Self::TurnStart,
            AfterMandatoryDraw => Self::AfterMandatoryDraw,
            ApproachIce => Self::ApproachIce,
            FullBreak | FullBreakHere => Self::FullBreak,
            NextEncounterUnbroken => Self::EncounterEnd,
            BeforeNetDamage => Self::BeforeDamage,
            RunnerRemovedTag => Self::RemoveTag,
            RunnerTagged => Self::Tag,
            PassedIce if event == PassedAllIceHere => Self::PassAllIce,
            PassedIce => Self::PassIce,
            PassedAllIceHere => Self::PassAllIce,
            Accessed | AgendaAccessed => Self::Access,
            TagAvoided => Self::AvoidedTag,
            OutsideSpent => Self::SpendOutside,
            CorpCardTrashedByRunner => Self::Trash,
            CorpInstalled => Self::Install,
            Advanced => Self::Advance,
            Scored => Self::Score,
            Forfeited => Self::Forfeit,
            Rezzed => Self::Rez,
            FirstAgenda | StolenFromServer | Stolen => Self::Steal,
            TurnEnded | DiscardEnded | ScoredTurnEnded => Self::TurnEnd,
            Purged => Self::Purge,
            SuccessfulRun => Self::Success,
            RunStarted => Self::RunStart,
            SuccessfulTrace => Self::SuccessfulTrace,
            SecretBid => Self::SecretBid,
            FirstCorpDraw | FirstRunnerDraw | CorpCardDrawn | RunnerCardDrawn => Self::Draw,
            _ => return None,
        })
    }
}
