//! Runner action phase and private installation/search continuations.
//! The registry describes what a card does. This layer owns timing,
//! movement and costs shared by each print with the same instructions.
pub(crate) mod discount;
pub(crate) mod hosting;
mod install;
pub(crate) use install::{event_adjustment, extra_cost, install_pick, install_quote};
pub mod memory;
pub mod program_hosts;
pub mod protect;
pub use memory::unused_memory;
pub(crate) mod paid;
pub mod resource;
pub mod set_aside;
pub use paid::{ability_price, is_paid, paid_abilities, resolve_paid};
mod depths;
pub(crate) use depths::threat_modes;
pub mod holding;
pub(crate) use depths::after;
pub use depths::mode_warning;
pub use depths::stack_choices;
pub use depths::{After, Mode, Modes, programs, rd_access};
pub(crate) use depths::{heap_programs, install_from_discard, install_from_trash};
mod movement;
mod power;
pub use movement::PaidMove;
mod reactions;
mod source;
mod temporary;
mod trade;
pub use temporary::ProgramPrompt;
pub(crate) use temporary::return_program;
pub(crate) mod virus;
pub(crate) use reactions::{
    access_left, access_trash, check_host_costs, derezzed, enforce_hosts, passed_ice,
};
pub use virus::{retained_viruses, virus_donor};
mod returns;
pub(crate) use crate::triggers::Observer;
pub(crate) use reactions::{
    TrashBatch, after_break, encounter_triggers, interrupt, notify_host, notify_on, trash_reactions,
};
pub use reactions::{Trigger, notify, triggers};
pub(crate) use reactions::{
    after_first_event, collect_observers, collect_observers_with, finish_cost_group, ice_rezzed,
    observe, played, queue as queue_observers, queue_after_trash,
};
pub(crate) use reactions::{archive_replacements, exchange, swap_ice};
pub use returns::AfterInstall;
mod routes;
pub mod stack;
pub mod targets;
pub(crate) use depths::heap_installable;
pub use install::{
    InstallFrom, InstallWindow, PaidInstall, ProgramReview, ProjectedEvent, RunnerPrices,
    conflicts, cost, enforce_memory, install_price, max_memory, memory, needs_memory, printed_cost,
    replacement_options,
};
pub(crate) use install::{InstallStage, after_program_trash};
pub use install::{Suspended as SuspendedInstall, memory_cost};
pub(crate) use reactions::{access_reactions, bypassed};
pub(crate) use returns::has_install;
pub(crate) use routes::can_offer as can_offer_run;
pub use routes::{choose_run, targets};

use crate::{
    Action, Effect, Event, Game, Kind, Phase, Piece, Result, Side, Side::Runner, Uid, definition,
    run,
};
use serde::{Deserialize, Serialize};
use trace7_cards::{Ability, Cost, Modifier, Run, RunnerEffect};

fn one_counter() -> u8 {
    1
}

const INVALID: &str = "That action is unavailable";

/// Capture the opportunity when a batch is offered. A competing interrupt
/// may reduce it to zero, or offer another batch before this one resolves.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct TagWindow {
    pub offered: u16,
    pub remaining: u16,
    #[serde(default)]
    pub first_in_run: bool,
    /// The damage component of this same instruction. A nested tag opens
    /// a different window, even when the very same copy caused both.
    /// Some(0) still counts as an attempted hit after prevention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paired_net: Option<u8>,
}

/// The original movement survives the Corp's replacement decision. A
/// temporary discard position can't tell us which zone the card left.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PendingHeapTarget {
    pub uid: Uid,
    pub from: crate::Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<crate::EventRef>,
    /// A pending destination separates the trash instruction from the
    /// physical departure. Detaching clears counters, attachments and
    /// activation state, so retain the installation until consent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation: Option<Box<Departing>>,
    /// A held card loses its host and turns faceup on the way to the
    /// heap. Unlike an installation, it has no retained rig slot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held_faceup: bool,
}

impl PendingHeapTarget {
    pub(crate) fn new(uid: Uid, from: crate::Location, parent: Option<crate::EventRef>) -> Self {
        Self {
            uid,
            from,
            parent,
            installation: None,
            held_faceup: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Departing {
    pub slot: usize,
    pub piece: crate::Piece,
}

impl State {
    /// Forget turn-long permissions and restrictions for this installation.
    /// An obligation owned by another copy survives losing its source.
    pub(crate) fn forget_installation(&mut self, uid: Uid) {
        // A facedown installation can be a pending heap replacement.
        self.retire_heap_target(uid);
        self.expiring_installs.retain(|&id| id != uid);
        // A later install of this copy is not the one leased until turn end.
        self.delayed
            .retain(|d| d.program != Some(uid) && !d.removal.is_some_and(|t| t.uid == uid));
        self.return_programs.retain(|&(_, target)| target != uid);
        self.run_responses.retain(|&source| source != uid);
        self.last_passed.retain(|&ice| ice != uid);
        self.turn_strength.retain(|&(target, _)| target != uid);
        if self.next_boost.is_some_and(|(_, target, _)| target == uid) {
            self.next_boost = None;
        }
        // A vanished target leaves a consumed choice. Reinstalling the same
        // piece does not restore the link to its prior instance.
        self.assignments
            .retain(|assignment| assignment.source != uid);
        self.designated.retain(|(source, _)| *source != uid);
        self.server_uses.retain(|(source, ..)| *source != uid);
        self.chosen_breach.retain(|(source, ..)| *source != uid);
        self.declarations.retain(|(program, _)| *program != uid);
        self.run_targets.retain(|(uid0, _)| *uid0 != uid);
        self.painted.retain(|(ice, _)| *ice != uid);
        self.extra_rez.retain(|&(target, _, _)| target != uid);
        self.muted.retain(|&(target, _)| target != uid);
        self.temporary_blanks
            .retain(|&(_, target, _, _)| target != uid);
        self.primary_types.retain(|&ice| ice != uid);
        self.no_rez.retain(|&target| target != uid);
        self.no_access.retain(|&target| target != uid);
        self.rez_observers.retain(|&(_, ice)| ice != uid);
        self.gained_virus.retain(|&id| id != uid);
        self.marked_ice.retain_mut(|(source, target)| {
            if *target == Some(uid) {
                *target = None;
            }
            *source != uid
        });
        self.turn_pump.retain(|p| p.target != uid);
        self.turn_grip.retain(|&(target, _)| target != uid);
        self.equipped.retain(|&source| source != uid);
    }

    pub fn designated_site(&self, uid: Uid) -> Option<trace7_cards::selection::Site> {
        let (_, chosen) = self.designated.iter().find(|(source, _)| *source == uid)?;
        trace7_cards::selection::Site::from_id(chosen)
    }

    pub(crate) fn retire_heap_target(&mut self, uid: Uid) {
        self.staged_heap.retain(|t| t.uid != uid);
    }

    pub(crate) fn pending_heap(&self, uid: Uid) -> bool {
        self.staged_heap.iter().any(|target| target.uid == uid)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    #[serde(skip_serializing_if = "crate::is_default")]
    pub(crate) stack: stack::Knowledge,
    // Checkpoint projection only. The play itself lives in delayed.
    #[serde(rename = "access_from_heap", skip_serializing_if = "Vec::is_empty")]
    pub(crate) legacy_access: Vec<Uid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) next_ice_tax: Option<(Uid, i16)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) remove_on_access: Vec<crate::PrintId>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) access_removals: Vec<(crate::PrintId, crate::Source)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) operation_access: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) memory_loss: Option<memory::Penalty>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) omitted_start: Option<crate::PrintId>,
    /// Copies actually issued outside the deck registration at setup,
    /// independent of where they move after installation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) opening_extras: Vec<crate::PrintId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) damaged_by_corp: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suffered_meat: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suffered_net: Option<u32>,
    /// Only already detached cards need a snapshot of their origin. Losses
    /// still in hand and a resolving play belong to their stack instructions.
    #[serde(
        default,
        rename = "heap_targets",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) staged_heap: Vec<PendingHeapTarget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) muted: Vec<(Uid, u32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) install_prohibited: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub temporary_blanks: Vec<(crate::Source, Uid, u32, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) extra_rez: Vec<(Uid, u32, i16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bottom_after_draw: Option<Uid>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) recheck_corp_score: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tag_escape: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_action: Option<u32>,
    /// A nested response can cause another batch of tags before the first settles.
    /// Entries hold the original amount and the number still incoming.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tag_windows: Vec<TagWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tag_shield: Option<(u32, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) delayed: Vec<reactions::Delayed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub return_programs: Vec<(Uid, Uid)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turn_strength: Vec<(Uid, i16)>,
    /// Boosts extended by an attachment are not independent turn bonuses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turn_pump: Vec<crate::run::TurnPump>,
    /// Counts of grip-based increases retained after their runs ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turn_grip: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipped: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) derezzed_ice: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) access_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) central_access_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub purged_counters: i16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) held_install: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reserved: Vec<(Uid, Uid)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aside: Option<run::aside::Access>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assignments: Vec<crate::run::Assignment>,
    /// A persistent installation choice, unlike a turn's assignment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub designated: Vec<(Uid, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_credit_source: Option<(Uid, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen_breach: Vec<(Uid, String, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_targets: Vec<(Uid, String)>,
    /// (physical copy, central server or all remotes, turn, run within turn).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub server_uses: Vec<(Uid, String, u32, usize)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declarations: Vec<(Uid, trace7_cards::Class)>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) gained_virus: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) run_clicks: Option<(u32, u8)>,
    /// Public physical targets remain attached across swaps and derezzes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marked_ice: Vec<(Uid, Option<Uid>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fully_broken: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outer_broken: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashable_access: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) required_trash: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broke_outer: Option<u32>,
    pub first_core: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_faction_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_click_spent: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) action_income: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_hits: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_points: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_window: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_responses: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_attempts: u8,
    #[serde(default)]
    pub(crate) tag_attempts: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) ice_rezzed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) last_passed: Vec<Uid>,
    /// A pre-run target follows the event that picked it through server selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) next_boost: Option<(Uid, Uid, i16)>,
    // The ordinal belongs to the turn, even before a current enters play.
    #[serde(
        default,
        rename = "boost_granted",
        skip_serializing_if = "crate::is_default"
    )]
    pub(crate) increased_breaker: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_damage: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub event_played: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) equipment_trashed: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) check_grip: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) ice_rezzed_this_turn: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) basic_run: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) encountered: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub encounter_count: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub event_trashed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) trashed_installed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) trashed_program: bool,
    pub first_trash: Option<(u32, Vec<Uid>)>,
    /// Explicit one-shot request, consumed only after selecting a host.
    pub review_programs: bool,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next_main_access: Vec<(Uid, u32, u8)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_run: Option<u32>,
    /// A reader that lacks this capability would lose a pending follow-up.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub installation_ids: bool,
    /// Readers must preserve an interrupted move or a bound breaker purchase.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub paid_moves: bool,
    /// A pending surcharge owns the cards selected for the same cost.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub interface_payments: bool,
    #[serde(flatten)]
    pub(crate) installation: install::Terms,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) expiring_installs: Vec<Uid>,
    /// A UI preselection is a hint, never authority to spend a program.
    pub program_target: Option<(Uid, Uid)>,
    /// Persistent program-install stop, independent of manual timing.
    pub always_review_programs: bool,
    return_to: Option<(Phase, Side)>,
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
    pub(crate) draw_blocked: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) drawn: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) runs_blocked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) blocked_servers: Vec<String>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) last_corp_score: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) extra_turns: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) hand_penalty: i16,
    #[serde(default)]
    pub(crate) next_turn_hand_penalty: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) outer_ice_block: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lost_click_in_run: Option<u32>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) installed_resource: Option<u32>,
}

/// A discard trigger may impose a click loss or group same-print offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeapOffer {
    LoseClick,
    Encounter,
    Install,
}

/// The incoming card already left the grip. Memory replacement choices
/// reserve targets without trashing or paying until the complete selection.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Pending {
    DiscountCost(Box<discount::Payment>),
    VariableInstall {
        incoming: Piece,
        price: PowerPrice,
    },
    Temporary {
        source: Uid,
        prompt: ProgramPrompt,
    },
    ProtectWith(Box<protect::Sources>),
    Protection(Box<protect::Offer>),
    InterfaceCost(Box<crate::run::interface::Payment>),
    RevealedStack(stack::Offer),
    Stack {
        source: Uid,
        search: trace7_cards::selection::StackChoice,
        offer: bool,
    },
    Replenish {
        source: Uid,
    },
    BoardTarget {
        source: Uid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paid: Option<targets::Paid>,
    },
    ChooseBreachServer {
        source: Uid,
        skip_first: bool,
    },
    ChooseInstallType {
        source: Uid,
        count: u8,
    },
    ChooseSetAside {
        source: Uid,
        kind: Kind,
    },
    InstallFromHeap {
        source: Uid,
        offer: HeapOffer,
    },
    Resource(Box<resource::Pending>),
    PaintIce {
        source: Uid,
        ice: Option<Uid>,
    },
    ChooseSubtype {
        source: Uid,
        ice: Uid,
    },
    TrashGrip {
        source: Uid,
        index: usize,
    },
    TradeRig {
        source: Uid,
    },
    Reward {
        source: Uid,
    },
    CentralAccess {
        source: Uid,
        amount: u8,
        cost: u8,
    },
    RemoveFromHeap {
        source: Uid,
        credits: i16,
    },
    RunBoost {
        source: Uid,
        boost: trace7_cards::selection::RunBoost,
        selected: Vec<Uid>,
    },
    TrashInstalled {
        source: Uid,
    },
    MoveHost {
        source: Uid,
        program: Uid,
        optional: bool,
        #[serde(default)]
        price: Option<i16>,
    },
    InstallOtherProgram {
        source: Uid,
        filter: trace7_cards::selection::Program,
    },
    DeclareClass {
        source: Uid,
        types: [trace7_cards::Class; 3],
    },
    RunTarget {
        source: Uid,
    },
    ServerIceTrash {
        source: Uid,
    },
    ChallengeServer {
        source: Uid,
        bonus: u8,
    },
    DesignateServer {
        source: Uid,
        designation: trace7_cards::selection::Designation,
    },
    AdjustPower {
        source: Uid,
    },
    BoostBreaker {
        source: Uid,
        // Earlier saves asked for a target before debiting this price.
        // Today's paid instructions always arrive with nothing owed.
        #[serde(rename = "cost")]
        unpaid_power: u8,
        amount: i16,
        allow_ai: bool,
    },
    PlaceVirus {
        source: Uid,
        kind: trace7_cards::selection::VirusGrant,
    },
    TransferViruses {
        source: Uid,
        count: i16,
    },
    SpendVirus(Box<virus::Payment>),
    RecycleInstalled {
        source: Uid,
        discount: i16,
    },
    #[serde(alias = "ProgramSearch")]
    StackInstall {
        source: Uid,
        #[serde(default)]
        replacing: Option<(trace7_catalog::PrintId, bool)>,
    },
    HeapBatch {
        source: Uid,
        candidates: Vec<Uid>,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        discarded: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Kind>,
    },
    HeapProgram {
        source: Uid,
    },
    ShuffleCopy {
        source: Uid,
    },
    TradeProgram {
        source: Uid,
        index: usize,
    },
    Charge {
        source: Uid,
        optional: bool,
    },
    ChargeInstalled {
        source: Uid,
        target: crate::InstallationId,
    },
    AccessVirus {
        source: Uid,
    },
    DerezPower {
        source: Uid,
        grantor: Uid,
        target: Uid,
        index: usize,
    },
    AccessPower {
        source: Uid,
        cost: u8,
    },
    Modes(Modes),
    Return {
        source: Uid,
        owner: Side,
    },
    OptionalRun {
        source: Uid,
        target: trace7_cards::Target,
    },
    Discount {
        #[serde(default, skip_serializing_if = "crate::is_default")]
        review_target: bool,
        source: Uid,
        amount: i16,
        after_install: AfterInstall,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cards: Option<trace7_cards::selection::GripInstall>,
    },
    CombinedPump {
        source: Uid,
        from: Uid,
        fee: i16,
    },
    VariablePump {
        source: Uid,
        from: Uid,
    },
    BuyPower {
        source: Uid,
    },
    MarkIce {
        source: Uid,
    },
    Mark {
        source: Uid,
    },
    /// Consecutive, independently payable counters on a single program.
    CounterRewards {
        source: Uid,
        each: u8,
        remaining: Vec<Trigger>,
    },
    TrashReward {
        source: Uid,
        reward: trace7_cards::economy::TrashReward,
    },
    AccessCredits {
        source: Uid,
        amount: i16,
    },
    Order {
        remaining: Vec<Trigger>,
    },
    Virus {
        source: Uid,
        target: Uid,
        #[serde(default = "one_counter")]
        count: u8,
    },
    Grip {
        source: Uid,
        hardware_or_resource: bool,
    },
    SwapPassed {
        source: Uid,
        first: Uid,
    },
    SwapAdjacent {
        source: Uid,
        ice: Uid,
    },
    Swap {
        source: Uid,
        terms: trace7_cards::selection::ExchangeTerms,
        first: Option<Uid>,
    },
    Route {
        source: Uid,
        spec: Run,
    },
    ScoreToll {
        owner: Uid,
        source: Option<Uid>,
        server: String,
        spec: Run,
    },
    RunToll {
        source: Uid,
        server: String,
        spec: Run,
    },
    Host {
        incoming: Piece,
    },
    Memory {
        incoming: Piece,
        replacing: Vec<Uid>,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        requested: bool,
    },
    OverMemory {
        phase: Phase,
        side: Side,
        selected: Vec<Uid>,
    },
    SearchToGrip {
        source: Uid,
        filter: trace7_cards::selection::Program,
    },
    SelectForStorage {
        source: Uid,
        candidates: Vec<Uid>,
        picked: Vec<Uid>,
    },
    InstallHeld {
        source: Uid,
        grant: holding::Grant,
    },
    HostFromPile {
        source: Uid,
        area: Option<trace7_cards::selection::ProgramArea>,
    },
    MoveProgram {
        source: Uid,
        filter: trace7_cards::selection::Program,
        swap_cost: Option<i16>,
    },
    PaidMove(PaidMove),
    Search {
        source: Uid,
    },
    Searched {
        source: Uid,
        found: Piece,
        reveal: Option<crate::EventRef>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerPrice {
    pub adjustment: i16,
    /// Additional costs survive any unused discount on X.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub minimum: i16,
    pub maximum: i16,
    pub rate: u8,
    pub draw: bool,
}

impl PowerPrice {
    pub fn cost(self, n: i16) -> i16 {
        n.saturating_add(self.adjustment).max(self.minimum)
    }
}

impl Pending {
    pub(crate) fn respondent(&self) -> Side {
        match self {
            Self::Resource(p) if matches!(p.question, resource::Question::Sabotage { .. }) => {
                Side::Corp
            }
            _ => Runner,
        }
    }

    pub(crate) fn incoming(&self) -> Option<&Piece> {
        match self {
            Self::DiscountCost(offer) => offer.detached(),
            Self::VariableInstall { incoming, .. }
            | Self::Host { incoming }
            | Self::Memory { incoming, .. } => Some(incoming),
            Self::Searched { found, .. } => Some(found),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    Resource(resource::Choice),
    Assign(Option<String>),
    Subtype(std::borrow::Cow<'static, str>),
    Mode(Mode),
    Type(Kind),
    Area(trace7_cards::selection::ProgramArea),
    Amount(i16),
    Order(Uid),
    OrderPart(Uid, crate::InstructionId),
    SkipEncounterCopies(Uid),
    SkipArchiveCopies(Uid),
    Confirm(bool),
    Pick(Uid),
    Pass,
    Run(String),
    Replace(Uid),
    Trash(Uid),
    Keep,
    Host(Uid),
    Reveal(Uid),
    Decline,
    Install(bool),
    SkipProtectionCopies {
        source: Uid,
        others: Vec<crate::InstallationId>,
    },
}

pub(crate) fn ask(g: &mut Game, pending: Pending) -> Result<()> {
    if g.runner_pending.is_some() {
        return Err("Unresolved Runner decision");
    }
    g.side = pending.respondent();
    g.runner_pending = Some(pending);
    g.phase = Phase::Runner;
    Ok(())
}

impl Game {
    /// The pending mode and the matching public preview use one contract.
    /// The queued branch is for rendering the controller's private answer.
    pub fn reward_source(&self) -> Option<Uid> {
        if let Some(pending) = &self.runner_pending {
            return match pending {
                Pending::Reward { source } => Some(*source),
                _ => None,
            };
        }
        let q = self
            .legal_start_question()
            .or_else(|| self.start_answer().map(|a| a.question))?;
        match q.runner_pending() {
            Some(Pending::Reward { source }) => Some(source),
            _ => None,
        }
    }

    pub fn rewards(&self, source: Uid) -> Option<trace7_cards::selection::Rewards> {
        self.ability_text(self.piece(source)?)?.rewards
    }

    pub(crate) fn available_rewards(
        &self,
        source: Uid,
    ) -> impl Iterator<Item = &'static trace7_cards::selection::Reward> + '_ {
        let power = self.piece(source).map_or(0, |piece| piece.power);
        self.rewards(source)
            .into_iter()
            .flat_map(|menu| menu.options)
            .filter(move |reward| reward.available(power, self.runner.tags))
    }

    pub fn reward(
        &self,
        source: Uid,
        key: Mode,
    ) -> Option<&'static trace7_cards::selection::Reward> {
        self.available_rewards(source)
            .find(|option| option.key == key)
    }
}

impl State {
    pub(crate) fn return_to(&self) -> Option<(Phase, Side)> {
        self.return_to
    }
}

fn finish(g: &mut Game) -> Result<()> {
    if let Some((phase, side)) = g.runner_state.return_to.take() {
        g.phase = phase;
        g.side = side;
        Ok(())
    } else {
        g.after_action()
    }
}

fn modifiers(p: &Piece) -> &'static [Modifier] {
    definition(p.id).map_or(&[], |d| d.modifiers)
}

impl Game {
    pub(crate) fn trojans(&self) -> impl Iterator<Item = &Piece> {
        self.rig
            .iter()
            .filter(|p| p.faceup && p.id.card().has_subtype("trojan"))
    }

    pub(crate) fn attacked_ice(&self) -> impl Iterator<Item = &Piece> {
        self.run
            .as_ref()
            .and_then(crate::run::Run::attack)
            .and_then(|r| self.server(&r.server))
            .into_iter()
            .flat_map(|s| &s.ice)
    }
}

/// A run event remains in play until its granted install is accepted.
/// Taking that exact copy cancels ordinary discard at play completion.
pub(crate) fn install_reverse(
    g: &mut Game,
    uid: Uid,
    reverse: trace7_catalog::PrintId,
) -> Result<()> {
    let Some(event) = g.runner.resolving.iter().find(|p| p.uid == uid) else {
        return Ok(());
    };
    let mut candidate = event.clone();
    candidate.id = reverse;
    g.offer_free_install(uid);
    if !install::eligible(g, &candidate) {
        g.runner_state.cancel_install();
        return Ok(());
    }
    reactions::set_return(g, (g.phase, g.side))?;
    let mut incoming = g.take(uid)?;
    incoming.id = reverse;
    let flip = g.record_occurrence(crate::Occurrence::Flipped(crate::Source::from(&incoming)));
    // Installing the reverse is a new instruction. Its costs and initial
    // counters belong to the installation, not the event on the front.
    g.start_rule_from(crate::Rule::Install, flip);
    // The run event stopped resolving before the reverse's installation.
    install::begin(g, incoming, crate::Location::Other)
}

pub(crate) fn installable_hosted(g: &Game, host: Uid) -> impl Iterator<Item = &Piece> {
    g.stored_cards(host)
        .filter(move |p| p.faceup && install::eligible(g, p))
}

pub(crate) fn can_install_revealed_top(g: &Game, uid: Uid) -> bool {
    g.runner_state.return_to.is_none()
        && g.runner
            .deck
            .first()
            .is_some_and(|p| p.uid == uid && install::eligible(g, p))
}

pub(crate) fn install_revealed_top(g: &mut Game, uid: Uid) -> Result<()> {
    if !can_install_revealed_top(g, uid) {
        return Err(INVALID);
    }
    let mut card = g.take(uid)?;
    card.faceup = true;
    reactions::set_return(g, (g.phase, g.side))?;
    install::begin(g, card, crate::Location::Deck)
}

pub(crate) fn eligible_free(g: &Game, p: &Piece) -> bool {
    install::eligible_free(g, p)
}

pub(crate) fn install_on_source(g: &mut Game, source: Uid, uid: Uid) -> Result<()> {
    reactions::set_return(g, (g.phase, g.side))?;
    let from = g.location_before_move(uid);
    let mut card = g.take(uid)?;
    card.faceup = true;
    card.host = Some(source);
    g.offer_free_install(source);
    g.runner_state.select_install(uid, from, None, None);
    install::install_on_source(g, card)
}

pub(crate) fn install_free(g: &mut Game, uid: Uid) -> Result<()> {
    install_free_from(g, uid, false, None)
}

fn install_free_from(
    g: &mut Game,
    uid: Uid,
    heap: bool,
    follow: Option<install::FollowUp>,
) -> Result<()> {
    let pile = if heap {
        &g.runner.discard
    } else {
        &g.runner.hand
    };
    if g.runner_state.return_to.is_some()
        || heap && g.heap_locked()
        || !pile.iter().any(|p| p.uid == uid && eligible_free(g, p))
    {
        return Err(INVALID);
    }
    let mut p = g.take(uid)?;
    p.faceup = true;
    reactions::set_return(g, (g.phase, g.side))?;
    if !g.runner_state.free_install() {
        g.offer_free_install(uid);
    }
    install::begin_with(
        g,
        p,
        if heap {
            crate::Location::Discard
        } else {
            crate::Location::Hand
        },
        None,
        follow,
    )
}

/// Installation can suspend the enclosing choice for hosting or memory.
/// Current quotes for a possible installation from the heap. Selecting
/// a particular program remains a later decision after paying the cost.
pub(crate) fn recovery_quote(g: &Game, p: &Piece, discount: i16) -> Option<i16> {
    install::eligible_with(g, p, discount).then(|| install::price(g, p).discounted(discount))
}

pub(crate) fn install_heap_program(g: &mut Game, uid: Uid) -> Result<()> {
    if g.runner_state.return_to.is_some() || !heap_programs(g).any(|p| p.uid == uid) {
        return Err(INVALID);
    }
    reactions::set_return(g, (g.phase, g.side))?;
    install::from_pile(g, uid, crate::Location::Discard)
}

fn action_sources(g: &Game) -> impl Iterator<Item = &Piece> {
    active(g).chain(g.hosted.iter().filter(|p| {
        p.is_condition()
            && definition(p.id)
                .is_some_and(|d| d.modifiers.contains(&Modifier::RunnerHostedActions))
    }))
}

impl Game {
    pub(crate) fn first_run_hardware_use(&self, uid: Uid) -> bool {
        self.active_run().is_some()
            && self.runner_state.hardware_during_run != Some(self.serial)
            && self
                .rig
                .iter()
                .any(|p| p.uid == uid && p.faceup && p.id.card().kind == Kind::Hardware)
    }

    /// Mark the use once. A payment collects this occurrence alongside the
    /// other accounts it debited instead of opening a separate window.
    pub(crate) fn note_first_run_hardware_use(&mut self, uid: Uid) -> bool {
        if self.first_run_hardware_use(uid) {
            self.runner_state.hardware_during_run = Some(self.serial);
            true
        } else {
            false
        }
    }

    pub(crate) fn used_hardware(&mut self, uid: Uid) -> Result<()> {
        if self.note_first_run_hardware_use(uid) {
            notify(self, Event::FirstRunHardwareUse)?;
        }
        Ok(())
    }
}

fn playable_hand(g: &Game) -> impl Iterator<Item = &Piece> {
    let held = g.hosted.iter().filter(|p| {
        !p.is_condition()
            && p.host.is_some_and(|uid| {
                g.rig.iter().any(|q| {
                    q.uid == uid
                        && q.faceup
                        && !g.suppressed(uid)
                        && definition(q.id)
                            .is_some_and(|d| d.modifiers.contains(&Modifier::HeldAsHand))
                })
            })
    });
    install::grip_sources(g, None).chain(held)
}

pub(crate) fn active(g: &Game) -> impl Iterator<Item = &Piece> {
    active_in(g, g.rig.iter())
}

pub(crate) fn active_in<'a>(
    g: &'a Game,
    rig: impl Iterator<Item = &'a Piece>,
) -> impl Iterator<Item = &'a Piece> {
    let status = crate::run::Suppression::new(g);
    std::iter::once(&g.runner.identity)
        .filter(move |p| !status.suppressed(p.uid))
        .chain(rig.filter(move |p| p.faceup && !status.suppressed(p.uid)))
        .chain(g.hosted.iter().filter(|p| g.active_condition(p)))
        .chain(g.current(Runner))
}

impl Game {
    pub(crate) fn active_condition(&self, p: &Piece) -> bool {
        p.is_condition()
            && p.id.card().side == Runner
            && p.host
                .is_some_and(|host| self.rig.iter().any(|q| q.uid == host && q.faceup))
            && definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::HostedCondition))
            && !self.suppressed(p.uid)
    }

    pub(crate) fn refresh_balance(&self, p: &Piece) -> Option<i16> {
        let amount = self.live_text(p)?.recurring_credits()?;
        Some(crate::pay::refreshed_credits(
            p.credits,
            crate::bonus::refill(self, p, amount),
        ))
    }
}

pub(crate) fn bonuses(g: &Game) -> impl Iterator<Item = Modifier> + '_ {
    modifier_sources(g).map(|(_, m)| m)
}

/// The text may be borrowed. Counters, payments and their receipts all
/// belong to the active copy supplying that text.
pub(crate) fn modifier_sources(g: &Game) -> impl Iterator<Item = (&Piece, Modifier)> {
    active_modifiers(g, g.rig.iter())
}

fn active_modifiers<'a>(
    g: &'a Game,
    rig: impl Iterator<Item = &'a Piece>,
) -> impl Iterator<Item = (&'a Piece, Modifier)> {
    active_in(g, rig)
        .filter_map(|p| Some((p, g.ability_text(p)?.modifiers)))
        .flat_map(|(p, modifiers)| modifiers.iter().map(move |&m| (p, m)))
}

pub fn hand_size(g: &Game) -> usize {
    grip_limit(g).max(0) as usize
}

pub fn grip_limit(g: &Game) -> i16 {
    let bonus: i32 = g.runner_hand_sources().map(|(_, n)| i32::from(n)).sum();
    crate::bounded_stat(
        5 - i32::from(g.runner.core) + bonus
            - i32::from(g.runner_state.hand_penalty)
            - i32::from(g.runner_state.next_turn_hand_penalty),
    )
}

pub fn link(g: &Game) -> i16 {
    link_in(g, g.rig.iter())
}

fn link_in<'a>(g: &'a Game, rig: impl Iterator<Item = &'a Piece>) -> i16 {
    let identity = &g.runner.identity;
    let printed = identity
        .reverse_identity()
        .map_or_else(|| identity.id.card().link, |(link, _)| link);
    printed
        + g.runner_sources_in(g.runner.hand.len(), rig)
            .map(|(_, b)| b.link)
            .sum::<i16>()
}

pub fn identity_has_subtype(g: &Game, subtype: &str) -> bool {
    g.runner.identity.identity_has_subtype(subtype)
}

fn first_full_break(g: &mut Game) -> bool {
    g.runner_state.fully_broken.replace(g.serial) != Some(g.serial)
}

pub fn first_draw_bonus(g: &Game) -> u8 {
    bonuses(g)
        .filter_map(|m| match m {
            Modifier::FirstDraw(n) if g.runner_state.drew != Some(g.serial) => Some(n),
            Modifier::BasicDraw(n) => Some(n),
            _ => None,
        })
        .sum()
}

/// Snapshot each active copy before changing the pool or refunding clicks.
pub(crate) fn modifier_rewards<T>(
    g: &Game,
    reward: impl Fn(Modifier) -> Option<T>,
) -> Vec<(crate::Source, T)> {
    active(g)
        .filter_map(|p| {
            let amount = g
                .ability_text(p)?
                .modifiers
                .iter()
                .copied()
                .find_map(&reward)?;
            Some((crate::Source::from(p), amount))
        })
        .collect()
}

pub(crate) fn reward_modifiers(g: &mut Game, income: impl Fn(Modifier) -> Option<i16>) {
    for (source, amount) in modifier_rewards(g, income) {
        g.modifier_income(source, amount);
    }
}

pub(crate) fn emptied_pool(g: &mut Game) {
    reactions::on_payment(g, Event::RunnerPoolEmptied);
    if g.runner_state.empty_pool.replace(g.serial) != Some(g.serial) {
        reward_modifiers(g, |m| match m {
            Modifier::PoolEmptyReward(n) => Some(n),
            _ => None,
        });
    }
}

pub(crate) fn genetics(g: &Game, count: u8) -> bool {
    count == 1 || (count == 2 && bonuses(g).any(|m| m == Modifier::RepeatGenetics))
}

fn next_basic_draw(g: &Game) -> u8 {
    if g.runner_state.drew == Some(g.serial) {
        g.runner_state.basic_draws.max(1).saturating_add(1)
    } else {
        1
    }
}

fn draw_rewards(g: &Game, count: u8) -> impl Iterator<Item = (crate::Source, i16)> {
    genetics(g, count)
        .then(|| g.runner_sources(g.runner.hand.len()))
        .into_iter()
        .flatten()
        .filter(|(_, b)| b.basic_draw_reward > 0)
        .map(|(p, b)| (crate::Source::from(p), b.basic_draw_reward))
}

/// Only the first basic draw, or the second with a repeated genetics
/// effect, can pay a reward. Do not spend the first-use marker to quote it.
pub(crate) fn basic_draw_rewards(g: &Game) -> [i64; 2] {
    let next = next_basic_draw(g);
    [next, next.saturating_add(1)].map(|n| {
        draw_rewards(g, n)
            .map(|(_, amount)| i64::from(amount))
            .sum()
    })
}

pub fn basic_draw(g: &mut Game) -> Result<usize> {
    let n = 1 + usize::from(first_draw_bonus(g));
    let count = next_basic_draw(g);
    let rewards: Vec<_> = draw_rewards(g, count).collect();
    for (source, amount) in rewards {
        if amount > i16::MAX - g.runner.credits {
            return Err("Credit limit");
        }
        g.modifier_income(source, amount);
    }
    g.runner_state.basic_draws = count;
    g.runner_state.drew = Some(g.serial);
    Ok(n)
}

fn allowed(g: &Game, p: &Piece, ability: &Ability) -> bool {
    if !ability.usable(p.id.card().side, Runner) {
        return false;
    }
    let can_pay = match ability.cost {
        Cost::Click(n) | Cost::ClickAndTrash(n) => n <= g.runner.clicks,
        Cost::ClickThenPay(n) => g.runner.clicks > 0 && crate::pay::ability(g, p.uid) >= n,
        Cost::ClickAndPay(n) => g.runner.clicks > 0 && crate::pay::ordinary(g) >= n,
        Cost::ClickPower(n) => g.runner.clicks > 0 && p.power >= i16::from(n),
        Cost::ClickVirus(n) => g.runner.clicks > 0 && g.viruses(p) >= i16::from(n),
        _ => false,
    };
    can_pay
        && ability.encounter().is_none()
        && g.meets_requirements(p, ability)
        && ability
            .run_target()
            .is_none_or(|target| routes::candidates(g, target).next().is_some())
}

pub(crate) fn type_choices(kinds: &[Kind]) -> impl Iterator<Item = Action> + '_ {
    kinds
        .iter()
        .copied()
        .map(|kind| Action::Runner(Choice::Type(kind)))
}

pub(crate) fn subtype_choice(name: &'static str) -> Action {
    Action::Runner(Choice::Subtype(name.into()))
}

fn grant_encounter_subtype(g: &mut Game, source: Uid, ice: Uid, name: &'static str) -> Result<()> {
    let grantor = crate::Source::from(g.piece(source).ok_or(INVALID)?);
    let run = g
        .run
        .as_mut()
        .filter(|r| r.ice == Some(ice))
        .ok_or(INVALID)?;
    run.added_types.push((grantor, ice, name.into()));
    g.record_type_grant(ice, source, Some(name));
    Ok(())
}

pub(crate) fn class_choices(types: &[trace7_cards::Class]) -> impl Iterator<Item = Action> + '_ {
    types.iter().filter_map(|c| c.subtype()).map(subtype_choice)
}

pub(crate) fn chosen_class(
    types: &[trace7_cards::Class],
    choice: &Choice,
) -> Result<trace7_cards::Class> {
    let Choice::Subtype(name) = choice else {
        return Err(INVALID);
    };
    types
        .iter()
        .copied()
        .find(|c| c.subtype() == Some(name.as_ref()))
        .ok_or(INVALID)
}

const PAINT_TYPES: [trace7_cards::Class; 3] = [
    trace7_cards::Class::Sentry,
    trace7_cards::Class::CodeGate,
    trace7_cards::Class::Barrier,
];

fn paint_targets(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers
        .iter()
        .flat_map(|site| &site.ice)
        .filter(|p| p.rezzed)
}

pub(crate) fn pending_options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::ProtectWith(sources) => sources.options(g, out),
        Pending::Protection(offer) => offer.options(g, out),
        Pending::BoardTarget { source, paid } => targets::options(g, *source, *paid, out),
        Pending::Temporary { source, prompt } => temporary::options(g, *source, *prompt, out),
        Pending::RevealedStack(offer) => offer.options(g, out),
        Pending::Stack {
            source,
            search,
            offer,
        } => stack::options(g, *source, *search, *offer, out),
        Pending::Replenish { .. } => {
            out.extend(
                g.refill_targets()
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::ChooseInstallType { .. } | Pending::ChooseSetAside { .. } => {
            set_aside::options(g, pending, out)
        }
        Pending::PaintIce { ice: None, .. } => {
            out.extend(paint_targets(g).map(|p| Action::Runner(Choice::Pick(p.uid))))
        }
        Pending::PaintIce { ice: Some(_), .. } => out.extend(class_choices(&PAINT_TYPES)),
        Pending::ChooseSubtype { .. } => {
            out.extend(g.ice_subtypes().iter().copied().map(subtype_choice))
        }
        Pending::TrashGrip { .. } => out.extend(
            g.runner
                .hand
                .iter()
                .map(|card| Action::Runner(Choice::Pick(card.uid))),
        ),
        Pending::Reward { source } => out.extend(
            g.available_rewards(*source)
                .map(|reward| Action::Runner(Choice::Mode(reward.key))),
        ),
        Pending::RemoveFromHeap { .. } => {
            if !g.heap_locked() {
                out.extend(
                    g.runner
                        .discard
                        .iter()
                        .map(|p| Action::Runner(Choice::Pick(p.uid))),
                );
            }
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::RunBoost {
            boost, selected, ..
        } => {
            out.extend(boost_choices(g, selected).map(|p| Action::Runner(Choice::Pick(p.uid))));
            if matches!(boost, trace7_cards::selection::RunBoost::Link(_)) {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::TradeRig { source } => {
            out.extend(
                g.trade_targets(*source)
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            if g.trade(*source).is_some_and(|trade| trade.optional) {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::TrashInstalled { .. } => out.extend(
            g.rig
                .iter()
                .map(|card| Action::Runner(Choice::Pick(card.uid))),
        ),
        Pending::MoveHost { .. } | Pending::InstallOtherProgram { .. } => {
            hosting::options(g, pending, out)
        }
        Pending::PaidMove(paid) => paid.options(g, out),
        Pending::DeclareClass { types, .. } => out.extend(class_choices(types)),
        Pending::RunTarget { .. } => {
            out.push(Action::Runner(Choice::Assign(None)));
            out.extend(
                g.servers
                    .iter()
                    .map(|s| Action::Runner(Choice::Assign(Some(s.id.clone())))),
            );
        }
        Pending::CentralAccess { .. } => {
            out.extend(["hq", "rd"].map(|id| Action::Runner(Choice::Assign(Some(id.to_owned())))))
        }
        Pending::ChooseBreachServer { skip_first, .. } => {
            let decline = Action::Runner(Choice::Assign(None));
            if *skip_first {
                out.push(decline.clone());
            }
            out.extend(
                g.servers
                    .iter()
                    .map(|s| Action::Runner(Choice::Assign(Some(s.id.clone())))),
            );
            if !*skip_first {
                out.push(decline);
            }
        }
        Pending::ChallengeServer { .. } => out.extend(
            g.servers
                .iter()
                .filter(|s| !s.ice.is_empty())
                .map(|s| Action::Runner(Choice::Assign(Some(s.id.clone())))),
        ),
        Pending::ServerIceTrash { .. } | Pending::DesignateServer { .. } => out.extend(
            g.servers
                .iter()
                .map(|s| Action::Runner(Choice::Assign(Some(s.id.clone())))),
        ),
        Pending::BoostBreaker { allow_ai, .. } => out.extend(
            g.boost_targets(*allow_ai)
                .map(|p| Action::Runner(Choice::Pick(p.uid))),
        ),
        Pending::AdjustPower { source } => {
            out.push(Action::Runner(Choice::Amount(1)));
            if g.piece(*source).is_some_and(|p| p.power > 0) {
                out.push(Action::Runner(Choice::Amount(-1)));
            }
        }
        Pending::PlaceVirus { source, kind } => {
            out.extend(
                virus::targets(g, *source, *kind).map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            if matches!(
                kind,
                trace7_cards::selection::VirusGrant::Program
                    | trace7_cards::selection::VirusGrant::Transfer
            ) {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::TransferViruses { .. } => {
            out.extend(virus::programs(g).map(|p| Action::Runner(Choice::Pick(p.uid))))
        }
        Pending::InterfaceCost(payment) => payment.options(g, out),
        Pending::SpendVirus(payment) => payment.options(g, out),
        Pending::AccessVirus { source } => {
            if let Some(offer) = crate::terms::AccessOffer::virus(g, *source) {
                offer.options(out);
            }
        }
        Pending::CombinedPump { source, fee, .. } => {
            let max = crate::pay::ability(g, *source).saturating_sub(*fee);
            out.extend((1..=max).map(|n| Action::Runner(Choice::Amount(n))));
        }
        Pending::VariablePump { source, .. } => {
            out.extend(
                (1..=crate::pay::ability(g, *source)).map(|n| Action::Runner(Choice::Amount(n))),
            );
        }
        Pending::BuyPower { source } => power::options(g, *source, out),
        Pending::SelectForStorage { .. } | Pending::InstallHeld { .. } => {
            holding::options(g, pending, out)
        }
        Pending::HostFromPile { source, area } => {
            program_hosts::search_options(g, *source, *area, out)
        }
        Pending::MoveProgram {
            source,
            filter,
            swap_cost,
        } => {
            let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
            if swap_cost.is_none() {
                out.extend(program_hosts::stack_targets(g, *filter).map(pick));
            } else if let Some(program) = program_hosts::swap_source(g, *source) {
                out.extend(program_hosts::replacements(g, program, *filter).map(pick));
            }
        }
        Pending::Resource(p) => resource::options(g, p, out),
        Pending::Host { .. } | Pending::Memory { .. } | Pending::OverMemory { .. } => {
            install::options(g, pending, out)
        }
        Pending::DiscountCost(offer) => offer.options(g, out),
        Pending::VariableInstall { price, .. } => {
            out.extend((0..=price.maximum).map(|n| Action::Runner(Choice::Amount(n))))
        }
        Pending::Return { .. } | Pending::OptionalRun { .. } | Pending::Discount { .. } => {
            returns::options(g, pending, out)
        }
        Pending::Mark { .. }
        | Pending::CounterRewards { .. }
        | Pending::TrashReward { .. }
        | Pending::AccessCredits { .. }
        | Pending::Order { .. }
        | Pending::Virus { .. }
        | Pending::Grip { .. }
        | Pending::MarkIce { .. }
        | Pending::SwapPassed { .. }
        | Pending::SwapAdjacent { .. }
        | Pending::Swap { .. } => reactions::options(g, pending, out),
        Pending::ShuffleCopy { .. }
        | Pending::TradeProgram { .. }
        | Pending::InstallFromHeap { .. }
        | Pending::HeapProgram { .. }
        | Pending::HeapBatch { .. }
        | Pending::RecycleInstalled { .. }
        | Pending::StackInstall { .. }
        | Pending::Charge { .. }
        | Pending::ChargeInstalled { .. }
        | Pending::DerezPower { .. }
        | Pending::AccessPower { .. }
        | Pending::Modes(_) => depths::options(g, pending, out),
        _ => routes::options(g, pending, out),
    }
}

/// The directive constrains the action that spends the click. A Run event
/// pays its own play costs here. Its later choice of server and any cost
/// to initiate that run belong to a separate instruction.
pub(crate) fn first_action(g: &Game, out: &mut Vec<Action>) {
    use crate::pay::Obligation;
    if !bonuses(g).any(|m| m == trace7_cards::Modifier::FirstActionRun) {
        return;
    }
    let satisfies = |action: &Action| match action {
        Action::Run(server) => g.server(server).map(|site| {
            Obligation::with_additional(
                !run::fees::basic(g, site).free() || run::fees::score_toll(g, site).is_some(),
            )
        }),
        Action::Play { uid, .. } => playable_hand(g)
            .find(|p| p.uid == *uid && p.id.card().has_subtype("run"))
            .map(|p| {
                Obligation::with_additional(
                    g.play_clicks(p.id) > 1
                        || extra_cost(g, p) > 0
                        || definition(p.id)
                            .is_some_and(|d| crate::effects::additional_play_cost(d, false, None)),
                )
            }),
        _ => None,
    };
    // Declining is implicit in spending the click elsewhere. No debit or
    // first-run marker is consumed by merely considering the alternatives.
    if out
        .iter()
        .any(|a| satisfies(a) == Some(Obligation::Required))
    {
        out.retain(|a| satisfies(a).is_some());
    }
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if let Some(pending) = &g.runner_pending {
        return pending_options(g, pending, out);
    }
    if g.side != Runner || g.runner.clicks == 0 {
        return;
    }
    // The order is also the stable tie break for policy and recorded picks.
    for p in playable_hand(g) {
        if !g.can_play_with_costs(p, g.play_clicks(p.id), false) {
            continue;
        }
        let Some(cost) = action_price(g, p) else {
            continue;
        };
        let uid = p.uid;
        if p.id.card().kind == Kind::Event {
            out.push(Action::Play { uid, cost });
        } else {
            out.push(Action::Install {
                uid,
                server: None,
                cost,
            });
        }
    }
    out.extend(
        routes::permitted(g, trace7_cards::Target::Any)
            .filter(|s| run::fees::basic(g, s).can_pay(g, true))
            .map(|s| Action::Run(s.id.clone())),
    );
    if g.basic_tag_removal().is_some() {
        out.push(Action::RemoveTag);
    }
    for p in action_sources(g) {
        if let Some(d) = g.ability_text(p) {
            for ability in d.abilities {
                let index = ability.id;
                if allowed(g, p, ability) {
                    out.push(Action::Ability { uid: p.uid, index });
                }
            }
        }
    }
}

fn boost_choices<'a>(g: &'a Game, selected: &'a [Uid]) -> impl Iterator<Item = &'a Piece> {
    g.boost_targets(true).filter(move |p| {
        selected.is_empty() || (p.id.card().has_subtype("cloud") && !selected.contains(&p.uid))
    })
}

/// A sole legal target can still require review of the actual price or
/// the loss of a conflicting installation, regardless of the prompt's source.
pub(crate) fn forced(g: &Game, action: &Action) -> bool {
    let free_install = || {
        install_pick(g, action).is_some_and(|pick| {
            let p = pick.for_price();
            cost(g, p) == 0 && conflicts(g, p).next().is_none()
        })
    };
    match g.runner_pending.as_ref() {
        // The player reviews a loss even when only one copy can pay it.
        Some(Pending::TradeProgram { .. } | Pending::TrashInstalled { .. }) => false,
        Some(Pending::InstallHeld {
            grant: holding::Grant::Storage { .. },
            ..
        }) => true,
        Some(Pending::BoardTarget { source, paid }) => targets::pending_rule(g, *source, *paid)
            .is_some_and(|rule| {
                matches!(
                    rule.action,
                    trace7_cards::selection::BoardAction::RemoveForNonVirus
                        | trace7_cards::selection::BoardAction::ReturnToHq
                        | trace7_cards::selection::BoardAction::Derez
                )
            }),
        Some(
            Pending::TransferViruses { .. }
            | Pending::SpendVirus(_)
            | Pending::MarkIce { .. }
            | Pending::SwapAdjacent { .. }
            | Pending::Swap { first: Some(_), .. }
            | Pending::Charge {
                optional: false, ..
            }
            | Pending::Return { .. }
            | Pending::MoveProgram {
                swap_cost: None, ..
            }
            | Pending::RunBoost { .. }
            | Pending::Host { .. }
            | Pending::MoveHost {
                optional: false,
                price: None,
                ..
            },
        ) => true,
        Some(Pending::Resource(p)) => match &p.question {
            resource::Question::Recover { top: true } => true,
            resource::Question::Install => free_install(),
            _ => false,
        },
        Some(
            Pending::Discount {
                review_target: false,
                ..
            }
            | Pending::HeapProgram { .. }
            | Pending::HostFromPile { area: Some(_), .. },
        ) => free_install(),
        _ => false,
    }
}

pub fn paid(g: &Game, out: &mut Vec<Action>) {
    paid_abilities(g, out);
    run::pump_options(g, out);
}

fn action_price(g: &Game, p: &Piece) -> Option<i16> {
    if p.id.card().kind == Kind::Event {
        discount::event_offer(g, p)
    } else {
        install::eligible(g, p).then(|| cost(g, p))
    }
}

fn play(g: &mut Game, uid: Uid, price: i16, event: bool) -> Result<()> {
    let p = playable_hand(g).find(|p| p.uid == uid).ok_or(INVALID)?;
    let from_heap = g.runner.discard.iter().any(|p| p.uid == uid);
    if event != (p.id.card().kind == Kind::Event)
        || action_price(g, p) != Some(price)
        || !g.can_play_with_costs(p, g.play_clicks(p.id), false)
    {
        return Err(INVALID);
    }
    let held = p.host.is_some();
    g.spend(Runner, g.play_clicks(p.id))?;
    let from = if from_heap {
        crate::Location::Discard
    } else if held {
        crate::Location::Hosted
    } else {
        crate::Location::Hand
    };
    if !event {
        return install::from_pile(g, uid, from);
    }
    discount::PlayTerms::Normal { basic: true, from }.begin(g, uid)
}

fn use_ability(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let p = action_sources(g).find(|p| p.uid == uid).ok_or(INVALID)?;
    let ability = g.printed_ability(p, index).ok_or(INVALID)?.ability;
    if !allowed(g, p, ability) {
        return Err(INVALID);
    }
    let resource_action = p.id.card().kind == Kind::Resource;
    let power = p.power;
    let captured = ability.cash_out_effect(g.ability_counters(p));
    g.spend(Runner, ability.cost.clicks().ok_or(INVALID)?)?;
    // A repeatable action may share a source with a once-per-turn ability.
    if ability.mark_on_activation() {
        let serial = g.serial;
        g.piece_mut(uid).ok_or(INVALID)?.used = Some(serial);
    }
    if matches!(
        ability.requirement,
        Some(trace7_cards::ability::Requirement::UnusedEquipmentInstall(
            _
        ))
    ) {
        g.runner_state.equipped.push(uid);
    }
    // Action reactions follow any suspended choices and cost reactions.
    if resource_action && g.runner_state.resource_action.replace(g.serial) != Some(g.serial) {
        notify(g, Event::FirstResourceAction)?;
    }
    // Put the continuation below all cost reactions. In particular a
    // core hit can interrupt the activation before a run target is chosen.
    if let Some(effect) = captured {
        g.effects(Runner, uid, &[effect])?;
    } else if let Some(sequence) = ability.per_power() {
        // The queue is a stack. Bind the whole sequence once so that
        // draw reactions cannot reset the number of remaining steps.
        for group in sequence.groups(power).rev() {
            g.effects(Runner, uid, group)?;
        }
    } else {
        g.effects(Runner, uid, ability.effects())?;
    }
    // A printed additional cost can itself suspend. In particular the
    // trash and core damage on Light the Fire form one activation cost.
    // Hold the trash observers below that damage and above the paid run.
    // A plain action has already paid its click. In particular, an
    // amount chosen later (Misdirection) is its own payment. A virus
    // source choice below also owns its outstanding counter debit.
    let immediate = match ability.cost {
        Cost::Click(_) | Cost::ClickVirus(_) => None,
        other => Some(other),
    };
    let action = crate::resolution::cost::optional(immediate, |g, cost| match cost {
        Cost::ClickThenPay(n) => crate::pay::ability_pay(g, uid, n),
        Cost::ClickAndPay(n) => crate::pay::activation(g, n),
        Cost::ClickAndTrash(_) => g.trash_for_ability(uid),
        Cost::ClickPower(n) => {
            let purpose = match ability.effects() {
                [Effect::Draw(count)] => Some(crate::CounterPurpose::Draw {
                    requested: *count,
                    cost: n,
                    remaining: 0,
                }),
                _ => None,
            };
            g.spend_power_for(uid, n.into(), purpose)?;
            if g.piece(uid).ok_or(INVALID)?.power == 0 {
                g.trigger(uid, Event::Emptied)?;
            }
            Ok(())
        }
        _ => Err(INVALID),
    });
    if let Some(extra) = ability.extra {
        action.finish_with(g, |g, _| g.effects(Runner, uid, extra.effects))?;
    } else {
        action.settle(g)?;
    }
    g.after_action()?;
    if let Cost::ClickVirus(n) = ability.cost {
        return virus::spend(g, uid, n, virus::Then::Done);
    }
    Ok(())
}

pub fn resolve(g: &mut Game, action: &Action) -> Result<()> {
    if g.side
        != g.runner_pending
            .as_ref()
            .map_or(Runner, Pending::respondent)
    {
        return Err(INVALID);
    }
    if g.phase == Phase::Runner {
        let Action::Runner(choice) = action else {
            return Err(INVALID);
        };
        let pending = g.runner_pending.take().ok_or(INVALID)?;
        return match pending {
            Pending::ProtectWith(sources) => sources.apply(g, choice),
            Pending::Protection(offer) => offer.apply(g, choice),
            Pending::BoardTarget { source, paid } => targets::apply(g, source, paid, choice),
            Pending::Temporary { source, prompt } => temporary::apply(g, source, prompt, choice),
            Pending::RevealedStack(offer) => offer.apply(g, choice),
            Pending::Stack {
                source,
                search,
                offer,
            } => stack::apply(g, source, search, offer, choice),
            Pending::Replenish { .. } => {
                match choice {
                    Choice::Pass => (),
                    Choice::Pick(target) if g.refill_targets().any(|p| p.uid == *target) => {
                        let p = g.piece_mut(*target).ok_or(INVALID)?;
                        p.credit_spent = (p.credit_spent - 1).max(0);
                        g.add_hosted_credits(*target, 1)?;
                    }
                    _ => return Err(INVALID),
                }
                finish(g)
            }
            Pending::ChooseInstallType { .. } | Pending::ChooseSetAside { .. } => {
                set_aside::resume(g, pending, choice)
            }
            Pending::PaintIce { source, ice } => match (ice, choice) {
                (None, Choice::Pick(target)) if paint_targets(g).any(|p| p.uid == *target) => ask(
                    g,
                    Pending::PaintIce {
                        source,
                        ice: Some(*target),
                    },
                ),
                (Some(ice), select) if paint_targets(g).any(|p| p.uid == ice) => {
                    let class = chosen_class(&PAINT_TYPES, select)?;
                    if !g.runner_state.painted.contains(&(ice, class)) {
                        g.runner_state.painted.push((ice, class));
                        g.record_type_grant(ice, source, None);
                    }
                    finish(g)
                }
                _ => Err(INVALID),
            },
            Pending::ChooseSubtype { source, ice } => {
                let Choice::Subtype(name) = choice else {
                    return Err(INVALID);
                };
                let subtype = g
                    .ice_subtypes()
                    .iter()
                    .copied()
                    .find(|ty| *ty == name.as_ref())
                    .ok_or(INVALID)?;
                grant_encounter_subtype(g, source, ice, subtype)?;
                finish(g)
            }
            Pending::Reward { source } => {
                let Choice::Mode(key) = *choice else {
                    return Err(INVALID);
                };
                let reward = g.reward(source, key).ok_or(INVALID)?;
                finish(g)?;
                if reward.power != 0 {
                    g.spend_power(source, reward.power)?;
                }
                if let Some(effect) = reward.effect {
                    g.effects(Runner, source, &[effect])?;
                }
                Ok(())
            }
            Pending::RemoveFromHeap { source, credits } => {
                if matches!(choice, Choice::Pass) {
                    return finish(g);
                }
                let Choice::Pick(uid) = *choice else {
                    return Err(INVALID);
                };
                if g.heap_locked() || !g.runner.discard.iter().any(|p| p.uid == uid) {
                    return Err(INVALID);
                }
                finish(g)?;
                g.remove_from_game(uid)?;
                g.card_gain(source, Runner, credits)
            }
            Pending::RunBoost {
                source,
                boost,
                mut selected,
            } => {
                use trace7_cards::selection::RunBoost;
                if matches!(choice, Choice::Pass) && matches!(boost, RunBoost::Link(_)) {
                    return finish(g);
                }
                let Choice::Pick(target) = *choice else {
                    return Err(INVALID);
                };
                let cloud = boost_choices(g, &selected)
                    .find(|p| p.uid == target)
                    .ok_or(INVALID)?
                    .id
                    .card()
                    .has_subtype("cloud");
                if let RunBoost::Link(n) = boost {
                    let amount = link(g).checked_mul(n).ok_or(INVALID)?;
                    g.grant_strength(target, run::StrengthGrant::Run(amount))?;
                    selected.push(target);
                    if cloud && boost_choices(g, &selected).next().is_some() {
                        return ask(
                            g,
                            Pending::RunBoost {
                                source,
                                boost,
                                selected,
                            },
                        );
                    }
                }
                finish(g)?;
                match boost {
                    RunBoost::Link(_) => {}
                    RunBoost::NextRun(n) => g.runner_state.next_boost = Some((source, target, n)),
                    RunBoost::TurnStrength(n) => {
                        g.grant_strength(target, run::StrengthGrant::Turn(n))?
                    }
                    RunBoost::Strength(n) => {
                        g.grant_strength(target, run::StrengthGrant::Run(n))?;
                    }
                    RunBoost::Grip => {
                        g.grant_strength(target, run::StrengthGrant::Grip)?;
                    }
                    // Previous saves opened the breaker choice before
                    // payment. Only that continuation still owes [trash].
                    RunBoost::Bind(Event::Activated) => {
                        g.effects(
                            Runner,
                            source,
                            &[Effect::Runner(RunnerEffect::StrengthenByGrip(target))],
                        )?;
                        g.trash_for_ability(source)?;
                    }
                    RunBoost::Bind(_) => return Err(INVALID),
                }
                Ok(())
            }
            Pending::TradeRig { source } => match *choice {
                Choice::Pass if g.trade(source).is_some_and(|t| t.optional) => finish(g),
                Choice::Pick(uid) => {
                    let terms = g.trade_terms(source, uid).ok_or(INVALID)?;
                    finish(g)?;
                    terms.resolve(g)
                }
                _ => Err(INVALID),
            },
            Pending::TrashInstalled { .. } => {
                let Choice::Pick(uid) = *choice else {
                    return Err(INVALID);
                };
                if !g.rig.iter().any(|p| p.uid == uid) {
                    return Err(INVALID);
                }
                finish(g)?;
                g.trash_by(Runner, uid)
            }
            Pending::TrashGrip { source, index } => {
                let Choice::Pick(uid) = *choice else {
                    return Err(INVALID);
                };
                if !g.runner.hand.iter().any(|p| p.uid == uid) {
                    return Err(INVALID);
                }
                let a = g
                    .piece(source)
                    .and_then(|p| g.printed_ability(p, index))
                    .map(|text| text.ability)
                    .ok_or(INVALID)?;
                if a.cost != Cost::TrashGrip {
                    return Err(INVALID);
                }
                finish(g)?;
                paid::effects(g, source, a)?;
                g.trash_grip_cost(&[uid])
            }
            Pending::PaidMove(paid) => paid.apply(g, choice),
            Pending::MoveHost { .. } | Pending::InstallOtherProgram { .. } => {
                hosting::resume(g, pending, choice)
            }
            Pending::DeclareClass { source, types } => {
                let class = chosen_class(&types, choice)?;
                if !g.rig.iter().any(|p| p.uid == source && p.faceup) {
                    return Err(INVALID);
                }
                g.runner_state.declarations.push((source, class));
                finish(g)
            }
            Pending::RunTarget { source } => {
                let Choice::Assign(site) = choice else {
                    return Err(INVALID);
                };
                if let Some(site) = site {
                    if g.server(site).is_none() {
                        return Err(INVALID);
                    }
                    g.runner_state.run_targets.push((source, site.clone()));
                }
                finish(g)
            }
            Pending::CentralAccess {
                source,
                amount,
                cost,
            } => {
                let Choice::Assign(Some(id)) = choice else {
                    return Err(INVALID);
                };
                let i = match id.as_str() {
                    "hq" => 0,
                    "rd" => 1,
                    _ => return Err(INVALID),
                };
                let total = g.run.as_ref().ok_or(INVALID)?.central_access[i]
                    .checked_add(u16::from(amount))
                    .ok_or("Access limit")?;
                g.spend_power(source, cost)?;
                g.run.as_mut().ok_or(INVALID)?.central_access[i] = total;
                finish(g)
            }
            Pending::ChallengeServer { source, bonus } => {
                let Choice::Assign(Some(id)) = choice else {
                    return Err(INVALID);
                };
                let site = g
                    .servers
                    .iter()
                    .position(|s| &s.id == id && !s.ice.is_empty())
                    .ok_or(INVALID)?;
                finish(g)?;
                g.effects(
                    Runner,
                    source,
                    &[Effect::RunnerPile(
                        trace7_cards::selection::RunnerPile::ChallengeIce { site, bonus },
                    )],
                )
            }
            Pending::ServerIceTrash { source } => {
                let Choice::Assign(Some(id)) = choice else {
                    return Err(INVALID);
                };
                let site = g.servers.iter().position(|s| &s.id == id).ok_or(INVALID)?;
                finish(g)?;
                g.effects(Runner, source, &[Effect::TrashProtectingIce(site)])
            }
            Pending::ChooseBreachServer { source, .. } => {
                let Choice::Assign(site) = choice else {
                    return Err(INVALID);
                };
                g.runner_state
                    .chosen_breach
                    .retain(|(owner, ..)| *owner != source);
                if let Some(site) = site {
                    if g.server(site).is_none() {
                        return Err(INVALID);
                    }
                    g.runner_state
                        .chosen_breach
                        .push((source, site.clone(), g.serial));
                }
                finish(g)
            }
            Pending::DesignateServer { source, .. } => {
                let Choice::Assign(Some(site)) = choice else {
                    return Err(INVALID);
                };
                if g.server(site).is_none() || !g.rig.iter().any(|p| p.uid == source && p.faceup) {
                    return Err(INVALID);
                }
                g.runner_state.designated.push((source, site.clone()));
                finish(g)
            }
            Pending::BoostBreaker {
                source,
                unpaid_power,
                amount,
                allow_ai,
            } => {
                let Choice::Pick(target) = *choice else {
                    return Err(INVALID);
                };
                if !g.boost_targets(allow_ai).any(|p| p.uid == target) {
                    return Err(INVALID);
                }
                if unpaid_power > 0 {
                    g.spend_power(source, unpaid_power)?;
                }
                g.grant_strength(target, run::StrengthGrant::Encounter(amount))?;
                finish(g)
            }
            Pending::AdjustPower { source } => {
                match choice {
                    Choice::Amount(1) => g.add_power(source, 1)?,
                    Choice::Amount(-1) => g.spend_power(source, 1)?,
                    _ => return Err(INVALID),
                }
                finish(g)
            }
            Pending::PlaceVirus { source, kind } => virus::resolve(g, source, kind, choice),
            Pending::TransferViruses { count, .. } => {
                let Choice::Pick(uid) = *choice else {
                    return Err(INVALID);
                };
                if !virus::programs(g).any(|p| p.uid == uid) {
                    return Err(INVALID);
                }
                virus::place(g, uid, count)?;
                finish(g)
            }
            Pending::InterfaceCost(payment) => {
                finish(g)?;
                payment.resume(g, choice)
            }
            Pending::SpendVirus(payment) => payment.resume(g, choice),
            Pending::AccessVirus { source } => {
                let answer = crate::terms::AccessOffer::virus(g, source)
                    .and_then(|offer| offer.choose(choice))
                    .ok_or(INVALID)?;
                run::extra_access(g, answer.extra() as usize)?;
                finish(g)
            }
            Pending::CombinedPump { source, from, fee } => {
                let Choice::Amount(n) = *choice else {
                    return Err(INVALID);
                };
                finish(g)?;
                g.pay_combined_boost(source, from, n + fee, n)
            }
            Pending::VariablePump { source, from } => {
                let Choice::Amount(n) = *choice else {
                    return Err(INVALID);
                };
                finish(g)?;
                g.pay_mixed_boost(source, from, n, n)
            }
            Pending::BuyPower { source } => power::resume(g, source, choice),
            Pending::SelectForStorage { .. } | Pending::InstallHeld { .. } => {
                holding::resume(g, pending, choice)
            }
            Pending::HostFromPile { source, area } => {
                program_hosts::search_resume(g, source, area, choice)
            }
            Pending::MoveProgram {
                source,
                filter,
                swap_cost,
            } => program_hosts::resolve(g, source, filter, swap_cost, choice),
            Pending::Resource(p) => resource::resume(g, *p, choice),
            Pending::Host { .. } | Pending::Memory { .. } | Pending::OverMemory { .. } => {
                install::resume(g, pending, choice)
            }
            Pending::DiscountCost(offer) => offer.apply(g, choice),
            Pending::VariableInstall { incoming, price } => {
                let Choice::Amount(n) = *choice else {
                    return Err(INVALID);
                };
                install::buy_power(g, incoming, price, n)
            }
            Pending::Return { .. } | Pending::OptionalRun { .. } | Pending::Discount { .. } => {
                returns::resume(g, pending, choice)
            }
            Pending::Mark { .. }
            | Pending::CounterRewards { .. }
            | Pending::TrashReward { .. }
            | Pending::AccessCredits { .. }
            | Pending::Order { .. }
            | Pending::Virus { .. }
            | Pending::Grip { .. }
            | Pending::MarkIce { .. }
            | Pending::SwapPassed { .. }
            | Pending::SwapAdjacent { .. }
            | Pending::Swap { .. } => reactions::resume(g, pending, choice),
            Pending::ShuffleCopy { .. }
            | Pending::TradeProgram { .. }
            | Pending::InstallFromHeap { .. }
            | Pending::HeapProgram { .. }
            | Pending::HeapBatch { .. }
            | Pending::RecycleInstalled { .. }
            | Pending::StackInstall { .. }
            | Pending::Charge { .. }
            | Pending::ChargeInstalled { .. }
            | Pending::DerezPower { .. }
            | Pending::AccessPower { .. }
            | Pending::Modes(_) => depths::resume(g, pending, choice),
            _ => routes::resume(g, pending, choice),
        };
    }
    match action {
        Action::Play { uid, cost } => play(g, *uid, *cost, true),
        Action::Install {
            uid,
            server: None,
            cost,
        } => play(g, *uid, *cost, false),
        Action::Ability { uid, index } if is_paid(g, *uid, *index) => resolve_paid(g, *uid, *index),
        Action::Ability { uid, index } => use_ability(g, *uid, *index),
        Action::RemoveTag => {
            let price = g.basic_tag_removal().ok_or(INVALID)?;
            use crate::resolution::cost::{credits, debit};
            let at = debit(|g| g.spend(Runner, 1))
                .and(credits(price, crate::pay::pay_remove_tag))
                .pay(g)?;
            After::RemoveTag.paid(g, at)?;
            g.after_action()
        }
        _ => Err(INVALID),
    }
}

/// Searches notify the Corp before looking at the stack. If a random
/// discard interrupts, the checkpoint retains the precise search rule.
pub(crate) fn search_stack(g: &mut Game, next: After) -> Result<()> {
    if !g
        .corp_agenda_text()
        .any(|p| g.matches_trigger(p, Event::SearchedStack))
    {
        return after(g, next);
    }
    g.queue.push(crate::effects::Task::RunnerAfter(next));
    g.scored_reactions(Event::SearchedStack, false)
}

pub fn effect(g: &mut Game, uid: Uid, effect: RunnerEffect) -> Result<()> {
    let p = g.piece(uid).ok_or(INVALID)?;
    match effect {
        RunnerEffect::DrawForBadPublicity(n) => {
            g.draw(Runner, usize::from(n) * usize::from(g.effective_bad_pub()))
        }
        RunnerEffect::InstallFromHeapFree => {
            if !g.heap_locked()
                && g.runner
                    .discard
                    .iter()
                    .any(|p| p.uid == uid && eligible_free(g, p))
            {
                install_free_from(g, uid, true, None)?;
            }
            Ok(())
        }
        RunnerEffect::SpendPowerIfAny => {
            if p.power > 0 {
                g.spend_power(uid, 1)?;
            }
            Ok(())
        }
        RunnerEffect::RemoveFromHeapForCredits(credits) => {
            if g.runner.discard.is_empty() || g.heap_locked() {
                return Ok(());
            }
            interrupt(
                g,
                Pending::RemoveFromHeap {
                    source: uid,
                    credits,
                },
            )
        }
        RunnerEffect::StrengthenByGrip(target) => {
            g.grant_strength(target, run::StrengthGrant::Grip)
        }
        RunnerEffect::RunBoost(boost) => {
            if g.boost_targets(true).next().is_none() {
                return Ok(());
            }
            interrupt(
                g,
                Pending::RunBoost {
                    source: uid,
                    boost,
                    selected: Vec::new(),
                },
            )
        }
        RunnerEffect::Reward => interrupt(g, Pending::Reward { source: uid }),
        RunnerEffect::BoardTarget => targets::start(g, uid),
        RunnerEffect::ChooseBreachServer => {
            let skip_first = matches!(
                definition(p.id).and_then(|d| d.alternative_breach),
                Some(trace7_cards::AlternativeBreach::GainFirstChosen(_))
            );
            interrupt(
                g,
                Pending::ChooseBreachServer {
                    source: uid,
                    skip_first,
                },
            )
        }
        RunnerEffect::ReplenishRecurring => {
            if g.refill_targets().next().is_none() {
                return Ok(());
            }
            interrupt(g, Pending::Replenish { source: uid })
        }
        RunnerEffect::RewardEmptyPool(amount) => {
            g.runner_state.empty_pool = Some(g.serial);
            g.gain(Runner, amount)
        }
        RunnerEffect::TrashIfEmpty => {
            if p.credits == 0 && g.rig.iter().any(|q| q.uid == uid) {
                g.trash_by(Runner, uid)?;
            }
            Ok(())
        }
        RunnerEffect::BlockOuterIce => {
            g.runner_state.outer_ice_block = Some(g.serial);
            Ok(())
        }
        RunnerEffect::TradeRig => {
            if g.trade_targets(uid).next().is_none() {
                return Ok(());
            }
            interrupt(g, Pending::TradeRig { source: uid })
        }
        RunnerEffect::TrashInstalled => {
            if g.rig.is_empty() {
                return Ok(());
            }
            interrupt(g, Pending::TrashInstalled { source: uid })
        }
        RunnerEffect::Response(e) => resource::resolve_effect(g, uid, e),
        RunnerEffect::TopFromHeap => resource::recover(g, uid, true),
        RunnerEffect::Charge { optional } => depths::charge(g, uid, optional),
        RunnerEffect::SetAsideInstall(count) => {
            reactions::interrupt(g, Pending::ChooseInstallType { source: uid, count })
        }
        RunnerEffect::SelectForStorage => holding::begin_batch(g, uid),
        RunnerEffect::HostGripCopy => holding::host_copy(g, uid),
        RunnerEffect::RestoreHeldCopies => {
            for p in &mut g.hosted {
                if p.host == Some(uid) {
                    p.faceup = true;
                }
            }
            Ok(())
        }
        RunnerEffect::TakeHeld => g.effects(
            Runner,
            uid,
            &[Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::RetrieveHosted(uid),
            )],
        ),
        RunnerEffect::InstallOnSource => g.effects(
            Runner,
            uid,
            &[Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::InstallProgramFree(uid),
            )],
        ),
        RunnerEffect::ReturnFromSource => g.effects(
            Runner,
            uid,
            &[Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::ReturnInstalled(uid),
            )],
        ),
        RunnerEffect::TrashHostedPrograms => {
            let cards: Vec<_> = g
                .rig
                .iter()
                .filter(|p| p.host == Some(uid))
                .map(|p| p.uid)
                .collect();
            for card in cards {
                g.trash_by(Runner, card)?;
            }
            Ok(())
        }
        RunnerEffect::InstallHeld => holding::offer_storage_install(g, uid),
        RunnerEffect::InstallHostedProgram => holding::offer_install(g, uid, 0, false),
        RunnerEffect::OfferHeldInstall(discount) => holding::offer_install(g, uid, discount, true),
        RunnerEffect::HostStack { count } => holding::host_stack(g, uid, count),
        RunnerEffect::HostFromPile => interrupt(
            g,
            Pending::HostFromPile {
                source: uid,
                area: None,
            },
        ),
        RunnerEffect::SearchToGrip(filter) => search_stack(
            g,
            After::SearchToGrip {
                source: uid,
                filter,
            },
        ),
        RunnerEffect::StackInstalled(filter) => {
            if program_hosts::stack_targets(g, filter).next().is_none() {
                return Ok(());
            }
            interrupt(
                g,
                Pending::MoveProgram {
                    source: uid,
                    filter,
                    swap_cost: None,
                },
            )
        }
        RunnerEffect::SearchStack(search) => stack::start(g, uid, search),
        RunnerEffect::PayInstalledVirusesForDraw { cost, requested } => {
            virus::pay_installed(g, uid, cost, requested)
        }
        RunnerEffect::SearchProgram => search_stack(g, After::SearchProgram(uid)),
        RunnerEffect::ReplaceFromStack { discount } => {
            if g.rig.iter().any(|p| p.uid != uid) {
                interrupt(
                    g,
                    Pending::RecycleInstalled {
                        source: uid,
                        discount,
                    },
                )?;
            }
            Ok(())
        }
        RunnerEffect::InstallProgramFromHeap => depths::install_from_heap(g, uid),
        RunnerEffect::SearchTemporaryProgram => temporary::offer(g, uid, ProgramPrompt::ChoosePile),
        RunnerEffect::ReturnRunProgram => temporary::return_run_program(g),
        RunnerEffect::ReturnProgramToStack => temporary::return_program(g, uid, None),
        RunnerEffect::OfferGripUntilRunEnd => temporary::offer(g, uid, ProgramPrompt::Grip),
        RunnerEffect::TrashTemporaryPrograms => temporary::trash_programs(g),
        RunnerEffect::TrashUsedProgram => temporary::offer(g, uid, ProgramPrompt::Used),
        RunnerEffect::OfferHeapProgram => {
            if heap_programs(g).any(|p| p.uid == uid) {
                interrupt(
                    g,
                    Pending::InstallFromHeap {
                        source: uid,
                        offer: HeapOffer::Encounter,
                    },
                )?;
            }
            Ok(())
        }
        RunnerEffect::OfferReinstall => {
            if depths::reinstallable(g, uid) {
                reactions::interrupt(
                    g,
                    Pending::InstallFromHeap {
                        source: uid,
                        offer: HeapOffer::Install,
                    },
                )?;
            }
            Ok(())
        }
        RunnerEffect::OfferHeapInstall => {
            if heap_installable(g, uid) {
                reactions::interrupt(
                    g,
                    Pending::InstallFromHeap {
                        source: uid,
                        offer: HeapOffer::LoseClick,
                    },
                )?;
            }
            Ok(())
        }
        RunnerEffect::FreeGripInstall(limit) => returns::offer_install(
            g,
            uid,
            install::Grant::Waive,
            AfterInstall::Done,
            Some(trace7_cards::selection::GripInstall::PrintedCostAtMost(
                limit,
            )),
            false,
        ),
        RunnerEffect::DiscountInstall {
            cards,
            amount,
            review_target,
        } => returns::offer_install(
            g,
            uid,
            install::Grant::Discount(
                if cards == trace7_cards::selection::GripInstall::ProgramsOnPower {
                    p.power
                } else {
                    amount
                },
            ),
            AfterInstall::Done,
            Some(cards),
            review_target,
        ),
        RunnerEffect::InstallEquipment { discount, charge } => {
            let after = if charge {
                AfterInstall::Charge
            } else {
                AfterInstall::Done
            };
            returns::offer_install(
                g,
                uid,
                install::Grant::Discount(discount),
                after,
                None,
                false,
            )
        }
        RunnerEffect::ExtraAccessPerVirus => {
            if g.viruses(p) > 1 {
                interrupt(g, Pending::AccessVirus { source: uid })?;
            }
            Ok(())
        }
        RunnerEffect::ExtraAccessForPower(max) => depths::access(g, uid, max),
        RunnerEffect::ExtraMultiAccess => depths::access(g, uid, 0),
        RunnerEffect::ExtraAccess(n) => run::extra_access(g, n.into()),
        RunnerEffect::GrantRunAccess => g.grant_run_access(uid),
        RunnerEffect::TrashNextAccess => {
            g.run.as_mut().ok_or(INVALID)?.trash_next_access = Some(uid);
            Ok(())
        }
        RunnerEffect::TrashOnAccess(target) => {
            if g.accessed_card() == Some(target)
                && !g.corp.discard.iter().any(|p| p.uid == target)
                && g.piece(target).is_some_and(|p| !g.runner_trash_blocked(p))
            {
                run::trash_after_payment(g, target)?;
            }
            Ok(())
        }
        RunnerEffect::ChooseModes => depths::modes(g, uid),
        RunnerEffect::BuyPower => power::purchase(g, uid),
        RunnerEffect::Power(n) if n < 0 => {
            g.spend_power(uid, u8::try_from(n.unsigned_abs()).map_err(|_| INVALID)?)
        }
        RunnerEffect::Power(n) => g.add_power(uid, n),
        RunnerEffect::ReturnCorpCard => returns::start(g, uid, Side::Corp),
        RunnerEffect::ReturnForDiscount => returns::start(g, uid, Runner),
        RunnerEffect::OptionalRun(target) => {
            if routes::can_offer(g, target) {
                reactions::interrupt(
                    g,
                    Pending::OptionalRun {
                        source: uid,
                        target,
                    },
                )?;
            }
            Ok(())
        }
        RunnerEffect::TrashHosted => {
            let programs: Vec<_> = g
                .rig
                .iter()
                .filter(|p| p.host == Some(uid))
                .map(|p| p.uid)
                .collect();
            for target in programs {
                g.trash_by(Runner, target)?;
            }
            Ok(())
        }
        RunnerEffect::BonusBreach(server) => {
            let run = g.run.as_mut().ok_or(INVALID)?;
            if run.server == server.id() {
                let slot = match server {
                    trace7_cards::Central::Hq => 0,
                    trace7_cards::Central::Rd => 1,
                    trace7_cards::Central::Archives => return Err(INVALID),
                };
                run.central_access[slot] += 1;
            } else {
                run.defer_successful_end(uid);
            }
            Ok(())
        }
        RunnerEffect::IdentifyMark => {
            if g.runner_state.mark.is_none() {
                const CENTRAL_COUNT: usize = 3;
                let index = g.random(CENTRAL_COUNT);
                let server = g.servers.get(index).ok_or(INVALID)?.id.clone();
                g.record_occurrence(crate::Occurrence::MarkIdentified(server.clone()));
                g.runner_state.mark = Some(server);
            }
            Ok(())
        }
        RunnerEffect::ShuffleCopy => depths::shuffle_copy(g, uid),
        RunnerEffect::LimitIceRezzes(limit) => {
            let run = g.run.as_mut().ok_or(INVALID)?.run_effects_mut();
            run.ice_rezzes_left = Some(run.ice_rezzes_left.unwrap_or(limit).min(limit));
            Ok(())
        }
        RunnerEffect::MoveHost => hosting::offer(g, uid, uid, false),
        RunnerEffect::MoveInstalled => Err("Missing installed program"),
        RunnerEffect::InstallOtherProgramFree(filter) => hosting::offer_program(g, uid, filter),
        RunnerEffect::PaintIce => {
            if paint_targets(g).next().is_none() {
                return Ok(());
            }
            interrupt(
                g,
                Pending::PaintIce {
                    source: uid,
                    ice: None,
                },
            )
        }
        RunnerEffect::AddEncounterSubtype(class) => {
            let Some(ice) = g.run.as_ref().and_then(|run| run.ice) else {
                return Ok(());
            };
            grant_encounter_subtype(g, uid, ice, class.subtype().ok_or(INVALID)?)
        }
        RunnerEffect::DeclareClass(types) => {
            interrupt(g, Pending::DeclareClass { source: uid, types })
        }
        RunnerEffect::ReturnSelfToGrip => {
            if g.rig.iter().any(|p| p.uid == uid) {
                g.return_to_hand(uid)?;
            } else if g.runner.resolving.iter().any(|p| p.uid == uid) {
                let event = g.detach(uid)?;
                g.give_to_hand(event, crate::Location::Resolving);
            }
            Ok(())
        }
        RunnerEffect::OptionalRunTarget => interrupt(g, Pending::RunTarget { source: uid }),
        RunnerEffect::RunSelected(spec) => {
            if let Some(site) = g.selected_site(uid).map(str::to_owned) {
                run::start(g, &site, Some(uid), spec)?;
            }
            Ok(())
        }
        RunnerEffect::ReserveToProgram(discount) => set_aside::reserve_to_program(g, uid, discount),
        RunnerEffect::ReturnReserved => set_aside::return_reserved(g, uid),
        RunnerEffect::ReserveTop {
            count,
            discount,
            keep,
        } => set_aside::reserve(g, uid, count, discount, keep),
        RunnerEffect::HostIdentity(id) => {
            let guest = g.create_copy(id)?;
            g.host_card(guest, uid, true)
        }
        RunnerEffect::ChallengeServer(bonus) => {
            if g.servers.iter().all(|s| s.ice.is_empty()) {
                return Ok(());
            }
            interrupt(g, Pending::ChallengeServer { source: uid, bonus })
        }
        RunnerEffect::ChooseServerForIceTrash => {
            interrupt(g, Pending::ServerIceTrash { source: uid })
        }
        RunnerEffect::DesignateServer(designation) => interrupt(
            g,
            Pending::DesignateServer {
                source: uid,
                designation,
            },
        ),
        RunnerEffect::AdjustPower => interrupt(g, Pending::AdjustPower { source: uid }),
        RunnerEffect::CheckHost => virus::check_host(g, uid),
        RunnerEffect::PlaceVirus(kind) => virus::offer(g, uid, kind),
        RunnerEffect::TransferViruses(n) => virus::transfer(g, uid, n),
        RunnerEffect::EncounterBonus(n) => g.grant_strength(uid, run::StrengthGrant::Encounter(n)),
        RunnerEffect::Boost(n) => {
            g.paid_boost(uid, n, None, None, false)?;
            Ok(())
        }
        RunnerEffect::MarkIce => reactions::mark_ice(g, uid),
        RunnerEffect::OptionalRunMark => reactions::interrupt(g, Pending::Mark { source: uid }),
        RunnerEffect::OptionalTrashReward(reward) => reactions::interrupt(
            g,
            Pending::TrashReward {
                source: uid,
                reward,
            },
        ),
        RunnerEffect::GainForLink { minimum, amount } => {
            if link(g) >= minimum {
                g.effects(Runner, uid, &[Effect::Gain(amount)])?;
            }
            Ok(())
        }
        RunnerEffect::OptionalAccessCredits => reactions::access_credits(g, uid),
        RunnerEffect::OptionalInstall => reactions::grip(g, uid, false),
        RunnerEffect::InstallHardwareOrResource => reactions::grip(g, uid, true),
        RunnerEffect::SwapPassedIce => reactions::swap_passed(g, uid),
        RunnerEffect::SwapIce => reactions::swap(g, uid),
        RunnerEffect::ApproachBypass(accepted) => {
            let r = g.run.as_mut().ok_or("Missing run")?;
            r.mark_used(uid);
            if accepted {
                r.prepaid_bypass = r.ice;
            }
            Ok(())
        }
        RunnerEffect::OfferJackOut => g.trigger(uid, Event::ExposureFinished),
        RunnerEffect::RevealAccess | RunnerEffect::RequireTrash => {
            let target = g.accessed_card().ok_or(INVALID)?;
            let print = g.piece(target).ok_or(INVALID)?.id;
            g.reveal_by_corp(print);
            if matches!(effect, RunnerEffect::RequireTrash) {
                g.runner_state.required_trash = Some(target);
            }
            Ok(())
        }
        RunnerEffect::BottomAccess => {
            g.bottom_accessed_rd(None);
            Ok(())
        }
        RunnerEffect::ExposeApproached => {
            let r = g.run.as_mut().ok_or(INVALID)?;
            let ice = r.ice.ok_or(INVALID)?;
            r.mark_used(uid);
            g.trigger(uid, Event::ExposureFinished)?;
            g.expose(ice)
        }
        RunnerEffect::RunAt { target, spec } => {
            let server = target.id();
            if g.run.is_none()
                && routes::targets(g, spec.target).any(|s| s == server)
                && g.server(&server)
                    .is_some_and(|s| run::fees::quote(g, s).can_pay(g, false))
            {
                run::start(g, &server, Some(uid), spec)?;
            }
            Ok(())
        }
        RunnerEffect::StoreRunCreditsFromPower => {
            let amount = p.power;
            g.runner_state.run_credit_source = Some((uid, p.handle));
            g.add_hosted_credits(uid, amount)
        }
        RunnerEffect::ClearRunCredits => {
            let (power, balance, handle) = (p.power, p.credits, p.handle);
            if g.runner_state.run_credit_source.take() == Some((uid, handle))
                && g.rig.iter().any(|q| q.uid == uid)
            {
                if power > 0 {
                    g.spend_power(uid, 1)?;
                }
                if balance > 0 {
                    g.clear_hosted_credits(uid)?;
                }
            }
            Ok(())
        }
        RunnerEffect::JackOut if g.run.is_none() => Ok(()),
        // Leaving the run can fail even when the ability's own cost was
        // payable. Keep that cost paid and let the run continue.
        RunnerEffect::JackOut => {
            if g.run
                .as_ref()
                .is_some_and(|r| !r.jack_locked() && r.can_afford_exit(g))
            {
                crate::run::jack_out(g)?;
            }
            Ok(())
        }
        RunnerEffect::ConvertVirus(rate) => {
            let gain = g.viruses(p).checked_mul(rate).ok_or(INVALID)?;
            g.clear_viruses(uid)?;
            g.gain(Runner, gain)
        }
        RunnerEffect::CashInVirus(rate) => {
            let gain = g.viruses(p).checked_mul(rate).ok_or(INVALID)?;
            g.effects(Runner, uid, &[Effect::Gain(gain)])?;
            g.trash_for_ability(uid)
        }
        RunnerEffect::DerezHostAt(threshold) => {
            if g.viruses(p) >= i16::from(threshold)
                && let Some(host) = p.host.filter(|uid| g.piece(*uid).is_some_and(|h| h.rezzed))
            {
                g.derez_by(crate::Side::Runner, host)?;
            }
            Ok(())
        }
    }
}

mod exposure;
pub use exposure::{Exposure, ExposureAttempt};

pub fn run_start(g: &mut Game) -> Result<()> {
    reactions::run_start(g)
}

pub fn start(g: &mut Game) -> Result<()> {
    // Recurring credit accounts refill before start-of-turn triggers.
    fn refill(g: &Game, p: &Piece) -> Option<(Uid, i16)> {
        let balance = g.refresh_balance(p)?;
        (balance > p.credits || p.credit_spent > 0).then_some((p.uid, balance))
    }
    if let Some((uid, n)) = refill(g, &g.runner.identity) {
        g.refill_hosted_credits(uid, n);
    }
    if let Some((uid, n)) = g.current(Runner).and_then(|p| refill(g, p)) {
        g.refill_hosted_credits(uid, n);
    }
    for i in 0..g.rig.len() {
        if g.rig[i].faceup
            && let Some((uid, n)) = refill(g, &g.rig[i])
        {
            g.refill_hosted_credits(uid, n);
        }
    }
    notify(g, Event::TurnStarted)
}

pub fn turn_end(g: &mut Game) -> Result<()> {
    g.runner_state.ice_rezzed_this_turn.clear();
    g.runner_state.equipped.clear();
    if g.active == Runner {
        g.runner_state.run_targets.clear();
        g.runner_state.installed_program = None;
        g.runner_state.installed_hardware = None;
    }
    reactions::end_triggers(g)
}

#[cfg(test)]
mod tests;
