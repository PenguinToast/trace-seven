//! Seat-level bid tests use the engine's sealed menus. The driver may
//! choose the first bidder's input, but only the public offers are scored.
mod access;
mod funds;
mod resistance;
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::json;
use trace7_rules::{
    Action,
    Side::{Corp, Runner},
};

fn select(
    v: &Observation,
    m: &Memory,
    level: u8,
    opponent: Option<&List>,
    practice: bool,
    roll: f64,
) -> i64 {
    let choice = decide(
        v,
        m,
        Context {
            level,
            practice,
            opponent,
            roll: Some(roll),
            ..Default::default()
        },
    )
    .unwrap();
    v.offers[choice.index].amount.unwrap()
}

fn pick(v: &Observation, roll: f64) -> i64 {
    let list = if v.side == Runner {
        List::from([(id("bellona").unwrap(), 1), (id("adrian_seis").unwrap(), 1)])
    } else {
        List::from([(id("sure_gamble").unwrap(), 3)])
    };
    select(v, &Memory::default(), ARCHITECT, Some(&list), true, roll)
}

fn bids(v: &Observation) -> Vec<i64> {
    let mut seen = Vec::new();
    for roll in [0., 0.25, 0.5, 0.75, 0.99999] {
        let n = pick(v, roll);
        if !seen.contains(&n) {
            seen.push(n);
        }
    }
    seen
}

fn seis(server: &str, agenda: Option<&str>, corp: i16, runner: i16, temporary: i16) -> Pilot {
    let mut root = vec![json!({"id":"adrian_seis","rezzed":true})];
    let mut hand = vec![];
    if let Some(print) = agenda {
        if server == "hq" {
            hand.push(print);
        } else {
            root.push(json!({"id":print,"faceup":true}));
        }
    }
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":corp,"deck":vec!["hedge_fund";8],"hand":hand},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":runner,"deck":vec!["sure_gamble";8]},
        "servers":[{"id":server,"root":root}]
    }));
    // The source fixture explicitly turns the installed agenda faceup.
    // Puzzle placement uses the printed installation default instead.
    if server != "hq"
        && let Some(name) = agenda
    {
        let remote = p.game.servers.iter_mut().find(|s| s.id == server).unwrap();
        remote
            .root
            .iter_mut()
            .find(|p| p.id.name() == name)
            .unwrap()
            .faceup = true;
    }
    p.game.runner.points = p.game.goal - if server == "hq" { 2 } else { 3 };
    p.until_action();
    p.apply(Action::Run(server.into()));
    p.game.run.as_mut().unwrap().credits = temporary;
    for _ in 0..22 {
        let menu = p.game.actions();
        if menu.contains(&Action::Bid(0)) {
            assert_eq!(p.game.side, Corp);
            return p;
        }
        p.apply(if menu.contains(&Action::Continue) {
            Action::Continue
        } else {
            menu[0].clone()
        });
    }
    panic!("missing sealed bid")
}

#[test]
fn seis_bids_account_for_the_last_affordable_temporary_credit_on_each_seat() {
    for (temporary, corp, runner) in [
        (0, vec![1], vec![0]),
        (1, vec![2], vec![0, 1]),
        (2, vec![0, 1, 2], vec![0, 1, 2]),
    ] {
        let mut p = seis("remote1", Some("bellona"), 30, 5, temporary);
        assert_eq!(bids(&p.observe()), corp);
        p.apply(Action::Bid(corp[0] as i16));
        let v = p.observe();
        assert_eq!(v.side, Runner);
        assert_eq!(
            v.psi.as_ref().unwrap().available[1],
            5 + i64::from(temporary)
        );
        assert_eq!(bids(&v), runner);
    }
}

#[test]
fn a_broke_corp_lets_the_runner_choose_the_valuable_side_of_the_breach() {
    let price = id("adrian_seis").unwrap().card().trash.unwrap() + 1;
    for (agenda, want) in [(Some("offworld_office"), 0), (None, 1)] {
        let mut p = seis("remote1", agenda, 0, price, 0);
        p.apply(Action::Bid(0));
        assert_eq!(bids(&p.observe()), [want]);
    }
}

#[test]
fn every_practice_tier_mixes_on_a_decisive_hq_prize_but_scripted_play_is_repeatable() {
    let mut p = seis("hq", Some("offworld_office"), 5, 30, 0);
    let corp = p.observe();
    p.apply(Action::Bid(1));
    let runner = p.observe();
    for v in [&corp, &runner] {
        for tier in [-1., -0.5, 0., 0.5, 1., 1.5, 2.] {
            if tier < 0. && v.side == Runner {
                continue;
            }
            let level = planning_depth(tier, v);
            let modes =
                [0., 0.5, 0.999].map(|roll| select(v, &Memory::default(), level, None, true, roll));
            assert_eq!(modes, [0, 1, 2], "{tier}, {:?}", v.side);
        }
        assert_eq!(bids(v), [0, 1, 2]);
        let fixed = |roll| select(v, &Memory::default(), 1, None, false, roll);
        assert_eq!(fixed(0.), fixed(0.999));
    }
}

fn scored_contest(
    limit: i64,
    credits: i64,
    grip: usize,
    threat: bool,
    used: Option<bool>,
    clicks: i64,
) -> Observation {
    let mut v = vault(Corp, 0);
    v.run = None;
    v.servers.clear();
    v.corp.credits = credits;
    v.corp.clicks = clicks;
    v.corp.deck = 8;
    v.runner.deck = 8;
    v.runner.tags = 1;
    v.runner.credits = 0;
    v.runner.limit = limit;
    v.runner.hand_size = grip;
    v.runner.points = 0;
    if let Some(used) = used {
        v.runner.active_identity = Some(id("esa_afontov_eco_insurrectionist").unwrap());
        v.runner.identity_used = vec![used];
    }
    if threat {
        v.hand.push(Seen {
            id: Some(id("end_of_the_line").unwrap()),
            ..Default::default()
        });
        v.corp.hand_size = 1;
    }
    let psi = v.psi.as_mut().unwrap();
    psi.id = id("see_how_they_run").unwrap();
    psi.available = [credits, 0];
    v
}

#[test]
fn a_core_hit_prices_the_live_identity_reward_and_the_next_damage_threshold() {
    let bid = |limit, cash, threat, used| bids(&scored_contest(limit, cash, 1, threat, used, 0));
    assert_eq!(bid(5, 2, false, None), [0]);
    assert_eq!(bid(3, 2, false, None), [1]);
    assert_eq!(bid(4, 2, true, None), [1]);
    assert_eq!(bid(5, 10, false, None), [1]);
    assert_eq!(bid(5, 10, false, Some(false)), [0]);
    assert_eq!(bid(5, 10, false, Some(true)), [1]);
}

#[test]
fn core_bids_preserve_the_credit_needed_for_a_lethal_followup() {
    let price = i64::from(id("end_of_the_line").unwrap().card().cost.unwrap());
    let bid = |grip, cash| {
        let mut v = scored_contest(5, cash, grip, true, None, 1);
        v.runner.credits = 30;
        v.psi.as_mut().unwrap().available[1] = 30;
        bids(&v)
    };
    assert_eq!(bid(0, price + 2), [0]);
    assert_eq!(bid(4, price), [0]);
    assert!(bid(4, price + 2).len() > 1);
    assert!(bid(5, price).len() > 1);
}

#[test]
fn the_cheapest_certain_hq_block_respects_the_price_of_stealing() {
    for (prize, credits, want) in [
        ("offworld_office", 0, 1),
        ("offworld_office", 1, 2),
        ("bellona", 1, 0),
    ] {
        let mut v = vault(Corp, 0);
        v.run.as_mut().unwrap().server = "hq".into();
        v.servers[0].id = "hq".into();
        v.servers[0].root.clear();
        v.hand = vec![Seen {
            id: Some(id(prize).unwrap()),
            ..Default::default()
        }];
        v.corp.hand_size = 1;
        v.runner.credits = credits;
        v.runner.points = v.runner.goal - 2;
        let psi = v.psi.as_mut().unwrap();
        psi.id = id("hyoubu_precog_manifold").unwrap();
        psi.available[1] = credits;
        assert_eq!(bids(&v), [want], "{prize} {credits}");
    }
}
