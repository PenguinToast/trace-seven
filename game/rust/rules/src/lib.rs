//! Game rules and the private position. Each card's text lives in the card
//! registry. Rules consume typed instructions and never dispatch by print.
#[cfg(test)]
#[macro_use]
#[path = "../../rulings.rs"]
mod rulings;
pub use trace7_cards as cards;
mod abilities;
#[cfg(test)]
mod access;
mod activity;
pub use activity::{
    Activity, AdditionalRez, BreakActivation, Cause, ClickChange, CounterKind, CounterPurpose,
    DamageType, EventId, EventRef, ForcedPrompt, JournalEntry, Location, ModifierChange,
    Occurrence, Origin, PaymentReason, Pool, Receipt, Rule, ScoreExit, ShuffleBatch, Source,
    TagPurpose, Transaction, WagerGuess,
};
mod behavior;
mod bonus;
pub mod corp;
mod current;
mod disclosure;
mod eligibility;
pub mod heist;
mod held;
mod install_plan;
mod interchangeable;
mod lockdown;
pub mod mission;
mod outcome;
pub use outcome::{Finish, Outcome};
mod resolution;
mod result;
pub use result::GameResult;
pub mod pay;
pub mod play;
pub mod prevention;
pub mod priority;
pub mod puzzle;
pub mod run;
pub mod runner;
pub use runner::resource;
pub mod setup;
mod state;
mod tags;
pub use state::{RecoveryStop, printed_play_clicks};
mod triggers;
pub use triggers::{InstructionId, OrderWindow, TriggerPlan};
pub mod psi;
mod start;
pub use start::Question as StartQuestion;
pub mod terms;
pub mod trace;
mod turn_pass;
mod turns;
pub use terms::{ActionTerms, BoundTarget, ClickTarget, ClickTerms, GripFollow, GripPump};
#[cfg(feature = "test-fixtures")]
pub use turns::DecisionSnapshot;
pub use turns::{DecisionMode, DecisionPoint, DecisionSelection};
pub mod observation;
pub mod visibility;

// The unit fixtures build private game states and verify both resulting
// wire projections. Compile the adapter only in the test harness.
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
#[path = "../../view/src/view/mod.rs"]
pub mod view;
pub use corp::Replacement;
pub mod corp_extra;
pub mod effects;
#[cfg(test)]
pub(crate) mod test_support;
use serde::{Deserialize, Serialize};
pub use trace7_cards::{Effect, Event, definition};
pub use trace7_catalog::{
    CURRENT_CARD_POOL, Card, Kind, LAST_UNVERSIONED_POOL, PrintId, Side, card, id,
};
use trace7_chance::Chance;
use trace7_entropy::Handles;
pub type Uid = u32;

mod installation;
pub use installation::InstallationId;

pub type Result<T> = std::result::Result<T, &'static str>;

/// Keep the full counter totals in state. Only the derived signed stat
/// is bounded, after combining the base value, modifiers and penalties.
fn bounded_stat(value: i32) -> i16 {
    value.clamp(i16::MIN.into(), i16::MAX.into()) as i16
}

/// Edition written on exported solution lines. Existing recordings retain
/// their metadata, while any game being played uses the current rules.
pub const CURRENT_TIMING: u8 = 13;

// Most copies are in a deck or hand. Omit inactive counters and flags
// without changing named-field compatibility for individual cards.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    value == &T::default()
}

/// A counter emptied in play is still present. Removing a counter type or
/// moving the card clears the marker. Unused cards omit this entire field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct EmptyCounters {
    #[serde(skip_serializing_if = "is_default")]
    advancement: bool,
    #[serde(skip_serializing_if = "is_default")]
    agenda: bool,
    #[serde(skip_serializing_if = "is_default")]
    publicity: bool,
    #[serde(skip_serializing_if = "is_default")]
    credits: bool,
    #[serde(skip_serializing_if = "is_default")]
    power: bool,
    #[serde(skip_serializing_if = "is_default")]
    virus: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    #[serde(default, skip_serializing_if = "is_default")]
    pub created: bool,
    pub uid: Uid,
    pub id: PrintId,
    pub handle: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_value: Option<i16>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) hosted_points: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub host: Option<Uid>,
    /// Set by attaching a resolving card to a host. Storing a card,
    /// even faceup, never activates its condition text.
    #[serde(default, skip_serializing_if = "is_default")]
    condition: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub runner_seen: bool,
    /// Zero denotes the printed front. Additional faces follow catalog order.
    #[serde(default, skip_serializing_if = "is_default")]
    pub face: u8,
    #[serde(default, skip_serializing_if = "is_default")]
    pub rezzed: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub faceup: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub advancement: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub scored_advancement: i16,
    /// Excess above the modified requirement at score time. A preceding
    /// reaction can change that requirement before this ability resolves.
    #[serde(default, skip_serializing_if = "is_default")]
    pub scored_excess: i16,
    /// Set by an actual score ability, including replayed score text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scored_turn: Option<u32>,
    #[serde(default, skip_serializing_if = "is_default")]
    empty: EmptyCounters,
    #[serde(default, skip_serializing_if = "is_default")]
    pub credit_spent: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub agenda: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub publicity: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub credits: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub power: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub virus: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub installed: u32,
    // A turn number and a public handle can both survive a heap reinstall.
    #[serde(default, skip_serializing_if = "is_default")]
    incarnation: u32,
    /// A click advance differs from placing or moving counters by card effect.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) advanced: u32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub used: Option<u32>,
    /// Independent from a paid or optional ability on the same copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_advanced: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub identity: Piece,
    pub hand: Vec<Piece>,
    pub deck: Vec<Piece>,
    pub scored: Vec<Piece>,
    pub discard: Vec<Piece>,
    #[serde(default)]
    pub resolving: Vec<Piece>,
    pub credits: i16,
    pub clicks: u8,
    /// Losses due after this player's next start window, independent of
    /// modifiers to the number of clicks granted at the start of a turn.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) start_loss: u8,
    #[serde(default)]
    pub removed: Vec<Piece>,
    pub tags: u16,
    pub points: i16,
    pub core: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub root: Vec<Piece>,
    pub ice: Vec<Piece>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Mulligan,
    Start,
    Response,
    Action,
    End,
    Discard,
    Choice,
    Runner,
    Run,
    Replace,
    Finished,
    RaidPayout,
}

/// Declining an optional discount is a distinct choice, even on the same target.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TrashRate {
    Minimum,
    Full,
}

impl Action {
    pub fn trash(uid: Uid) -> Self {
        Self::Trash {
            uid,
            rate: TrashRate::Minimum,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Bid(i16),
    Deposit(i16),
    Keep,
    Mulligan,
    Continue,
    EndTurn,
    Credit,
    Draw,
    Discard(Uid),
    Play {
        uid: Uid,
        cost: i16,
    },
    Install {
        uid: Uid,
        server: Option<String>,
        cost: i16,
    },
    Rez {
        uid: Uid,
        cost: i16,
    },
    Advance(Uid),
    Score(Uid),
    Trash {
        uid: Uid,
        rate: TrashRate,
    },
    Ability {
        uid: Uid,
        /// Stable ID on the source's effective print, independent of display order.
        index: usize,
    },
    Run(String),
    RemoveTag,
    Purge,
    Select(Uid),
    CorpChoice(corp_extra::orders::Choice),
    Name(PrintId),
    Answer(bool),
    Both(bool),
    Runner(runner::Choice),
    Encounter(run::Choice),
    Funding(i16),
    Prevent(usize),
    RaidPayout(trace7_heist::Payload),
}

/// A public declaration keeps its original handle, even after the source
/// moves to a private zone. Only an installation can be a specific target.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ScoreLock {
    pub target: Option<Uid>,
    pub declaration: Option<Source>,
    pub scope: ScoreScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreScope {
    Score,
    ScoreAndRez,
    ScoreAndRezUntilCorp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Game {
    /// Transient facts belong to the action record, never to a checkpoint.
    #[serde(skip)]
    activity: Option<Activity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heist: Option<heist::Raid>,
    pub corp: Player,
    pub runner: Player,
    pub rig: Vec<Piece>,
    /// Faceup hosted cards that are neither installed nor in a discard pile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosted: Vec<Piece>,
    pub servers: Vec<Server>,
    pub side: Side,
    pub active: Side,
    pub turn: u32,
    pub serial: u32,
    pub phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<Box<Replacement>>,
    pub run: Option<run::Run>,
    pub runner_pending: Option<runner::Pending>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<mission::Mission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<puzzle::Objective>,
    pub goal: i16,
    /// The winning seat only. Use result() and is_finished() for draws.
    pub winner: Option<Side>,
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Box<Outcome>>,
    // Score-area transfers update both totals before testing either win.
    #[serde(skip)]
    crossings: [Option<Box<Outcome>>; 2],
    #[serde(default, getter = "Game::checkpoint_runner")]
    pub runner_state: runner::State,
    /// Once per game per title. The associated steal restriction ends with the turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) protected_titles: Vec<(PrintId, u32)>,
    /// Persistent choices are attached to a physical scored copy, not a title.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen_servers: Vec<(Uid, String)>,
    /// Sources of first subroutines, in order of activation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) prefix_order: Vec<Uid>,
    /// A rez declaration links physical cards, never their printed titles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rez_marks: Vec<(Uid, Uid)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ice_types: Vec<(Uid, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staged_archives: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named_cards: Vec<(Uid, PrintId)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_type: Option<Kind>,
    /// Only effects still waiting for the end of this turn.
    #[serde(
        default,
        getter = "Game::checkpoint_derezzes",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub deferred_derezzes: Vec<corp::temporary::DelayedDerez>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub score_locks: Vec<ScoreLock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) repeats: Option<Vec<corp::history::Repeat>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) repeat_spend: Vec<corp::history::Spend>,
    pub operation_played: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) operation_window: bool,
    /// Reevaluate each declared boost independently against the source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) power_boosts: Vec<installation::PowerBoost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) revealed_access: Option<Uid>,
    #[serde(default)]
    pub(crate) distinct_action_from: Option<Source>,
    pub secret_server: Option<cards::Central>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_face: Option<u8>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub installed_hq: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub installed_roots: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) advanced_roots: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub removed_tag: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub agenda_op_credit: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) corp_income: bool,
    #[serde(default)]
    pub(crate) observed: observation::events::History,
    #[serde(default, skip_serializing_if = "is_default")]
    pub installed_ice: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub added_archives: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) blocked_breaks: Vec<cards::Class>,
    #[serde(default)]
    pub manual_windows: [bool; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_timing: Option<run::Timing>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub manual_funding: [bool; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funding: Option<Box<pay::Pending>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prevention: Option<Box<prevention::Pending>>,
    pub bad_pub: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<current::Active>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) drew_corp: bool,
    /// Per-card adjustment already included in runner.points. Keep it only
    /// while a rezzed source can affect the current score.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) runner_point_tax: Option<i16>,
    /// Handle range of the first draw batch while a printed draw modifier
    /// was active. Cards moved out of HQ lose membership on rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) draw_batch: Option<std::ops::Range<u64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) draw_replacements: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_double: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) played_mandate: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) play_rewards: Vec<PrintId>,
    #[serde(default)]
    pub scored_points: i16,
    #[serde(default)]
    pub received_tag: bool,
    #[serde(default)]
    pub next_clicks: i16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub printed_ice_locks: Vec<Source>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub advance_blocked: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub skip_discard: bool,
    pub ran: run::Visits,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_clock: Option<run::RunOwner>,
    pub breached: Vec<String>,
    pub successful: run::Visits,
    #[serde(default, skip_serializing_if = "run::Visits::is_empty")]
    pub successful_servers_last_turn: run::Visits,
    pub successful_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub ran_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stolen_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub acted: bool,
    /// The action is paid for, but its nested instructions still count as
    /// being played in the same action until priority returns.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) first_action_open: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub traced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_run: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) advancement_blocked: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessed_turn: Option<u32>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub scored_this_turn: bool,
    #[serde(default)]
    pub(crate) scored_older_agenda: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stolen_points: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub last_stolen_points: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub central_extra_access: u16,
    pub stolen_this_turn: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) stolen_outside_archives: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub purged: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub trashed_corp_this_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub trashed_corp_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub interference_last_turn: bool,
    #[serde(skip)]
    pub chance: Option<Chance>,
    pub random_index: u64,
    /// Monotonic within a line of play. Unlike the random cursor this only
    /// changes when a player can learn previously hidden information.
    #[serde(default, skip_serializing_if = "is_default")]
    disclosure: u64,
    /// The already identified card in the current selection. Never a
    /// persistent exception for a copy returned to a deck.
    #[serde(skip)]
    known_pick: Option<Uid>,
    /// One imported command can require a fresh private hand handle
    /// before the rest of the searched pile gets its own handles.
    #[serde(skip)]
    staged_allocation: Option<Uid>,
    /// A verified historical decision that automation must leave open.
    #[serde(skip)]
    recovery_stop: Option<RecoveryStop>,
    #[serde(skip)]
    handles: std::sync::Arc<Handles>,
    next_handle: u64,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    next_row: u64,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    next_instruction: u64,
    pub generation: u64,
    pub next_remote: u16,
    pub prompt: Option<effects::Prompt>,
    pub formats: [String; 2],
    /// Only a room announces a restriction for both decks. A solo match
    /// can have the same two registration labels without that restriction.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) announced: bool,
    pub pool_version: u8,
    queue: resolution::Stack,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_order: Option<Box<triggers::History>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runner_turn_order: Option<Box<triggers::History>>,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    turn_passes: turn_pass::Passes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    response_pass: Option<Box<turn_pass::ResponsePass>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    corp_response_pass: Option<Box<turn_pass::CorpResponse>>,
    #[serde(default, skip_serializing_if = "is_default")]
    start_interrupted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_smart: Option<[bool; 2]>,
    /// Private permission to reuse a decline in this seat's break plan.
    /// Neither eligibility nor action terms depend on this preference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encounter_smart: Option<[bool; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_answer: Option<Box<start::Answer>>,
    #[serde(default)]
    combined: bool,
    #[serde(default)]
    pub selected: Vec<Uid>,
    /// The first half of a simultaneous exchange remains in its origin zone
    /// until the corresponding cards have also been chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) exchange: Vec<Uid>,
    /// Public reveals to be recorded with this decision.
    #[serde(default)]
    pub revealed: Vec<PrintId>,
    /// A card leaving HQ loses its handle, even on returning to HQ.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    awaiting_cycle: Vec<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    corp_revealed: Option<u32>,
    /// Last Archives breach this turn. Keep the handle at disclosure, never
    /// a physical UID that could follow the card back into a hidden zone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    archives_revealed: Vec<(PrintId, u64)>,
    /// Private transcript observations indexed by viewer, not pile owner.
    /// The side in each observation identifies the pile (R&D or stack).
    #[serde(default, skip_serializing_if = "is_default")]
    pub looks: [Vec<(Side, PrintId)>; 2],
}

#[derive(Clone, Debug)]
pub struct Deck {
    pub identity: PrintId,
    pub format: String,
    pub copies: Vec<PrintId>,
}
