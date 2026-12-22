//! Native breaker interfaces during manual-priority encounters.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::encounter::{self, Encounter, SubMask, first_rows};
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};

use crate::rig::programs::{self, interface};

mod listeners;
pub(crate) use listeners::{BreakWindow, priority_full_break, waiting_for_tag};

pub(crate) fn pump_price(g: &Game, id: CardId) -> Option<i16> {
    interface(g, id)
        .filter(|b| b.boost > 0)
        .map(|b| b.pump_cost)
}

fn current(g: &Game) -> &Encounter {
    g.run.as_ref().unwrap().encounter.as_ref().unwrap()
}

fn current_mut(g: &mut Game) -> &mut Encounter {
    g.run.as_mut().unwrap().encounter.as_mut().unwrap()
}

fn live(e: &Encounter) -> SubMask {
    first_rows(e.count) & !(e.broken | e.fired)
}

fn dragon(g: &Game, i: usize) -> bool {
    g.rig.nested.child(i).is_some_and(|slot| {
        crate::reactions::triggers(g.rig.pieces[slot].id).on_encounter_end
            == Some(crate::reactions::EncounterEnd::Dragon)
    })
}

pub(crate) fn strength(g: &Game, i: usize) -> i16 {
    let boost = g
        .run
        .as_ref()
        .and_then(|r| match &r.encounter {
            Some(e) => e.boosts.get(i),
            None => r.displaced_boosts.get(i),
        })
        .copied()
        .unwrap_or(0);
    let hardware = if dragon(g, i) {
        1 + g.run.as_ref().map_or(0, |r| r.retained_boost)
    } else {
        0
    };
    programs::base_strength(g, &g.rig.pieces[i]) + boost + hardware
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PendingBreak {
    Umbrella(usize, Option<bool>),
    Pelangi(usize),
    Bypass(usize),
    Select {
        rig: Option<usize>,
        trashed: Option<CardId>,
        heap: Option<usize>,
        remaining: u16,
        exact: bool,
        prior: SubMask,
    },
    Fund(Payment, crate::reactions::Source),
    Exchange(usize),
}

/// A full break is a series of individually funded pumps and activations.
/// Preserve the original window even when an Overclock choice suspends it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Payment {
    phase: Phase,
    slot: usize,
    pumps: i16,
    full: bool,
    bypass: bool,
    cost: Extra,

    // Preserve the selected interface through the last funding prompt.
    fee: i16,
    batch: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extra {
    None,
    Once,
    Power,
    Printed,
    Flip,
}

impl Payment {
    fn price(self, g: &Game) -> i16 {
        if self.pumps > 0 {
            pump_price(g, g.rig.pieces[self.slot].id).unwrap()
        } else {
            self.fee
        }
    }
}

pub fn funding_phase(g: &Game) -> Phase {
    match g.rig.pending_break {
        Some(PendingBreak::Fund(p, _)) => p.phase,
        _ => g.phase,
    }
}

// The paid window can outlive its ice. Snapshot its run timing before
// a damage choice replaces the funding prompt or ends the game.
pub(crate) fn funding_window(g: &Game, run: &crate::run::Run) -> &'static str {
    match funding_phase(g) {
        Phase::EncounterIce if run.encounter.is_none() => "movement",
        Phase::ApproachIce if crate::approach::vacant(g) => "movement",
        phase => phase.name(),
    }
}

pub fn pass_ice(g: &mut Game) {
    clear_ice(g, false);
}

pub(crate) fn clear_ice(g: &mut Game, displaced: bool) {
    // On removal, swap or derez the paid window can outlive its ice.
    // Retain its temporary boosts until encounterEnd has matched the rig.
    if displaced || !current(g).ended {
        let r = g.run.as_mut().unwrap();
        r.displaced_boosts = std::mem::take(&mut r.encounter.as_mut().unwrap().boosts);
    }
    for p in &mut g.rig.pieces {
        if card(p.id).id == "slap_vandal" {
            p.used = None;
        }
    }
    g.rig.pending_break = None;
    // The encounter overlay survives through movement, but Pelangi's
    // temporary subtypes expire with encounter boosts. Lycian lasts the turn.
    let types = g
        .servers
        .get(current(g).site)
        .map_or(0, |p| p.extra.lycian_types);
    let e = current_mut(g);
    e.gained_types = u32::from(types);
    e.boosts.clear();
    e.reduction = 0;
}

pub fn finish(g: &mut Game) {
    for p in &mut g.rig.pieces {
        if matches!(
            card(p.id).id.as_str(),
            "slap_vandal" | "pressure_spike" | "utae"
        ) {
            p.used = None;
        }
    }
    g.rig.pending_break = None;
}

pub(crate) fn focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    if let Some(site) = g.rig.shackleton {
        return Some(Source::Site(site));
    }
    match g.rig.pending_break? {
        PendingBreak::Select { rig: Some(i), .. }
        | PendingBreak::Umbrella(i, ..)
        | PendingBreak::Pelangi(i)
        | PendingBreak::Exchange(i)
        | PendingBreak::Bypass(i) => Some(Source::Rig(i)),
        PendingBreak::Select { trashed: None, .. } => encounter::focus_source(g),
        PendingBreak::Fund(p, _) => crate::rig::credits::focus_source(g, Some(Source::Rig(p.slot))),
        PendingBreak::Select { heap, .. } => heap.map(Source::Heap),
    }
}

pub fn focus_id(g: &Game) -> Option<CardId> {
    if let Some(site) = g.rig.shackleton {
        return g.servers.get(site).map(|p| p.id);
    }
    if crate::reactions::ordering(g) {
        return None;
    }
    match g.rig.pending_break? {
        PendingBreak::Select { rig: Some(i), .. }
        | PendingBreak::Umbrella(i, ..)
        | PendingBreak::Pelangi(i)
        | PendingBreak::Exchange(i)
        | PendingBreak::Bypass(i) => Some(g.rig.pieces[i].id),
        PendingBreak::Select {
            rig: None, trashed, ..
        } => Some(trashed.unwrap_or(current(g).ice)),
        PendingBreak::Fund(p, _) => crate::rig::credits::focus_id(g, g.rig.pieces[p.slot].id),
    }
}

pub fn focus(g: &Game) -> Value {
    if let Some(site) = g.rig.shackleton {
        return g
            .servers
            .get(site)
            .unwrap()
            .projection(site.0.starts_with("remote"), None);
    }
    if crate::reactions::ordering(g) {
        return Value::Null;
    }
    match g.rig.pending_break {
        Some(
            PendingBreak::Select { rig: Some(i), .. }
            | PendingBreak::Umbrella(i, ..)
            | PendingBreak::Pelangi(i)
            | PendingBreak::Exchange(i)
            | PendingBreak::Bypass(i),
        ) => crate::rig::credits::installed_focus(g, i),
        Some(PendingBreak::Select {
            trashed: Some(id), ..
        }) => {
            serde_json::json!({"id":card(id).id})
        }
        Some(PendingBreak::Select { rig: None, .. }) => encounter::focus(g),
        Some(PendingBreak::Fund(p, _)) => {
            crate::rig::credits::focus(g, || crate::rig::credits::installed_focus(g, p.slot))
        }
        None => Value::Null,
    }
}

pub fn projection(g: &Game, rig: &mut Value) {
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if card(p.id).strength.is_some() {
            rig[i]["strength"] = json!(strength(g, i));
        }
    }
}

fn only_breakers(g: &Game) -> bool {
    g.delayed
        .lockdown
        .is_some_and(|id| card(id).id == "next_activation_command")
}

pub(crate) fn may_break(g: &Game, slot: usize) -> bool {
    if only_breakers(g)
        && !card(g.rig.pieces[slot].id)
            .subtypes
            .iter()
            .any(|s| s == "icebreaker")
    {
        return false;
    }
    g.run.as_ref().is_none_or(|r| {
        !r.no_break.contains(&slot)
            && !r
                .encounter
                .as_ref()
                .and_then(|e| g.servers.get(e.site))
                .is_some_and(|ice| {
                    crate::servers::roots::sources(g)
                        .any(|(_, p)| p.extra.trieste == Some(ice.instance))
                })
    })
}

fn granted_mask(e: &Encounter) -> SubMask {
    first_rows(e.before) | (first_rows(e.count) ^ first_rows(e.count - e.after))
}

fn printed_left(e: &Encounter, id: CardId) -> u8 {
    let broken = e.broken & !granted_mask(e);
    if let Some(limit) = e.printed_limit {
        return limit.saturating_sub(broken.count_ones() as u8);
    }
    match card(e.ice).id.as_str() {
        "semak_samun" if !card(id).subtypes.iter().any(|s| s == "fracter") => 0,
        "hammer" if !card(id).subtypes.iter().any(|s| s == "killer") => u8::from(!e.non_killer),
        "afshar" if e.site.0 == "hq" => u8::from(broken == 0),
        _ => e.count,
    }
}

fn break_limit(e: &Encounter, id: CardId) -> u8 {
    let granted = live(e) & granted_mask(e);
    printed_left(e, id) + granted.count_ones() as u8
}

fn breakable(e: &Encounter, id: CardId) -> SubMask {
    if printed_left(e, id) == 0 {
        live(e) & granted_mask(e)
    } else {
        live(e)
    }
}

/// Returns subroutines per activation, and paid activations still available.
/// Non-breaker tools bypass the usual strength test.
fn counter_break(g: &Game, i: usize) -> Option<(u16, u16)> {
    let p = &g.rig.pieces[i];
    let e = current(g);
    let left = live(e).count_ones() as u16;
    let limit = u16::from(break_limit(e, p.id));
    if left == 0 || limit == 0 || !may_break(g, i) {
        return None;
    }
    let (batch, charges) = match card(p.id).id.as_str() {
        "botulus" if p.host == Some(e.site) => (1, p.virus.unwrap_or(0)),
        "endurance" => (2, p.power.unwrap_or(0) / 2),
        "audrey_v2" if strength(g, i) >= encounter::strength(e) => {
            (left.min(limit).min(2), p.virus.unwrap_or(0))
        }
        _ => return None,
    };
    (charges > 0).then_some((batch, charges))
}

fn spend_counters(g: &mut Game, slot: usize, batch: u16, full: bool) -> Result<(), &'static str> {
    let left = live(current(g)).count_ones() as u16;
    let activations = if full { left.div_ceil(batch) } else { 1 };
    let id = g.rig.pieces[slot].id;
    for n in 0..activations {
        let p = &mut g.rig.pieces[slot];
        match card(id).id.as_str() {
            "botulus" | "audrey_v2" => *p.virus.as_mut().unwrap() -= 1,
            "endurance" => *p.power.as_mut().unwrap() -= 2,
            _ => return Err("Invalid counter break"),
        }
        if full {
            automatic_break(g, slot, batch)?;
            if g.rig.break_window.is_some() && n + 1 < activations {
                return listeners::counters(g, slot, batch);
            }
        } else {
            manual(g, Some(slot), batch)?;
        }
    }
    after_break(g, id)
}

fn choices(g: &Game, mut emit: impl FnMut(Action)) {
    if matches!(g.rig.pending_break, Some(PendingBreak::Umbrella(..))) {
        for answer in [true, false] {
            emit(Action {
                kind: "choice",
                purpose: Some("draw"),
                answer: Some(answer),
                ..Default::default()
            });
        }
        return;
    }
    if g.rig.shackleton.is_some() {
        for answer in [true, false] {
            emit(Action {
                kind: "choice",
                answer: Some(answer),
                ..Default::default()
            });
        }
        return;
    }
    if g.side != Side::Runner {
        return;
    }
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    match g.rig.pending_break {
        Some(PendingBreak::Umbrella(..)) => unreachable!(),
        Some(PendingBreak::Pelangi(_)) => {
            for i in 0..programs::ice_types(g).len() {
                emit(Action {
                    ice_type: Some(i as u8),
                    ..choice
                });
            }
            return;
        }
        Some(PendingBreak::Bypass(_)) => {
            for answer in [true, false] {
                emit(Action {
                    answer: Some(answer),
                    purpose: Some("optional"),
                    ..choice
                });
            }
            return;
        }
        Some(PendingBreak::Fund(..)) => {
            for n in crate::rig::credits::choices(g) {
                emit(Action {
                    contribution: Some(n),
                    ..choice
                });
            }
            return;
        }
        Some(PendingBreak::Exchange(_)) => {
            for (i, &id) in g.deal.runner.hand.iter().enumerate() {
                emit(Action {
                    kind: "select",
                    id: Some(id),
                    hand: Some(i),
                    purpose: Some("trash"),
                    ..Action::default()
                });
            }
            emit(Action {
                mode: Some("decline"),
                purpose: Some("trash"),
                ..choice
            });
            return;
        }
        Some(PendingBreak::Select {
            rig,
            trashed,
            prior,
            exact,
            ..
        }) => {
            let e = current(g);
            let source = trashed
                .or_else(|| rig.map(|i| g.rig.pieces[i].id))
                .unwrap_or(e.ice);
            let available = breakable(e, source);
            for i in 0..e.count {
                if available & (1 << i) != 0 {
                    emit(Action {
                        sub_index: Some(i),
                        ..choice
                    });
                }
            }
            if !exact && e.broken != prior {
                emit(Action {
                    mode: Some("done"),
                    ..choice
                });
            }
            return;
        }
        None => {}
    }
    if g.phase != Phase::EncounterIce {
        return;
    }
    let e = current(g);
    let left = live(e).count_ones() as i16;
    let pool = crate::rig::credits::money(g, crate::rig::credits::Purpose::Other);
    let money = crate::rig::credits::money(g, crate::rig::credits::Purpose::Ability);
    let ability = Action {
        kind: "ability",
        ..Action::default()
    };
    // Custom paid abilities come first in rig order. Printed pumps and
    // automatic breaks follow Brân, even for a card with both kinds.
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let base = Action {
            rig: Some(i),
            id: Some(p.id),
            ..ability
        };
        if let Some((batch, _)) = counter_break(g, i) {
            emit(Action {
                break_count: Some(batch),
                ..base
            });
        }
        // Manual toolBreak abilities have no counterBreak plan for the
        // automatic full-break shortcut, even when paid with a counter.
        let tool = match card(p.id).id.as_str() {
            "boomerang" => g
                .servers
                .get(e.site)
                .is_some_and(|ice| p.boomerang == Some(ice.instance)),
            "poison_vial" => e.broken != 0 && p.power.unwrap_or(0) > 0,
            _ => false,
        };
        if tool && left > 0 && may_break(g, i) && break_limit(e, p.id) > 0 {
            emit(Action {
                break_count: Some(2),
                ..base
            });
        }
        crate::rig::paid_abilities(g, i, p).for_each(&mut emit);
        if card(p.id).id == "arruaceiras_crew" && !crate::rig::muted(g, i) {
            if p.used != Some(g.serial) {
                emit(Action {
                    ability_mode: Some("weaken"),
                    ..base
                });
            }
            if encounter::strength(e) <= 0 && pool >= 2 {
                emit(Action {
                    ability_mode: Some("trash"),
                    ..base
                });
            }
        }
        if p.virus.unwrap_or(0) > 0 && card(p.id).id == "leech" {
            emit(base);
        }
        if (programs::pump_counters(p).is_some() || programs::stealth_change(p.id).is_some())
            && let Some(action) = crate::rig::pump(g, i, p)
        {
            emit(action);
        }
        if left == 0
            || !may_break(g, i)
            || break_limit(e, p.id) == 0
            || strength(g, i) < encounter::strength(e)
        {
            continue;
        }
        if let Some(fee) = programs::alternative(g, p, e.ice)
            && money >= fee
        {
            emit(Action {
                break_count: Some(1),
                credit_cost: Some(fee),
                ability_mode: (card(p.id).id == "utae").then_some("virtual"),
                ..base
            });
        }
        let utae = card(p.id).id == "utae"
            && p.used.is_none()
            && programs::ice_type(g, e.ice, "code gate");
        let lobo = card(p.id).id == "lobisomem"
            && p.power.unwrap_or(0) > 0
            && programs::ice_type(g, e.ice, "barrier");
        let matryoshka = card(p.id).id == "matryoshka" && p.copies > p.flipped;
        if utae || lobo || matryoshka {
            let max = left.min(money).min(i16::from(break_limit(e, p.id)));
            for count in 1..=max {
                emit(Action {
                    ability_mode: utae.then_some("paid"),
                    break_count: Some(count as u16),
                    credit_cost: Some(count),
                    ..base
                });
            }
        }
        if card(p.id).id == "slap_vandal"
            && p.host == Some(e.site)
            && p.used.is_none()
            && money >= 1
        {
            emit(Action {
                break_count: Some(1),
                credit_cost: Some(1),
                ..base
            });
        }
        if card(p.id).id == "revolver" && programs::ice_type(g, e.ice, "sentry") {
            let one = Action {
                break_count: Some(1),
                ..base
            };
            if p.power.unwrap_or(0) > 0 {
                emit(Action {
                    ability_mode: Some("power"),
                    ..one
                });
            }
            emit(Action {
                ability_mode: Some("trash"),
                ..one
            });
        }
    }
    // Resolving events follow the rig and precede the Corp's ice abilities.
    if let Some(a) = crate::rig::spree::ability(g) {
        emit(a);
    }
    let fee = match card(e.ice).id.as_str() {
        "n_pot" => Some(3),
        "f2p" if g.tags == 0 => Some(2),
        _ => None,
    };
    let clicks = listeners::clicks(e.ice);
    let click_break = matches!(
        card(e.ice).id.as_str(),
        "bran_1_0" | "hakarl_1_0" | "ansel_1_0" | "ansel_2_0" | "bumi_1_0" | "tyr"
    );
    #[cfg(feature = "catalog-probe")]
    let click_break = click_break || crate::catalog_probe::click_break(e.ice);
    if left > 0
        && (g.clicks[1] >= clicks && g.servers.bioroid_lock != Some(g.serial) && click_break
            || fee.is_some_and(|n| pool >= n))
        && !only_breakers(g)
        && !crate::rig::hosts::attached(g, e.site, "hush")
    {
        emit(Action {
            kind: "runner-ability",
            credit_cost: fee,
            id: Some(e.ice),
            site: Some(e.site),
            break_count: Some(u16::from(clicks)),
            ..Action::default()
        });
    }
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if let Some((batch, charges)) = counter_break(g, i)
            && left <= i16::from(break_limit(e, p.id))
            && (left as u16).div_ceil(batch) <= charges
        {
            emit(Action {
                kind: "dynamic-ability",
                id: Some(p.id),
                rig: Some(i),
                dynamic: Some("auto-pump-and-break"),
                credit_cost: Some(0),
                ..Action::default()
            });
        }
        let Some(b) = interface(g, p.id) else {
            continue;
        };
        let base = Action {
            id: Some(p.id),
            rig: Some(i),
            ..ability
        };
        // Target conditions belong to the encountered installation. A forced
        // encounter can be on another server, and pumps remain available.
        let standard = programs::ice_type(g, e.ice, b.target)
            && match card(p.id).id.as_str() {
                "tunnel_vision" => g.identity.mark == Some(e.site.0),
                "living_mural" => p.host.is_some_and(|h| h.0 == e.site.0),
                "umbrella" => g
                    .rig
                    .pieces
                    .iter()
                    .any(|q| q.host == Some(e.site) && programs::matches(q.id, "trojan")),
                _ => true,
            };
        let alternate = programs::alternative(g, p, e.ice);
        let limit = break_limit(e, p.id);
        if left > 0 && may_break(g, i) && limit > 0 && (standard || alternate.is_some()) {
            let gap = (encounter::strength(e) - strength(g, i)).max(0);
            let boost_cost = if gap == 0 {
                Some(0)
            } else if b.boost > 0 {
                Some((gap + b.boost - 1) / b.boost * b.pump_cost)
            } else {
                programs::pump_counters(p)
                    .filter(|&n| n >= token_count(gap))
                    .map(|_| 0)
            };
            // A shortcut can never substitute a trash cost if power runs out.
            let revolver = card(p.id).id == "revolver";
            if let Some(spend) = boost_cost
                && left <= i16::from(limit)
                && (!revolver || p.power.unwrap_or(0) >= left as u16)
            {
                let (fee, batch) = alternate.map_or((b.fee, b.batch), |price| (price, 1));
                let batch = batch as i16;
                let total = spend + (left + batch - 1) / batch * fee;
                if money >= total {
                    emit(Action {
                        kind: "dynamic-ability",
                        dynamic: Some("auto-pump-and-break"),
                        credit_cost: Some(total),
                        boost_credits: (spend > 0).then_some(spend),
                        ..base
                    });
                }
            }
            if standard && !revolver && gap == 0 && money >= b.fee {
                emit(Action {
                    break_count: Some(b.batch),
                    credit_cost: Some(b.fee),
                    ..base
                });
            }
        }
        if b.boost > 0 && money >= b.pump_cost {
            emit(Action {
                dynamic: Some("pump"),
                credit_cost: Some(b.pump_cost),
                ..base
            });
        }
    }
}

fn token_count(gap: i16) -> u16 {
    (gap.max(0) as u16).div_ceil(2)
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    choices(g, |a| out.push(a));
}

fn mark_break(g: &mut Game, slot: Option<usize>, i: u8) {
    let source = slot.map(|i| g.rig.pieces[i].target());
    let e = current_mut(g);
    if e.broken == 0 || e.sole_breaker != source {
        e.sole_breaker = if e.broken == 0 { source } else { None };
    }
    let printed = card(e.ice).printed.rows;
    let start = e.printed_start();
    if i >= start && i - start < printed {
        let prior = (e.broken >> start) & first_rows(printed);
        if prior == 0 || e.printed_breaker != source {
            e.printed_breaker = if prior == 0 { source } else { None };
        }
    }
    encounter::settle(g, i);
    current_mut(g).broken |= 1 << i;
    let before = current(g).before;
    if i == before {
        current_mut(g).first_by_decoder =
            slot.is_some_and(|i| programs::matches(g.rig.pieces[i].id, "decoder"));
    }
    let printed = i >= before && i < current(g).count - current(g).after;
    if printed
        && card(current(g).ice).id == "hammer"
        && !slot.is_some_and(|i| programs::matches(g.rig.pieces[i].id, "killer"))
    {
        current_mut(g).non_killer = true;
    }
    g.run.as_mut().unwrap().broke = true;
}

// A manual target is visibly broken immediately. The break and full-break
// reactions wait for the whole activation, including an optional Done.
fn finish_break(g: &mut Game, slot: Option<usize>) -> Result<(), &'static str> {
    if g.rig.break_window.is_some() {
        return Err("Nested break activation");
    }
    if let Some(i) = slot {
        let p = &g.rig.pieces[i];
        // The source's own onBreak finishes before listeners are matched.
        match card(p.id).id.as_str() {
            "mayfly" => {
                let marks = &mut g.run.as_mut().unwrap().trash_at_run_end;
                if !marks.contains(&p.target()) {
                    marks.push(p.target());
                }
            }
            "umbrella" => {
                g.side = g.active;
                g.phase = Phase::Break;
                g.rig.pending_break = Some(PendingBreak::Umbrella(i, None));
                g.rig.break_window = Some(BreakWindow::default());
                return Ok(());
            }
            _ => {}
        }
    }
    listeners::emit(g)
}

pub(crate) fn manual(g: &mut Game, rig: Option<usize>, batch: u16) -> Result<(), &'static str> {
    select_rows(g, rig, batch, false)
}

fn select_rows(
    g: &mut Game,
    rig: Option<usize>,
    batch: u16,
    exact: bool,
) -> Result<(), &'static str> {
    let prior = current(g).broken;
    let source = rig.map_or(current(g).ice, |i| g.rig.pieces[i].id);
    let available = breakable(current(g), source);
    let batch = rig.map_or(batch, |slot| {
        batch.min(u16::from(break_limit(current(g), g.rig.pieces[slot].id)))
    });
    if available.count_ones() == 1 {
        mark_break(g, rig, available.trailing_zeros() as u8);
        finish_break(g, rig)?;
    } else {
        g.rig.pending_break = Some(PendingBreak::Select {
            rig,
            trashed: None,
            heap: None,
            remaining: batch,
            exact,
            prior,
        });
        g.phase = Phase::Break;
    }
    Ok(())
}

fn automatic_break(g: &mut Game, slot: usize, batch: u16) -> Result<(), &'static str> {
    for _ in 0..batch {
        let i = live(current(g)).trailing_zeros() as u8;
        mark_break(g, Some(slot), i);
        if live(current(g)) == 0 {
            break;
        }
    }
    finish_break(g, Some(slot))
}

pub(crate) fn boost(g: &mut Game, slot: usize, amount: i16) {
    let run = g.run.as_mut().unwrap();
    let boosts = match &mut run.encounter {
        Some(e) => &mut e.boosts,
        None => &mut run.displaced_boosts,
    };
    if boosts.len() <= slot {
        boosts.resize(slot + 1, 0);
    }
    boosts[slot] += amount;
}

/// One forced payment or the next observable funding decision at a time.
fn pay(
    g: &mut Game,
    mut p: Payment,
    mut contribution: Option<i16>,
    mut paid: bool,
) -> Result<(), &'static str> {
    use crate::rig::credits;
    let id = g.rig.pieces[p.slot].id;
    let stealth = programs::stealth_change(id);
    loop {
        if !paid {
            // A depleted account may vacate an earlier slot while this
            // payment waits on a different card's ability.
            let source = crate::reactions::Source::rig(g, p.slot)?;
            let (purpose, price) = if p.bypass && card(id).id == "physarum_entangler" {
                (credits::Purpose::Ability, i16::from(current(g).count))
            } else if p.bypass {
                (credits::Purpose::StealthProgram, 2)
            } else if stealth.is_some() && p.pumps > 0 {
                (credits::Purpose::StealthProgram, 1)
            } else {
                (credits::Purpose::Ability, p.price(g))
            };
            let receipts = credits::allocate(g, purpose, price, contribution.take())?;
            if !receipts.as_ref().is_some_and(credits::Receipts::is_empty) {
                g.rig.pending_break = Some(PendingBreak::Fund(p, source));
                g.phase = Phase::BreakerFunding;
                if let Some(receipts) = receipts {
                    return receipts.then(g, Phase::BreakerFunding, paid_breaker);
                }
                return Ok(());
            }
            p.slot = source
                .resolve(g)
                .and_then(|a| a.rig)
                .ok_or("Missing paid breaker")?;
        }
        paid = false;
        g.phase = p.phase;
        if card(id).id == "banner" {
            current_mut(g).no_end = true;
            return Ok(());
        }
        // Trashing encountered ice leaves its priority window open until
        // both players pass. A paid pump still costs credits, but there is
        // no encounter to retain its strength bonus.
        let active =
            p.phase == Phase::EncounterIce && g.run.as_ref().is_some_and(|r| r.encounter.is_some());
        if p.cost == Extra::Printed && card(id).id == "pressure_spike" {
            g.rig.pieces[p.slot].used = Some(g.serial);
            if active {
                boost(g, p.slot, 9);
            }
            return Ok(());
        }
        if !active {
            if p.pumps > 0 && dragon(g, p.slot) {
                let amount = interface(g, id).ok_or("Missing retained boost")?.boost;
                if p.phase == Phase::EncounterIce {
                    boost(g, p.slot, amount);
                } else if let Some(r) = &mut g.run {
                    r.retained_boost += amount;
                }
            }
            return Ok(());
        }
        if p.bypass {
            if card(g.rig.pieces[p.slot].id).id == "afterimage" {
                g.rig.pieces[p.slot].used = Some(g.serial);
            }
            return encounter::after_bypass(g);
        }
        if p.pumps > 0 {
            let amount = stealth
                .or_else(|| interface(g, id).map(|b| b.boost))
                .ok_or("Missing pump interface")?;
            if amount < 0 {
                current_mut(g).reduction -= amount;
            } else {
                boost(g, p.slot, amount);
            }
            p.pumps -= 1;
            if !p.full {
                return Ok(());
            }
            // The quote caps the number of pumps. After applying the paid
            // boost, include any strength change from its payment reactions
            // before funding another boost or the first break.
            if strength(g, p.slot) >= encounter::strength(current(g)) {
                p.pumps = 0;
            } else if p.pumps == 0 {
                return Ok(());
            }
        } else {
            let piece = &mut g.rig.pieces[p.slot];
            if p.cost == Extra::Once {
                piece.used = Some(g.serial);
            }
            if p.cost == Extra::Flip {
                piece.flipped += 1;
            }
            if p.cost == Extra::Power || card(piece.id).id == "revolver" {
                *piece.power.as_mut().unwrap() -= 1;
            }
            if !p.full {
                // Modern per-subroutine payments commit to the quoted count.
                // An ordinary up-to activation still permits an early finish.
                let exact = g.menu_pool.is_some()
                    && matches!(p.cost, Extra::Once | Extra::Flip | Extra::Power);
                return select_rows(g, Some(p.slot), p.batch, exact);
            }
            automatic_break(g, p.slot, p.batch)?;
            if live(current(g)) == 0 {
                return Ok(());
            }
            if g.rig.break_window.is_some() {
                return listeners::paid(g, p);
            }
            // A Gold Farmer trigger may spend the next activation's credits.
            if p.fee > 0 && credits::money(g, credits::Purpose::Ability) < p.fee {
                return Ok(());
            }
        }
    }
}

/// A single paid program action goes through normal run-credit selection.
/// Neither the threat pump nor Banner is part of an automatic full break.
pub(crate) fn special(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    pay(
        g,
        Payment {
            phase: g.phase,
            slot,
            pumps: 0,
            full: false,
            bypass: false,
            cost: Extra::Printed,
            fee: 2,
            batch: 0,
        },
        None,
        false,
    )
}

pub(crate) fn outside_pump(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    pay(
        g,
        Payment {
            phase: g.phase,
            slot,
            pumps: 1,
            full: false,
            bypass: false,
            cost: Extra::None,
            fee: 0,
            batch: 0,
        },
        None,
        false,
    )
}

/// A tool may trash itself before the subroutine selection, but hardware
/// listeners only fire once the entire activation has resolved.
fn after_break(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    if g.rig.pending_break.is_none() && card(id).kind == Kind::Hardware {
        return listeners::hardware(g);
    }
    Ok(())
}

fn tool_break(g: &mut Game, slot: usize, id: CardId, batch: u16) -> Result<(), &'static str> {
    let batch = batch.min(u16::from(break_limit(current(g), id)));
    let mut trash = true;
    let address = match card(id).id.as_str() {
        "boomerang" => crate::rig::trash_boomerang(g, slot),
        "poison_vial" => {
            let power = g.rig.pieces[slot].power.as_mut().unwrap();
            *power -= 1;
            trash = *power == 0;
            if trash {
                crate::rig::trash_for_prompt(g, slot)
            } else {
                None
            }
        }
        "revolver" => crate::rig::trash_for_prompt(g, slot),
        _ => return Err("Invalid manual break tool"),
    };
    manual(g, (!trash).then_some(slot), batch)?;
    if trash && let Some(PendingBreak::Select { trashed, heap, .. }) = &mut g.rig.pending_break {
        *trashed = Some(id);
        *heap = address;
    }
    after_break(g, id)
}

fn paid_breaker(g: &mut Game) -> Result<(), &'static str> {
    let Some(PendingBreak::Fund(mut p, source)) = g.rig.pending_break.take() else {
        return Err("Missing paid breaker");
    };
    p.slot = source
        .resolve(g)
        .and_then(|a| a.rig)
        .ok_or("Missing paid breaker")?;
    g.side = Side::Runner;
    pay(g, p, None, true)
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut valid = false;
    choices(g, |candidate| valid |= candidate == a);
    if !valid {
        return Err("Invalid breaker activation");
    }
    if let Some(pending) = g.rig.pending_break {
        match pending {
            PendingBreak::Umbrella(slot, first) => {
                let draw = a.answer.ok_or("Missing draw choice")?;
                let Some(first) = first else {
                    g.rig.pending_break = Some(PendingBreak::Umbrella(slot, Some(draw)));
                    g.side = g.active.other();
                    return Ok(());
                };
                let (runner, corp) = if g.active == Side::Runner {
                    (first, draw)
                } else {
                    (draw, first)
                };
                g.rig.pending_break = None;
                g.side = Side::Runner;
                g.phase = Phase::EncounterIce;
                return match (runner, corp) {
                    (true, true) => {
                        crate::rig::draw::together(g, Phase::EncounterIce, listeners::emit)
                    }
                    (true, false) => {
                        crate::rig::draw::then(g, 1, Phase::EncounterIce, listeners::emit)
                    }
                    (false, true) if !crate::effects::draw_corp(g, 1) => Ok(()),
                    _ => listeners::emit(g),
                };
            }
            PendingBreak::Pelangi(_) => {
                current_mut(g).gained_types |= 1 << a.ice_type.unwrap();
                g.rig.pending_break = None;
                g.phase = Phase::EncounterIce;
            }
            PendingBreak::Bypass(slot) => {
                g.rig.pending_break = None;
                g.phase = Phase::EncounterIce;
                if a.answer == Some(true) {
                    pay(
                        g,
                        Payment {
                            phase: Phase::EncounterIce,
                            slot,
                            pumps: 0,
                            full: false,
                            bypass: true,
                            cost: Extra::None,
                            fee: 0,
                            batch: 0,
                        },
                        None,
                        false,
                    )?;
                } else {
                    return encounter::declined_bypass(g);
                }
            }
            PendingBreak::Exchange(_) => {
                g.rig.pending_break = None;
                if let Some(i) = a.hand {
                    let heap = g.discard[1].len();
                    g.discard[1].push(g.deal.runner.hand.remove(i));
                    if encounter::reactions::grip_trash(g, heap, encounter::Resume::Abaasy)? {
                        return Ok(());
                    }
                    return crate::rig::draw::then(
                        g,
                        1,
                        Phase::EncounterIce,
                        crate::reactions::resume,
                    );
                }
                return crate::reactions::resume(g);
            }
            PendingBreak::Fund(p, _) => {
                if g.rig.shackleton.is_some() {
                    return crate::rig::credits::resolve_outside(g, a);
                }
                g.rig.pending_break = None;
                pay(g, p, a.contribution, false)?
            }
            PendingBreak::Select {
                rig,
                trashed,
                heap,
                remaining,
                exact,
                prior,
            } => {
                g.rig.pending_break = None;
                g.phase = Phase::EncounterIce;
                if let Some(i) = a.sub_index {
                    mark_break(g, rig, i);
                    let source = trashed
                        .or_else(|| rig.map(|slot| g.rig.pieces[slot].id))
                        .unwrap_or(current(g).ice);
                    if remaining > 1 {
                        let available = breakable(current(g), source);
                        if exact && available.count_ones() == 1 {
                            mark_break(g, rig, available.trailing_zeros() as u8);
                        } else if available != 0 {
                            g.rig.pending_break = Some(PendingBreak::Select {
                                rig,
                                trashed,
                                heap,
                                remaining: remaining - 1,
                                exact,
                                prior,
                            });
                            g.phase = Phase::Break;
                            return Ok(());
                        }
                    }
                }
                finish_break(g, rig)?;
                if let Some(id) = trashed.or_else(|| rig.map(|slot| g.rig.pieces[slot].id)) {
                    after_break(g, id)?;
                }
            }
        }
        return Ok(());
    }
    if let Some(slot) = a.rig {
        let id = g.rig.pieces[slot].id;
        if crate::rig::paid_abilities(g, slot, &g.rig.pieces[slot]).any(|x| x == a) {
            crate::rig::pay(g, a)?;
        } else if matches!(card(id).id.as_str(), "boomerang" | "poison_vial") {
            tool_break(g, slot, id, 2)?;
        } else if let Some((batch, _)) = counter_break(g, slot) {
            spend_counters(g, slot, batch, a.kind == "dynamic-ability")?;
        } else if card(id).id == "slap_vandal" {
            // Its limit is spent when the payment completes, even when a
            // run-credit contribution or a spend trigger intervenes.
            pay(
                g,
                Payment {
                    phase: g.phase,
                    slot,
                    pumps: 0,
                    full: false,
                    bypass: false,
                    cost: Extra::Once,
                    fee: 1,
                    batch: 1,
                },
                None,
                false,
            )?;
        } else if card(id).id == "arruaceiras_crew" {
            return encounter::crew(g, slot, a.ability_mode == Some("weaken"));
        } else if card(id).id == "leech" {
            *g.rig.pieces[slot].virus.as_mut().unwrap() -= 1;
            current_mut(g).reduction += 1;
        } else if a.ability_mode == Some("trash") {
            tool_break(g, slot, id, 1)?;
        } else {
            let b = interface(g, id).unwrap();
            let full = a.kind == "dynamic-ability";
            let pump = a.dynamic == Some("pump");
            let piece = &g.rig.pieces[slot];
            let (fee, batch) = if full {
                programs::alternative(g, piece, current(g).ice)
                    .map_or((b.fee, b.batch), |price| (price, 1))
            } else {
                (a.credit_cost.unwrap_or(0), a.break_count.unwrap_or(0))
            };
            if programs::pump_counters(piece).is_some() && (pump || full) {
                let n = if pump {
                    1
                } else {
                    token_count(encounter::strength(current(g)) - strength(g, slot))
                };
                programs::spend_pump_counters(&mut g.rig.pieces[slot], n);
                boost(g, slot, 2 * n as i16);
                if pump {
                    g.passed = false;
                    return Ok(());
                }
            }
            let pumps = if pump {
                1
            } else {
                a.boost_credits.map_or(0, |cost| cost / b.pump_cost)
            };
            pay(
                g,
                Payment {
                    phase: g.phase,
                    slot,
                    pumps,
                    full,
                    bypass: false,
                    cost: if a.ability_mode == Some("paid") {
                        Extra::Once
                    } else if !full && !pump && card(id).id == "matryoshka" {
                        Extra::Flip
                    } else if !full
                        && !pump
                        && card(id).id == "lobisomem"
                        && programs::ice_type(g, current(g).ice, "barrier")
                    {
                        if programs::ice_type(g, current(g).ice, "code gate")
                            && a.break_count == Some(1)
                        {
                            return Err("Unsupported ambiguous Lobisomem single break on dual ice");
                        }
                        Extra::Power
                    } else {
                        Extra::None
                    },
                    fee,
                    batch,
                },
                None,
                false,
            )?;
        }
    } else if matches!(card(current(g).ice).id.as_str(), "n_pot" | "f2p") {
        encounter::native_payment(g)?;
    } else {
        let clicks = a.break_count.unwrap_or(1);
        g.clicks[1] -= clicks as u8;
        listeners::click_spent(g)?;
    }
    g.passed = false;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn take(g: &mut Game, kind: &str) {
        let a = menu(g).into_iter().find(|a| a.kind == kind).unwrap();
        g.apply(a).unwrap();
    }

    fn encounter(name: &str, programs: &[&str]) -> Game {
        let mut g = crate::menu::test_game(Side::Corp, &[name], 3, 20);
        let ice = menu(&g)
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("hq"))
            .unwrap();
        g.apply(ice).unwrap();
        g.servers.get_mut(("hq", true, 0)).unwrap().rezzed = true;
        g.side = Side::Runner;
        g.active = g.side;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.credits[1] = 20;
        g.deal.runner.hand = programs.iter().map(|s| id(s).unwrap()).collect();
        for _ in programs {
            take(&mut g, "play");
            if g.phase == Phase::RigChoice && menu(&g)[0].purpose == Some("markIce") {
                take(&mut g, "select");
            }
            if g.phase == Phase::Program && menu(&g)[0].purpose == Some("hostOnIce") {
                take(&mut g, "select");
            }
            if g.phase == Phase::Program {
                take(&mut g, "choice");
            }
            if g.phase == Phase::Trigger && menu(&g)[0].trigger == Some("install") {
                take(&mut g, "choice");
            }
            take(&mut g, "continue");
            take(&mut g, "continue");
        }
        take(&mut g, "run");
        for _ in 0..4 {
            take(&mut g, "continue");
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        g
    }

    #[test]
    fn tyr_awards_the_target_once_before_selecting_an_arrow() {
        let mut g = encounter("tyr", &[]);
        let clicks = g.clicks[1];
        take(&mut g, "runner-ability");
        assert_eq!((g.phase, current(&g).broken), (Phase::Break, 0));
        assert_eq!((g.clicks[1], g.delayed.next_clicks), (clicks - 1, 1));
        take(&mut g, "choice");
        assert_eq!(g.delayed.next_clicks, 1);

        let mut other = encounter("ansel_2_0", &[]);
        let mut tyr = g.servers.sites[0].ice[0].clone();
        tyr.instance += 1;
        other.servers.sites[1].ice.push(tyr);
        #[cfg(feature = "listener-audit")]
        {
            other.listener_tape = Some(Vec::new());
        }
        take(&mut other, "runner-ability");
        assert_eq!(
            (other.clicks[1], other.delayed.next_clicks),
            (clicks - 2, 0)
        );
        #[cfg(feature = "listener-audit")]
        assert_eq!(
            other.listener_tape.unwrap(),
            ["match", "iceBreakClick:tyr", "fire:iceBreakClick:tyr"]
        );
    }

    #[test]
    fn hush_preserves_envelopments_trailing_printed_break_and_its_source() {
        let site = ("hq", true, 0);
        let mut g = encounter("envelopment", &["cleaver", "curupira"]);
        g.servers.get_mut(site).unwrap().power = 4;
        current_mut(&mut g).count = 5;
        mark_break(&mut g, Some(0), 0);
        mark_break(&mut g, Some(1), 4);
        let source = g.rig.pieces[1].target();
        crate::rig::place(&mut g, id("hush").unwrap(), 0, Some(site)).unwrap();

        // Matching a new reaction also refreshes rows, before the next paid window.
        crate::rig::place(&mut g, id("gachapon").unwrap(), 0, None).unwrap();
        assert_eq!((current(&g).count, current(&g).broken), (1, 1));
        assert_eq!(current(&g).sole_breaker, Some(source));
        crate::rig::remove_source(&mut g, 2);
        encounter::check_priority(&mut g).unwrap();
        assert_eq!((current(&g).count, current(&g).broken), (5, 0b10000));
        assert_eq!(current(&g).sole_breaker, Some(source));
    }

    #[test]
    fn hush_removing_the_last_unbroken_row_rewards_only_the_surviving_breaker() {
        let mut g = encounter("palisade", &["curupira", "cleaver"]);
        // Only the printed row survives suppression. A granted row was
        // broken with a second program, and another is still unbroken.
        let e = current_mut(&mut g);
        e.count = 3;
        e.after = 2;
        mark_break(&mut g, Some(0), 0);
        finish_break(&mut g, Some(0)).unwrap();
        mark_break(&mut g, Some(1), 1);
        finish_break(&mut g, Some(1)).unwrap();
        assert!(!current(&g).fully_broken);
        assert_eq!(g.rig.pieces[0].power.unwrap_or(0), 0);
        let identity = id("arissana_rocha_nahu_street_artist").unwrap();
        g.identities[1] = identity;
        g.deal.runner.hand.push(id("hush").unwrap());
        let offer = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(identity))
            .unwrap();
        g.apply(offer).unwrap();
        take(&mut g, "select");
        take(&mut g, "select");
        if g.phase == Phase::Program {
            take(&mut g, "choice");
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!((current(&g).count, current(&g).broken), (1, 1));
        assert!(current(&g).fully_broken);
        assert_eq!(g.rig.pieces[0].power, Some(1));
        take(&mut g, "continue");
        assert_eq!(g.rig.pieces[0].power, Some(1));
        assert_eq!(g.side, Side::Corp);
    }

    #[test]
    fn restoring_a_granted_arrow_does_not_repeat_full_break() {
        let mut g = encounter("palisade", &["curupira"]);
        take(&mut g, "dynamic-ability");
        assert_eq!(g.rig.pieces[0].power, Some(1));
        // A restored row changes the live mask but not the encounter.
        let e = current_mut(&mut g);
        e.count += 1;
        e.after += 1;
        take(&mut g, "dynamic-ability");
        assert_eq!(current(&g).broken, 3);
        assert_eq!(g.rig.pieces[0].power, Some(1));
    }

    #[test]
    fn full_break_and_break_share_an_order_even_when_charge_has_no_target_yet() {
        let mut g = encounter("palisade", &["flux_capacitor", "curupira"]);
        take(&mut g, "dynamic-ability");
        let order = menu(&g);
        assert_eq!(
            order.iter().map(|a| (a.rig, a.trigger)).collect::<Vec<_>>(),
            [(Some(0), Some("break")), (Some(1), Some("fullBreak"))]
        );
        // The source was already matched when there were no legal targets.
        // Resolving it first consumes the opportunity without a charge.
        let mut early = g.clone();
        early.apply(order[0]).unwrap();
        assert_eq!(early.phase, Phase::EncounterIce);
        assert_eq!(early.rig.pieces[1].power, Some(1));
        g.apply(order[1]).unwrap();
        assert_eq!(crate::rig::focus_id(&g), id("flux_capacitor").ok());
        assert_eq!(g.rig.pieces[1].power, Some(1));
        take(&mut g, "select");
        assert_eq!(g.rig.pieces[1].power, Some(2));
        assert_eq!(g.phase, Phase::EncounterIce);
    }

    #[test]
    fn trigger_order_is_per_event_and_seat_before_gold_farmer_collects() {
        for active in [Side::Runner, Side::Corp] {
            let mut g = encounter("gold_farmer", &["makler", "the_tungsten_tailor"]);
            g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
            g.active = active;
            g.credits[1] = 2;
            let corp = g.credits[0];
            take(&mut g, "dynamic-ability");
            let order = menu(&g);
            // Break matches before fullBreak, even with Makler first in rig.
            assert_eq!(
                order.iter().map(|a| (a.rig, a.trigger)).collect::<Vec<_>>(),
                [(Some(1), Some("break")), (Some(0), Some("fullBreak"))]
            );
            assert_eq!(g.credits, [corp, 0]);
            for choice in order {
                let mut branch = g.clone();
                branch.apply(choice).unwrap();
                // On the Corp turn both losses resolve against an empty pool.
                let paid = if active == Side::Runner { 2 } else { 0 };
                assert_eq!(branch.credits, [corp + paid, 2 - paid]);
                assert_eq!(
                    (branch.phase, branch.side),
                    (Phase::EncounterIce, Side::Runner)
                );
            }
        }
    }

    #[test]
    fn active_seat_finishes_both_charges_before_lethe_interrupts_with_a_tag() {
        let mut g = encounter("lethe", &["flux_capacitor", "dr_nuka_vrolyck", "orca"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        take(&mut g, "dynamic-ability");
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(g.tags, 0);
        for first in 0..2 {
            let mut branch = g.clone();
            branch.apply(order[first]).unwrap();
            for i in [first, 1 - first] {
                assert_eq!(branch.tags, 0);
                assert_eq!(crate::rig::focus_id(&branch), order[i].id);
                take(&mut branch, "select");
            }
            assert_eq!(branch.rig.pieces[1].power, Some(4));
            assert_eq!(
                (branch.phase, branch.side, branch.tags),
                (Phase::Identity, Side::Corp, 1)
            );
            take(&mut branch, "choice");
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::EncounterIce, Side::Runner)
            );
            assert!(branch.rig.break_window.is_none());
        }
    }

    #[test]
    fn first_activation_reactions_resume_the_same_counter_break_after_a_removal() {
        let mut g = encounter(
            "bran_1_0",
            &["environmental_testing", "flux_capacitor", "endurance"],
        );
        g.rig.pieces[0].power = Some(3);
        g.rig.pieces[2].power = Some(4);
        let before = g.credits[1];
        take(&mut g, "dynamic-ability");
        assert_eq!(current(&g).broken, 3);
        take(&mut g, "select");
        assert_eq!(g.credits[1], before + 9);
        assert_eq!(g.rig.pieces[1].id, id("endurance").unwrap());
        assert_eq!(g.rig.pieces[1].power, Some(0));
        assert_eq!((g.phase, current(&g).broken), (Phase::EncounterIce, 7));
    }

    #[test]
    fn flux_is_optional_once_after_the_first_break_activation() {
        let mut g = encounter("bran_1_0", &["flux_capacitor", "dr_nuka_vrolyck"]);
        g.clicks[1] = 2;
        take(&mut g, "runner-ability");
        assert_eq!(g.phase, Phase::Break);
        take(&mut g, "choice");
        assert_eq!(crate::rig::focus_id(&g), id("flux_capacitor").ok());
        for (kind, power) in [("choice", 2), ("select", 3)] {
            let mut branch = g.clone();
            take(&mut branch, kind);
            assert_eq!(branch.phase, Phase::EncounterIce);
            take(&mut branch, "runner-ability");
            take(&mut branch, "choice");
            assert_eq!(branch.phase, Phase::EncounterIce);
            assert_eq!(current(&branch).broken, 3);
            assert_eq!(branch.rig.pieces[1].power, Some(power));
        }
    }

    #[test]
    fn flux_pauses_auto_breaks_before_the_second_payment() {
        let mut g = encounter("pharos", &["flux_capacitor", "dr_nuka_vrolyck", "cleaver"]);
        let before = g.credits[1];
        let auto = menu(&g)
            .into_iter()
            .find(|a| a.dynamic == Some("auto-pump-and-break"))
            .unwrap();
        g.apply(auto).unwrap();
        assert_eq!((g.phase, current(&g).broken), (Phase::RigChoice, 3));
        assert!(g.credits[1] > before - auto.credit_cost.unwrap());
        take(&mut g, "choice");
        assert_eq!(g.credits[1], before - auto.credit_cost.unwrap());
        assert_eq!((g.phase, current(&g).broken), (Phase::EncounterIce, 7));

        let mut h = encounter("bran_1_0", &["flux_capacitor", "endurance"]);
        h.rig.pieces[1].power = Some(4);
        take(&mut h, "dynamic-ability");
        assert_eq!(h.rig.pieces[1].power, Some(2));
        assert_eq!(current(&h).broken, 3);
        take(&mut h, "select");
        assert_eq!(h.rig.pieces[1].power, Some(1));
        assert_eq!((h.phase, current(&h).broken), (Phase::EncounterIce, 7));
    }

    #[test]
    fn banner_prohibits_both_stops_but_leaves_the_other_subroutines_intact() {
        let mut g = encounter("pharos", &["banner"]);
        current_mut(&mut g).reduction = 10;
        let balance = g.credits[1];
        let banner = menu(&g)
            .into_iter()
            .find(|a| a.id == id("banner").ok())
            .unwrap();
        g.apply(banner).unwrap();
        assert!(!menu(&g).contains(&banner));
        assert_eq!(g.credits[1], balance - 2);
        take(&mut g, "continue");
        take(&mut g, "continue");
        assert_eq!(g.tags, 1);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(current(&g).fired, 7);
    }

    #[test]
    fn pressure_spike_orders_both_quotes_at_its_own_slot_outside_encounters() {
        let mut g =
            crate::menu::test_game(Side::Runner, &["unity", "pressure_spike", "mayfly"], 4, 20);
        for _ in 0..3 {
            take(&mut g, "play");
            if g.phase == Phase::Program {
                take(&mut g, "choice");
            }
            take(&mut g, "continue");
            take(&mut g, "continue");
        }
        g.points[0] = 4;
        take(&mut g, "run");
        let pumps = |g: &Game| {
            menu(g)
                .into_iter()
                .filter(|a| a.dynamic == Some("pump"))
                .collect::<Vec<_>>()
        };
        let offers = pumps(&g);
        assert_eq!(
            offers
                .iter()
                .map(|a| (a.rig, a.ability_mode))
                .collect::<Vec<_>>(),
            [
                (Some(0), None),
                (Some(1), None),
                (Some(1), Some("threat-pump")),
                (Some(2), None)
            ]
        );
        g.apply(offers[1]).unwrap();
        assert_eq!(pumps(&g), offers);
        g.apply(offers[2]).unwrap();
        assert_eq!(pumps(&g), [offers[0], offers[1], offers[3]]);
    }

    #[test]
    fn boosts_survive_the_ob_prompt_when_event_horizon_trashes_itself() {
        let mut g = encounter("event_horizon", &["marjanah", "unity"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let pump = menu(&g)
            .into_iter()
            .find(|a| a.dynamic == Some("pump") && a.rig == Some(1))
            .unwrap();
        g.apply(pump).unwrap();
        g.apply(pump).unwrap();
        assert_eq!(strength(&g, 1), 5);
        take(&mut g, "continue");
        take(&mut g, "ability");
        assert!(g.identity.ob.is_some());
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        assert_eq!(strength(&g, 1), 5);
        let decline = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(false))
            .unwrap();
        g.apply(decline).unwrap();
        assert!(g.run.is_none());
        assert_eq!(strength(&g, 1), 1);
    }

    #[test]
    fn hagen_tracks_mid_encounter_installs_and_removals_without_losing_other_modifiers() {
        let mut g = encounter("hagen", &["self_modifying_code"]);
        current_mut(&mut g).reduction = 2;
        let initial = encounter::strength(current(&g));
        let gauss = id("gauss").unwrap();
        g.deal.runner.deck = vec![gauss];
        take(&mut g, "ability");
        let install = menu(&g).into_iter().find(|a| a.id == Some(gauss)).unwrap();
        g.apply(install).unwrap();
        assert_eq!(encounter::strength(current(&g)), initial - 1);
        assert_eq!(crate::rig::remove_source(&mut g, 0), gauss);
        assert_eq!(encounter::strength(current(&g)), initial);
    }

    #[test]
    fn self_trash_after_both_pass_expires_boosts_when_ob_finishes() {
        for name in ["envelopment", "vicsek"] {
            let mut g = encounter(name, &["revolver"]);
            g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            let pump = menu(&g)
                .into_iter()
                .find(|a| a.dynamic == Some("pump"))
                .unwrap();
            g.apply(pump).unwrap();
            take(&mut g, "continue");
            take(&mut g, "continue");
            assert!(g.identity.ob.is_some());
            assert_eq!(strength(&g, 0), 4);
            let decline = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(false))
                .unwrap();
            g.apply(decline).unwrap();
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(strength(&g, 0), 1);
            assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        }
    }

    #[test]
    fn mic_click_preserves_prior_boosts_only_until_both_pass() {
        let mut g = encounter("m_i_c", &["marjanah"]);
        let pump = menu(&g)
            .into_iter()
            .find(|a| a.dynamic == Some("pump"))
            .unwrap();
        g.apply(pump).unwrap();
        take(&mut g, "continue");
        take(&mut g, "ability");
        assert_eq!(strength(&g, 0), 2);
        let pay = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("spend"))
            .unwrap();
        g.apply(pay).unwrap();
        take(&mut g, "continue");
        assert_eq!(strength(&g, 0), 2);
        take(&mut g, "continue");
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(strength(&g, 0), 1);
    }

    #[test]
    fn failed_hannah_run_expires_hantu_pump_before_sebastiao_install() {
        let mut corp = crate::menu::test_game(Side::Corp, &["palisade"], 3, 10);
        let ice = menu(&corp)
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("new"))
            .unwrap();
        corp.apply(ice).unwrap();
        corp.servers.get_mut(("remote1", true, 0)).unwrap().rezzed = true;
        let mut g = crate::menu::test_game(
            Side::Runner,
            &["hantu", "hannah_wheels_pilintra", "lago_paranoa_shelter"],
            4,
            20,
        );
        g.servers = corp.servers;
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        for _ in 0..2 {
            take(&mut g, "play");
            take(&mut g, "continue");
            take(&mut g, "continue");
        }
        let run = menu(&g)
            .into_iter()
            .find(|a| a.ability_mode == Some("run"))
            .unwrap();
        g.apply(run).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        for _ in 0..4 {
            take(&mut g, "continue");
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        let pump = menu(&g)
            .into_iter()
            .find(|a| a.dynamic == Some("pump"))
            .unwrap();
        g.apply(pump).unwrap();
        assert_eq!(strength(&g, 0), 4);
        take(&mut g, "continue");
        take(&mut g, "continue");
        assert_eq!((g.phase, g.tags), (Phase::RigChoice, 1));
        assert!(g.run.as_ref().unwrap().ended);
        assert_eq!(g.rig.pieces[0].virus, Some(1));
        assert_eq!(strength(&g, 0), 2);
        assert_eq!(menu(&g)[0].id, id("lago_paranoa_shelter").ok());
    }

    #[test]
    fn pressure_spike_separates_the_threat_boost_from_the_printed_pump() {
        let mut g = encounter("palisade", &["pressure_spike"]);
        assert!(
            !menu(&g)
                .iter()
                .any(|a| a.ability_mode == Some("threat-pump"))
        );
        g.points[0] = 4;
        let spike = menu(&g)
            .into_iter()
            .find(|a| a.ability_mode == Some("threat-pump"))
            .unwrap();
        let balance = g.credits[1];
        g.apply(spike).unwrap();
        assert_eq!((strength(&g, 0), g.credits[1]), (10, balance - 2));
        assert!(!menu(&g).contains(&spike));
        assert!(menu(&g).iter().any(|a| a.dynamic == Some("pump")));
    }

    #[test]
    fn current_pelangi_adds_each_extended_subtype_until_passing_the_ice() {
        let mut g = encounter("whitespace", &["pelangi", "marjanah"]);
        g.menu_pool = Some(crate::menu_pool::Pool::Open);
        let pay = menu(&g).into_iter().find(|a| a.rig == Some(0)).unwrap();
        g.apply(pay).unwrap();
        let choices = menu(&g);
        assert_eq!(choices.len(), 21);
        let ice = current(&g).ice;
        for (i, name) in [
            "advertisement",
            "ambush",
            "deep net",
            "deflector",
            "expendable",
            "grail",
            "liability",
            "morph",
            "next",
            "psi",
        ]
        .into_iter()
        .enumerate()
        {
            let mut named = g.clone();
            assert_eq!(choices[11 + i].ice_type, Some((11 + i) as u8));
            named.apply(choices[11 + i]).unwrap();
            assert!(programs::ice_type(&named, ice, name));
            pass_ice(&mut named);
            assert!(!programs::ice_type(&named, ice, name));
        }
    }

    #[test]
    fn pelangi_is_once_per_copy_and_changes_only_this_encounters_breaker_options() {
        let mut g = encounter("whitespace", &["pelangi", "marjanah"]);
        assert!(!menu(&g).iter().any(|a| a.kind == "dynamic-ability"));
        let pay = menu(&g).into_iter().find(|a| a.rig == Some(0)).unwrap();
        g.apply(pay).unwrap();
        assert_eq!(g.rig.pieces[0].virus, Some(1));
        let types = menu(&g);
        assert_eq!(types.len(), 11);
        let mut repeat = g.clone();
        repeat.apply(types[1]).unwrap();
        assert!(!menu(&repeat).iter().any(|a| a.kind == "dynamic-ability"));
        g.apply(types[0]).unwrap();
        assert!(menu(&g).iter().any(|a| a.kind == "dynamic-ability"));
        assert!(!menu(&g).contains(&pay));
        let id = current(&g).ice;
        let site = current(&g).site;
        assert!(programs::ice_type(&g, id, "barrier"));
        pass_ice(&mut g);
        assert!(!programs::ice_type(&g, id, "barrier"));
        crate::encounter::start(&mut g, site).unwrap();
        assert!(!programs::ice_type(&g, id, "barrier"));
        assert!(!menu(&g).contains(&pay));
    }

    #[test]
    fn umbrella_requires_a_trojan_and_defers_both_draws_until_the_inactive_choice() {
        let mut g = encounter("whitespace", &["botulus", "umbrella"]);
        let umbrella = id("umbrella").unwrap();
        let action = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(umbrella) && a.kind == "dynamic-ability")
            .unwrap();
        let mut no_host = g.clone();
        crate::rig::trash_source(&mut no_host, 0);
        assert!(!menu(&no_host).iter().any(|a| a.id == Some(umbrella)));
        let sizes = (g.deal.runner.hand.len(), g.deal.corp.hand.len());
        g.apply(action).unwrap();
        assert_eq!(current(&g).broken, 3);
        for side in [Side::Runner, Side::Corp] {
            assert_eq!((g.side, g.phase), (side, Phase::Break));
            assert_eq!((g.deal.runner.hand.len(), g.deal.corp.hand.len()), sizes);
            let yes = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(true))
                .unwrap();
            assert_eq!(yes.purpose, Some("draw"));
            g.apply(yes).unwrap();
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(g.deal.runner.hand.len(), sizes.0 + 1);
        assert_eq!(g.deal.corp.hand.len(), sizes.1 + 1);
    }

    #[test]
    fn umbrella_waits_for_class_act_before_shared_draw_and_break_listeners() {
        let mut g = encounter("whitespace", &["botulus", "umbrella", "the_class_act"]);
        let first = id("bravado").unwrap();
        let next = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![first, next];
        let action = menu(&g)
            .into_iter()
            .find(|a| a.id == Some(id("umbrella").unwrap()) && a.kind == "dynamic-ability")
            .unwrap();
        g.apply(action).unwrap();
        for _ in 0..2 {
            let yes = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(true))
                .unwrap();
            g.apply(yes).unwrap();
        }
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::RigChoice));
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.deal.corp.hand.is_empty());
        assert!(!current(&g).broke_once);
        let put_back = menu(&g).into_iter().find(|a| a.id == Some(first)).unwrap();
        let mut empty = g.clone();
        empty.deal.corp.deck.clear();
        empty.apply(put_back).unwrap();
        assert_eq!(empty.reason, Some("exhaustion"));
        assert!(empty.deal.runner.hand.is_empty());

        g.apply(put_back).unwrap();
        assert_eq!(g.deal.corp.hand.len(), 1);
        assert_eq!(g.deal.runner.hand, [next]);
        assert_eq!(g.deal.runner.deck, [first]);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::EncounterIce));
        assert!(current(&g).fully_broken);
    }

    #[test]
    fn poison_vial_requires_a_prior_break_and_never_quotes_an_auto_break() {
        let mut g = encounter("hakarl_1_0", &["poison_vial"]);
        assert!(!menu(&g).iter().any(|a| a.rig == Some(0)));
        take(&mut g, "runner-ability");
        take(&mut g, "choice");
        let vial: Vec<_> = menu(&g).into_iter().filter(|a| a.rig == Some(0)).collect();
        assert_eq!(vial.len(), 1);
        assert_eq!((vial[0].kind, vial[0].break_count), ("ability", Some(2)));
        g.apply(vial[0]).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(2));
        assert_eq!(live(current(&g)), 0);
    }

    #[test]
    fn empty_vial_leaves_play_before_selection_and_charges_the_back_afterwards() {
        let mut g = encounter("bran_1_0", &["poison_vial", "the_back"]);
        g.rig.pieces[0].power = Some(1);
        take(&mut g, "runner-ability");
        take(&mut g, "choice");
        take(&mut g, "ability");
        assert_eq!(g.phase, Phase::Break);
        assert_eq!(g.discard[1], [id("poison_vial").unwrap()]);
        assert_eq!(focus(&g), json!({"id":"poison_vial"}));
        assert_eq!(g.rig.pieces[0].id, id("the_back").unwrap());
        assert_eq!(g.rig.pieces[0].power.unwrap_or(0), 0);
        take(&mut g, "choice");
        assert_eq!(g.rig.pieces[0].power.unwrap_or(0), 0);
        let remaining = menu(&g);
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[1].mode, Some("done"));
        for pick in remaining {
            let mut branch = g.clone();
            branch.apply(pick).unwrap();
            assert_eq!(branch.phase, Phase::EncounterIce);
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(
                current(&branch).broken.count_ones(),
                if pick.mode.is_some() { 2 } else { 3 }
            );
        }
    }

    #[test]
    fn boomerang_tracks_the_marked_copy_and_trashes_before_a_selective_break() {
        let mut g = encounter("whitespace", &["boomerang"]);
        let site = current(&g).site;
        let mark = g.servers.get(site).unwrap().instance;
        assert_eq!(g.rig.pieces[0].boomerang, Some(mark));
        // An identical replacement at the same position is not the marked ice.
        g.servers.get_mut(site).unwrap().instance = mark + 1;
        assert!(!menu(&g).iter().any(|a| a.rig == Some(0)));
        g.servers.get_mut(site).unwrap().instance = mark;
        take(&mut g, "ability");
        assert!(g.rig.pieces.is_empty());
        let boom = id("boomerang").unwrap();
        assert_eq!(g.discard[1], [boom]);
        assert_eq!(focus_id(&g), Some(boom));
        let mut moved = g.clone();
        assert!(matches!(
            focus_source(&moved),
            Some(crate::tensor::focus::Source::Heap(0))
        ));
        crate::rig::remove_heap(&mut moved, 0);
        moved.discard[1].push(boom);
        assert!(focus_source(&moved).is_none());
        assert_eq!(menu(&g).len(), 2);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(current(&g).broken, 2);
        let mut success = g.clone();
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.mode == Some("done"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(current(&g).broken, 2);
        crate::run::finish(&mut g);
        assert!(g.run.is_none());
        assert_eq!(g.discard[1], [boom]);

        take(&mut success, "choice");
        assert_eq!(current(&success).broken, 3);
        success.run.as_mut().unwrap().successful = true;
        success.discard[1].extend([id("sure_gamble").unwrap(), boom]);
        success.resolving = id("bravado").ok();
        crate::run::finish(&mut success);
        let order = menu(&success);
        assert_eq!(order.len(), 2);
        assert_eq!(order[1].heap, Some(0));
        success.apply(order[1]).unwrap();
        let choices = menu(&success);
        assert_eq!(
            choices.iter().map(|a| a.heap).collect::<Vec<_>>(),
            [Some(0), Some(2), None]
        );
        let before = success.deal.runner.deck.len();
        success.apply(choices[2]).unwrap();
        assert!(success.run.is_none());
        assert_eq!(success.deal.runner.deck.len(), before);
    }

    #[test]
    fn audrey_pump_waits_for_the_trashed_card_and_expires_on_pass() {
        let mut g = encounter("palisade", &["audrey_v2"]);
        g.rig.pieces[0].virus = Some(1);
        g.deal.runner.hand = vec![id("strike_fund").unwrap(), id("sure_gamble").unwrap()];
        let pool = g.credits[1];
        assert_eq!(strength(&g, 0), 0);
        assert!(counter_break(&g, 0).is_none());
        take(&mut g, "ability");
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(crate::rig::choice_phase(&g), "encounter-ice");
        take(&mut g, "select");
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(strength(&g, 0), 0);
        assert_eq!(g.discard[1].last().copied(), id("strike_fund").ok());
        take(&mut g, "choice");
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(g.credits[1], pool + 2);
        assert_eq!(strength(&g, 0), 3);
        assert!(counter_break(&g, 0).is_some());
        pass_ice(&mut g);
        g.phase = Phase::Movement;
        take(&mut g, "ability");
        take(&mut g, "select");
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(strength(&g, 0), 0);
        assert!(g.deal.runner.hand.is_empty());
    }

    #[test]
    fn stealth_boosts_cannot_be_bundled_into_an_auto_break_or_paid_from_cash() {
        for (ice, breaker, increase) in [("karuna", "afterimage", 2), ("diviner", "penrose", 3)] {
            let mut g = encounter(ice, &[breaker, "mantle"]);
            g.run.as_mut().unwrap().credits = 5;
            let cash = g.credits[1];
            let before = strength(&g, 0);
            let options = menu(&g);
            assert_eq!(options[0].dynamic, Some("pump"));
            assert_eq!(options[0].credit_cost, Some(1));
            assert!(
                options
                    .iter()
                    .all(|a| a.dynamic != Some("auto-pump-and-break"))
            );
            g.apply(options[0]).unwrap();
            assert_eq!(strength(&g, 0), before + increase);
            assert_eq!(g.rig.pieces[1].credit, 0);
            assert_eq!(g.credits[1], cash);
            assert_eq!(g.run.as_ref().unwrap().credits, 5);
            let after = menu(&g);
            assert!(after.iter().all(|a| a.dynamic != Some("pump")));
            assert!(
                after
                    .iter()
                    .any(|a| a.dynamic == Some("auto-pump-and-break"))
            );
            assert!(g.apply(options[0]).is_err());
        }
    }

    #[test]
    fn corsair_weakens_only_barriers_and_restores_strength_at_pass() {
        let mut g = encounter("palisade", &["corsair", "mantle"]);
        let pump = menu(&g)[0];
        assert_eq!(pump.dynamic, Some("pump"));
        let starting = encounter::strength(current(&g));
        g.apply(pump).unwrap();
        assert_eq!(encounter::strength(current(&g)), starting - 3);
        assert_eq!(strength(&g, 0), 0);
        take(&mut g, "dynamic-ability");
        take(&mut g, "continue");
        take(&mut g, "continue");
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(encounter::strength(current(&g)), starting);
        g.rig.pieces[1].credit = 1;
        assert!(menu(&g).iter().all(|a| a.dynamic != Some("pump")));
        let gate = encounter("diviner", &["corsair", "mantle"]);
        assert!(menu(&gate).iter().all(|a| a.dynamic != Some("pump")));
    }

    #[test]
    fn afterimage_bypass_and_manual_funding_share_only_stealth_credits() {
        let mut g = encounter("karuna", &["afterimage", "mantle", "trickster_taka"]);
        g.rig.pieces[2].credit = 1;
        let site = current(&g).site;
        let cash = g.credits[1];
        encounter::start(&mut g, site).unwrap();
        assert_eq!(g.phase, Phase::Break);
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].purpose, Some("optional"));
        assert_eq!(choices[0].answer, Some(true));
        let mut declined = g.clone();
        declined.apply(choices[1]).unwrap();
        assert_eq!(declined.phase, Phase::EncounterIce);
        assert_eq!(declined.rig.pieces[0].used, None);
        let pump = menu(&declined)[0];
        declined.apply(pump).unwrap();
        assert_eq!(declined.phase, Phase::BreakerFunding);
        assert_eq!(strength(&declined, 0), 2);
        let split = menu(&declined);
        assert_eq!(split[1].contribution, Some(0));
        declined.apply(split[1]).unwrap();
        assert_eq!(declined.rig.pieces[1].credit, 1);
        assert_eq!(declined.rig.pieces[2].credit, 0);
        assert_eq!(strength(&declined, 0), 4);
        g.apply(choices[0]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.credits[1], cash);
        assert_eq!(g.rig.pieces[1].credit + g.rig.pieces[2].credit, 0);
        assert_eq!(g.rig.pieces[0].used, Some(g.serial));
        assert_eq!((current(&g).broken, current(&g).fired), (0, 0));
        g.rig.pieces[2].credit = 2;
        encounter::start(&mut g, site).unwrap();
        assert_eq!(g.phase, Phase::EncounterIce);
    }

    #[test]
    fn paid_pump_after_ice_trash_expires_in_the_open_priority_window() {
        let mut g = encounter("karuna", &["rising_tide"]);
        let site = current(&g).site;
        crate::encounter::outer_install(&mut g, site.0, &[site.2]);
        g.run.as_mut().unwrap().vacated = true;
        crate::servers::roots::trash_installed(&mut g, site);
        let cash = g.credits[1];
        let pump = menu(&g)
            .into_iter()
            .find(|a| a.dynamic == Some("pump"))
            .unwrap();
        g.apply(pump).unwrap();
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(g.credits[1], cash - 1);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        assert!(menu(&g).iter().any(|a| a.dynamic == Some("pump")));
    }

    #[test]
    fn slap_vandal_spends_its_limit_after_paying_with_run_credits() {
        let mut g = encounter("winchester", &["slap_vandal"]);
        g.run.as_mut().unwrap().credits = 1;
        let cash = g.credits[1];
        let action = menu(&g)
            .into_iter()
            .find(|a| a.break_count == Some(1))
            .unwrap();
        g.apply(action).unwrap();
        assert_eq!(g.phase, Phase::BreakerFunding);
        assert_eq!(g.rig.pieces[0].used, None);
        let spend = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(1))
            .unwrap();
        g.apply(spend).unwrap();
        assert_eq!(g.phase, Phase::Break);
        assert_eq!(g.rig.pieces[0].used, Some(g.serial));
        assert_eq!(g.credits[1], cash);
        assert_eq!(g.run.as_ref().unwrap().credits, 0);
    }

    #[test]
    fn automatic_pumps_recheck_strength_after_shackleton_damage() {
        let mut start = encounter("sandstone", &["rising_tide"]);
        let mut grid = start.servers.sites[0].ice[0].clone();
        grid.id = id("shackleton_grid").unwrap();
        grid.instance += 1;
        grid.extra = Default::default();
        start.servers.sites[0].root.push(grid);
        start.run.as_mut().unwrap().credits = 1;
        let cash = start.credits[1];
        for (fourth, spent) in [("penrose", 3), ("sure_gamble", 4)] {
            let mut g = start.clone();
            g.deal.runner.hand = ["steelskin_scarring", "keiko", "fermenter", fourth]
                .map(|name| id(name).unwrap())
                .to_vec();
            let full = menu(&g)
                .into_iter()
                .find(|a| a.dynamic == Some("auto-pump-and-break"))
                .unwrap();
            assert_eq!((full.boost_credits, full.credit_cost), (Some(4), Some(5)));
            g.apply(full).unwrap();
            let spend = menu(&g)
                .into_iter()
                .find(|a| a.contribution == Some(1))
                .unwrap();
            g.apply(spend).unwrap();
            for (side, phase) in [
                (Side::Corp, Phase::BreakerFunding),
                (Side::Runner, Phase::Damage),
            ] {
                assert_eq!((g.side, g.phase), (side, phase));
                let yes = menu(&g)
                    .into_iter()
                    .find(|a| a.answer == Some(true))
                    .unwrap();
                g.apply(yes).unwrap();
            }
            assert_eq!(g.phase, Phase::EncounterIce);
            assert_eq!((current(&g).broken, strength(&g, 0)), (1, 5));
            assert_eq!(g.credits[1], cash - spent);
            assert_eq!(g.run.as_ref().unwrap().credits, 0);
        }
    }

    #[test]
    fn shackleton_retains_the_paid_breaker_window_through_flatline_and_damage_receipts() {
        let mut g = crate::menu::test_game(Side::Corp, &["shackleton_grid"], 3, 12);
        let grid = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("archives"))
            .unwrap();
        g.apply(grid).unwrap();
        g.servers.sites[2].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.clicks[1] = 4;
        g.credits[1] = 20;
        g.deal.runner.hand = vec![id("cezve").unwrap(), id("shibboleth").unwrap()];
        for _ in 0..2 {
            take(&mut g, "play");
            if g.phase == Phase::Program {
                take(&mut g, "choice");
            }
            take(&mut g, "continue");
            take(&mut g, "continue");
        }
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
        let run = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("archives"))
            .unwrap();
        g.apply(run).unwrap();
        let timing = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
        let pump = menu(&g)
            .into_iter()
            .find(|a| a.dynamic == Some("pump"))
            .unwrap();
        g.apply(pump).unwrap();
        let spend = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(2))
            .unwrap();
        let pool = g.credits[1];
        g.apply(spend).unwrap();
        assert_eq!((g.phase, g.side), (Phase::BreakerFunding, Side::Corp));
        let yes = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        let mut lethal = g.clone();
        lethal.apply(yes).unwrap();
        assert_eq!(
            (lethal.reason, timing(&lethal)),
            (Some("flatline"), "initiation")
        );
        assert_eq!(lethal.deal.runner.hand.len(), 3);

        g.deal.runner.hand.push(id("strike_fund").unwrap());
        g.apply(yes).unwrap();
        assert_eq!((g.phase, timing(&g)), (Phase::Damage, "initiation"));
        let accept = menu(&g)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        g.apply(accept).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert_eq!((g.credits[1], g.rig.pieces[0].credit), (pool + 2, 0));
        assert!(g.rig.pending_break.is_none());
    }

    #[test]
    fn afterimage_spends_taka_during_initiation_and_expires_immediately() {
        let mut g = encounter("karuna", &["afterimage", "trickster_taka"]);
        g.run.as_mut().unwrap().encounter = None;
        g.phase = Phase::Initiation;
        g.rig.pieces[1].credit = 1;
        let cash = g.credits[1];
        let pump = menu(&g)[0];
        assert_eq!(pump.dynamic, Some("pump"));
        g.apply(pump).unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(g.rig.pieces[1].credit, 0);
        assert_eq!(g.credits[1], cash);
        assert_eq!(strength(&g, 0), 2);
        assert!(menu(&g).iter().all(|a| a.dynamic != Some("pump")));
    }

    #[test]
    fn special_break_restrictions_cover_both_shortcuts_and_individual_activations() {
        let g = encounter("semak_samun", &["mayfly"]);
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.break_count.is_none() && a.dynamic != Some("auto-pump-and-break"))
        );
        let mut g = encounter("afshar", &["unity"]);
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.dynamic != Some("auto-pump-and-break"))
        );
        let one = menu(&g)
            .into_iter()
            .find(|a| a.break_count.is_some())
            .unwrap();
        g.apply(one).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.phase, Phase::EncounterIce);
        assert!(
            menu(&g)
                .iter()
                .all(|a| a.break_count.is_none() && a.dynamic != Some("auto-pump-and-break"))
        );
    }

    #[test]
    fn marjanah_discounts_every_activation_after_success() {
        let mut g = encounter("bran_1_0", &["marjanah"]);
        let before = menu(&g)[1];
        assert_eq!(
            (before.boost_credits, before.credit_cost),
            (Some(5), Some(11))
        );
        g.success = true;
        let after = menu(&g)[1];
        assert_eq!((after.boost_credits, after.credit_cost), (Some(5), Some(8)));
        assert!(g.apply(before).is_err());
        g.apply(after).unwrap();
        assert_eq!((current(&g).broken, g.credits[1]), (7, 12));
    }

    #[test]
    fn euler_keeps_the_paid_batch_and_free_single_separate() {
        let mut g = encounter("diviner", &["euler"]);
        let full = menu(&g)[0];
        assert_eq!((full.credit_cost, full.boost_credits), (Some(1), Some(1)));
        let mut later = g.clone();
        later.serial += 1;
        assert_eq!(menu(&later)[0].credit_cost, Some(3));
        let pump = menu(&g)[1];
        g.apply(pump).unwrap();
        let rows = menu(&g);
        assert_eq!(
            (rows[0].break_count, rows[0].credit_cost),
            (Some(1), Some(0))
        );
        assert_eq!(
            (rows[1].kind, rows[1].credit_cost),
            ("dynamic-ability", Some(0))
        );
        assert_eq!(
            (rows[2].break_count, rows[2].credit_cost),
            (Some(2), Some(2))
        );
        let mut paid = g.clone();
        paid.apply(rows[2]).unwrap();
        g.apply(rows[1]).unwrap();
        assert_eq!(g.credits[1], paid.credits[1] + 2);
        assert_eq!(current(&g).broken, 1);
    }

    #[test]
    fn automatic_counter_pumps_spend_before_choosing_break_funding() {
        let mut g = encounter("bran_1_0", &["propeller"]);
        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 1;
        let actions = menu(&g);
        assert_eq!(
            (actions[0].dynamic, actions[0].credit_cost),
            (Some("pump"), None)
        );
        assert_eq!(actions[1].kind, "runner-ability");
        assert_eq!(
            (actions[2].credit_cost, actions[2].boost_credits),
            (Some(3), None)
        );
        g.apply(actions[2]).unwrap();
        assert_eq!(g.phase, Phase::BreakerFunding);
        assert_eq!(g.rig.pieces[0].power, Some(1));
        assert_eq!(strength(&g, 0), 6);
        take(&mut g, "choice");
        assert_eq!(current(&g).broken, 7);
        assert_eq!(g.credits[1], 17);
        let mut hantu = encounter("karuna", &["hantu"]);
        assert!(menu(&hantu).iter().any(|a| a.kind == "dynamic-ability"));
        hantu.rig.purge();
        assert_eq!(menu(&hantu).len(), 1);
    }

    #[test]
    fn revolver_shortcut_never_substitutes_its_trash_mode_for_power() {
        let mut g = encounter("karuna", &["revolver"]);
        assert_eq!(menu(&g)[0].credit_cost, Some(2));
        let mut complete = g.clone();
        take(&mut complete, "dynamic-ability");
        assert_eq!(
            (current(&complete).broken, complete.rig.pieces[0].power),
            (3, Some(4))
        );
        g.rig.pieces[0].power = Some(1);
        assert!(!menu(&g).iter().any(|a| a.kind == "dynamic-ability"));
        take(&mut g, "ability");
        let rows = menu(&g);
        assert_eq!(
            (rows[0].ability_mode, rows[1].ability_mode),
            (Some("power"), Some("trash"))
        );
        let mut trash_first = g.clone();
        trash_first.apply(rows[1]).unwrap();
        assert_eq!(trash_first.phase, Phase::Break);
        assert_eq!(focus(&trash_first), json!({"id":"revolver"}));
        assert!(trash_first.rig.pieces.is_empty());
        assert_eq!(menu(&trash_first).len(), 2);
        trash_first.apply(menu(&trash_first)[1]).unwrap();
        assert_eq!(current(&trash_first).broken, 2);
        assert_eq!(trash_first.rig.hardware_in_run, None);
        g.apply(rows[0]).unwrap();
        assert_eq!(g.rig.pieces[0].power, Some(0));
        take(&mut g, "choice");
        g.apply(rows[1]).unwrap();
        assert_eq!(current(&g).broken, 3);
        assert!(g.rig.pieces.is_empty());
    }

    #[test]
    fn next_activation_restricts_tools_and_bioroid_clicks_but_preserves_breakers() {
        let mut g = encounter("bran_1_0", &["endurance", "cleaver"]);
        g.rig.pieces[0].power = Some(4);
        g.clicks[1] = 2;
        assert!(menu(&g).iter().any(|a| a.kind == "runner-ability"));
        assert!(
            menu(&g)
                .iter()
                .any(|a| a.rig == Some(0) && a.break_count.is_some())
        );
        g.delayed.lockdown = Some(id("next_activation_command").unwrap());
        assert!(
            !menu(&g)
                .iter()
                .any(|a| a.kind == "runner-ability" || a.rig == Some(0))
        );
        assert!(may_break(&g, 1));
    }

    #[test]
    fn counter_breakers_spend_only_their_own_counters_and_obey_host_limits() {
        let mut g = encounter("palisade", &["botulus"]);
        let auto = menu(&g)
            .into_iter()
            .find(|a| a.kind == "dynamic-ability")
            .unwrap();
        assert_eq!(auto.credit_cost, Some(0));
        let mut other = g.clone();
        other.rig.pieces[0].host = Some(("rd", true, 0));
        assert!(!menu(&other).iter().any(|a| a.rig == Some(0)));
        let before = g.credits[1];
        g.apply(auto).unwrap();
        assert_eq!(current(&g).broken, 1);
        assert_eq!(g.rig.pieces[0].virus, Some(0));
        assert_eq!(g.credits[1], before);
        let mut h = encounter("bran_1_0", &["endurance"]);
        assert!(!menu(&h).iter().any(|a| a.kind == "dynamic-ability"));
        h.rig.pieces[0].power = Some(4);
        take(&mut h, "dynamic-ability");
        assert_eq!(current(&h).broken, 7);
        assert_eq!(h.rig.pieces[0].power, Some(0));
    }

    #[test]
    fn arissana_monkeywrench_updates_strength_inside_the_encounter() {
        let mut g = encounter("palisade", &[]);
        g.identities[1] = id("arissana_rocha_nahu_street_artist").unwrap();
        g.deal.runner.hand = vec![id("monkeywrench").unwrap()];
        let prior = encounter::strength(current(&g));
        take(&mut g, "ability");
        take(&mut g, "select");
        take(&mut g, "select");
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(encounter::strength(current(&g)), prior - 2);
    }

    #[test]
    fn gold_farmer_counts_unpaid_printed_breaks_when_hush_leaves_mid_encounter() {
        let start = encounter("gold_farmer", &["hush"]);
        for suppressed_first in [true, false] {
            let mut g = start.clone();
            if !suppressed_first {
                crate::rig::runner_trash(&mut g, 0);
            }
            let before = g.credits[1];
            mark_break(&mut g, None, 0);
            finish_break(&mut g, None).unwrap();
            assert_eq!(g.credits[1], before - i16::from(!suppressed_first));
            if suppressed_first {
                crate::rig::runner_trash(&mut g, 0);
            }
            let prior = current(&g).broken;
            assert_eq!(prior, 1);
            mark_break(&mut g, None, 1);
            finish_break(&mut g, None).unwrap();
            assert_eq!(g.credits[1], before - 2);
            assert_eq!(current(&g).gold_counted, 2);
        }
    }

    #[test]
    fn gold_farmer_waits_for_done_and_charges_each_new_printed_arrow_after_the_runner() {
        let mut g = encounter("gold_farmer", &["the_tungsten_tailor", "boomerang"]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        assert_eq!(encounter::strength(current(&g)), 0);
        let corp = g.credits[0];
        for pool in [0, 1] {
            let mut branch = g.clone();
            branch.credits[1] = pool;
            take(&mut branch, "ability");
            take(&mut branch, "choice");
            assert_eq!(branch.phase, Phase::Break);
            assert_eq!(current(&branch).broken, 1);
            assert_eq!(branch.credits, [corp, pool]);
            assert_eq!(branch.rig.weak_broken, None);
            for option in menu(&branch) {
                let mut resolved = branch.clone();
                resolved.apply(option).unwrap();
                let paid = if option.sub_index.is_some() {
                    1 + pool
                } else {
                    1
                };
                assert_eq!(resolved.credits, [corp + paid, 1 + pool - paid]);
                assert_eq!(resolved.rig.weak_broken, Some(resolved.serial));
                assert_eq!(resolved.phase, Phase::EncounterIce);
            }
        }
    }

    #[test]
    fn makler_full_break_income_precedes_gold_farmer_and_only_positive_losses_pay_gamenet() {
        let mut g = encounter("gold_farmer", &["makler"]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        let corp = g.credits[0];
        g.credits[1] = 2;
        take(&mut g, "dynamic-ability");
        assert_eq!(current(&g).broken, 3);
        assert_eq!(g.credits, [corp + 1, 0]);
    }

    #[test]
    fn gold_farmer_may_interrupt_a_full_break_after_the_first_activation() {
        let mut g = encounter("gold_farmer", &["curupira"]);
        current_mut(&mut g).reduction = 10;
        g.run.as_mut().unwrap().credits = 1;
        g.credits[1] = 1;
        take(&mut g, "dynamic-ability");
        assert_eq!(g.phase, Phase::BreakerFunding);
        // Spending the run credit first leaves the other credit exposed to
        // Gold Farmer. Paying from the pool first protects the run credit.
        for (amount, broken, power) in [(1, 1, None), (0, 3, Some(1))] {
            let mut branch = g.clone();
            let spend = menu(&branch)
                .into_iter()
                .find(|a| a.contribution == Some(amount))
                .unwrap();
            branch.apply(spend).unwrap();
            assert_eq!(branch.phase, Phase::EncounterIce);
            assert_eq!(current(&branch).broken, broken);
            assert_eq!(branch.rig.pieces[0].power, power);
            assert_eq!(branch.credits[1], 0);
            assert_eq!(branch.run.as_ref().unwrap().credits, 0);
        }
    }

    #[test]
    fn curupira_gains_one_power_for_a_full_break_and_turbine_excludes_ai() {
        let mut g = encounter("palisade", &["k2cp_turbine", "curupira"]);
        assert_eq!(strength(&g, 1), 3);
        take(&mut g, "dynamic-ability");
        assert_eq!(g.rig.pieces[1].power, Some(1));
        let ai = encounter("palisade", &["k2cp_turbine", "mayfly"]);
        assert_eq!(
            strength(&ai, 1),
            card(ai.rig.pieces[1].id).strength.unwrap()
        );
    }

    #[test]
    fn lethe_full_break_resumes_runner_priority_after_either_reality_reward() {
        let mut g = encounter("lethe", &["carmen"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        let credits = g.credits[0];
        let cards = g.deal.corp.hand.len();
        take(&mut g, "dynamic-ability");
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 1));
        assert_eq!(current(&g).broken, 3);
        for choice in ["draw", "gain"] {
            let mut branch = g.clone();
            let a = menu(&branch)
                .into_iter()
                .find(|a| a.mode == Some(choice))
                .unwrap();
            branch.apply(a).unwrap();
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::EncounterIce, Side::Runner)
            );
            assert_eq!(
                branch.credits[0] - credits,
                if choice == "gain" { 2 } else { 0 }
            );
            assert_eq!(
                branch.deal.corp.hand.len() - cards,
                if choice == "draw" { 2 } else { 0 }
            );
            take(&mut branch, "continue");
            take(&mut branch, "continue");
            assert_eq!((branch.phase, branch.tags), (Phase::Movement, 1));
        }
    }

    #[test]
    fn full_break_rewards_require_one_physical_source_and_one_turn() {
        let mut g = encounter("tithe", &["bukhgalter", "bukhgalter"]);
        let initial = g.credits[1];
        let mut split = g.clone();
        take(&mut split, "ability");
        take(&mut split, "choice");
        let last = menu(&split)
            .into_iter()
            .find(|a| a.rig == Some(1) && a.break_count.is_some())
            .unwrap();
        split.apply(last).unwrap();
        assert_eq!(split.credits[1], initial - 2);
        take(&mut g, "dynamic-ability");
        assert_eq!(g.credits[1], initial);
        pass_ice(&mut g);
        encounter::start(&mut g, ("hq", true, 0)).unwrap();
        take(&mut g, "dynamic-ability");
        assert_eq!(g.credits[1], initial - 2);
        assert_eq!(
            g.rig.projection()[0],
            json!({"id":"bukhgalter","strength":1})
        );
    }

    #[test]
    fn abaasy_can_exchange_once_and_resume_the_paid_window() {
        let mut g = encounter("diviner", &["abaasy"]);
        g.deal.runner.hand = vec![id("strike_fund").unwrap(), id("num").unwrap()];
        take(&mut g, "dynamic-ability");
        assert_eq!(g.phase, Phase::Break);
        assert_eq!(focus(&g), json!({"id":"abaasy","strength":3}));
        let rows = menu(&g);
        assert_eq!(rows[2].mode, Some("decline"));
        let mut payout = g.clone();
        let credits = payout.credits[1];
        payout.apply(rows[0]).unwrap();
        assert_eq!(payout.phase, Phase::Damage);
        assert_eq!(payout.deal.runner.hand.len(), 1);
        let yes = menu(&payout)
            .into_iter()
            .find(|a| a.answer == Some(true))
            .unwrap();
        payout.apply(yes).unwrap();
        assert_eq!(payout.credits[1], credits + 2);
        assert_eq!(payout.deal.runner.hand.len(), 2);
        assert_eq!(payout.phase, Phase::EncounterIce);
        g.apply(rows[1]).unwrap();
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(g.discard[1], [id("num").unwrap()]);
        assert_eq!(g.deal.runner.hand.len(), 2);
    }

    #[test]
    fn conditional_strength_is_visible_even_after_an_encounter_ends() {
        let mut g = encounter("tithe", &["gauss", "rising_tide", "echelon"]);
        assert_eq!(
            [strength(&g, 0), strength(&g, 1), strength(&g, 2)],
            [4, 1, 3]
        );
        g.serial += 1;
        g.discard[1].push(id("marjanah").unwrap());
        g.run = None;
        let mut rig = g.rig.projection();
        projection(&g, &mut rig);
        assert_eq!(rig[0]["strength"], 1);
        assert_eq!(rig[1]["strength"], 2);
        assert_eq!(rig[2]["strength"], 3);
    }

    #[test]
    fn exact_payment_commits_to_the_quoted_count_and_consumes_a_sole_remainder() {
        let mut initial = encounter("sleipnir", &["utae"]);
        boost(&mut initial, 0, 9);
        for (modern, count) in [(true, 2), (true, 3), (false, 2)] {
            let mut g = initial.clone();
            g.menu_pool = modern.then_some(crate::menu_pool::Pool::Open);
            let paid = menu(&g)
                .into_iter()
                .find(|a| a.ability_mode == Some("paid") && a.break_count == Some(count))
                .unwrap();
            g.apply(paid).unwrap();
            g.apply(menu(&g)[2]).unwrap();
            let choices = menu(&g);
            assert_eq!(choices[0].sub_index, Some(0));
            assert_eq!(choices[1].sub_index, Some(1));
            if !modern {
                assert_eq!(choices[2].mode, Some("done"));
                continue;
            }
            assert_eq!(choices.len(), 2);
            g.apply(choices[0]).unwrap();
            assert_eq!(g.phase, Phase::EncounterIce);
            assert_eq!(current(&g).broken, if count == 2 { 0b101 } else { 0b111 });
            assert!(menu(&g).iter().all(|a| a.ability_mode != Some("paid")));
        }
    }

    #[test]
    fn cleaver_partial_break_and_native_click_retain_original_sub_indices() {
        let mut g = encounter("bran_1_0", &["cleaver"]);
        let rows = menu(&g);
        assert_eq!(rows[0].kind, "runner-ability");
        assert_eq!(
            (rows[1].boost_credits, rows[1].credit_cost),
            (Some(6), Some(8))
        );
        let pump = rows[2];
        for _ in 0..3 {
            g.apply(pump).unwrap();
        }
        assert!(g.apply(rows[1]).is_err()); // stale price
        let manual = menu(&g)[2];
        assert_eq!(manual.break_count, Some(2));
        g.apply(manual).unwrap();
        assert_eq!(focus(&g), json!({"id":"cleaver","strength":6}));
        assert_eq!(g.credits[1], 10);
        let pick = menu(&g)[1];
        g.apply(pick).unwrap();
        assert!(g.apply(pick).is_err());
        let rows = menu(&g);
        assert_eq!(
            (rows[0].sub_index, rows[1].sub_index, rows[2].mode),
            (Some(0), Some(2), Some("done"))
        );
        g.apply(rows[2]).unwrap();
        take(&mut g, "runner-ability");
        assert_eq!(g.clicks[1], 1);
        assert_eq!(focus(&g)["subs"], json!([[0, 0], [1, 0], [0, 0]]));
        take(&mut g, "choice");
        assert_eq!(current(&g).broken, 3);
        take(&mut g, "runner-ability");
        assert_eq!(current(&g).broken, 7);
        assert_eq!(g.phase, Phase::EncounterIce);
        take(&mut g, "continue");
        take(&mut g, "continue");
        assert_eq!(strength(&g, 0), 3);
    }

    #[test]
    fn overclock_funds_each_boost_and_break_separately() {
        let mut g = encounter("bran_1_0", &["cleaver"]);
        g.run.as_mut().unwrap().credits = 5;
        g.resolving = Some(id("overclock").unwrap());
        g.credits[1] = 16;
        take(&mut g, "dynamic-ability");
        for (n, boost, left, broken) in [
            (0, 0, 5, 0),
            (1, 1, 5, 0),
            (2, 2, 4, 0),
            (0, 3, 2, 0),
            (1, 3, 2, 3),
        ] {
            assert_eq!(g.phase, Phase::BreakerFunding);
            assert_eq!(funding_phase(&g), Phase::EncounterIce);
            assert_eq!(focus(&g)["counters"]["credit"], left);
            assert_eq!(strength(&g, 0), 3 + boost);
            assert_eq!(current(&g).broken, broken);
            let a = menu(&g)
                .into_iter()
                .find(|a| a.contribution == Some(n))
                .unwrap();
            g.apply(a).unwrap();
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(current(&g).broken, 7);
        assert_eq!(g.credits[1], 12);
        assert_eq!(g.run.as_ref().unwrap().credits, 1);
    }

    #[test]
    fn leech_and_unity_change_costs_without_activating_unmatched_breakers() {
        let mut g = encounter("diviner", &["unity", "carmen", "leech"]);
        g.rig.pieces[2].virus = Some(2);
        let rows = menu(&g);
        assert_eq!(rows[0].rig, Some(2));
        assert_eq!(rows[1].credit_cost, Some(2));
        assert_eq!((rows[3].rig, rows[3].dynamic), (Some(1), Some("pump")));
        g.apply(rows[0]).unwrap();
        let mut copy = g.clone();
        copy.apply(rows[0]).unwrap();
        assert_eq!(menu(&copy)[0].credit_cost, Some(1));
        assert_eq!(copy.rig.pieces[2].virus, Some(0));
        take(&mut g, "dynamic-ability");
        assert_eq!(strength(&g, 0), 3);
        assert_eq!(current(&g).broken, 1);
        assert_eq!(g.rig.pieces[2].virus, Some(1));
    }

    #[test]
    fn only_the_mayfly_that_broke_a_subroutine_is_trashed_at_run_end() {
        let mut g = encounter("karuna", &["mayfly", "mayfly"]);
        let survivor = g.rig.pieces[0].target();
        let rows = menu(&g);
        g.apply(rows[1]).unwrap();
        g.apply(rows[2]).unwrap();
        assert_eq!((strength(&g, 0), strength(&g, 1)), (2, 3));
        assert_eq!(current(&g).broken, 3);
        for _ in 0..4 {
            take(&mut g, "continue");
        }
        assert_eq!(g.rig.pieces.len(), 2);
        take(&mut g, "jack-out");
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].target(), survivor);
        assert_eq!(g.discard[1], vec![id("mayfly").unwrap()]);
    }
}
