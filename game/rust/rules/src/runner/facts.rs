//! Current-turn Runner state. A charge that lasts until a particular
//! seat's next turn and a fact used on the following turn both live on
//! the persistent state, outside these short-lived records.
use super::{State, memory};
use crate::{Side, Uid};
use serde::{Deserialize, Serialize};

/// Occurrences counted once or in order within the current turn.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TurnFacts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) operation_access: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) damaged_by_corp: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suffered_meat: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suffered_net: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tag_escape: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_action: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipped: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) derezzed_ice: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) central_access_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) gained_virus: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) run_clicks: Option<(u32, u8)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fully_broken: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) outer_broken: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashable_access: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broke_outer: Option<u32>,
    pub first_core: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_faction_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_click_spent: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_hits: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_points: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_attempts: u8,
    #[serde(default)]
    pub(crate) tag_attempts: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) last_passed: Vec<Uid>,
    // The ordinal belongs to the turn, even before a current enters play.
    #[serde(
        default,
        rename = "boost_granted",
        skip_serializing_if = "crate::is_default"
    )]
    pub(crate) increased_breaker: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub event_played: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) equipment_trashed: Option<u32>,
    #[serde(flatten)]
    pub(crate) rezzed_ice: IceRezzes,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) basic_run: bool,
    #[serde(flatten, with = "encounters")]
    pub encounter_count: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub event_trashed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) trashed_installed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) trashed_program: bool,
    pub first_trash: Option<(u32, Vec<Uid>)>,
    pub mark: Option<String>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub mark_success: bool,
    /// A later grant must not turn the second qualifying run into the first.
    #[serde(skip_serializing_if = "crate::is_default")]
    pub(crate) subroutine_success: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub installed_virus: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub mark_run_ended: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub installed_spend: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_during_run: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_run: Option<u32>,
    /// The basic action and the first draw instruction have separate limits.
    pub drew: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) basic_draws: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw_turn: Option<u32>,
    /// An actual draw, distinct from a proposed draw or filtering prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) first_draw_resolved: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) drawn: u16,
    #[serde(default)]
    pub(crate) click_losses: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) empty_pool: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grip_program: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trashed_own: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed_installed_corp: Option<u32>,
    /// A companion installed or used for payment consumes the same opportunity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion: Option<u32>,
    pub installed_program: Option<u32>,
    pub installed_hardware: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weak_break: Option<u32>,
}

/// Bonuses, assignments and restrictions applying for at most this turn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TurnEffects {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_targets: Vec<(Uid, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) memory_loss: Option<memory::Penalty>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) install_prohibited: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) extra_rez: Vec<(Uid, u32, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "turn_strength")]
    pub(crate) strength: Vec<(Uid, i16)>,
    /// Boosts extended by an attachment are not independent turn bonuses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "turn_pump")]
    pub(crate) pumps: Vec<crate::run::TurnPump>,
    /// Counts of grip-based increases retained after their runs ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "turn_grip")]
    pub(crate) grip: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assignments: Vec<crate::run::Assignment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen_breach: Vec<(Uid, String, u32)>,
    /// Lasts until the first run ends or the turn changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) painted: Vec<(Uid, trace7_cards::Class)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub primary_types: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) no_rez: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) no_access: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rez_observers: Vec<(Uid, Uid)>,
    /// A pre-run target follows the event that picked it through server selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) next_boost: Option<(Uid, Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next_main_access: Vec<(Uid, u32, u8)>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) draw_blocked: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) runs_blocked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) blocked_servers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) outer_ice_block: Option<u32>,
}

impl TurnFacts {
    /// A prior full pass through the outermost ice implies both earlier
    /// break events. In live play those happen before the pass window.
    pub(crate) fn broke_outermost(&mut self, serial: u32) {
        self.fully_broken = Some(serial);
        self.outer_broken = Some(serial);
        self.broke_outer = Some(serial);
    }
}

impl State {
    pub(crate) fn begin_turn(&mut self, seat: Side) {
        self.this_turn = TurnFacts::default();
        self.turn_effects = TurnEffects::default();
        self.damage_window = false;
        self.run_responses.clear();
        match seat {
            Side::Runner => {
                self.expiring_installs.clear();
                self.next_turn_hand_penalty = 0;
                self.prevent_damage = false;
            }
            Side::Corp => self.hand_penalty = 0,
        }
    }
}

/// First-rez pricing needs only the occurrence. A derez target must
/// also be the installation that rezzed. A departed copy or an
/// anonymous puzzle occurrence still consumes the first rez.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "SavedRezzes", into = "SavedRezzes")]
// None until the first rez. An empty list means no known targets remain.
pub(crate) struct IceRezzes(Option<Vec<Uid>>);

impl IceRezzes {
    pub(crate) fn known(&self) -> &[Uid] {
        self.0.as_deref().unwrap_or_default()
    }

    pub(crate) fn any(&self) -> bool {
        self.0.is_some()
    }

    pub(crate) fn include_prior(&mut self, occurred: bool) {
        if occurred {
            self.0.get_or_insert_default();
        }
    }

    pub(crate) fn record(&mut self, uid: Uid) {
        let known = self.0.get_or_insert_default();
        if !known.contains(&uid) {
            known.push(uid);
        }
    }

    pub(super) fn forget(&mut self, uid: Uid) {
        if let Some(known) = &mut self.0 {
            known.retain(|&id| id != uid);
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedRezzes {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ice_rezzed_this_turn: Vec<Uid>,
    #[serde(skip_serializing_if = "crate::is_default")]
    ice_rezzed: bool,
}

impl From<SavedRezzes> for IceRezzes {
    fn from(saved: SavedRezzes) -> Self {
        Self(
            (saved.ice_rezzed || !saved.ice_rezzed_this_turn.is_empty())
                .then_some(saved.ice_rezzed_this_turn),
        )
    }
}

impl From<IceRezzes> for SavedRezzes {
    fn from(rezzes: IceRezzes) -> Self {
        Self {
            ice_rezzed: rezzes.any(),
            ice_rezzed_this_turn: rezzes.0.unwrap_or_default(),
        }
    }
}

// Earlier readers consulted both fields. Emit both and normalize an
// older flag-only position to one encounter. Never invent which ice.
mod encounters {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    struct Saved {
        #[serde(skip_serializing_if = "crate::is_default")]
        encounter_count: u16,
        #[serde(skip_serializing_if = "crate::is_default")]
        encountered: bool,
    }

    pub(super) fn serialize<S: Serializer>(count: &u16, serializer: S) -> Result<S::Ok, S::Error> {
        Saved {
            encounter_count: *count,
            encountered: *count != 0,
        }
        .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
        let saved = Saved::deserialize(deserializer)?;
        Ok(saved.encounter_count.max(u16::from(saved.encountered)))
    }
}
