//! tests/ai/rezPressure.test.ts. Exercise real action and encounter windows,
//! retaining only the Runner's decision memory between committed choices.
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::json;
use trace7_rules::{Action, Phase, Side::Runner, id};

const GUARDS: [&str; 6] = ["bastion", "guard", "bastion", "bastion", "guard", "guard"];
const EVENT: &str = "diversion_of_funds";

fn contest(via: &str, guards: &[&str]) -> Pilot {
    contest_with(via, "surfer", guards)
}

fn contest_with(via: &str, other: &str, guards: &[&str]) -> Pilot {
    let mut deck = vec!["hedge_fund"];
    deck.extend(guards.get(2).copied());
    deck.extend(["priority_requisition"; 3]);
    deck.extend(guards.iter().skip(3).rev().copied());
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":3,
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":7,
            "hand":["hedge_fund","hedge_fund"],"deck":deck},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"deck":vec!["sure_gamble";8],
            "hand":[other,"surfer","disrupter","disrupter",via]},
        "servers":[{"id":"rd","ice":[{"id":guards[0],"rezzed":false}]},
                   {"id":"hq","ice":[{"id":guards[1],"rezzed":false}]}]
    }));
    p.until_action();
    p.game.goal = 6;
    p.opponent = List::from([
        (id("hedge_fund").unwrap(), 3),
        (id("priority_requisition").unwrap(), 3),
    ]);
    for guard in guards {
        *p.opponent.entry(id(guard).unwrap()).or_default() += 1;
    }
    p
}

fn pick(p: &Pilot) -> Option<Probe> {
    let v = p.observe();
    let x = Seat::new(&v, &p.memory, p.context());
    x.rez_pressure(&crate::Menu::default())
}

#[test]
fn compare_both_first_runs_when_each_can_open_a_different_paid_event() {
    let mut p = contest_with(EVENT, "the_makers_eye", &GUARDS);
    let v = p.observe();
    let x = Seat::new(&v, &p.memory, p.context());
    let probes = x.rez_probes(&crate::Menu::default());
    assert_eq!(probes.len(), 2);
    for (lane, follow_up) in [("rd", EVENT), ("hq", "the_makers_eye")] {
        let first = probes
            .iter()
            .find(|s| v.offers[s.action].server.as_deref() == Some(lane))
            .unwrap();
        assert!((first.probability - 1.).abs() < 1e-10);
        for (_, reply) in &first.replies {
            assert_eq!(v.offers[reply.action].id, id(follow_up).ok());
        }
    }
    // One more Corp credit can rez both four-credit guards.
    p.game.corp.credits += 1;
    let v = p.observe();
    let x = Seat::new(&v, &p.memory, p.context());
    assert!(x.rez_probes(&crate::Menu::default()).is_empty());
}

fn act(p: &mut Pilot, rez: bool) -> Offer {
    let choice = p.step();
    for _ in 0..100 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action {
            return choice;
        }
        if p.game.side == Runner {
            p.step();
        } else if rez && p.observe().offers.iter().any(|a| a.kind == "rez") {
            p.choose(|a| a.kind == "rez");
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass();
        } else {
            p.apply(p.game.actions().remove(0));
        }
    }
    panic!("run did not finish")
}

#[test]
fn force_the_expensive_guard_off_rd_then_take_the_open_route() {
    let order = "forged_activation_orders";
    let mut p = contest(order, &["bastion", "ice_wall", "bastion", "ice_wall"]);
    p.game.corp.credits = 1;
    for name in ["hq", "rd"] {
        p.game.server_mut(name).unwrap().ice[0].runner_seen = true;
    }
    let score = |p: &Pilot| {
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let a = v.offers.iter().find(|o| o.id == id(order).ok()).unwrap();
        s.force_guard(Some(a)).map_or(0, |(_, n)| n)
    };
    let forced = score(&p);
    p.game.corp.credits = 8;
    assert!(score(&p) < forced);
    p.game.corp.credits = 1;
    assert_eq!(act(&mut p, false).id, id(order).ok());
    assert!(p.game.server("rd").unwrap().ice.is_empty());
    assert_eq!(act(&mut p, false).server.as_deref(), Some("rd"));
}

fn probe(p: &Pilot, entry: &str) -> Probe {
    let line = pick(p).expect("a paid stop should open the other central");
    let v = p.observe();
    assert_eq!(v.offers[line.action].server.as_deref(), Some(entry));
    assert_eq!(p.pick().server.as_deref(), Some(entry));
    line
}

// rezPressure:49
#[test]
fn a_paid_rd_probe_preserves_two_clicks_for_the_transfer() {
    let mut p = contest(EVENT, &GUARDS);
    let line = probe(&p, "rd");
    assert!((line.probability - 1.).abs() < 1e-10);
    for (_, reply) in line.replies {
        let v = p.observe();
        let a = &v.offers[reply.action];
        assert_eq!(a.id, id(EVENT).ok());
        assert_eq!(runs::fixed(runs::run_plan(a).unwrap().target), Some("hq"));
    }
    assert_eq!(act(&mut p, true).server.as_deref(), Some("rd"));
    assert!(p.game.server("rd").unwrap().ice[0].rezzed);
    assert_eq!((p.game.corp.credits, p.game.runner.clicks), (3, 2));
    assert_eq!(act(&mut p, true).id, id(EVENT).ok());
    assert!(!p.game.server("hq").unwrap().ice[0].rezzed);
    assert_eq!((p.game.corp.credits, p.game.runner.credits), (0, 8));
}

// rezPressure:66
#[test]
fn swapping_hidden_assignments_is_invisible_and_declining_keeps_the_bank() {
    let mut p = contest(EVENT, &GUARDS);
    let mut swapped = GUARDS;
    swapped.swap(0, 1);
    assert_eq!(probe(&p, "rd"), probe(&contest(EVENT, &swapped), "rd"));
    act(&mut p, false);
    assert!(!p.game.server("rd").unwrap().ice[0].rezzed);
    assert_eq!(p.game.corp.credits, 7);
    assert!(pick(&p).is_none());
    assert_ne!(p.pick().id, id(EVENT).ok());
}

// rezPressure:78
#[test]
fn multiaccess_waits_for_a_rez_at_hq() {
    let mut p = contest("the_makers_eye", &GUARDS);
    let line = probe(&p, "hq");
    let v = p.observe();
    for (_, reply) in line.replies {
        let route = runs::run_plan(&v.offers[reply.action]).unwrap();
        assert_eq!(runs::fixed(route.target), Some("rd"));
    }
    assert_eq!(act(&mut p, true).server.as_deref(), Some("hq"));
    assert!(p.game.server("hq").unwrap().ice[0].rezzed);
    assert_eq!(act(&mut p, true).id, id("the_makers_eye").ok());
    assert_eq!(p.game.runner.scored.len(), 1);
}

// rezPressure:88
#[test]
fn two_hidden_guards_sample_distinct_copies() {
    assert!(pick(&contest(EVENT, &["guard", "ice_wall"])).is_none());
    let mut mixed = GUARDS.to_vec();
    mixed.push("ice_wall");
    let mut p = contest(EVENT, &mixed);
    assert!((pick(&p).unwrap().probability - 6. / 7. * 5. / 6.).abs() < 1e-8);
    p.game.server_mut("hq").unwrap().ice[0].runner_seen = true;
    assert!((pick(&p).unwrap().probability - 5. / 6.).abs() < 1e-8);
}

// rezPressure:100
#[test]
fn no_probe_if_both_or_neither_fit_or_too_few_clicks_remain() {
    let mut p = contest(EVENT, &GUARDS);
    for n in [0, 8] {
        p.game.corp.credits = n;
        assert!(pick(&p).is_none());
    }
    p.game.corp.credits = 7;
    p.game.runner.clicks = 2;
    let v = p.observe();
    if let Some(line) = pick(&p) {
        assert!(
            line.replies
                .iter()
                .all(|(_, reply)| v.offers[reply.action].id != id(EVENT).ok())
        );
    }
    p.game.runner.clicks = 1;
    assert!(pick(&p).is_none());
}

// rezPressure:113
#[test]
fn choose_the_followup_after_the_first_price_is_observed() {
    let mut p = contest(
        EVENT,
        &[
            "lotus_field",
            "guard",
            "guard",
            "guard",
            "bastion",
            "bastion",
        ],
    );
    let plan = probe(&p, "rd");
    let v = p.observe();
    let reply = |name: &str| {
        let (_, reply) = plan
            .replies
            .iter()
            .find(|(print, _)| print.name() == name)
            .unwrap();
        assert!(reply.setup.is_none());
        &v.offers[reply.action]
    };
    assert_eq!(reply("guard").id, id(EVENT).ok());
    assert_eq!(reply("lotus_field").server.as_deref(), Some("hq"));
    assert_eq!(reply("lotus_field").kind, "run");
    act(&mut p, true);
    let next = p.pick();
    assert_eq!(next.server.as_deref(), Some("hq"));
    assert_eq!(next.kind, "run");
}

// rezPressure:127
#[test]
fn seeing_an_unaffordable_followup_guard_has_no_value() {
    let mut p = contest(EVENT, &GUARDS);
    let blind = probe(&p, "rd");
    p.game.server_mut("hq").unwrap().ice[0].runner_seen = true;
    let known = probe(&p, "rd");
    assert!((blind.probability - 1.).abs() < 1e-10);
    assert!((known.probability - blind.probability).abs() < 1e-10);
    assert!((known.value - blind.value).abs() < 1e-9);
    assert_eq!(known.replies, blind.replies);
}
