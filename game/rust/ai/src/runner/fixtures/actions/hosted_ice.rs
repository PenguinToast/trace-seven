use super::*;

// tests/ai/hostedIce.test.ts
fn reachable(p: &Pilot) -> bool {
    let view = p.observe();
    let mut m = p.memory.clone();
    m.knowledge.observe(&view, p.level, !p.opponent.is_empty());
    let seat = Seat::new(&view, &m, p.context());
    // A reachable but expensive route can be worse than taking a credit.
    // The question here is whether the approach can be paid at all.
    let site = seat.server("hq");
    let payable = seat
        .approach_cost(
            "hq",
            site.ice.iter(),
            seat.credits,
            seat.hand.len() as i64,
            0,
            Some(crate::runner::routes::Entry {
                cash: seat.credits,
                clicks: seat.clicks - 1,
                setup: Default::default(),
                event: None,
                pending_install: false,
            }),
        )
        .is_some();
    let rank = seat.route_cents("hq", None, 0, 1, None, crate::runner::Launch::Now);
    assert_eq!(
        payable,
        rank != 0,
        "HQ rank {rank} on {:?}",
        site.ice[0].print()
    );
    payable
}

#[test]
fn hush_removes_printed_break_permissions_but_preserves_stopping_rows() {
    for name in ["hakarl_1_0", "bran_1_0", "n_pot"] {
        for muted in [false, true] {
            let host = if muted { vec!["hush"] } else { vec![] };
            let p = access_position(json!({
                "corp":{"hand":["offworld_office"]},
                "servers":[{"id":"hq","ice":[{"id":name,"rezzed":true,"hosted":host}]}]
            }));
            assert_eq!(reachable(&p), !muted, "{name} {muted}");
        }
    }
}

#[test]
fn a_previously_seen_wall_needs_funding_and_a_hosted_answer_must_stay_installed() {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"]},
        "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":false}]}]
    }));
    p.game.server_mut("hq").unwrap().ice[0].runner_seen = true;
    assert!(!reachable(&p));
    p.game.corp.credits = 0;
    assert!(reachable(&p));
    let mut p = pilot(
        "spar-shaper",
        json!({
            "corp":{"credits":0,"hand":["offworld_office"]},
            "rig":["knickknack_obrian"],
            "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":true,
                "hosted":[{"id":"botulus","counters":{"virus":1}}]}]}]
        }),
    );
    p.own.clear();
    let prize = p.game.corp.hand[0].uid;
    let virus = p
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "botulus")
        .unwrap()
        .uid;
    assert!(reachable(&p));
    p.apply(Action::Run("hq".into()));
    settle(&mut p);
    assert!(p.game.rig.iter().any(|p| p.uid == virus));
    assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
}

#[test]
fn use_a_decoder_instead_of_a_bypass_if_a_tag_can_end_the_run() {
    for (decoder, fee) in [("sang_kancil", 1), ("shibboleth", 3)] {
        pay_for_decoder(decoder, fee);
    }
}
fn pay_for_decoder(decoder: &str, fee: i16) {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"]},
        "rig":[decoder,{"id":"malandragem","counters":{"power":2}}],
        "servers":[{"id":"remote1","root":[{"id":"b_1001","rezzed":true}]},
            {"id":"hq","ice":[{"id":"virtual_service_agent","rezzed":true}]}]
    }));
    p.opponent = List::from(
        [
            ("b_1001", 1),
            ("virtual_service_agent", 1),
            ("offworld_office", 3),
        ]
        .map(|(n, c)| (id(n).unwrap(), c)),
    );
    p.game.corp.points = 4;
    for cash in [fee - 1, fee] {
        p.game.runner.credits = cash;
        assert_eq!(reachable(&p), cash == fee, "{cash}");
    }
    let prize = p.game.corp.hand[0].uid;
    let bypass = p
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "malandragem")
        .unwrap()
        .uid;
    p.apply(Action::Run("hq".into()));
    let mut corp = Memory::default();
    for _ in 0..96 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            let v = p.observe();
            let d = decide(
                &v,
                &corp,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            )
            .unwrap();
            p.apply(p.game.actions()[d.index].clone());
            corp = d.memory;
        }
    }
    assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
    assert_eq!(p.game.runner.tags, 0);
    assert!(p.game.rig.iter().any(|p| p.uid == bypass && p.power == 2));
}

#[test]
fn bind_a_fresh_virus_to_the_guard_stopping_an_imminent_score() {
    let mut p = access_position(json!({
        "clicks": 2,
        "runner":{"credits":3, "hand":["botulus","surfer","surfer","surfer"]},
        "corp":{"credits":6, "scored":["offworld_office","offworld_office"],
                "hand":["hedge_fund"],"deck":["project_atlas"]},
        "servers":[
            {"id":"rd","ice":["palisade"]},
            {"id":"remote1","ice":["palisade"],
              "root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":1}}]}]
    }));
    p.opponent = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("palisade").unwrap(), 3),
        (id("hedge_fund").unwrap(), 9),
        (id("project_atlas").unwrap(), 1),
    ]);
    let offer = p.step();
    assert_eq!(offer.id, Some(id("botulus").unwrap()), "{offer:?}");
    settle(&mut p);
    let next = p.step();
    assert_eq!(next.server.as_deref(), Some("remote1"), "{next:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn let_a_virus_grow_on_the_guard_it_can_remove_soon() {
    for other in ["hadrians_wall", "wall_of_thorns"] {
        let mut p = access_position(json!({
            "runner":{"credits":5, "hand":["parasite","surfer","surfer","surfer"]},
            "corp":{"credits":6, "hand":["hedge_fund"],"deck":["project_atlas"]},
            "servers":[
                {"id":"hq","ice":[{"id":other,"rezzed":true}]},
                {"id":"rd","ice":["ice_wall"]}]
        }));
        p.opponent = List::from([
            (id("ice_wall").unwrap(), 2),
            (id(other).unwrap(), 1),
            (id("project_atlas").unwrap(), 1),
            (id("hedge_fund").unwrap(), 9),
        ]);
        let offer = p.step();
        assert_eq!(offer.id, Some(id("parasite").unwrap()), "{offer:?}");
        settle(&mut p);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(seat.server("rd").ice[0].hosted[0].id, offer.id);
    }
}

#[test]
fn pay_to_bypass_a_legal_host_before_the_corp_can_score() {
    let mut p = access_position(json!({
        "clicks":2,
        "runner":{"credits":8,"hand":["physarum_entangler","surfer","surfer","surfer"]},
        "corp":{"hand":["offworld_office"],"scored":["offworld_office","offworld_office"]},
        "servers":[
           {"id":"hq","ice":["wall_of_static"]},
           {"id":"remote1","ice":["enigma"],
            "root":[{"id":"project_atlas","rezzed":false,"counters":{"advancement":1}}]}
        ]
    }));
    p.opponent = List::from([
        (id("wall_of_static").unwrap(), 3),
        (id("project_atlas").unwrap(), 2),
        (id("enigma").unwrap(), 3),
        (id("offworld_office").unwrap(), 3),
        (id("hedge_fund").unwrap(), 8),
    ]);
    let install = p.step();
    assert_eq!(
        install.id,
        Some(id("physarum_entangler").unwrap()),
        "{install:?}"
    );
    settle(&mut p);
    let next = p.step();
    assert_eq!(next.server.as_deref(), Some("remote1"), "{next:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}
