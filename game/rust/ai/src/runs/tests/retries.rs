//! The original toll is an injected rule with no AI hint. Supply its public
//! stop and credit loss as observation facts without teaching the AI a card.
use super::*;
use trace7_rules::observation::OfferKind;

fn visit(v: &mut Observation, server: &str, success: bool) {
    append(
        v,
        [
            RunEvent::Start {
                server: server.to_owned(),
                via: None,
            },
            RunEvent::Outcome {
                server: server.to_owned(),
                success,
                stopped_by_ice: false,
            },
        ],
    );
    if success {
        v.central_runs.push(server.to_owned());
    }
}

// runRetries:16
#[test]
fn a_costly_unknown_stop_survives_restore_and_an_unrelated_success() {
    let mut v = turn();
    v.servers[0].root.push(Seen {
        id: Some(id("cayambe_grid").unwrap()),
        uid: "toll".into(),
        rezzed: true,
        ..Default::default()
    });
    v.corp.hand_size = 1;
    v.runner.hand_size = 4;
    v.hand = (0..4)
        .map(|i| Seen {
            id: Some(id("sure_gamble").unwrap()),
            uid: format!("card-{i}"),
            ..Default::default()
        })
        .collect();
    let context = Context {
        level: ARCHITECT,
        practice: true,
        ..Default::default()
    };
    let act = |v: &Observation, m: &Memory| crate::decide(v, m, context).unwrap();
    let first = act(&v, &Memory::default());
    assert_eq!(v.offers[first.index].kind, "run");
    visit(&mut v, "hq", false);
    v.runner.credits -= 2;
    assert_eq!(v.runner.credits, 6);
    // Public run facts have their own cursor. Appending or dropping log
    // captions can never invalidate this attempt.
    let wait = act(&v, &first.memory);
    assert_eq!(v.offers[wait.index].kind, "credit");
    v.turn += 1;
    v.runner.credits = 8;
    let mut restored: Memory =
        serde_json::from_slice(&serde_json::to_vec(&wait.memory).unwrap()).unwrap();
    assert_eq!(v.offers[act(&v, &restored).index].kind, "credit");
    assert_eq!(v.offers[act(&v, &Memory::default()).index].kind, "run");
    restored.runs.observe(&v, ARCHITECT);
    assert!(score(&v, &restored, "rd") > 0);
    let overclock = Offer {
        kind: OfferKind::Play,
        id: Some(id("overclock").unwrap()),
        credit_cost: 1,
        click_cost: 1,
        ..Default::default()
    };
    assert!(Seat::new(&v, &restored, context).offered_route(&overclock, "hq") > 0);
    assert!(
        !restored
            .runs
            .repeats_stop(&v, &v.servers[0], Some(id("overclock").unwrap()), 1)
    );
    v.runner.tags = 1;
    assert!(restored.runs.repeats_stop(&v, &v.servers[0], None, 1));
    v.runner.tags = 0;
    let rd = Offer {
        kind: OfferKind::Run,
        server: Some("rd".into()),
        click_cost: 1,
        ..Default::default()
    };
    restored.runs.remember(&v, ARCHITECT, &rd);
    visit(&mut v, "rd", true);
    let still_blocked = act(&v, &restored);
    assert_eq!(v.offers[still_blocked.index].kind, "credit");
    assert!(still_blocked.memory.runs.reached_server("rd"));
    v.runner.credits += 1;
    let rich = act(&v, &still_blocked.memory);
    assert_eq!(v.offers[rich.index].kind, "run");
    visit(&mut v, "hq", true);
    let mut learned = rich.memory;
    learned.runs.observe(&v, ARCHITECT);
    assert!(learned.runs.reached_server("hq"));
    v.turn += 1;
    v.central_runs.clear();
    v.runner.credits = 8;
    assert_eq!(v.offers[act(&v, &learned).index].kind, "credit");
    v.rig.push(Seen {
        id: Some(id("buzzsaw").unwrap()),
        ..Default::default()
    });
    assert_eq!(v.offers[act(&v, &learned).index].kind, "run");
    v.rig.clear();
    v.servers[0].root.clear();
    assert_eq!(v.offers[act(&v, &learned).index].kind, "run");
}

#[test]
fn a_new_grant_can_change_a_stopped_route_even_on_an_equivalent_resource() {
    let mut v = turn();
    v.rig.push(Seen {
        id: Some(id("dj_fenris").unwrap()),
        borrowed_print: Some(id("noise_hacker_extraordinaire").unwrap()),
        uid: "first".into(),
        ..Default::default()
    });
    v.servers[0].ice.push(Seen {
        id: Some(id("ice_wall").unwrap()),
        rezzed: true,
        ..Default::default()
    });
    let mut m = Runs::default();
    m.observe(&v, ARCHITECT);
    m.remember(&v, ARCHITECT, &v.offers[0]);
    append(&mut v, [start(), end(false)]);
    m.observe(&v, ARCHITECT);
    v.rig[0].uid = "replacement".into();
    assert!(m.repeats_stop(&v, &v.servers[0], None, 1));
    v.rig[0].borrowed_print = Some(id("quetzal_free_spirit").unwrap());
    assert!(!m.repeats_stop(&v, &v.servers[0], None, 1));
}

// runRetries:72
#[test]
fn an_empty_pool_only_retries_the_clickable_ice_next_turn() {
    for name in ["palisade", "bran_1_0"] {
        let mut v = turn();
        v.runner.clicks = 1;
        v.runner.credits = 0;
        v.servers[0].ice.push(Seen {
            id: Some(id(name).unwrap()),
            rezzed: true,
            ..Default::default()
        });
        let mut m = Runs::default();
        m.observe(&v, 1);
        m.remember(&v, 1, &v.offers[0]);
        v.runner.clicks -= 1;
        append(&mut v, [start(), end(false)]);
        m.observe(&v, 1);
        assert_eq!(m.stopped.len(), 1, "{name}");
        v.turn += 1;
        v.runner.clicks = 4;
        m.observe(&v, 1);
        assert_eq!(
            m.repeats_stop(&v, &v.servers[0], None, 1),
            name == "palisade",
            "{name}"
        );
    }
}
