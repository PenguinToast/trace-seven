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
            kind: OfferKind::Credit,
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Run,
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
fn a_blind_return_prices_the_prize_with_only_the_current_run_grant() {
    let mut v = access_race("hq");
    v.corp.hand_size = 3;
    v.corp.deck = 7;
    v.runner.credits = 2;
    let list = List::from([
        (id("napd_contract").unwrap(), 3),
        (id("hedge_fund").unwrap(), 7),
    ]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&list),
        ..Default::default()
    };
    for (grant, payable) in [(1, false), (2, true)] {
        v.corp.bad_pub = grant;
        let mut memory = Memory::default();
        memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &memory, ctx);
        let trip = seat.trip("hq").unwrap();
        assert_eq!(seat.prize_pool(trip.site, 4, 0, 0).unwrap().wins, 3);
        let first = seat.first_sample(&trip).unwrap();
        assert_eq!((first.funds.cash, first.funds.temporary), (2, grant));
        let prep = seat.preparations(trip.run)[0];
        assert_eq!(seat.line_value(&trip, prep, 2).is_some(), payable);
    }
}

#[test]
fn an_ordered_breach_can_leave_a_last_click_hq_run_for_the_win() {
    let mut v = access_race("rd");
    let stolen = |name: &str, uid: &str| Seen {
        id: Some(id(name).unwrap()),
        uid: uid.into(),
        ..Default::default()
    };
    v.runner.points = 2;
    v.runner.goal = 8;
    v.runner.scored.push(stolen("offworld_office", "prior"));
    v.corp.deck = 4;
    v.corp.hand_size = 5;
    v.servers.push(Server {
        id: "hq".into(),
        ..Default::default()
    });
    v.offers.push(Offer {
        kind: OfferKind::Run,
        server: Some("hq".into()),
        ..Default::default()
    });
    let list = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("efficiency_committee").unwrap(), 3),
        (id("hedge_fund").unwrap(), 4),
    ]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&list),
        ..Default::default()
    };
    let mut memory = Memory::default();
    memory.knowledge.observe(&v, ARCHITECT, true);
    memory
        .knowledge
        .remember_public(&["offworld_office", "efficiency_committee"], &[]);
    // The two known cards must both be reachable in the same breach.
    assert!(Seat::new(&v, &memory, ctx).visit_plan(1).is_none());
    v.rig.push(Seen {
        id: Some(id("r_d_interface").unwrap()),
        uid: "reader".into(),
        ..Default::default()
    });
    let proposed = Seat::new(&v, &memory, ctx).visit_plan(1).unwrap();
    assert_eq!(proposed.index, 1);
    memory.runs.goal = Some(proposed.goal);
    v.runner.clicks = 1;
    v.central_runs.push("rd".into());
    // A blocked steal has not earned the opportunity being priced.
    assert!(Seat::new(&v, &memory, ctx).visit_plan(0).is_none());
    v.corp.deck -= 2;
    v.runner.scored.extend([
        stolen("offworld_office", "first"),
        stolen("efficiency_committee", "second"),
    ]);
    v.runner.points = 6;
    memory.knowledge.observe(&v, ARCHITECT, true);
    memory
        .knowledge
        .remember_public(&["hedge_fund", "hedge_fund"], &[]);
    let last = Seat::new(&v, &memory, ctx).visit_plan(0).unwrap();
    assert_eq!(v.offers[last.index].server.as_deref(), Some("hq"));
    v.offers[2].credit_cost = v.runner.credits + 1;
    assert!(Seat::new(&v, &memory, ctx).visit_plan(0).is_none());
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
        kind: OfferKind::Run,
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
        pile_odds: 1.,
        agendas: 1,
        payable: 1,
        placed_payable: None,
        placement: None,
        slots: 2,
        held_payable: 0,
        point_tax: 0,
        held_wins: 0,
        held_blocks: 0,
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
    // One certain winner, one possible winner among two hidden slots.
    pool.held_wins = 1;
    pool.slots = 2;
    assert_eq!(pool.win(Pile::Hq { size: 2, held: 1 }, 1), 0.75);
    assert_eq!(pool.hq_chances(2, 1, 1, 1), [0.75, 0.875, 0.9375]);
    assert_eq!(pool.hq_chances(2, 1, 2, 1), [1.; 3]);
}

#[test]
fn a_retained_top_only_excludes_the_slots_already_seen() {
    let mut v = access_race("hq");
    v.runner.points = 6;
    v.corp.hand_size = 5;
    v.rig.push(Seen {
        id: Some(id("r_d_interface").unwrap()),
        ..Default::default()
    });
    v.servers.push(Server {
        id: "rd".into(),
        ..Default::default()
    });
    v.offers[1].credit_cost = 2;
    v.offers.push(Offer {
        kind: OfferKind::Run,
        server: Some("rd".into()),
        ..Default::default()
    });
    let list = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("hedge_fund").unwrap(), 12),
    ]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&list),
        ..Default::default()
    };
    let mut memory = Memory::default().observed(&v);
    memory.runs.prior_success_at(v.turn, "hq");
    memory.runs.prior_success_at(v.turn, "rd");
    memory.runs.goal = Some(memory.runs.plan(Central::Hq, 1));
    for (known, expected) in [(1, 2), (2, 1)] {
        memory
            .knowledge
            .remember_public(&["hedge_fund"; 2][..known], &["hedge_fund"]);
        let choice = Seat::new(&v, &memory, ctx).visit_plan(0).unwrap();
        assert_eq!(choice.index, expected, "known R&D slots {known}");
    }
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
        kind: OfferKind::Choice,
        access: Some(AccessKind::Steal),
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
            kind: OfferKind::Credit,
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Run,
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
    v.access_origin = Some(trace7_rules::observation::AccessOrigin::Deck);
    v.access_index = 1;
    v.access_total = Some(1);
    v.focus = Some(Seen {
        id: Some(id("hedge_fund").unwrap()),
        ..Default::default()
    });
    memory.runs.remember(
        &v,
        ARCHITECT,
        &Offer {
            kind: OfferKind::Choice,
            access: Some(AccessKind::Leave),
            ..Default::default()
        },
    );
    v.phase = "action";
    v.access_server = None;
    v.access_origin = None;
    v.access_total = None;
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
            kind: OfferKind::Credit,
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Run,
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
