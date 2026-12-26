use super::*;

fn arissana(credits: i16, hand: &[&str], rezzed: bool) -> Pilot {
    let mut p = access_position(json!({
        "runner":{"identity":"arissana_rocha_nahu_street_artist","credits":credits,"hand":hand},
        "corp":{"credits":0,"deck":["project_atlas","hedge_fund"]},
        "servers":[
            {"id":"hq","ice":[{"id":"wall_of_static","rezzed":true}]},
            {"id":"rd","ice":[{"id":"ice_wall","rezzed":rezzed}]}
        ]
    }));
    p.opponent = List::from([
        (id("project_atlas").unwrap(), 1),
        (id("hedge_fund").unwrap(), 9),
        (id("wall_of_static").unwrap(), 1),
        (id("ice_wall").unwrap(), 1),
    ]);
    p
}

#[test]
fn arissana_only_defers_paid_setup_while_the_identity_install_is_available() {
    for name in ["stowaway", "pichacao"] {
        let p = arissana(4, &[name, "sure_gamble"], false);
        let mut view = p.observe();
        let program = id(name).unwrap();
        let play = view
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == Some(program))
            .unwrap()
            .clone();
        let value = |v: &_| {
            Seat::new(v, &p.memory, p.context()).runner_play(
                &play,
                program.card(),
                definition(program).unwrap(),
            )
        };
        assert_eq!(value(&view), 0, "{name}");
        view.runner.identity_used = vec![true];
        assert!(value(&view) > 0, "{name}");
        view.runner.identity_used.clear();
        view.runner.active_identity = None;
        assert!(value(&view) > 0, "{name}");
    }
}

#[test]
fn arissana_saves_the_install_for_the_wall_or_the_success_on_its_server() {
    // HQ also offers a legal host. Only the R&D ice protects the prize.
    for (rezzed, program, credits) in [(true, "botulus", 0), (false, "stowaway", 4)] {
        let mut p = arissana(2, &["stowaway", "botulus", "sure_gamble"], rezzed);
        let host = p.game.server("rd").unwrap().ice[0].uid;
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.points, 2, "{program}");
        assert_eq!(p.game.runner.credits, credits, "{program}");
        assert_eq!(p.game.runner.clicks, 3);
        assert_eq!(p.game.rig.len(), 1);
        assert_eq!(p.game.rig[0].id, id(program).unwrap());
        assert_eq!(p.game.rig[0].host, Some(host));
    }
}

#[test]
fn arissana_keeps_the_activation_when_only_another_server_has_ice() {
    let mut p = arissana(1, &["stowaway", "pichacao", "sure_gamble"], false);
    p.apply(Action::Run("archives".into()));
    settle(&mut p);
    assert!(p.game.rig.is_empty());
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert_eq!(p.game.rig.len(), 1);
    assert_eq!(p.game.rig[0].id, id("pichacao").unwrap());
}

#[test]
fn arissana_prices_the_pass_reward_after_paying_for_the_run_event() {
    for (credits, program) in [(4, "pichacao"), (3, "stowaway")] {
        let mut p = arissana(
            credits,
            &["bravado", "stowaway", "pichacao", "sure_gamble"],
            false,
        );
        let host = p.game.server("rd").unwrap().ice[0].uid;
        p.choose(|a| a.id == id("bravado").ok());
        p.choose(|a| a.mode.as_deref() == Some("rd"));
        settle(&mut p);
        assert_eq!(p.game.rig.len(), 1);
        assert_eq!(p.game.rig[0].id, id(program).unwrap());
        assert_eq!(p.game.rig[0].host, Some(host));
        assert_eq!(p.game.runner.points, 2);
    }
}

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

#[test]
fn after_losing_a_card_recheck_funded_hosted_answers_before_jacking_out() {
    for (inner, tool, bank, grip, pass) in [
        ("karuna", json!("physarum_entangler"), 2, 3, true),
        ("karuna", json!("physarum_entangler"), 1, 3, false),
        (
            "anemone",
            json!({"id":"botulus","counters":{"virus":1}}),
            0,
            1,
            true,
        ),
        (
            "anemone",
            json!({"id":"botulus","counters":{"virus":0}}),
            0,
            1,
            false,
        ),
    ] {
        let mut p = pilot(
            "spar-shaper",
            json!({
                "runner":{"credits":bank,"hand":vec!["sure_gamble";grip]},
                "corp":{"deck":["offworld_office"]},
                "servers":[{"id":"rd","ice":[
                    {"id":inner,"rezzed":true,"hosted":[tool]},
                    {"id":"anemone","rezzed":true}
                ]}]
            }),
        );
        p.own.clear();
        p.opponent = List::from([(id("offworld_office").unwrap(), 1)]);
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.points > 0, pass, "{inner} {bank}");
        assert_eq!(p.game.runner.hand.len(), grip - 1);
        assert!(p.game.winner.is_none());
    }
}

#[test]
fn use_the_directive_when_a_hosted_bypass_covers_the_other_stop() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "clicks":3,
            "runner":{"credits":6},
            "rig":["always_be_running"],
            "servers":[{"id":"remote1","root":["napd_contract"],"ice":[
                {"id":"enigma","rezzed":true,"hosted":["physarum_entangler"]},
                {"id":"ice_wall","rezzed":true}
            ]}]
        }),
    );
    p.own.clear();
    p.opponent = List::from([
        (id("napd_contract").unwrap(), 1),
        (id("ice_wall").unwrap(), 1),
        (id("enigma").unwrap(), 1),
    ]);
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.game.runner.points = p.game.goal - 2;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn an_equal_price_repeatable_bypass_preserves_the_extra_rd_access() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "clicks":4,
            "corp":{"deck":["project_atlas","project_atlas"]},
            "runner":{"identity":"mercury_chrome_libertador","credits":6},
            "rig":["gordian_blade"],
            "servers":[{"id":"rd","ice":[
                {"id":"enigma","rezzed":true,"hosted":["physarum_entangler"]}
            ]}]
        }),
    );
    p.own.clear();
    p.opponent = List::from([
        (id("project_atlas").unwrap(), 2),
        (id("enigma").unwrap(), 1),
    ]);
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 4);
    assert_eq!(p.game.runner.points, 4);
}

#[test]
fn tutor_for_the_uncovered_central_even_before_the_first_successful_run() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "clicks":4,
            "corp":{"deck":["project_atlas"],"hand":["project_atlas","hedge_fund"]},
            "runner":{"credits":12,"hand":["mutual_favor","surfer","surfer","surfer","surfer"],
                      "deck":["gordian_blade","corroder"]},
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
                       {"id":"hq","ice":[{"id":"enigma","rezzed":true,"hosted":["physarum_entangler"]}]}]
        }),
    );
    p.game.runner.deck.truncate(2);
    p.own = List::from([
        (id("mutual_favor").unwrap(), 1),
        (id("surfer").unwrap(), 4),
        (id("physarum_entangler").unwrap(), 1),
        (id("gordian_blade").unwrap(), 1),
        (id("corroder").unwrap(), 1),
    ]);
    p.opponent = List::from([
        (id("project_atlas").unwrap(), 2),
        (id("hedge_fund").unwrap(), 2),
        (id("enigma").unwrap(), 1),
        (id("ice_wall").unwrap(), 1),
    ]);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let tutor = v
        .offers
        .iter()
        .find(|a| a.id == id("mutual_favor").ok())
        .unwrap();
    assert_eq!(seat.breaker_tutor(tutor), id("corroder").ok());
    assert_eq!(p.step().id, id("mutual_favor").ok());
    settle(&mut p);
    assert!(p.game.runner.hand.iter().any(|c| c.id.name() == "corroder"));
}

#[test]
fn a_pass_reward_uses_the_same_hidden_guard_risk_before_and_after_payment() {
    for (bank, destination, left) in [(6, "hq", 11), (0, "rd", 14)] {
        let mut p = pilot(
            "spar-shaper",
            json!({
                "corp":{"credits":bank, "hand":["project_atlas","project_atlas"],
                        "deck":["project_atlas","project_atlas","hedge_fund"]},
                "runner":{"identity":"mercury_chrome_libertador","credits":9,
                          "hand":["bravado","unity","unity","unity"]},
                "servers":[
                    {"id":"hq","ice":[{"id":"karuna","rezzed":true,"hosted":["physarum_entangler"]}]},
                    {"id":"rd","ice":vec![json!({"id":"ice_wall","rezzed":false});2]}
                ]
            }),
        );
        p.own.clear();
        p.opponent = List::from([
            (id("project_atlas").unwrap(), 4),
            (id("ice_wall").unwrap(), 2),
            (id("karuna").unwrap(), 1),
            (id("hedge_fund").unwrap(), 1),
        ]);
        let view = p.observe();
        let mut memory = p.memory.clone();
        memory.knowledge.observe(&view, p.level, true);
        let seat = Seat::new(&view, &memory, p.context());
        let event = view
            .offers
            .iter()
            .find(|a| a.id == id("bravado").ok())
            .unwrap();
        let hq = seat.offered_route(event, "hq");
        let rd = seat.offered_route(event, "rd");
        assert_eq!(hq > rd, destination == "hq", "{bank}: {hq}/{rd}");
        p.choose(|a| a.id == id("bravado").ok());
        assert_eq!(p.step().mode.as_deref(), Some(destination));
        settle(&mut p);
        assert_eq!(p.game.runner.credits, left);
        assert_eq!(p.game.runner.points, 4);
    }
}

#[test]
fn prepare_a_paid_bypass_on_a_blind_guard_only_if_it_can_open_the_lane() {
    for guard in ["karuna", "palisade"] {
        let mut p = access_position(json!({
            "clicks":1, "runner":{"credits":2,"identity":"mercury_chrome_libertador",
              "hand":["physarum_entangler","transfer_of_wealth","daily_casts","reprise","bravado"]},
            "corp":{"credits":11,"hand":["hedge_fund","hedge_fund"]},
            "servers":[{"id":"hq","ice":[{"id":guard,"rezzed":false}]}]
        }));
        p.opponent = List::from([
            (id(guard).unwrap(), 3),
            (id("hedge_fund").unwrap(), 10),
            (id("offworld_office").unwrap(), 4),
        ]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let program = id("physarum_entangler").unwrap();
        assert!(s.server("hq").ice[0].print().is_none());
        assert_eq!(s.host_investment(program, 2).is_some(), guard == "karuna");
        if guard == "karuna" {
            assert_eq!(p.step().id, Some(program));
            settle(&mut p);
            let v = p.observe();
            let hq = v.servers.iter().find(|s| s.id == "hq").unwrap();
            assert_eq!(hq.ice[0].hosted[0].id, Some(program));
        }
    }
}

#[test]
fn compare_installing_a_paid_bypass_before_a_success_transfer_on_a_blind_guard() {
    let program = id("physarum_entangler").unwrap();
    for hidden in ["karuna", "palisade"] {
        let mut p = access_position(json!({
            "clicks":4, "runner":{"credits":5,"identity":"mercury_chrome_libertador",
              "hand":["physarum_entangler","transfer_of_wealth","daily_casts","reprise","reprise"]},
            "corp":{"credits":11,"hand":["hedge_fund","offworld_office","hedge_fund"]},
            "servers":[{"id":"hq","ice":[{"id":hidden,"rezzed":false}]}]
        }));
        p.opponent = List::from([
            (id("karuna").unwrap(), 3),
            (id("palisade").unwrap(), 2),
            (id("enigma").unwrap(), 3),
            (id("hedge_fund").unwrap(), 10),
            (id("offworld_office").unwrap(), 4),
        ]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let hq = s.server("hq");
        let layer = &hq.ice[0];
        assert!(layer.print().is_none());
        let mut tool = s.project_install(program, hq, None);
        tool.marked_ice = Some(layer.uid.clone());
        let uncovered =
            |tool: &_, cash| s.uncovered_after(11, Some(layer), None, Some(tool), Some((hq, cash)));
        assert_eq!(uncovered(&tool, 1), Some(1.));
        assert_eq!(uncovered(&tool, 2), Some(0.25));
        tool.marked_ice = Some("other".into());
        assert_eq!(uncovered(&tool, 2), Some(1.));

        assert_eq!(p.step().id, Some(program));
        settle(&mut p);
        assert_eq!(p.pick().id, Some(id("transfer_of_wealth").unwrap()));
    }
}

#[test]
fn a_local_sacrifice_can_deny_success_after_payment_but_leaves_a_return_route() {
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"credits":14,"hand":["transfer_of_wealth","sure_gamble","sure_gamble","sure_gamble"]},
        "rig":["corroder"],
        "corp":{"credits":12,"hand":["offworld_office"]},
        "servers":[{"id":"hq","ice":[{"id":"border_control","rezzed":true}]}]
    }));
    p.opponent = List::from([
        (id("offworld_office").unwrap(), 3),
        (id("border_control").unwrap(), 2),
        (id("hedge_fund").unwrap(), 3),
    ]);
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    p.memory
        .knowledge
        .remember_public(&[], &["offworld_office"]);
    let score = |v: &trace7_rules::observation::Observation| {
        let seat = Seat::new(v, &p.memory, p.context());
        let event = v
            .offers
            .iter()
            .find(|a| a.id == id("transfer_of_wealth").ok())
            .unwrap();
        let mut arrival = None;
        let bid = seat.quote_offer(
            event,
            "hq",
            0,
            crate::runner::Launch::Now,
            Some(&mut arrival),
        );
        let plain = seat.route_cents("hq", None, 0, 1, None, crate::runner::Launch::Now);
        (bid, arrival.unwrap(), plain)
    };
    let (held, visit, plain) = score(&v);
    assert!(!visit.certain);
    let (_, miss) = visit.stopped.unwrap();
    assert_eq!((miss.corp, miss.tags), (12, 0));
    assert!(plain > held && plain > 0, "{plain} {held}");
    let mut after = v.clone();
    after
        .servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .ice
        .clear();
    let (free, visit, retry) = score(&after);
    assert!(visit.certain);
    assert!(visit.stopped.is_none());
    assert!(free > held && retry > plain);
}
