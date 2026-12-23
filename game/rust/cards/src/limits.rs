//! Public once-per-turn indicators. A card names the fact it tracks, so
//! changing its instructions or trigger order cannot change its display.
#[derive(Clone, Copy, Debug)]
pub struct TurnLimit {
    pub label: &'static str,
    pub usage: Usage,
    pub owner_turn_only: bool,
}

impl TurnLimit {
    pub const fn new(label: &'static str, usage: Usage) -> Self {
        Self {
            label,
            usage,
            owner_turn_only: false,
        }
    }

    pub const fn on_owner_turn(mut self) -> Self {
        self.owner_turn_only = true;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Usage {
    /// The individual copy, including optional abilities spent on acceptance.
    Source,
    Tag,
    CoreDamage,
    StealOrTrash,
    Purge,
    SuccessfulRun,
    RunStarted,
    DoubleOperation,
    Run(&'static str),
    Breach(&'static str),
    ProgramInstall,
    GripOrStackTrash,
    RunnerDraw,
    BasicDraw,
    EventPlayed,
    EventTrashed,
    CorpCardTrashedByRunner,
}
