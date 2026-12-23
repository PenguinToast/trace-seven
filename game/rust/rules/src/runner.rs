//! Runner action phase and private installation/search continuations.
//! The registry describes what a card does. This layer owns timing,
//! movement and costs shared by each print with the same instructions.
pub(crate) mod hosting;
mod install;
mod memory;
pub(crate) mod program_hosts;
pub(crate) mod protect;
pub use memory::unused_memory;
pub(crate) mod paid;
pub mod resource;
pub(crate) mod set_aside;
pub use paid::{ability_price, is_paid, paid_abilities, resolve_paid};
mod depths;
pub(crate) mod holding;
pub use depths::{After, Mode, Modes, programs, rd_access};
pub(crate) use depths::{after, mode_warning};
pub(crate) use depths::{heap_programs, install_from_discard, install_from_trash, stack_choices};
mod power;
mod reactions;
pub(crate) mod virus;
pub(crate) use reactions::{access_left, access_trash, derezzed, enforce_hosts, passed_ice};
mod returns;
pub use reactions::{Trigger, notify, triggers};
pub(crate) use reactions::{
    after_break, interrupt, notify_host, notify_on, trash_reactions, trashed,
};
pub(crate) use reactions::{after_first_event, ice_rezzed, observe, played};
pub(crate) use reactions::{archive_replacements, exchange};
pub use returns::AfterInstall;
pub(crate) use returns::discount;
mod routes;
pub(crate) mod stack;
pub(crate) mod targets;
pub(crate) use depths::heap_installable;
pub(crate) use install::memory_cost;
pub use install::{
    conflicts, cost, enforce_memory, install_price, max_memory, memory, needs_memory, printed_cost,
    replacement_options,
};
pub(crate) use reactions::{agenda_accessed, bypassed};
pub(crate) use returns::has_install;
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) omitted_start: Option<crate::PrintId>,
    /// Capture printed cost before the physical card leaves the rig. On-trash
    /// triggers may resolve a different event before this one is played.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) scrap: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) damaged_by_corp: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suffered_meat: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suffered_net: Option<u32>,
    /// Physical targets of one trash instruction, including hosted cards
    /// lost by rule. Discard reactions are held until the choice is final.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) heap_targets: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) muted: Vec<(Uid, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) extra_rez: Vec<(Uid, u32, i16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bottom_after_draw: Option<Uid>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) recheck_corp_score: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tag_escape: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) resource_action: Option<u32>,
    /// A nested response can cause another batch of tags before the first settles.
    /// Entries hold the original amount and the number still incoming.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tag_windows: Vec<(u8, u8)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tag_shield: Option<(u32, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) delayed: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turn_strength: Vec<(Uid, i16)>,
    /// Boosts extended by an attachment are not independent turn bonuses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turn_pump: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) derezzed_ice: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) access_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) purged_counters: i16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) held_install: Vec<Uid>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_install: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) aside: Option<run::aside::Access>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) assignments: Vec<crate::run::Assignment>,
    /// A persistent installation choice, unlike a turn's assignment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) designated: Vec<(Uid, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) chosen_breach: Vec<(Uid, String, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_targets: Vec<(Uid, String)>,
    /// (physical copy, central server or all remotes, turn, run within turn).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) server_uses: Vec<(Uid, String, u32, usize)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) declarations: Vec<(Uid, trace7_cards::Class)>,
    /// Lasts until the first run ends or the turn changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) painted: Vec<(Uid, trace7_cards::Class)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) primary_types: Vec<Uid>,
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
    pub(crate) marked_ice: Vec<(Uid, Option<Uid>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fully_broken: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outer_broken: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trashable_access: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) required_trash: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) broke_outer: Option<u32>,
    pub(crate) first_core: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_faction_trash: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) first_click_spent: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) action_income: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_hits: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_attempts: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) ice_rezzed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) last_passed: Vec<Uid>,
    /// A pre-run target follows the event that picked it through server selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) next_boost: Option<(Uid, Uid, i16)>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) boost_granted: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prevent_damage: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) event_played: bool,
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
    pub(crate) encounter_count: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) event_trashed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) trashed_installed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) trashed_program: bool,
    /// A heap install may still need a host or replacement choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) heap_install: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sponsored_install: Option<(Uid, Uid)>,
    pub(crate) first_trash: Option<(u32, Vec<Uid>)>,
    /// Explicit one-shot request, consumed only after selecting a host.
    pub review_programs: bool,
    pub mark: Option<String>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) mark_success: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) installed_virus: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) mark_run_ended: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) installed_spend: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played_run: Option<u32>,
    /// Applies only while selecting the install, a host, or program replacements.
    pub(crate) install_discount: i16,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) expiring_installs: Vec<Uid>,
    /// A UI preselection is a hint, never authority to spend a program.
    pub program_target: Option<(Uid, Uid)>,
    /// Persistent program-install stop, independent of manual timing.
    pub always_review_programs: bool,
    return_to: Option<(Phase, Side)>,
    /// The basic action and the first draw instruction have separate limits.
    pub(crate) drew: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) basic_draws: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) draw_turn: Option<u32>,
    /// An actual draw, distinct from a proposed draw or filtering prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) first_draw_resolved: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) draw_blocked: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) drawn: u16,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) runs_blocked: bool,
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
    pub(crate) from_grip: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grip_program: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trashed_own: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trashed_installed_corp: Option<u32>,
    /// A companion installed or used for payment consumes the same opportunity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) companion: Option<u32>,
    pub(crate) installed_program: Option<u32>,
    pub(crate) installed_hardware: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) weak_break: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) installed_resource: Option<u32>,
}

/// The incoming card already left the grip. Memory replacement choices
/// reserve targets without trashing or paying until the complete selection.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Pending {
    Protection(Box<protect::Offer>),
    InterfaceCost(Box<crate::run::interface::Payment>),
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
        #[serde(default)]
        on_encounter: bool,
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
    Promote {
        source: Uid,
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
    DesignateServer {
        source: Uid,
    },
    AdjustPower {
        source: Uid,
    },
    BoostBreaker {
        source: Uid,
        cost: u8,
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
        target: Uid,
    },
    AccessVirus {
        source: Uid,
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
        preferred: Option<i16>,
        fee: i16,
    },
    VariablePump {
        source: Uid,
        preferred: Option<i16>,
    },
    BuyPower {
        source: Uid,
        preferred: Option<i16>,
    },
    MarkIce {
        source: Uid,
    },
    Mark {
        source: Uid,
    },
    TrashReward {
        source: Uid,
        reward: Effect,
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
    SwapForVirus {
        source: Uid,
        first: Option<Uid>,
    },
    SwapAdjacent {
        source: Uid,
        ice: Uid,
    },
    Swap {
        source: Uid,
        first: Option<Uid>,
    },
    Route {
        source: Uid,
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
    HoldFromGrip {
        source: Uid,
    },
    HoldPrograms {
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
    Search {
        source: Uid,
    },
    Searched {
        source: Uid,
        found: Piece,
    },
}

impl Pending {
    pub(crate) fn incoming(&self) -> Option<&Piece> {
        match self {
            Self::Host { incoming } | Self::Memory { incoming, .. } => Some(incoming),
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
    Mode(Mode),
    Amount(i16),
    Order(Uid),
    SkipEncounterCopies(Uid),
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
}

pub(crate) fn ask(g: &mut Game, pending: Pending) -> Result<()> {
    if g.runner_pending.is_some() {
        return Err("Unresolved Runner decision");
    }
    g.runner_pending = Some(pending);
    g.side = Runner;
    g.phase = Phase::Runner;
    Ok(())
}

impl Game {
    pub(crate) fn rewards(&self, source: Uid) -> Option<trace7_cards::selection::Rewards> {
        definition(self.piece(source)?.id)?.rewards
    }

    fn reward(&self, source: Uid, index: i16) -> Option<trace7_cards::selection::Reward> {
        let reward = *self
            .rewards(source)?
            .options
            .get(usize::try_from(index).ok()?)?;
        reward
            .available(self.piece(source)?.power, self.runner.tags)
            .then_some(reward)
    }

    pub(crate) fn rig_trade(&self, uid: Uid) -> Option<trace7_cards::selection::RigTrade> {
        definition(self.piece(uid)?.id)?.rig_trade
    }

    pub(crate) fn rig_trade_targets(&self, uid: Uid) -> impl Iterator<Item = &Piece> {
        let trade = self.rig_trade(uid);
        self.rig
            .iter()
            .filter(move |p| p.uid != uid && trade.is_some_and(|t| t.exchange.accepts(p.id)))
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
    g.runner_state.free_install = true;
    if !install::eligible(g, &candidate) {
        g.runner_state.free_install = false;
        return Ok(());
    }
    let mut incoming = g.take(uid)?;
    incoming.id = reverse;
    g.runner_state.return_to = Some((g.phase, g.side));
    install::begin(g, incoming)
}

pub(crate) fn installable_hosted(g: &Game, host: Uid) -> impl Iterator<Item = &Piece> {
    g.hosted
        .iter()
        .filter(move |p| p.host == Some(host) && p.faceup && install::eligible(g, p))
}

pub(crate) fn eligible_free(g: &Game, p: &Piece) -> bool {
    install::eligible_free(g, p)
}

pub(crate) fn install_free(g: &mut Game, uid: Uid) -> Result<()> {
    install_free_from(g, uid, false)
}

fn install_free_from(g: &mut Game, uid: Uid, heap: bool) -> Result<()> {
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
    if heap {
        g.runner_state.heap_install = Some(uid);
    }
    let mut p = g.take(uid)?;
    p.faceup = true;
    g.runner_state.return_to = Some((g.phase, g.side));
    g.runner_state.free_install = true;
    install::begin(g, p)
}

/// Installation can suspend the enclosing choice for hosting or memory.
pub(crate) fn install_heap_program(g: &mut Game, uid: Uid) -> Result<()> {
    if g.runner_state.return_to.is_some() || !heap_programs(g).any(|p| p.uid == uid) {
        return Err(INVALID);
    }
    g.runner_state.return_to = Some((g.phase, g.side));
    g.runner_state.heap_install = Some(uid);
    let mut piece = g.take(uid)?;
    piece.faceup = true;
    install::begin(g, piece)
}

fn action_sources(g: &Game) -> impl Iterator<Item = &Piece> {
    active(g).chain(g.hosted.iter().filter(|p| {
        p.faceup
            && p.host.is_some()
            && definition(p.id)
                .is_some_and(|d| d.modifiers.contains(&Modifier::RunnerHostedActions))
    }))
}

pub(crate) fn active(g: &Game) -> impl Iterator<Item = &Piece> {
    std::iter::once(&g.runner.identity)
        .filter(|p| !g.suppressed(p.uid))
        .chain(g.rig.iter().filter(|p| p.faceup && !g.suppressed(p.uid)))
        .chain(g.current(Runner))
}

pub(crate) fn bonuses(g: &Game) -> impl Iterator<Item = Modifier> + '_ {
    active(g).flat_map(modifiers).copied()
}

pub fn hand_size(g: &Game) -> usize {
    grip_limit(g).max(0) as usize
}

pub(crate) fn grip_limit(g: &Game) -> i16 {
    let bonus: i16 = g.runner_hand_sources().map(|(_, n)| n).sum();
    (5 - i16::from(g.runner.core) + bonus)
        .saturating_sub(g.runner_state.hand_penalty)
        .saturating_sub(g.runner_state.next_turn_hand_penalty)
}

fn reverse_identity(g: &Game) -> Option<(i16, &'static [&'static str])> {
    let id = &g.runner.identity;
    if id.face == 0 {
        return None;
    }
    crate::definition(id.id)?.bonuses.reverse_identity
}

pub fn link(g: &Game) -> i16 {
    let printed =
        reverse_identity(g).map_or_else(|| g.runner.identity.id.card().link, |(link, _)| link);
    printed + g.runner_bonuses().map(|b| b.link).sum::<i16>()
}

pub fn identity_has_subtype(g: &Game, subtype: &str) -> bool {
    reverse_identity(g).map_or_else(
        || g.runner.identity.id.card().has_subtype(subtype),
        |(_, subtypes)| subtypes.contains(&subtype),
    )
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

pub(crate) fn emptied_pool(g: &mut Game) {
    reactions::on_payment(g, Event::RunnerPoolEmptied);
    if g.runner_state.empty_pool.replace(g.serial) != Some(g.serial) {
        let rewards = bonuses(g)
            .filter_map(|m| match m {
                Modifier::PoolEmptyReward(n) => Some(n),
                _ => None,
            })
            .sum::<i16>();
        if rewards > 0 {
            g.runner.credits = rewards;
            g.record_gain(Runner, rewards);
        }
    }
}

pub(crate) fn genetics(g: &Game, count: u8) -> bool {
    count == 1 || (count == 2 && bonuses(g).any(|m| m == Modifier::RepeatGenetics))
}

pub fn basic_draw(g: &mut Game) -> Result<usize> {
    let n = 1 + usize::from(first_draw_bonus(g));
    let count = if g.runner_state.drew == Some(g.serial) {
        g.runner_state.basic_draws.max(1).saturating_add(1)
    } else {
        1
    };
    if genetics(g, count) {
        let reward = g.runner_bonuses().map(|b| b.basic_draw_reward).sum::<i16>();
        g.gain(Runner, reward)?;
    }
    g.runner_state.basic_draws = count;
    g.runner_state.drew = Some(g.serial);
    Ok(n)
}

fn allowed(g: &Game, p: &Piece, ability: &Ability) -> bool {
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
            .is_none_or(|target| g.has_run_target(target))
}

pub(crate) const PAINT_TYPES: [trace7_cards::Class; 3] = [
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

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if let Some(pending) = &g.runner_pending {
        match pending {
            Pending::Protection(offer) => offer.options(g, out),
            Pending::BoardTarget { source } => targets::options(g, *source, out),
            Pending::Stack { search, offer, .. } => stack::options(g, *search, *offer, out),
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
            Pending::PaintIce { ice: Some(_), .. } => {
                out.extend((0..PAINT_TYPES.len()).map(|i| Action::Runner(Choice::Amount(i as i16))))
            }
            Pending::ChooseSubtype { .. } => out.extend(
                (0..run::ICE_TYPES.len()).map(|i| Action::Runner(Choice::Amount(i as i16))),
            ),
            Pending::TrashGrip { .. } => out.extend(
                g.runner
                    .hand
                    .iter()
                    .map(|card| Action::Runner(Choice::Pick(card.uid))),
            ),
            Pending::Reward { source } => {
                if let Some(menu) = g.rewards(*source) {
                    out.extend(
                        (0..menu.options.len() as i16)
                            .filter(|&index| g.reward(*source, index).is_some())
                            .map(|index| Action::Runner(Choice::Amount(index))),
                    );
                }
            }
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
                    g.rig_trade_targets(*source)
                        .map(|p| Action::Runner(Choice::Pick(p.uid))),
                );
                out.push(Action::Runner(Choice::Pass));
            }
            Pending::TrashInstalled { .. } => out.extend(
                g.rig
                    .iter()
                    .map(|card| Action::Runner(Choice::Pick(card.uid))),
            ),
            Pending::MoveHost { .. } | Pending::Promote { .. } => hosting::options(g, pending, out),
            Pending::DeclareClass { types, .. } => {
                out.extend((0..types.len()).map(|i| Action::Runner(Choice::Amount(i as i16))))
            }
            Pending::RunTarget { .. } => {
                out.push(Action::Runner(Choice::Assign(None)));
                out.extend(
                    g.servers
                        .iter()
                        .map(|s| Action::Runner(Choice::Assign(Some(s.id.clone())))),
                );
            }
            Pending::CentralAccess { .. } => out
                .extend(["hq", "rd"].map(|id| Action::Runner(Choice::Assign(Some(id.to_owned()))))),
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
                if *kind != trace7_cards::selection::VirusGrant::Bearing {
                    out.push(Action::Runner(Choice::Pass));
                }
            }
            Pending::TransferViruses { .. } => {
                out.extend(virus::programs(g).map(|p| Action::Runner(Choice::Pick(p.uid))))
            }
            Pending::InterfaceCost(payment) => payment.options(g, out),
            Pending::SpendVirus(payment) => payment.options(g, out),
            Pending::AccessVirus { source } => {
                if let Some(p) = g.piece(*source) {
                    out.extend((0..g.viruses(p)).map(|n| Action::Runner(Choice::Amount(n))));
                }
            }
            Pending::CombinedPump { source, fee, .. } => {
                let max = crate::pay::ability(g, *source).saturating_sub(*fee);
                out.extend((1..=max).map(|n| Action::Runner(Choice::Amount(n))));
            }
            Pending::VariablePump { source, .. } => {
                out.extend(
                    (1..=crate::pay::ability(g, *source))
                        .map(|n| Action::Runner(Choice::Amount(n))),
                );
            }
            Pending::BuyPower { source, .. } => power::options(g, *source, out),
            Pending::HoldFromGrip { .. }
            | Pending::HoldPrograms { .. }
            | Pending::InstallHeld { .. } => holding::options(g, pending, out),
            Pending::HostFromPile { source, area } => {
                program_hosts::search_options(g, *source, *area, out)
            }
            Pending::MoveProgram {
                filter, swap_cost, ..
            } => {
                out.extend(
                    program_hosts::targets(g, *filter, swap_cost.is_some())
                        .map(|p| Action::Runner(Choice::Pick(p.uid))),
                );
            }
            Pending::Resource(p) => resource::options(g, p, out),
            Pending::Host { .. } | Pending::Memory { .. } | Pending::OverMemory { .. } => {
                install::options(g, pending, out)
            }
            Pending::Return { .. } | Pending::OptionalRun { .. } | Pending::Discount { .. } => {
                returns::options(g, pending, out)
            }
            Pending::Mark { .. }
            | Pending::TrashReward { .. }
            | Pending::AccessCredits { .. }
            | Pending::Order { .. }
            | Pending::Virus { .. }
            | Pending::Grip { .. }
            | Pending::MarkIce { .. }
            | Pending::SwapPassed { .. }
            | Pending::SwapForVirus { .. }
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
            | Pending::AccessPower { .. }
            | Pending::Modes(_) => depths::options(g, pending, out),
            _ => routes::options(g, pending, out),
        }
        return;
    }
    if g.side != Runner || g.runner.clicks == 0 {
        return;
    }
    // The order is also the stable tie break for policy and recorded picks.
    let extra = g
        .runner
        .discard
        .iter()
        .filter(|p| install::heap_action(g, p));
    for p in g.runner.hand.iter().chain(extra) {
        if !g.can_play(p.id) {
            continue;
        }
        let cost = cost(g, p);
        if !affordable(g, p, cost) {
            continue;
        }
        let uid = p.uid;
        if p.id.card().kind == Kind::Event {
            out.push(Action::Play { uid, cost });
        } else if install::eligible(g, p) {
            out.push(Action::Install {
                uid,
                server: None,
                cost,
            });
        }
    }
    out.extend(
        g.servers
            .iter()
            .filter(|s| routes::permitted(g, &s.id) && run::fees::basic(g, s).can_pay(g, true))
            .map(|s| Action::Run(s.id.clone())),
    );
    if g.runner.tags > 0 && crate::pay::remove_tag(g) >= g.remove_tag_price() {
        out.push(Action::RemoveTag);
    }
    for p in action_sources(g) {
        if let Some(d) = definition(p.id) {
            for (index, ability) in d.abilities.iter().enumerate() {
                if allowed(g, p, ability) {
                    out.push(Action::Ability { uid: p.uid, index });
                }
            }
        }
    }
}

/// Called only for a single legal mandatory selection. Keep review on
/// actual installation costs and automatic replacement of another copy.
fn boost_choices<'a>(g: &'a Game, selected: &'a [Uid]) -> impl Iterator<Item = &'a Piece> {
    g.boost_targets(true).filter(move |p| {
        selected.is_empty() || (p.id.card().has_subtype("cloud") && !selected.contains(&p.uid))
    })
}

pub(crate) fn forced(g: &Game, uid: Uid) -> bool {
    match g.runner_pending.as_ref() {
        // The player reviews a loss even when only one copy can pay it.
        Some(Pending::TradeProgram { .. } | Pending::TrashInstalled { .. }) => false,
        Some(
            Pending::MarkIce { .. }
            | Pending::SwapAdjacent { .. }
            | Pending::SwapForVirus { first: Some(_), .. }
            | Pending::Swap { first: Some(_), .. }
            | Pending::Charge {
                optional: false, ..
            }
            | Pending::Return { .. }
            | Pending::RunBoost { .. }
            | Pending::Host { .. },
        ) => true,
        Some(
            Pending::Discount {
                review_target: false,
                ..
            }
            | Pending::HeapProgram { .. },
        ) => g
            .piece(uid)
            .is_some_and(|p| cost(g, p) == 0 && conflicts(g, p).next().is_none()),
        _ => false,
    }
}

pub fn paid(g: &Game, out: &mut Vec<Action>) {
    paid_abilities(g, out);
    run::pump_options(g, out);
}

/// A run whose activation can be interrupted while paying an additional
/// cost cannot offer a direct server shortcut.
pub(crate) fn additional_run_cost(p: &Piece) -> bool {
    definition(p.id).is_some_and(|d| !d.pay_extra.is_empty())
}

fn affordable(g: &Game, p: &Piece, price: i16) -> bool {
    // Installs check the actual destination against the available funds.
    p.id.card().kind != Kind::Event || price <= crate::pay::event(g, p.id)
}

fn play(g: &mut Game, uid: Uid, price: i16, event: bool) -> Result<()> {
    let p = g
        .runner
        .hand
        .iter()
        .find(|p| p.uid == uid)
        .or_else(|| {
            g.runner
                .discard
                .iter()
                .find(|p| p.uid == uid && install::heap_action(g, p))
        })
        .ok_or(INVALID)?;
    let from_heap = g.runner.discard.iter().any(|p| p.uid == uid);
    if price != cost(g, p)
        || !affordable(g, p, price)
        || !g.can_play(p.id)
        || (event && p.id.card().kind != Kind::Event)
        || (!event && !install::eligible(g, p))
    {
        return Err(INVALID);
    }
    g.spend(Runner, g.play_clicks(p.id))?;
    if from_heap {
        g.runner_state.heap_install = Some(uid);
    }
    let mut piece = g.take(uid)?;
    piece.faceup = true;
    if !event {
        return install::begin(g, piece);
    }
    crate::pay::event_pay(g, piece.id, price)?;
    g.play_card(piece)?;
    g.after_action()
}

fn use_ability(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let p = action_sources(g).find(|p| p.uid == uid).ok_or(INVALID)?;
    let ability = definition(p.id)
        .and_then(|d| d.abilities.get(index))
        .ok_or(INVALID)?;
    if !allowed(g, p, ability) {
        return Err(INVALID);
    }
    let resource_action = p.id.card().kind == Kind::Resource;
    let captured = ability.cash_out_effect(g.ability_counters(p));
    g.spend(Runner, ability.cost.clicks().ok_or(INVALID)?)?;
    // A repeatable action may share a source with a once-per-turn ability.
    if ability.once {
        let serial = g.serial;
        g.piece_mut(uid).ok_or(INVALID)?.used = Some(serial);
    }
    // Action reactions follow any suspended choices and cost reactions.
    if resource_action && g.runner_state.resource_action.replace(g.serial) != Some(g.serial) {
        notify(g, Event::FirstResourceAction)?;
    }
    // Put the continuation below all cost reactions. In particular a
    // core hit can interrupt the activation before a run target is chosen.
    if let Some(effect) = captured {
        g.effects(Runner, uid, &[effect])?;
    } else {
        g.effects(Runner, uid, ability.effects())?;
    }
    if let Some(extra) = ability.extra {
        g.effects(Runner, uid, extra.effects)?;
    }
    match ability.cost {
        Cost::ClickThenPay(n) => crate::pay::ability_pay(g, uid, n)?,
        Cost::ClickAndPay(n) => crate::pay::debit(g, n)?,
        Cost::ClickAndTrash(_) => g.trash_as_cost(uid)?,
        Cost::ClickVirus(n) => {
            g.after_action()?;
            return virus::spend(g, uid, n, virus::Then::Done);
        }
        Cost::ClickPower(n) => {
            g.spend_power(uid, n)?;
            if g.piece(uid).ok_or(INVALID)?.power == 0 {
                g.trigger(uid, Event::Emptied)?;
            }
        }
        _ => (),
    }
    g.after_action()
}

pub fn resolve(g: &mut Game, action: &Action) -> Result<()> {
    if g.side != Runner && !matches!(g.runner_pending, Some(Pending::Resource(_))) {
        return Err(INVALID);
    }
    if g.phase == Phase::Runner {
        let Action::Runner(choice) = action else {
            return Err(INVALID);
        };
        let pending = g.runner_pending.take().ok_or(INVALID)?;
        return match pending {
            Pending::Protection(offer) => offer.apply(g, choice),
            Pending::BoardTarget { source } => targets::apply(g, source, choice),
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
                (Some(ice), Choice::Amount(n)) if paint_targets(g).any(|p| p.uid == ice) => {
                    let class = *PAINT_TYPES.get(*n as usize).ok_or(INVALID)?;
                    if !g.runner_state.painted.contains(&(ice, class)) {
                        g.runner_state.painted.push((ice, class));
                    }
                    finish(g)
                }
                _ => Err(INVALID),
            },
            Pending::ChooseSubtype { source, ice } => {
                let Choice::Amount(index) = *choice else {
                    return Err(INVALID);
                };
                let index = u8::try_from(index).map_err(|_| INVALID)?;
                let run = g.run.as_mut().ok_or(INVALID)?;
                if run.ice != Some(ice) || usize::from(index) >= run::ICE_TYPES.len() {
                    return Err(INVALID);
                }
                run.added_types.push((source, ice, index));
                finish(g)
            }
            Pending::Reward { source } => {
                let Choice::Amount(index) = *choice else {
                    return Err(INVALID);
                };
                let reward = g.reward(source, index).ok_or(INVALID)?;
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
                let p = g.detach(uid)?;
                g.runner.removed.push(p);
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
                    g.run
                        .as_mut()
                        .ok_or(INVALID)?
                        .breaks
                        .strengthen(target, amount)?;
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
                    RunBoost::TurnStrength(n) => g.runner_state.turn_strength.push((target, n)),
                    RunBoost::Strength(n) => {
                        if let Some(run) = g.run.as_mut() {
                            run.breaks.strengthen(target, n)?;
                        }
                    }
                    RunBoost::TrashForGrip => {
                        g.trash_as_cost(source)?;
                        if let Some(run) = g.run.as_mut() {
                            run.breaks.strengthen_by_grip(target)?;
                        }
                    }
                }
                Ok(())
            }
            Pending::TradeRig { source } => {
                use trace7_cards::selection::Exchange;
                if matches!(choice, Choice::Pass) {
                    return finish(g);
                }
                let Choice::Pick(uid) = *choice else {
                    return Err(INVALID);
                };
                let trade = g.rig_trade(source).ok_or(INVALID)?;
                let price = g
                    .rig_trade_targets(source)
                    .find(|p| p.uid == uid)
                    .ok_or(INVALID)?
                    .id
                    .card()
                    .cost
                    .unwrap_or_default();
                finish(g)?;
                // Cost reactions resolve before the payout.
                match trade.exchange {
                    Exchange::TrashForReward => {
                        g.effects(Runner, source, &[Effect::Runner(RunnerEffect::Reward)])?;
                        g.trash_as_cost(uid)
                    }
                    Exchange::TrashFor(n) => {
                        g.effects(Runner, source, &[Effect::Gain(n)])?;
                        g.trash_as_cost(uid)
                    }
                    Exchange::TrashForPrice { draw } => {
                        g.effects(Runner, source, &[Effect::Gain(price), Effect::Draw(draw)])?;
                        g.trash_as_cost(uid)
                    }
                    Exchange::ReturnNonVirusTrojan { store } => {
                        g.effects(Runner, source, &[Effect::Load(store)])?;
                        g.return_to_hand(uid).map(|_| ())
                    }
                }
            }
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
                    .and_then(|p| definition(p.id)?.abilities.get(index))
                    .ok_or(INVALID)?;
                if a.cost != Cost::TrashGrip {
                    return Err(INVALID);
                }
                finish(g)?;
                g.effects(Runner, source, a.effects())?;
                g.trash_by(Runner, uid)
            }
            Pending::MoveHost { .. } | Pending::Promote { .. } => {
                hosting::resume(g, pending, choice)
            }
            Pending::DeclareClass { source, types } => {
                let Choice::Amount(i) = *choice else {
                    return Err(INVALID);
                };
                let class = types.get(i as usize).copied().ok_or(INVALID)?;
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
            Pending::DesignateServer { source } => {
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
                cost,
                amount,
                allow_ai,
            } => {
                let Choice::Pick(target) = *choice else {
                    return Err(INVALID);
                };
                if !g.boost_targets(allow_ai).any(|p| p.uid == target) {
                    return Err(INVALID);
                }
                g.spend_power(source, cost)?;
                g.run
                    .as_mut()
                    .ok_or(INVALID)?
                    .breaks
                    .encounter_bonus(target, amount)?;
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
                let Choice::Amount(n) = *choice else {
                    return Err(INVALID);
                };
                if !(0..g.viruses(g.piece(source).ok_or(INVALID)?)).contains(&n) {
                    return Err(INVALID);
                }
                run::extra_access(g, n as usize)?;
                finish(g)
            }
            Pending::CombinedPump {
                source, from, fee, ..
            } => {
                let Choice::Amount(n) = *choice else {
                    return Err(INVALID);
                };
                finish(g)?;
                g.pay_combined_boost(source, from, n + fee, n)
            }
            Pending::VariablePump { source, .. } => {
                let Choice::Amount(n) = *choice else {
                    return Err(INVALID);
                };
                finish(g)?;
                g.pay_mixed_boost(source, n, n)
            }
            Pending::BuyPower { source, .. } => power::resume(g, source, choice),
            Pending::HoldFromGrip { .. }
            | Pending::HoldPrograms { .. }
            | Pending::InstallHeld { .. } => holding::resume(g, pending, choice),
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
            Pending::Return { .. } | Pending::OptionalRun { .. } | Pending::Discount { .. } => {
                returns::resume(g, pending, choice)
            }
            Pending::Mark { .. }
            | Pending::TrashReward { .. }
            | Pending::AccessCredits { .. }
            | Pending::Order { .. }
            | Pending::Virus { .. }
            | Pending::Grip { .. }
            | Pending::MarkIce { .. }
            | Pending::SwapPassed { .. }
            | Pending::SwapForVirus { .. }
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
        Action::RemoveTag
            if g.runner.tags > 0 && crate::pay::remove_tag(g) >= g.remove_tag_price() =>
        {
            g.spend(Runner, 1)?;
            let price = g.remove_tag_price();
            crate::pay::pay_remove_tag(g, price)?;
            g.remove_tags_by(Runner, 1)?;
            g.after_action()
        }
        _ => Err(INVALID),
    }
}

/// Searches notify the Corp before looking at the stack. If a random
/// discard interrupts, the checkpoint retains the precise search rule.
pub(crate) fn search_stack(g: &mut Game, next: After) -> Result<()> {
    if !g
        .corp
        .scored
        .iter()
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
                install_free_from(g, uid, true)?;
            }
            Ok(())
        }
        RunnerEffect::SpendPowerIfAny => {
            if p.power > 0 {
                g.spend_power(uid, 1)?;
            }
            Ok(())
        }
        RunnerEffect::DepletePower(count) => {
            g.spend_power(uid, count)?;
            if g.piece(uid).is_some_and(|p| p.power == 0) {
                g.trash_by(Runner, uid)?;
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
        RunnerEffect::TrashGripAndEquipment => protect::Batch::grip_and_equipment(g).offer(g),
        RunnerEffect::LosePoolAndTags => {
            g.gain(Runner, -g.runner.credits)?;
            g.remove_tags_by(Runner, g.runner.tags)
        }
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
        RunnerEffect::TrashIfTagged => {
            if g.is_tagged() {
                g.trash_by(Runner, uid)?;
            }
            Ok(())
        }
        RunnerEffect::BlockOuterIce => {
            g.runner_state.outer_ice_block = Some(g.serial);
            Ok(())
        }
        RunnerEffect::TradeRig => {
            if g.rig_trade_targets(uid).next().is_none() {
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
        RunnerEffect::HoldToDraw { capacity } => holding::offer_draw(g, uid, capacity),
        RunnerEffect::RevealAndHostPrograms(count) => holding::reveal(g, uid, count),
        RunnerEffect::HostGripCopy => holding::host_copy(g, uid),
        RunnerEffect::RestoreHeldCopies => {
            for p in &mut g.hosted {
                if p.host == Some(uid) {
                    p.faceup = true;
                }
            }
            Ok(())
        }
        RunnerEffect::InstallHostedProgram => holding::offer_install(g, uid, 0, false),
        RunnerEffect::OfferHeldInstall(discount) => holding::offer_install(g, uid, discount, true),
        RunnerEffect::AdvanceProject => g.effects(
            Runner,
            uid,
            &[Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::AdvanceProject(uid),
            )],
        ),
        RunnerEffect::HostStackFacedown(n) => {
            for _ in 0..n {
                let Some(p) = g.runner.deck.first() else {
                    break;
                };
                g.host_hidden(uid, p.uid)?;
            }
            Ok(())
        }
        RunnerEffect::RetrieveHeld => {
            let held = g
                .hosted
                .iter()
                .filter(|p| p.host == Some(uid))
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            for id in held {
                g.collect_hidden(uid, id, Runner)?;
            }
            Ok(())
        }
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
            if program_hosts::targets(g, filter, false).next().is_none() {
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
        RunnerEffect::GainHalfPrice | RunnerEffect::ReinstallProgram => {
            let index = g
                .runner_state
                .scrap
                .iter()
                .position(|&(source, _)| source == uid)
                .ok_or(INVALID)?;
            let (_, price) = g.runner_state.scrap.remove(index);
            if matches!(effect, RunnerEffect::GainHalfPrice) {
                g.card_gain(uid, Runner, price / 2)
            } else {
                returns::offer_install(
                    g,
                    uid,
                    price,
                    AfterInstall::Done,
                    Some(trace7_cards::selection::GripInstall::ReinstallProgram),
                    false,
                )
            }
        }
        RunnerEffect::InstallTopOrTrash(discount) => {
            let Some(top) = g.runner.deck.first() else {
                return Ok(());
            };
            let target = top.uid;
            g.revealed.push(top.id);
            returns::offer_install(
                g,
                uid,
                discount,
                AfterInstall::Done,
                Some(trace7_cards::selection::GripInstall::RevealedTop(target)),
                false,
            )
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
        RunnerEffect::OfferHeapProgram => {
            if heap_programs(g).any(|p| p.uid == uid) {
                interrupt(
                    g,
                    Pending::InstallFromHeap {
                        source: uid,
                        on_encounter: true,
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
                        on_encounter: false,
                    },
                )?;
            }
            Ok(())
        }
        RunnerEffect::FreeGripInstall(limit) => {
            g.runner_state.free_install = true;
            returns::offer_install(
                g,
                uid,
                0,
                AfterInstall::Done,
                Some(trace7_cards::selection::GripInstall::PrintedCostAtMost(
                    limit,
                )),
                false,
            )
        }
        RunnerEffect::DiscountInstall {
            cards,
            amount,
            review_target,
        } => returns::offer_install(
            g,
            uid,
            if cards == trace7_cards::selection::GripInstall::ProgramsOnPower {
                p.power
            } else {
                amount
            },
            AfterInstall::Done,
            Some(cards),
            review_target,
        ),
        RunnerEffect::InstallThenCharge(amount) => {
            returns::offer_install(g, uid, amount, AfterInstall::Charge, None, false)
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
        RunnerEffect::ReplacePoolWithRezCost => {
            if let Some(target) = g.run.as_ref().and_then(|r| r.ice)
                && let Some(ice) = g.piece(target)
                && let Some(price) = g.ice_rez_cost(ice)
            {
                g.lose_credits(Side::Runner, g.runner.credits);
                g.card_gain(uid, Side::Runner, price)?;
            }
            Ok(())
        }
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
        RunnerEffect::ClearPower => g.clear_power(uid),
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
                run.deferred.push(uid);
            }
            Ok(())
        }
        RunnerEffect::IdentifyMark => {
            if g.runner_state.mark.is_none() {
                let index = g.random(3);
                g.runner_state.mark = Some(g.servers.get(index).ok_or(INVALID)?.id.clone());
            }
            Ok(())
        }
        RunnerEffect::ShuffleCopy => depths::shuffle_copy(g, uid),
        RunnerEffect::LimitIceRezzes(limit) => {
            let run = g.run.as_mut().ok_or(INVALID)?;
            run.ice_rezzes_left = Some(run.ice_rezzes_left.unwrap_or(limit).min(limit));
            Ok(())
        }
        RunnerEffect::MoveHost => hosting::offer(g, uid, uid, false),
        RunnerEffect::MoveInward => hosting::advance(g, uid),
        RunnerEffect::MoveInstalled => Err("Missing installed program"),
        RunnerEffect::Promote => hosting::promote(g, uid),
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
            let Some(run) = g.run.as_mut() else {
                return Ok(());
            };
            let Some(ice) = run.ice else { return Ok(()) };
            let index = run::ICE_TYPES
                .iter()
                .position(|&t| Some(t) == class.subtype())
                .ok_or(INVALID)?;
            run.added_types.push((uid, ice, index as u8));
            Ok(())
        }
        RunnerEffect::DeclareClass(types) => {
            interrupt(g, Pending::DeclareClass { source: uid, types })
        }
        RunnerEffect::ReturnSelfToGrip => {
            if g.rig.iter().any(|p| p.uid == uid) {
                g.return_to_hand(uid)?;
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
        RunnerEffect::ChooseServerForIceTrash => {
            interrupt(g, Pending::ServerIceTrash { source: uid })
        }
        RunnerEffect::DesignateServer => interrupt(g, Pending::DesignateServer { source: uid }),
        RunnerEffect::AdjustPower => interrupt(g, Pending::AdjustPower { source: uid }),
        RunnerEffect::CheckHost => virus::check_host(g, uid),
        RunnerEffect::PlaceVirus(kind) => virus::offer(g, uid, kind),
        RunnerEffect::TransferViruses(n) => virus::transfer(g, uid, n),
        RunnerEffect::Boost(n) => {
            run::boost(g, uid, n);
            Ok(())
        }
        RunnerEffect::MarkIce => reactions::mark_ice(g, uid),
        RunnerEffect::OptionalRunMark => reactions::interrupt(g, Pending::Mark { source: uid }),
        RunnerEffect::OptionalTrashGain(amount) => reactions::interrupt(
            g,
            Pending::TrashReward {
                source: uid,
                reward: Effect::Gain(amount),
            },
        ),
        RunnerEffect::OptionalTrashDraw(amount) => reactions::interrupt(
            g,
            Pending::TrashReward {
                source: uid,
                reward: Effect::Draw(amount),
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
        RunnerEffect::TakeAndTrashAt { minimum, draw } => {
            if p.credits >= minimum {
                g.effects(
                    Runner,
                    uid,
                    &[Effect::TakeAll, Effect::TrashSelf, Effect::Draw(draw)],
                )?;
            }
            Ok(())
        }
        RunnerEffect::SwapForVirus => interrupt(
            g,
            Pending::SwapForVirus {
                source: uid,
                first: None,
            },
        ),
        RunnerEffect::SwapPassedIce => reactions::swap_passed(g, uid),
        RunnerEffect::SwapIce => reactions::swap(g, uid),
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
            if let Some(target) = g.accessed_card()
                && let Some(i) = g.corp.deck.iter().position(|p| p.uid == target)
            {
                let p = g.corp.deck.remove(i);
                g.corp.deck.push(p);
            }
            Ok(())
        }
        RunnerEffect::ExposeApproached => {
            let r = g.run.as_mut().ok_or(INVALID)?;
            let ice = r.ice.ok_or(INVALID)?;
            r.activated.push(uid);
            g.trigger(uid, Event::ExposureFinished)?;
            g.expose(ice)
        }
        RunnerEffect::JackOut => crate::run::jack_out(g),
        RunnerEffect::ConvertVirus(rate) => {
            let gain = g.viruses(p).checked_mul(rate).ok_or(INVALID)?;
            g.clear_viruses(uid)?;
            g.gain(Runner, gain)
        }
        RunnerEffect::CashInVirus(rate) => {
            let gain = g.viruses(p).checked_mul(rate).ok_or(INVALID)?;
            g.effects(Runner, uid, &[Effect::Gain(gain)])?;
            g.trash_as_cost(uid)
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

impl Game {
    pub fn can_expose(&self, target: &Piece) -> bool {
        target.id.card().side == Side::Corp
            && !target.rezzed
            && !target.faceup
            && self.installed().any(|p| p.uid == target.uid)
            && !self
                .local_modifiers(target, target.id.card().kind == Kind::Ice)
                .any(|m| matches!(m, Modifier::NoExposeHere))
    }

    /// Keep the installed physical copy facedown and record the Runner's
    /// knowledge. Subsequent installs reset that memory through detach.
    pub fn expose(&mut self, uid: Uid) -> Result<()> {
        if self.piece(uid).is_some_and(|p| self.can_expose(p)) {
            let p = self.piece_mut(uid).ok_or(INVALID)?;
            p.runner_seen = true;
            let print = p.id;
            self.revealed.push(print);
            self.trigger(uid, Event::Exposed)?;
            notify_on(self, Event::Exposed, Some(uid))?;
        }
        Ok(())
    }
}

pub fn run_start(g: &mut Game) -> Result<()> {
    reactions::run_start(g)
}

impl Game {
    /// Removing all counters is distinct from paying a cost. It does not
    /// mark the last counter as spent or require the count to fit a u8.
    pub(crate) fn clear_power(&mut self, uid: Uid) -> Result<()> {
        let piece = self.piece_mut(uid).ok_or(INVALID)?;
        let removed = std::mem::take(&mut piece.power);
        if removed > 0 {
            let source = crate::Source::from(&*piece);
            self.record_counter(source, crate::CounterKind::Power, -removed, 0);
        }
        Ok(())
    }
}

pub fn start(g: &mut Game) -> Result<()> {
    // Recurring credit accounts refill before start-of-turn triggers.
    fn refill(g: &Game, p: &Piece) -> Option<(Uid, i16)> {
        let amount = definition(p.id)?.recurring_credits()?;
        let balance = crate::bonus::refill(g, p, amount);
        (balance > p.credits || p.credit_spent > 0).then_some((p.uid, balance))
    }
    if !g.suppressed(g.runner.identity.uid)
        && let Some((uid, n)) = refill(g, &g.runner.identity)
    {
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
    if g.active == Runner {
        g.runner_state.mark = None;
        g.runner_state.run_targets.clear();
        g.runner_state.played_run = None;
        g.runner_state.installed_program = None;
        g.runner_state.installed_hardware = None;
    }
    reactions::end_triggers(g)
}

#[cfg(test)]
mod tests;
