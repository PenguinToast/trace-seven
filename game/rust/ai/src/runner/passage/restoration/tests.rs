//! Native ports of tests/ai/iceInstalls. Inspect the public response
//! branches, then make the actual choices on the same physical board.
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::json;
use trace7_rules::{Action, Phase, Side::Runner, id};
const SITE: &str = "remote1";

fn rig(guard: &str, credits: i16) -> Pilot {
    let occupied = guard == "crick";
    let support = if occupied { "ash_2x3zb9cy" } else { guard };
    let mut root = vec![json!({"id":"project_atlas","rezzed":false})];
    if occupied {
        root.push(json!({"id":support,"rezzed":true}));
    }
    let ice = if occupied { "crick" } else { "architect" };
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":2,
        "runner":{"identity":"the_catalyst_convention_breaker","credits":credits,"deck":vec!["sure_gamble";8]},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":vec!["hedge_fund";8],
            "discard":if occupied{vec![]}else{vec![support]}},
        "servers":[{"id":SITE,"ice":[{"id":ice,"rezzed":true}],"root":root}],
        "rig":if guard=="manegarm_skunkworks"{vec!["mimic"]}else{vec![]}
    }));
    p.game.phase = Phase::Action;
    p.game.goal = 2;
    p.game.servers[3].root[0].runner_seen = true;
    if !occupied {
        p.game.corp.discard[0].faceup = true;
    }
    p.opponent = [
        (ice, 1),
        ("project_atlas", 1),
        (support, if guard == "manegarm_skunkworks" { 2 } else { 1 }),
        ("hedge_fund", 8),
    ]
    .into_iter()
    .map(|(id, n)| (trace7_rules::id(id).unwrap(), n))
    .collect();
    p
}

fn assess(p: &Pilot, check: impl FnOnce(Route<'_>)) {
    let v = p.observe();
    let m = p.memory.observed(&v);
    let seat = Seat::new(&v, &m, p.context());
    check(Route::launch(&seat, seat.server(SITE), None).unwrap());
}

fn play(p: &mut Pilot, site: &str) -> Vec<usize> {
    p.apply(Action::Run(site.into()));
    let mut broken = Vec::new();
    for _ in 0..100 {
        if p.game.winner.is_some() || p.game.run.is_none() {
            return broken;
        }
        if p.game.side == Runner {
            let a = p.step();
            if let Some(row) = a.sub_index {
                broken.push(row);
            }
            continue;
        }
        let menu = p.game.actions();
        let v = p.observe();
        let choose = |predicate: fn(&Offer) -> bool| v.offers.iter().position(predicate);
        let slot = choose(|a| {
            a.id == id("red_herrings").ok()
                || a.server.as_deref() == Some(SITE)
                || a.mode.as_deref() == Some(SITE)
        })
        .or_else(|| menu.iter().position(|a| a == &Action::Continue))
        .or_else(|| menu.iter().position(|a| a == &Action::Answer(false)))
        .or_else(|| choose(|a| a.answer == Some(false)))
        .unwrap_or(0);
        p.apply(menu[slot].clone());
    }
    panic!("a response failed to settle")
}

#[test]
fn bank_the_full_break_before_counting_a_prize_through_two_install_rows() {
    let mut p = rig("manegarm_skunkworks", 1);
    assess(&p, |route| {
        assert!(route.step(None).is_empty());
        assert!(!route.scores());
        assert!(!route.step(None).iter().any(|r| !r.stopped));
    });
    assert_eq!(p.step().kind, "credit");
    p.until_action();
    assert_eq!(p.game.runner.credits, 2);
    assess(&p, |route| {
        let replies = route.step(None);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].left.cash, 0);
        assert!(route.scores());
    });
    play(&mut p, SITE);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn with_one_break_protect_against_the_visible_upgrade_before_the_blind_install() {
    let mut p = rig("manegarm_skunkworks", 1);
    p.game.goal = 7;
    p.game.runner.clicks = 4;
    p.opponent.remove(&id("project_atlas").unwrap());
    let arch = p.game.servers[3].ice.remove(0);
    p.game.server_mut("hq").unwrap().ice.push(arch);
    assert_eq!(play(&mut p, "hq"), vec![1]);
}

#[test]
fn a_stripped_trace_guard_moves_from_archives_to_exactly_one_root_on_the_return() {
    let p = rig("crick", 3);
    assess(&p, |route| {
        let guard = &route.site.root[1];
        let first = route.step(None).pop().unwrap();
        assert!(!first.stopped);
        let next = first.after_trashing(guard).unwrap();
        assert_eq!(
            next.discards().map(|p| &p.uid).collect::<Vec<_>>(),
            vec![&guard.uid]
        );
        let replies = next.step(None);
        assert!(replies.iter().all(|path| path.discards().next().is_none()));
        assert!(
            replies
                .iter()
                .any(|path| path.location(guard) == Some(Destination::Root("rd")))
        );
        assert!(replies.iter().any(|path| {
            path.local_cards().any(|(copy, active)| {
                copy.uid == guard.uid && !active && copy.print() == id("ash_2x3zb9cy").ok()
            })
        }));
        assert!(!next.scores());
    });
}

#[test]
fn a_hosted_agenda_remains_the_prize_when_forecasting_a_returning_tax() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":2,
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"deck":["sure_gamble"]},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
           "deck":["hedge_fund"],"discard":["ash_2x3zb9cy"]},
        "servers":[{"id":SITE,"ice":[{"id":"architect","rezzed":true}],
            "root":[{"id":"full_immersion_recstudio","rezzed":true,"hosted":["project_atlas"]}]}]
    }));
    p.game.phase = Phase::Action;
    p.game.goal = 2;
    // The public board shows a back. A prior access can have identified
    // that same installed handle in the Runner's own memory.
    let view = p.observe();
    p.memory = p.memory.observed(&view);
    let uid = view.servers.iter().find(|s| s.id == SITE).unwrap().root[0].hosted[0]
        .uid
        .clone();
    for known in [false, true] {
        if known {
            p.memory
                .knowledge
                .observed_roots()
                .insert(uid.clone(), id("project_atlas").unwrap());
        }
        assess(&p, |route| {
            assert_eq!(route.site.root_slots().len(), 1);
            assert_eq!(route.local_cards().count(), 2);
            assert_eq!(route.site.root[0].hosted[0].print(), None);
            assert_eq!(
                route.actor.memory.knowledge.known_root(&uid).is_some(),
                known
            );
            assert_eq!(route.can_steal(), known);
        });
    }
}

#[test]
fn a_trace_upgrade_in_archives_blocks_the_win_only_if_the_corp_can_rez_it() {
    let mut p = rig("ash_2x3zb9cy", 2);
    p.game.runner.clicks = 1;
    p.memory.runs.prior_success_at(p.observe().turn, SITE);
    for (cash, pick) in [(0, "run"), (10, "credit")] {
        p.game.corp.credits = cash;
        let mut v = p.observe();
        v.offers
            .retain(|a| a.kind == "credit" || a.kind == "run" && a.server.as_deref() == Some(SITE));
        let choice = crate::decide(&v, &p.memory, p.context()).unwrap().index;
        assert_eq!(v.offers[choice].kind, pick);
    }
}

#[test]
fn budget_a_visible_returning_tax_and_leave_an_unseen_alternative_unproved() {
    let mut p = rig("red_herrings", 4);
    assess(&p, |route| {
        let replies = route.step(None);
        assert!(replies.iter().any(|path| path.discards().count() == 1));
        assert!(replies.iter().any(|path| path.local_cards().count() == 2));
    });
    assert_eq!(p.pick().kind, "credit");
    p.opponent.insert(id("ash_2x3zb9cy").unwrap(), 1);
    p.opponent.insert(id("hedge_fund").unwrap(), 7);
    assess(&p, |route| assert!(route.step(None).is_empty()));
    p.opponent.remove(&id("ash_2x3zb9cy").unwrap());
    p.opponent.insert(id("hedge_fund").unwrap(), 8);
    assert_eq!(p.step().kind, "credit");
    p.until_action();
    assert_eq!(p.pick().server.as_deref(), Some(SITE));
    play(&mut p, SITE);
    assert_eq!(p.game.winner, Some(Runner));
    assert_eq!(p.game.runner.credits, 0);
}
