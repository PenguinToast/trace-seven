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
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"]},
        "rig":["sang_kancil",{"id":"malandragem","counters":{"power":2}}],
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
    for cash in [0, 1] {
        p.game.runner.credits = cash;
        assert_eq!(reachable(&p), cash == 1, "{cash}");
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
