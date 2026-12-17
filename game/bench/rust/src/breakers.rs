//! Starter breaker interfaces during manual-priority encounters.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::encounter::{self, Encounter};
use crate::game::{Action, Game, Phase};
use serde_json::{Value, json};

/// All four starter breakers charge 1 credit per break activation.
struct Interface {
    target: &'static str,
    price: i16,
    boost: i16,
    batch: u8,
}

fn interface(g: &Game, id: CardId) -> Option<Interface> {
    let (target, price, boost, batch) = match card(id).id.as_str() {
        "mayfly" => ("all", 1, 1, 1),
        "cleaver" => ("barrier", 2, 1, 2),
        "carmen" => ("sentry", 2, 3, 1),
        "unity" => {
            let breakers = g
                .rig
                .pieces
                .iter()
                .filter(|p| card(p.id).subtypes.iter().any(|s| s == "icebreaker"))
                .count();
            ("code gate", 1, breakers as i16, 1)
        }
        _ => return None,
    };
    Some(Interface {
        target,
        price,
        boost,
        batch,
    })
}

pub(crate) fn pump_price(g: &Game, id: CardId) -> Option<i16> {
    interface(g, id).map(|b| b.price)
}

fn current(g: &Game) -> &Encounter {
    g.run.as_ref().unwrap().encounter.as_ref().unwrap()
}

fn current_mut(g: &mut Game) -> &mut Encounter {
    g.run.as_mut().unwrap().encounter.as_mut().unwrap()
}

fn live(e: &Encounter) -> u8 {
    ((1 << e.count) - 1) & !(e.broken | e.fired)
}

fn strength(g: &Game, i: usize) -> i16 {
    let printed = card(g.rig.pieces[i].id).strength.unwrap_or(0);
    printed + current(g).boosts.get(i).copied().unwrap_or(0)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PendingBreak {
    Select {
        rig: Option<usize>,
        remaining: u8,
        optional: bool,
    },
    Fund(Payment),
}

/// A full break is a series of individually funded pumps and activations.
/// Preserve the original window even when an Overclock choice suspends it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Payment {
    phase: Phase,
    slot: usize,
    pumps: i16,
    full: bool,
}

impl Payment {
    fn price(self, g: &Game) -> i16 {
        if self.pumps > 0 {
            pump_price(g, g.rig.pieces[self.slot].id).unwrap()
        } else {
            1
        }
    }

    fn range(self, g: &Game) -> std::ops::RangeInclusive<i16> {
        let cost = self.price(g);
        let run = g.run.as_ref().map_or(0, |r| r.credits);
        (cost - g.credits[1]).max(0)..=cost.min(run)
    }
}

pub fn funding_phase(g: &Game) -> Phase {
    match g.rig.pending_break {
        Some(PendingBreak::Fund(p)) => p.phase,
        _ => g.phase,
    }
}

pub fn pass_ice(g: &mut Game) {
    g.rig.pending_break = None;
    let e = current_mut(g);
    e.boosts.clear();
    e.reduction = 0;
}

pub fn finish(g: &mut Game) {
    g.rig.pending_break = None;
}

pub fn focus_id(g: &Game) -> Option<CardId> {
    match g.rig.pending_break? {
        PendingBreak::Select { rig: Some(i), .. } => Some(g.rig.pieces[i].id),
        PendingBreak::Select { rig: None, .. } => Some(current(g).ice),
        PendingBreak::Fund(_) => g.resolving,
    }
}

pub fn focus(g: &Game) -> Value {
    match g.rig.pending_break {
        Some(PendingBreak::Select { rig: Some(i), .. }) => {
            let mut rig = g.rig.projection();
            projection(g, &mut rig);
            rig[i].take()
        }
        Some(PendingBreak::Select { rig: None, .. }) => encounter::focus(g),
        Some(PendingBreak::Fund(_)) => json!({
            "id":card(g.resolving.unwrap()).id,
            "counters":{"credit":g.run.as_ref().unwrap().credits}
        }),
        None => Value::Null,
    }
}

pub fn projection(g: &Game, rig: &mut Value) {
    if let Some(e) = g.run.as_ref().and_then(|r| r.encounter.as_ref()) {
        for (i, &boost) in e.boosts.iter().enumerate() {
            if boost != 0 {
                rig[i]["strength"] = json!(strength(g, i));
            }
        }
    }
}

fn choices(g: &Game, mut emit: impl FnMut(Action)) {
    if g.side != Side::Runner {
        return;
    }
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    match g.rig.pending_break {
        Some(PendingBreak::Fund(p)) => {
            for n in p.range(g).rev() {
                emit(Action {
                    contribution: Some(n),
                    ..choice
                });
            }
            return;
        }
        Some(PendingBreak::Select { optional, .. }) => {
            let e = current(g);
            for i in 0..e.count {
                if live(e) & (1 << i) != 0 {
                    emit(Action {
                        sub_index: Some(i),
                        ..choice
                    });
                }
            }
            if optional {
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
    let money = g.credits[1] + g.run.as_ref().unwrap().credits;
    let ability = Action {
        kind: "ability",
        ..Action::default()
    };
    // Ordinary paid abilities precede Brân's native ability and then the
    // breaker interfaces, even if Leech was installed last.
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if p.virus.unwrap_or(0) > 0 && card(p.id).id == "leech" {
            emit(Action {
                rig: Some(i),
                id: Some(p.id),
                ..ability
            });
        }
    }
    if left > 0 && g.clicks[1] > 0 && card(e.ice).id == "bran_1_0" {
        emit(Action {
            kind: "runner-ability",
            id: Some(e.ice),
            site: Some(e.site),
            break_count: Some(1),
            ..Action::default()
        });
    }
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let Some(b) = interface(g, p.id) else {
            continue;
        };
        let base = Action {
            id: Some(p.id),
            rig: Some(i),
            ..ability
        };
        if left > 0 && (b.target == "all" || card(e.ice).subtypes.iter().any(|s| s == b.target)) {
            let gap = (encounter::strength(e) - strength(g, i)).max(0);
            let boost_cost = (gap + b.boost - 1) / b.boost * b.price;
            let batch = i16::from(b.batch);
            let total = boost_cost + (left + batch - 1) / batch;
            if money >= total {
                emit(Action {
                    kind: "dynamic-ability",
                    dynamic: Some("auto-pump-and-break"),
                    credit_cost: Some(total),
                    boost_credits: (boost_cost > 0).then_some(boost_cost),
                    ..base
                });
            }
            if gap == 0 && money >= 1 {
                emit(Action {
                    break_count: Some(b.batch),
                    credit_cost: Some(1),
                    ..base
                });
            }
        }
        // A pump stays legal even when it cannot help break this ice.
        if money >= b.price {
            emit(Action {
                dynamic: Some("pump"),
                credit_cost: Some(b.price),
                ..base
            });
        }
    }
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    choices(g, |a| out.push(a));
}

fn mark_break(g: &mut Game, slot: Option<usize>, i: u8) {
    current_mut(g).broken |= 1 << i;
    if let Some(slot) = slot
        && card(g.rig.pieces[slot].id).id == "mayfly"
    {
        g.rig.pieces[slot].trash_at_run_end = true;
    }
}

fn manual(g: &mut Game, rig: Option<usize>, batch: u8) {
    let available = live(current(g));
    if available.count_ones() == 1 {
        mark_break(g, rig, available.trailing_zeros() as u8);
    } else {
        g.rig.pending_break = Some(PendingBreak::Select {
            rig,
            remaining: batch,
            optional: false,
        });
        g.phase = Phase::Break;
    }
}

/// One forced payment or the next observable funding decision at a time.
fn pay(g: &mut Game, mut p: Payment, mut contribution: Option<i16>) {
    let b = interface(g, g.rig.pieces[p.slot].id).unwrap();
    loop {
        let range = p.range(g);
        if contribution.is_none() && range.start() != range.end() {
            g.rig.pending_break = Some(PendingBreak::Fund(p));
            g.phase = Phase::BreakerFunding;
            return;
        }
        let n = contribution.take().unwrap_or(*range.start());
        g.credits[1] -= p.price(g) - n;
        if n > 0 {
            g.run.as_mut().unwrap().credits -= n;
        }
        g.phase = p.phase;
        if p.phase != Phase::EncounterIce {
            return; // Outside an encounter the boost expires immediately.
        }
        if p.pumps > 0 {
            let boosts = &mut current_mut(g).boosts;
            if boosts.len() <= p.slot {
                boosts.resize(p.slot + 1, 0);
            }
            boosts[p.slot] += b.boost;
            p.pumps -= 1;
            if !p.full {
                return;
            }
        } else if !p.full {
            return manual(g, Some(p.slot), b.batch);
        } else {
            for _ in 0..b.batch {
                let i = live(current(g)).trailing_zeros() as u8;
                mark_break(g, Some(p.slot), i);
                if live(current(g)) == 0 {
                    return;
                }
            }
        }
    }
}

pub(crate) fn outside_pump(g: &mut Game, slot: usize) {
    pay(
        g,
        Payment {
            phase: g.phase,
            slot,
            pumps: 1,
            full: false,
        },
        None,
    );
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut valid = false;
    choices(g, |candidate| valid |= candidate == a);
    if !valid {
        return Err("Invalid breaker activation");
    }
    if let Some(pending) = g.rig.pending_break.take() {
        match pending {
            PendingBreak::Fund(p) => pay(g, p, a.contribution),
            PendingBreak::Select { rig, remaining, .. } => {
                if let Some(i) = a.sub_index {
                    mark_break(g, rig, i);
                    if remaining > 1 && live(current(g)) != 0 {
                        g.rig.pending_break = Some(PendingBreak::Select {
                            rig,
                            remaining: remaining - 1,
                            optional: true,
                        });
                        return Ok(());
                    }
                }
                g.phase = Phase::EncounterIce;
            }
        }
        return Ok(());
    }
    if let Some(slot) = a.rig {
        let id = g.rig.pieces[slot].id;
        if card(id).id == "leech" {
            *g.rig.pieces[slot].virus.as_mut().unwrap() -= 1;
            current_mut(g).reduction += 1;
        } else {
            let pumps = if a.dynamic == Some("pump") {
                1
            } else {
                a.boost_credits.unwrap_or(0) / pump_price(g, id).unwrap()
            };
            pay(
                g,
                Payment {
                    phase: g.phase,
                    slot,
                    pumps,
                    full: a.kind == "dynamic-ability",
                },
                None,
            );
        }
    } else {
        g.clicks[1] -= 1;
        manual(g, None, 1);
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
            if g.phase == Phase::Program {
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
        assert!(!g.rig.pieces[0].trash_at_run_end);
        assert_eq!(g.discard[1], vec![id("mayfly").unwrap()]);
    }
}
