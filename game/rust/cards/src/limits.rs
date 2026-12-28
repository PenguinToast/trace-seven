//! Public once-per-turn indicators. A card names the fact it tracks, so
//! changing its instructions or trigger order cannot change its display.
#[derive(Clone, Copy, Debug)]
pub struct TurnLimit {
    pub label: &'static str,
    pub usage: Usage,
    turns: Turns,
}

#[derive(Clone, Copy, Debug)]
enum Turns {
    Either,
    Owner,
    Opponent,
}

impl TurnLimit {
    pub const fn new(label: &'static str, usage: Usage) -> Self {
        Self {
            label,
            usage,
            turns: Turns::Either,
        }
    }

    pub fn visible(&self, owner: trace7_catalog::Side, active: trace7_catalog::Side) -> bool {
        match self.turns {
            Turns::Either => true,
            Turns::Owner => owner == active,
            Turns::Opponent => owner != active,
        }
    }

    pub const fn on_opponent_turn(mut self) -> Self {
        self.turns = Turns::Opponent;
        self
    }

    pub const fn on_owner_turn(mut self) -> Self {
        self.turns = Turns::Owner;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Usage {
    CorpReveal,
    /// A system can spend an ordinal even while its card is offline.
    System,
    ServerAssignment,
    BrokenOuter,
    Encounter,
    /// The individual copy, including optional abilities spent on acceptance.
    Source,
    /// A scored ability stays visible on the turn of its final use.
    AgendaCounter,
    RootInstall,
    InstalledSource,
    FirstAdvancement,
    FirstAgenda,
    HardwareDuringRun,
    Tag,
    CoreDamage,
    FactionTrash,
    StealOrTrash,
    Equipped,
    Purge,
    SuccessfulRun,
    SuccessfulCentral,
    SuccessfulServer(&'static str),
    SuccessfulMark,
    SuccessfulAfterSubroutine,
    AccessTrash,
    InstalledVirus,
    MarkRunEnded,
    InstalledSpend,
    RunStarted,
    RootInstalled,
    ResourceAction,
    DoubleOperation,
    OperationOnReverse,
    Run(&'static str),
    Breach(&'static str),
    ProgramInstall,
    HardwareInstall,
    FirstWeakBreak,
    Companion,
    TagRemoved,
    AgendaOpCredit,
    GripOrStackTrash,
    RunnerDraw,
    ClickGainedDuringRun,
    BasicDraw,
    EventPlayed,
    RunEventPlayed,
    Success(&'static str),
    EventTrashed,
    CorpCardTrashedByRunner,
    InstalledCorpCardTrashedByRunner,
}
