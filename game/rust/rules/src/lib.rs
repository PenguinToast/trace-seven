//! Game rules and the private position. Each card's text lives in the card
//! registry. Rules consume typed instructions and never dispatch by print.
pub use trace7_cards as cards;
#[cfg(test)]
mod access;
mod activity;
pub use activity::{
    Activity, Cause, CounterKind, DamageType, JournalEntry, Location, Occurrence, Origin, Pool,
    Rule, ScoreExit, Source, Transaction,
};
mod behavior;
mod bonus;
mod corp;
mod current;
mod eligibility;
pub mod heist;
mod held;
mod lockdown;
pub mod mission;
pub mod pay;
mod prevention;
pub mod priority;
pub mod puzzle;
pub mod run;
pub mod runner;
pub use runner::resource;
pub mod setup;
mod state;
mod triggers;
pub use triggers::TriggerPlan;
mod psi;
mod start;
mod trace;
mod turn_pass;
mod turns;
pub mod view;
pub use corp::Replacement;
pub mod corp_extra;
pub mod effects;
#[cfg(test)]
pub(crate) mod test_support;
use serde::{Deserialize, Serialize};
pub use trace7_cards::{Effect, Event, definition};
pub use trace7_catalog::{Card, Kind, PrintId, Side, card, id};
use trace7_chance::Chance;
pub type Uid = u32;
pub type Result<T> = std::result::Result<T, &'static str>;

// Most copies are in a deck or hand. Omit inactive counters and flags
// without changing named-field compatibility for individual cards.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    value == &T::default()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Piece {
    #[serde(default, skip_serializing_if = "is_default")]
    pub created: bool,
    pub uid: Uid,
    pub id: PrintId,
    pub handle: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_value: Option<i16>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub host: Option<Uid>,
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
    /// Set by an actual score ability, including replayed score text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scored_turn: Option<u32>,
    /// Spending the last counter leaves a public zero until the card moves.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) advancement_spent: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) credit_spent: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) empty_credit_counter: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) power_spent: bool,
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
    /// A click advance differs from placing or moving counters by card effect.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) advanced: u32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub cannot_score: Option<u32>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub used: Option<u32>,
    /// Independent from a paid or optional ability on the same copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_advanced: Option<u32>,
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
    #[serde(default)]
    pub removed: Vec<Piece>,
    pub tags: u8,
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Bid(i16),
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
    Trash(Uid),
    Ability {
        uid: Uid,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct InstallLock {
    #[serde(default, skip_serializing_if = "is_default")]
    pub this_turn_only: bool,
    pub target: Uid,
    // A played card declares its public restriction for the current turn.
    // Once the source leaves play, its new private handle is not disclosed.
    pub declaration: Option<Source>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    pub winner: Option<Side>,
    pub reason: Option<String>,
    #[serde(default)]
    pub runner_state: runner::State,
    /// Once per game per title. The associated steal restriction ends with the turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) protected_titles: Vec<(PrintId, u32)>,
    /// Persistent choices are attached to a physical scored copy, not a title.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) chosen_servers: Vec<(Uid, String)>,
    /// Sources of first subroutines, in order of activation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) prefix_order: Vec<Uid>,
    /// A rez declaration links physical cards, never their printed titles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rez_marks: Vec<(Uid, Uid)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) ice_types: Vec<(Uid, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) flipped_archives: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) named_cards: Vec<(Uid, PrintId)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chosen_type: Option<Kind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) deferred_derezzes: Vec<corp::temporary::DelayedDerez>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) locked_until_corp: Vec<InstallLock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) repeats: Option<Vec<corp::history::Repeat>>,
    pub(crate) operation_played: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) operation_window: bool,
    /// Reevaluate each declared boost independently against the source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) power_boosts: Vec<(Uid, Uid)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) revealed_access: Option<Uid>,
    pub(crate) different_action: bool,
    pub(crate) secret_server: Option<cards::Central>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) secret_face: Option<u8>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub installed_hq: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) installed_roots: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) advanced_roots: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) removed_tag: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) agenda_op_credit: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) corp_income: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) psi_played: bool,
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
    pub(crate) prevention: Option<Box<prevention::Pending>>,
    pub bad_pub: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) current: Option<current::Active>,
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
    #[serde(default)]
    pub scored_points: i16,
    #[serde(default)]
    pub received_tag: bool,
    #[serde(default)]
    pub next_clicks: i16,
    #[serde(default)]
    pub bioroid_lock: Option<u32>,
    #[serde(default)]
    pub scoring_blocked: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub advance_blocked: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub skip_discard: bool,
    pub ran: run::Visits,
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
    #[serde(default, skip_serializing_if = "is_default")]
    pub traced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_run: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessed_turn: Option<u32>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub scored_this_turn: bool,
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
    #[serde(skip)]
    handles: std::sync::Arc<Handles>,
    next_handle: u64,
    pub generation: u64,
    pub next_remote: u16,
    pub prompt: Option<effects::Prompt>,
    pub formats: [String; 2],
    pub pool_version: u8,
    queue: activity::Stack,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_order: Option<Box<triggers::History>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runner_turn_order: Option<Box<triggers::History>>,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    turn_passes: turn_pass::Passes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    response_pass: Option<Box<turn_pass::ResponsePass>>,
    #[serde(default, skip_serializing_if = "is_default")]
    start_interrupted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_smart: Option<[bool; 2]>,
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

/// Runtime secret. Never encode it or display it in a state dump.
#[derive(Default)]
struct Handles(Vec<u8>);
impl std::fmt::Debug for Handles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Handles")
    }
}
#[derive(Clone, Debug)]
pub struct Deck {
    pub identity: PrintId,
    pub format: String,
    pub copies: Vec<PrintId>,
}
