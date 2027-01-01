//! Position facts with exactly one turn of storage. Acquiring a fact,
//! publishing its consequence and importing an authored starting position
//! are separate operations. No decision is reconstructed from the journal.
use crate::{PrintId, Source, corp, installation, is_default, run};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// Events and choices that happened this turn.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TurnFacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) repeats: Option<Vec<corp::history::Repeat>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) repeat_spend: Vec<corp::history::Spend>,
    pub operation_played: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) operation_window: bool,
    #[serde(default)]
    pub(crate) distinct_action_from: Option<Source>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub installed_hq: bool,
    /// Older turn snapshots only set this flag for a hosted installation.
    /// New installations record the server in installed_roots instead.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) installed_hosted: bool,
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
    #[serde(default, skip_serializing_if = "is_default")]
    pub installed_ice: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub added_archives: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) drew_corp: bool,
    /// Handle range of the first draw batch while a printed draw modifier
    /// was active. Cards moved out of HQ lose membership on rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) draw_batch: Option<std::ops::Range<u64>>,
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
    pub ran: run::Visits,
    pub breached: Vec<String>,
    pub successful: run::Visits,
    #[serde(default, skip_serializing_if = "is_default")]
    pub acted: bool,
    /// The action is paid for, but its nested instructions still count as
    /// being played in the same action until priority returns.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) first_action_open: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub traced: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    #[serde(rename = "scored_this_turn")]
    pub scored: bool,
    #[serde(default)]
    pub(crate) scored_older_agenda: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stolen_points: i16,
    #[serde(rename = "stolen_this_turn")]
    pub stole: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) stolen_outside_archives: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub purged: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    #[serde(rename = "trashed_corp_this_turn")]
    pub trashed_corp: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) corp_revealed: Option<u32>,
    /// Last Archives breach this turn. Keep the handle at disclosure, never
    /// a physical UID that could follow the card back into a hidden zone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) archives_revealed: Vec<(PrintId, u64)>,
}

/// Grants and restrictions expiring with this turn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TurnEffects {
    /// Reevaluate each declared boost independently against the source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) power_boosts: Vec<installation::PowerBoost>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub printed_ice_locks: Vec<Source>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub advance_blocked: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub skip_discard: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub central_extra_access: u16,
}

impl TurnFacts {
    pub(super) fn runner_result(&mut self) -> LastRunnerTurn {
        LastRunnerTurn {
            attempted: !self.ran.is_empty(),
            successful: std::mem::take(&mut self.successful),
            stole: self.stole,
            stolen_points: self.stolen_points,
            trashed_corp: self.trashed_corp,
        }
    }

    pub(super) fn renew(&mut self) {
        // Recording repeated actions is enabled only for decks that
        // need it. Keep that capability and recycle the empty buffer.
        let repeats = self.repeats.take().map(|mut v| {
            v.clear();
            v
        });
        *self = Self {
            repeats,
            ..Self::default()
        };
    }
}

/// Previous Runner turn as seen by the Corp. An anonymous success still
/// implies a run. A zero-point steal is a steal. Losing a Corp card and
/// losing an agenda qualify independently for interference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedResult", into = "SavedResult")]
pub struct LastRunnerTurn {
    pub attempted: bool,
    pub successful: run::Visits,
    pub stole: bool,
    pub stolen_points: i16,
    pub trashed_corp: bool,
}

impl LastRunnerTurn {
    /// An aggregate or a named success supplied by a puzzle also proves
    /// that a run occurred. A failed run alone implies no destination.
    pub(crate) fn ensure_successes(&mut self, total: usize) {
        self.successful.ensure_total(total);
        self.attempted |= self.succeeded();
    }

    pub fn succeeded(&self) -> bool {
        !self.successful.is_empty()
    }

    pub fn ran(&self) -> bool {
        self.attempted || self.succeeded()
    }

    pub fn interfered(&self) -> bool {
        self.stole || self.trashed_corp
    }
}

// Earlier readers consult the aggregate fields directly. Keep them on
// the wire and derive them only when serializing.
#[derive(Default, Serialize, Deserialize)]
struct SavedResult {
    #[serde(default, skip_serializing_if = "run::Visits::is_empty")]
    successful_servers_last_turn: run::Visits,
    successful_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    ran_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    stolen_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    last_stolen_points: i16,
    #[serde(default, skip_serializing_if = "is_default")]
    trashed_corp_last_turn: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    interference_last_turn: bool,
}

impl From<LastRunnerTurn> for SavedResult {
    fn from(turn: LastRunnerTurn) -> Self {
        Self {
            ran_last_turn: turn.ran(),
            successful_last_turn: turn.succeeded(),
            interference_last_turn: turn.interfered(),
            successful_servers_last_turn: turn.successful,
            stolen_last_turn: turn.stole,
            last_stolen_points: turn.stolen_points,
            trashed_corp_last_turn: turn.trashed_corp,
        }
    }
}

impl From<SavedResult> for LastRunnerTurn {
    fn from(saved: SavedResult) -> Self {
        let mut turn = Self {
            attempted: saved.ran_last_turn,
            successful: saved.successful_servers_last_turn,
            stole: saved.stolen_last_turn,
            stolen_points: saved.last_stolen_points,
            // The old puzzle loader set only the aggregate for lastTrash.
            trashed_corp: saved.trashed_corp_last_turn
                || (saved.interference_last_turn && !saved.stolen_last_turn),
        };
        turn.ensure_successes(usize::from(saved.successful_last_turn));
        turn
    }
}
