//! Narrow, seat-limited decision inputs. Observations contain visible handles,
//! never engine UIDs or references back into hidden zones. Like a legal menu,
//! each is valid only for the revision at which it was captured.
use crate::{Action, Game, PrintId, Side};
mod board;
pub(crate) mod events;
mod limits;
pub use events::{HqChange, HqChanges, RunEvent};
pub use limits::turn_limits;
mod offers;
pub mod row;
#[cfg(test)]
mod tests;
pub use row::Consequence;

#[derive(PartialEq)]
pub struct Observation {
    pub heist: bool,
    pub mission: bool,
    pub ordering: bool,
    pub access_server: Option<String>,
    pub access_index: usize,
    pub access_total: Option<usize>,
    pub run_bottom_access: bool,
    pub run_events: Vec<RunEvent>,
    pub run_event_count: u64,
    pub corp_shuffles: u64,
    /// Public total of cards drawn after setup, without names or order.
    pub corp_draws: u64,
    pub hq_changes: HqChanges,
    pub psi_result: Option<(u32, PrintId, [u8; 2])>,
    pub reveals: Vec<Card>,
    pub side: Side,
    pub active: Side,
    pub turn: u32,
    pub phase: &'static str,
    pub window: Option<&'static str>,
    pub corp: Player,
    pub runner: Player,
    /// Only the acting player's hand. Other hands contribute a count only.
    pub hand: Vec<Card>,
    pub servers: Vec<Server>,
    pub rig: Vec<Card>,
    pub central_runs: Vec<String>,
    pub focus: Option<Card>,
    pub accessing: Option<Card>,
    pub run: Option<Run>,
    pub offers: Vec<Offer>,
    pub trace: Option<Trace>,
    pub psi: Option<Psi>,
    pub suggested_funding: Option<i64>,
}

#[derive(Default, Debug, Hash, PartialEq)]
pub struct Player {
    pub face: u8,
    pub identity: Option<PrintId>,
    /// Current public balances, including partially spent recurring credits.
    pub identity_counters: Counters,
    pub scored: Vec<Card>,
    pub other: Vec<Card>,
    pub visible_hand: Vec<Card>,
    pub limit: i64,
    pub link: i64,
    pub scored_this_turn: i64,
    pub stolen_last_turn: i64,
    /// Remote names announced on successful steals, without card or slot data.
    pub stolen_from: Vec<String>,
    /// The public, active identity. Blanked text grants no printed benefits.
    pub active_identity: Option<PrintId>,
    pub credits: i64,
    pub clicks: i64,
    pub points: i64,
    pub goal: i64,
    pub tags: i64,
    pub bad_pub: i64,
    pub memory: i64,
    pub max_memory: i64,
    pub deck: i64,
    pub hand_size: usize,
    pub discard: Vec<Card>,
}

#[derive(Default, Debug, PartialEq)]
pub struct Trace {
    pub base: i64,
    pub link: i64,
    pub corp: Option<i64>,
    pub runner: Option<i64>,
}

#[derive(Debug, PartialEq)]
pub struct Psi {
    pub id: PrintId,
    pub uid: String,
    pub copied_from: Option<PrintId>,
    pub pool_locked: bool,
    pub available: [i64; 2],
    pub limit: i64,
}

#[derive(Default, Debug, Hash, PartialEq)]
pub struct Server {
    pub marked: bool,
    pub id: String,
    pub ice: Vec<Card>,
    pub root: Vec<Card>,
}

#[derive(Default, Debug, Hash, PartialEq)]
pub struct Card {
    pub used: Vec<bool>,
    pub rez_cost: Option<i64>,
    pub cannot_score: bool,
    pub id: Option<PrintId>,
    /// Known from a previous exposure. Suppressed by a rotated handle.
    pub seen_id: Option<PrintId>,
    pub uid: String,
    pub rezzed: bool,
    pub installed_this_turn: bool,
    pub suppressed: bool,
    pub hosted: Vec<Card>,
    pub strength: Option<i64>,
    pub advancement: Option<i64>,
    pub counters: Counters,
    pub ice_types: Option<Vec<&'static str>>,
    pub subs: Vec<Row>,
}

#[derive(Default, Debug, Hash, PartialEq)]
pub struct Counters {
    pub agenda: i64,
    pub credit: i64,
    pub power: i64,
    pub virus: i64,
    pub advancement: i64,
}

#[derive(Default, Debug, Hash, PartialEq)]
pub struct Run {
    pub source: Option<PrintId>,
    pub source_handle: Option<String>,
    pub phase: &'static str,
    pub server: String,
    pub position: usize,
    pub temporary: bool,
    pub ice_ahead: usize,
    pub ice: Option<Card>,
    pub no_access: bool,
    pub no_steal: bool,
    pub credits: i64,
}

#[derive(Default, Debug, Hash, PartialEq)]
pub struct Row {
    pub broken: bool,
    pub fired: bool,
    pub effect: Consequence,
}

/// Additional rules terms belonging only to this legal choice. Row numbers
/// always index the visible encounter. No engine handles cross this boundary.
#[derive(Debug, PartialEq)]
pub enum Interaction {
    /// The number increases both strength and the maximum rows. Fees
    /// increase the payment without increasing either benefit.
    CombinedPump {
        fee: i16,
    },
    ExtraBreak {
        eligible: Vec<usize>,
    },
    Bypass,
    Derez {
        effective: bool,
    },
    AccessCount,
    GainCredits(i16),
    Draw(u8),
    /// Net counters placed on accepting a free optional reward.
    AddCounters(i16),
    TrashForAccess {
        extra: i64,
    },
}

/// What choosing this option would do, independent of its button label.
/// Monetary and click amounts use the same fields as paid actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Toll {
    Pay,
    Spend,
    LoseCredits(i16),
    Tags(u8),
    Damage(u8),
    CoreDamage,
    Mill(u8),
    TrashCard,
    TrashProgram,
    EndRun,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steal {
    pub points: i16,
    /// Cards required from grip, including net damage paid as a cost.
    pub cards: usize,
    pub corp_copies: usize,
    pub suppressed: bool,
}

/// A policy receives stable choice terms, independent of translated labels,
/// display grouping, signed keys, playbacks, or guessed action positions.
#[derive(Default, Debug, PartialEq)]
pub struct Offer {
    pub card_pick: bool,
    pub trigger: bool,
    pub deck_position: Option<usize>,
    pub kind: &'static str,
    pub id: Option<PrintId>,
    pub card: Option<String>,
    pub server: Option<String>,
    pub mode: Option<String>,
    pub amount: Option<i64>,
    pub answer: Option<bool>,
    pub interaction: Option<Interaction>,
    pub pick_purpose: Option<&'static str>,
    pub access: Option<&'static str>,
    pub access_source: bool,
    /// Minimum paid from the Runner's pool after eligible temporary credits.
    pub trash_pool_cost: Option<i64>,
    pub steal: Option<Steal>,
    pub toll: Option<Toll>,
    pub early_answer: bool,
    pub secondary: bool,
    pub play_warning: bool,
    pub empty_purge: bool,
    pub run_targets: Vec<String>,
    pub credit_cost: i64,
    pub click_cost: i64,
    pub ability_mode: Option<&'static str>,
    pub ability_order: Option<u8>,
    pub auto_break: bool,
    pub break_quote: bool,
    pub break_count: i64,
    pub break_clicks: i64,
    pub counters_spent: i64,
    pub sub_index: Option<usize>,
    pub row: Row,
}
