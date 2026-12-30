mod decisions;
use super::*;
use trace7_rules::{Side, id, observation::Run};

#[test]
fn maximin_mixes_against_the_worst_affordable_reply() {
    assert_eq!(mix(&[[1., 0., 0.], [0., 3., 0.]], 2), [0.75, 0.25, 0.]);
    assert_eq!(
        mix(&[[0., 1., 0.], [1., 0., 0.], [1., 1., 0.]], 2),
        [0., 0., 1.]
    );
    assert_eq!(
        mix(&[[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], 3),
        [1. / 3.; 3]
    );
}

fn vault(side: Side, temporary: i64) -> Observation {
    let mut v = crate::tests::position(side, "choice");
    let source = id("adrian_seis").unwrap();
    v.corp.credits = 5;
    v.runner.credits = 5;
    v.runner.points = 4;
    v.runner.hand_size = 5;
    v.run = Some(Run {
        server: "remote1".into(),
        credits: temporary,
        ..Run::default()
    });
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![
            Seen {
                uid: "prize".into(),
                id: Some(id("bellona").unwrap()),
                ..Default::default()
            },
            Seen {
                uid: "gate".into(),
                id: Some(source),
                rezzed: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    v.psi = Some(Psi {
        id: source,
        uid: "gate".into(),
        available: [5, 5 + temporary],
        limit: 2,
        exit_returns: 0,
        pool_locked: false,
        copied_from: None,
    });
    v.offers = (0..=2)
        .map(|i| Offer {
            kind: OfferKind::Choice,
            amount: Some(i),
            ..Default::default()
        })
        .collect();
    v
}

fn bid(v: &Observation, memory: &Memory, roll: f64) -> usize {
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        roll: Some(roll),
        ..Default::default()
    };
    Seat::new(v, memory, ctx).psi_bid().expect("legal psi bid")
}

#[test]
fn a_delayed_steal_can_deny_a_corp_win_without_winning_the_breach() {
    let mut v = vault(Side::Corp, 0);
    v.corp.points = v.corp.goal - 3;
    v.runner.points = v.runner.goal - 3;
    v.servers[0].root[0].id = Some(id("project_vacheron").unwrap());
    let value = |v: &Observation| {
        Seat::new(v, &Memory::default(), Context::default()).access_value(
            &v.servers[0],
            5,
            "gate",
            false,
        )
    };
    assert!(value(&v) == Value(20.));
    v.servers[0].root[0].suppressed = true;
    assert!(value(&v) == Win);
    v.servers.push(Server {
        id: "remote2".into(),
        root: vec![Seen {
            id: Some(id("the_board").unwrap()),
            rezzed: true,
            ..Default::default()
        }],
        ..Default::default()
    });
    assert!(value(&v) == Value(20.));
}

#[test]
fn spend_the_last_winning_advance_only_to_stop_a_winning_steal() {
    let memory = Memory::default();
    let mut v = vault(Side::Corp, 0);
    v.active = Side::Runner;
    v.corp.credits = 3;
    v.corp.points = 5;
    v.corp.deck = 8;
    v.psi.as_mut().unwrap().available[0] = 3;
    v.servers.push(Server {
        id: "remote2".into(),
        root: vec![Seen {
            uid: "finish".into(),
            id: Some(id("project_vitruvius").unwrap()),
            ..Default::default()
        }],
        ..Default::default()
    });
    // One defeats the only reply that pays Bellona's steal cost.
    assert_eq!(bid(&v, &memory, 0.5), 1);
    v.runner.points = 1;
    assert_eq!(bid(&v, &memory, 0.5), 0);
    v.corp.credits += 1;
    v.psi.as_mut().unwrap().available[0] += 1;
    assert_eq!(bid(&v, &memory, 0.5), 1);
}

#[test]
fn protect_the_steal_price_and_use_run_credits_to_cover_more_bids() {
    let memory = Memory::default();
    let picks = |side, credits| {
        let v = vault(side, credits);
        [0., 0.4, 0.9].map(|roll| bid(&v, &memory, roll))
    };
    assert_eq!(picks(Side::Corp, 0), [1; 3]);
    assert_eq!(picks(Side::Runner, 0), [0; 3]);
    assert_eq!(picks(Side::Corp, 1), [2; 3]);
    assert_eq!(picks(Side::Runner, 1), [0, 0, 1]);
    assert_eq!(picks(Side::Corp, 2), [0, 1, 2]);
    assert_eq!(picks(Side::Runner, 2), [0, 1, 2]);
}

#[test]
fn a_psi_bid_cannot_unlock_an_unpayable_net_cost() {
    for side in [Side::Runner, Side::Corp] {
        for printed in [true, false] {
            let mut v = vault(side, 0);
            v.servers[0].root[0].id = Some(
                id(if printed {
                    "obokata_protocol"
                } else {
                    "priority_requisition"
                })
                .unwrap(),
            );
            if !printed {
                v.servers[0].lingering.push(id("ben_musashi").unwrap());
            }
            let memory = Memory::default();
            let outcomes = |v: &Observation| {
                let psi = v.psi.as_ref().unwrap();
                Seat::new(v, &memory, Context::default()).payoff(
                    psi,
                    stakes(psi.id).unwrap(),
                    psi.available[1],
                )
            };
            assert!(outcomes(&v)[0] == Win);
            v.rig.push(Seen {
                id: Some(id("guru_davinder").unwrap()),
                ..Default::default()
            });
            // Different bids still let the Runner trash Adrian Seis.
            // Neither seat should pay to influence the outcome once
            // that alternative is also out of reach.
            let [same, different] = outcomes(&v);
            assert!(same == Value(0.));
            assert!(matches!(different, Value(n) if n > 0.));
            v.runner.credits = 1;
            v.psi.as_mut().unwrap().available[1] = 1;
            if side == Side::Runner {
                v.offers.retain(|o| o.amount != Some(2));
            }
            assert!(outcomes(&v) == [Value(0.); 2]);
            assert_eq!(bid(&v, &memory, 0.99), 0);
            v.rig[0].suppressed = true;
            assert!(outcomes(&v)[0] == Win);
        }
    }
}

#[test]
fn neither_seat_spends_on_a_steal_blocked_independently_of_the_psi_result() {
    let memory = Memory::default();
    for side in [Side::Runner, Side::Corp] {
        let mut v = vault(side, 0);
        v.servers.clear();
        v.run.as_mut().unwrap().server = "hq".into();
        v.access_server = Some("hq".into());
        v.psi.as_mut().unwrap().id = id("the_future_perfect").unwrap();
        v.runner.steal_limits.all = true;
        assert_eq!(bid(&v, &memory, 0.99), 0);
        v.runner.steal_limits.all = false;
        v.runner.steal_limits.outside_archives = true;
        assert_eq!(bid(&v, &memory, 0.99), 0);
        v.access_server = Some("archives".into());
        assert_eq!(bid(&v, &memory, 0.99), 2);
    }
}

#[test]
fn a_reveal_teaches_once_and_forced_zero_never_displaces_a_voluntary_bid() {
    let mut v = vault(Side::Runner, 1);
    let mut memory = Memory::default();
    let mut source = v.psi.take().unwrap();
    let bids = [1, 1, 0, 1, 1];
    for (i, amount) in bids.into_iter().chain([0; 8]).enumerate() {
        source.available[0] = if i < bids.len() { 2 } else { 0 };
        v.psi = Some(source);
        memory.psi.remember(&v, ARCHITECT, &v.offers[0]);
        source = v.psi.take().unwrap();
        v.psi_result = Some((i as u32 + 1, source.id, [amount, 0]));
        memory.psi.observe(&v, ARCHITECT);
        memory.psi.observe(&v, ARCHITECT);
    }
    assert_eq!(memory.psi.samples.len(), 5);
    source.available[0] = 5;
    v.psi = Some(source);
    assert_eq!(bid(&v, &memory, 0.60), 1);
    assert_eq!(bid(&v, &memory, 0.80), 0);
    assert_eq!(bid(&v, &Memory::default(), 0.4), 0);
    assert_eq!(bid(&v, &Memory::default(), 0.6), 1);
    v.psi_result = None;
    memory.psi.observe(&v, ARCHITECT);
    assert!(memory.psi.samples.is_empty());
}
