use super::*;
use crate::tests::position;
use trace7_rules::{Side::Runner, id};

fn access_race(central: &str) -> Observation {
    let mut v = position(Runner, "action");
    v.runner.points = 5;
    v.runner.clicks = 2;
    v.runner.credits = 8;
    v.corp.deck = 10;
    v.corp.credits = 5;
    v.corp.identity = Some(id("the_syndicate_profit_over_principle").unwrap());
    v.servers.push(Server {
        id: central.into(),
        ..Default::default()
    });
    v.offers = vec![
        Offer {
            kind: "credit",
            ..Default::default()
        },
        Offer {
            kind: "run",
            server: Some(central.into()),
            ..Default::default()
        },
    ];
    v
}

fn opening(v: &Observation, list: &List) -> Option<usize> {
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(list),
        ..Default::default()
    };
    let mut memory = Memory::default();
    memory.knowledge.observe(v, ARCHITECT, true);
    Seat::new(v, &memory, ctx).visit_plan(0).map(|p| p.index)
}

#[test]
fn another_rd_run_needs_a_removable_top_and_a_budget_for_both_entries() {
    let mut v = access_race("rd");
    v.offers[1].credit_cost = 3;
    let mut list = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("nico_campaign").unwrap(), 3),
        (id("hedge_fund").unwrap(), 4),
    ]);
    assert_eq!(opening(&v, &list), Some(1));
    v.runner.credits -= 1;
    assert_eq!(opening(&v, &list), None);
    v.runner.credits = 12;
    list.remove(&id("nico_campaign").unwrap());
    list.insert(id("hedge_fund").unwrap(), 7);
    assert_eq!(opening(&v, &list), None);
}

#[test]
fn check_a_possible_remote_before_a_singleton_hq_only_with_ambush_cover() {
    let mut v = access_race("hq");
    v.corp.hand_size = 1;
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![Seen {
            uid: "blind".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    v.offers.push(Offer {
        kind: "run",
        server: Some("remote1".into()),
        ..Default::default()
    });
    let list = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("urtica_cipher").unwrap(), 3),
        (id("hedge_fund").unwrap(), 6),
    ]);
    v.hand = vec![Seen::default(), Seen::default()];
    assert_eq!(opening(&v, &list), Some(2));
    v.hand.pop();
    assert_eq!(opening(&v, &list), None);
}

#[test]
fn repeated_breaches_can_revisit_a_miss_but_multiaccess_cannot() {
    let mut pool = Pool {
        slots: 2,
        wins: 1,
        blocks: 0,
        placed_win: None,
        placed_block: None,
        hidden_win_share: 1.,
    };
    assert_eq!(pool.hq_chances(2, 0, 1, 1), [0.5, 0.75, 0.875]);
    assert_eq!(pool.hq_chances(2, 0, 2, 1), [1.; 3]);
    // A known miss still occupies one of the two slots.
    pool.slots = 1;
    assert_eq!(pool.hq_chances(2, 1, 1, 1), [0.5, 0.75, 0.875]);
    assert_eq!(pool.hq_chances(2, 2, 1, 1), [0.; 3]);
}

#[test]
fn remote_steal_needs_confirmed_points_and_a_fresh_top_to_extend_through_rd() {
    let mut v = position(Runner, "access");
    v.runner.points = 4;
    v.runner.clicks = 1;
    v.runner.credits = 3;
    v.corp.deck = 10;
    v.corp.identity = Some(id("the_syndicate_profit_over_principle").unwrap());
    v.access_server = Some("remote1".into());
    v.offers.push(Offer {
        kind: "choice",
        access: Some("steal"),
        ..Default::default()
    });
    let list = List::from([
        (id("hedge_fund").unwrap(), 7),
        (id("offworld_office").unwrap(), 3),
    ]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&list),
        ..Default::default()
    };
    let mut memory = memory_after(&v, &Memory::default(), ctx, 0).unwrap();
    v.phase = "action";
    v.access_server = None;
    v.servers.push(Server {
        id: "rd".into(),
        ..Default::default()
    });
    v.offers = vec![
        Offer {
            kind: "credit",
            ..Default::default()
        },
        Offer {
            kind: "run",
            server: Some("rd".into()),
            ..Default::default()
        },
    ];
    let proposal =
        |v: &Observation, m: &Memory| Seat::new(v, m, ctx).visit_plan(0).map(|p| p.index);
    assert_eq!(proposal(&v, &memory), None);
    v.runner.points = 6;
    assert_eq!(proposal(&v, &memory), Some(1));
    v.phase = "access";
    v.access_server = Some("rd".into());
    v.focus = Some(Seen {
        id: Some(id("hedge_fund").unwrap()),
        ..Default::default()
    });
    memory.runs.remember(
        &v,
        ARCHITECT,
        &Offer {
            kind: "choice",
            access: Some("leave"),
            ..Default::default()
        },
    );
    v.phase = "action";
    v.access_server = None;
    v.focus = None;
    assert_eq!(proposal(&v, &memory), None);
}

#[test]
fn private_hq_intent_follows_the_recorded_opening_and_expires_on_a_new_turn() {
    let mut v = position(Runner, "action");
    v.runner.points = 6;
    v.runner.clicks = 2;
    v.runner.credits = 4;
    v.corp.hand_size = 3;
    v.corp.deck = 7;
    v.corp.identity = Some(id("the_syndicate_profit_over_principle").unwrap());
    v.servers.push(Server {
        id: "hq".into(),
        ..Default::default()
    });
    v.offers = vec![
        Offer {
            kind: "credit",
            ..Default::default()
        },
        Offer {
            kind: "run",
            server: Some("hq".into()),
            ..Default::default()
        },
    ];
    let list = List::from([
        (id("hedge_fund").unwrap(), 7),
        (id("offworld_office").unwrap(), 3),
    ]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&list),
        ..Default::default()
    };
    let prior = Memory::default();
    let picked = decide(&v, &prior, ctx).unwrap();
    assert_eq!(picked.index, 1);
    let saved: Memory =
        serde_json::from_slice(&serde_json::to_vec(&picked.memory).unwrap()).unwrap();
    assert!(saved.runs.following(Central::Hq));
    assert_eq!(memory_after(&v, &prior, ctx, 1).unwrap(), saved);
    assert!(
        !memory_after(&v, &prior, ctx, 0)
            .unwrap()
            .runs
            .following(Central::Hq)
    );
    v.runner.clicks = 1;
    let next = decide(&v, &saved, ctx).unwrap();
    assert_eq!(next.index, 1);
    assert!(!next.memory.runs.following(Central::Hq));
    v.turn += 1;
    let fresh = decide(&v, &saved, ctx).unwrap();
    assert!(fresh.memory.runs.goal.is_none());
}
