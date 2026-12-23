//! Runner action phase and private installation/search continuations.
//! The registry describes what a card does. This layer owns timing,
//! movement and costs shared by each print with the same instructions.
mod install;
mod paid;
pub mod resource;
pub(crate) mod set_aside;
pub use paid::{ability_price, is_paid, paid_abilities, resolve_paid};
mod depths;
pub use depths::{After, Mode, Modes, programs, rd_access};
pub(crate) use depths::{after, mode_warning};
pub(crate) use depths::{heap_programs, install_from_trash};
mod power;
mod reactions;
pub(crate) mod virus;
pub(crate) use reactions::enforce_hosts;
mod returns;
pub use reactions::{Trigger, notify, triggers};
pub(crate) use reactions::{
    after_break, interrupt, notify_host, notify_on, trash_reactions, trashed,
};
pub(crate) use reactions::{ice_rezzed, observe, played};
pub use returns::AfterInstall;
pub(crate) use returns::discount;
mod routes;
pub(crate) use depths::heap_installable;
pub(crate) use install::memory_cost;
pub use install::{
    conflicts, cost, enforce_memory, install_price, max_memory, memory, needs_memory, printed_cost,
    replacement_options,
};
pub(crate) use reactions::bypassed;
pub(crate) use returns::has_install;
pub use routes::{choose_run, search, targets};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) run_clicks: Option<(u32, u8)>,
    /// Public physical targets remain attached across swaps and derezzes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) marked_ice: Vec<(Uid, Option<Uid>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fully_broken: Option<u32>,
    pub(crate) first_core: Option<u32>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_hits: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) damage_attempts: u8,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) ice_rezzed: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) event_played: bool,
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
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) draw_blocked: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) hand_penalty: i16,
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
    pub(crate) installed_resource: Option<u32>,
}

/// The incoming card already left the grip. Memory replacement choices
/// reserve targets without trashing or paying until the complete selection.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Pending {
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
    },
    Resource(Box<resource::Pending>),
    ChooseSubtype {
        source: Uid,
        ice: Uid,
    },
    TrashGrip {
        source: Uid,
        index: usize,
    },
    TrashInstalled {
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
    TransferViruses {
        source: Uid,
        count: i16,
    },
    SpendVirus(Box<virus::Payment>),
    ProgramSearch {
        source: Uid,
    },
    HeapBatch {
        source: Uid,
        candidates: Vec<Uid>,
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

pub(crate) fn active(g: &Game) -> impl Iterator<Item = &Piece> {
    std::iter::once(&g.runner.identity).chain(g.rig.iter().filter(|p| p.faceup))
}

pub(crate) fn bonuses(g: &Game) -> impl Iterator<Item = Modifier> + '_ {
    active(g).flat_map(modifiers).copied()
}

pub fn hand_size(g: &Game) -> usize {
    grip_limit(g).max(0) as usize
}

pub(crate) fn grip_limit(g: &Game) -> i16 {
    let bonus: i16 = g.runner_hand_sources().map(|(_, n)| n).sum();
    (5 - i16::from(g.runner.core) + bonus).saturating_sub(g.runner_state.hand_penalty)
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
        Cost::ClickAndPay(n) => g.runner.clicks > 0 && crate::pay::ordinary(g) >= n,
        Cost::ClickPower(n) => g.runner.clicks > 0 && p.power >= i16::from(n),
        Cost::ClickVirus(n) => g.runner.clicks > 0 && g.viruses(p) >= i16::from(n),
        _ => false,
    };
    can_pay
        && g.meets_requirements(p, ability)
        && ability
            .run_target()
            .is_none_or(|target| g.has_run_target(target))
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if let Some(pending) = &g.runner_pending {
        match pending {
            Pending::ChooseInstallType { .. } | Pending::ChooseSetAside { .. } => {
                set_aside::options(g, pending, out)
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
            Pending::TrashInstalled { .. } => out.extend(
                g.rig
                    .iter()
                    .map(|card| Action::Runner(Choice::Pick(card.uid))),
            ),
            Pending::DesignateServer { .. } => out.extend(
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
            Pending::TransferViruses { .. } => {
                out.extend(virus::programs(g).map(|p| Action::Runner(Choice::Pick(p.uid))))
            }
            Pending::SpendVirus(payment) => payment.options(g, out),
            Pending::AccessVirus { source } => {
                if let Some(p) = g.piece(*source) {
                    out.extend((0..g.viruses(p)).map(|n| Action::Runner(Choice::Amount(n))));
                }
            }
            Pending::BuyPower { source, .. } => power::options(g, *source, out),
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
            | Pending::Swap { .. } => reactions::options(g, pending, out),
            Pending::ShuffleCopy { .. }
            | Pending::TradeProgram { .. }
            | Pending::InstallFromHeap { .. }
            | Pending::HeapProgram { .. }
            | Pending::HeapBatch { .. }
            | Pending::ProgramSearch { .. }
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
    for p in &g.runner.hand {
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
            .filter(|s| run::fees::quote(g, s).can_pay(g, true))
            .map(|s| Action::Run(s.id.clone())),
    );
    if g.runner.tags > 0 && crate::pay::remove_tag(g) >= 2 {
        out.push(Action::RemoveTag);
    }
    for p in active(g) {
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
pub(crate) fn forced(g: &Game, uid: Uid) -> bool {
    match g.runner_pending.as_ref() {
        Some(
            Pending::MarkIce { .. }
            | Pending::Swap { first: Some(_), .. }
            | Pending::Charge {
                optional: false, ..
            }
            | Pending::Return { .. }
            | Pending::TradeProgram { .. }
            | Pending::TrashInstalled { .. }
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
    price <= g.runner.credits
        || price
            <= if p.id.card().kind == Kind::Event {
                crate::pay::event(g)
            } else {
                crate::pay::install(g, p.id)
            }
}

fn play(g: &mut Game, uid: Uid, price: i16, event: bool) -> Result<()> {
    let slot = g
        .runner
        .hand
        .iter()
        .position(|p| p.uid == uid)
        .ok_or(INVALID)?;
    let p = &g.runner.hand[slot];
    if price != cost(g, p)
        || !affordable(g, p, price)
        || !g.can_play(p.id)
        || (event && p.id.card().kind != Kind::Event)
        || (!event && !install::eligible(g, p))
    {
        return Err(INVALID);
    }
    g.spend(Runner, g.play_clicks(p.id))?;
    let mut piece = g.runner.hand.remove(slot);
    piece.faceup = true;
    if !event {
        return install::begin(g, piece);
    }
    crate::pay::event_pay(g, price)?;
    g.play_card(piece)?;
    g.after_action()
}

fn use_ability(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let p = active(g).find(|p| p.uid == uid).ok_or(INVALID)?;
    let ability = definition(p.id)
        .and_then(|d| d.abilities.get(index))
        .ok_or(INVALID)?;
    if !allowed(g, p, ability) {
        return Err(INVALID);
    }
    let captured = ability.cash_out_effect(g.ability_counters(p));
    g.spend(Runner, ability.cost.clicks().ok_or(INVALID)?)?;
    // A repeatable action may share a source with a once-per-turn ability.
    if ability.once {
        let serial = g.serial;
        g.piece_mut(uid).ok_or(INVALID)?.used = Some(serial);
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
        Cost::ClickAndPay(n) => crate::pay::debit(g, n)?,
        Cost::ClickAndTrash(_) => g.trash_as_cost(uid)?,
        Cost::ClickVirus(n) => {
            g.after_action()?;
            return virus::spend(g, uid, n, virus::Then::Done);
        }
        Cost::ClickPower(n) => {
            let p = g.piece_mut(uid).ok_or(INVALID)?;
            p.spend_power(n)?;
            if p.power == 0 {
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
            Pending::ChooseInstallType { .. } | Pending::ChooseSetAside { .. } => {
                set_aside::resume(g, pending, choice)
            }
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
                g.piece_mut(source).ok_or(INVALID)?.spend_power(cost)?;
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
                    Choice::Amount(-1) => g.piece_mut(source).ok_or(INVALID)?.spend_power(1)?,
                    _ => return Err(INVALID),
                }
                finish(g)
            }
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
            Pending::BuyPower { source, .. } => power::resume(g, source, choice),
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
            | Pending::Swap { .. } => reactions::resume(g, pending, choice),
            Pending::ShuffleCopy { .. }
            | Pending::TradeProgram { .. }
            | Pending::InstallFromHeap { .. }
            | Pending::HeapProgram { .. }
            | Pending::HeapBatch { .. }
            | Pending::ProgramSearch { .. }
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
        Action::RemoveTag if g.runner.tags > 0 && crate::pay::remove_tag(g) >= 2 => {
            g.spend(Runner, 1)?;
            crate::pay::pay_remove_tag(g, 2)?;
            g.remove_tags_by(Runner, 1)?;
            g.after_action()
        }
        _ => Err(INVALID),
    }
}

pub fn effect(g: &mut Game, uid: Uid, effect: RunnerEffect) -> Result<()> {
    let p = g.piece(uid).ok_or(INVALID)?;
    match effect {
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
        RunnerEffect::SearchProgram => depths::search(g, uid),
        RunnerEffect::InstallProgramFromHeap => depths::install_from_heap(g, uid),
        RunnerEffect::OfferHeapInstall => {
            if heap_installable(g, uid) {
                reactions::interrupt(g, Pending::InstallFromHeap { source: uid })?;
            }
            Ok(())
        }
        RunnerEffect::DiscountInstall {
            cards,
            amount,
            review_target,
        } => returns::offer_install(
            g,
            uid,
            amount,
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
        RunnerEffect::ChooseModes => depths::modes(g, uid),
        RunnerEffect::BuyPower => power::purchase(g, uid),
        RunnerEffect::ClearPower => {
            g.piece_mut(uid).ok_or(INVALID)?.power = 0;
            Ok(())
        }
        RunnerEffect::Power(n) if n < 0 => g
            .piece_mut(uid)
            .ok_or(INVALID)?
            .spend_power(u8::try_from(n.unsigned_abs()).map_err(|_| INVALID)?),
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
        RunnerEffect::DesignateServer => interrupt(g, Pending::DesignateServer { source: uid }),
        RunnerEffect::AdjustPower => interrupt(g, Pending::AdjustPower { source: uid }),
        RunnerEffect::CheckHost => virus::check_host(g, uid),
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
        RunnerEffect::SwapIce => reactions::swap(g, uid),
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
                g.derez(host)?;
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
            notify_on(self, Event::Exposed, Some(uid))?;
        }
        Ok(())
    }
}

pub fn run_start(g: &mut Game) -> Result<()> {
    reactions::run_start(g)
}

pub fn start(g: &mut Game) -> Result<()> {
    // Recurring credit accounts refill before start-of-turn triggers.
    fn refill(g: &Game, p: &Piece) -> i16 {
        definition(p.id)
            .and_then(|d| d.recurring_credits())
            .map_or(p.credits, |n| p.credits.max(crate::bonus::refill(g, p, n)))
    }
    g.runner.identity.credits = refill(g, &g.runner.identity);
    for i in 0..g.rig.len() {
        if g.rig[i].faceup {
            g.rig[i].credits = refill(g, &g.rig[i]);
        }
    }
    notify(g, Event::TurnStarted)
}

pub fn turn_end(g: &mut Game) -> Result<()> {
    if g.active == Runner {
        g.runner_state.mark = None;
        g.runner_state.played_run = None;
        g.runner_state.installed_program = None;
        g.runner_state.installed_hardware = None;
    }
    reactions::end_triggers(g)
}

#[cfg(test)]
mod tests;
