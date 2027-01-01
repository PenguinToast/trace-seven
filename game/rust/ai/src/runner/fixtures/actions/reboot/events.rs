use super::*;
fn listed(position: Value, cards: &[(&str, u16)]) -> Pilot {
    let mut p = setup(position);
    p.opponent = cards
        .iter()
        .map(|(name, n)| (id(name).unwrap(), *n))
        .collect();
    p
}

fn play(p: &mut Pilot, name: &str) {
    p.choose(|a| a.id == id(name).ok() && a.kind == "play");
    settle(p);
}

fn remember_top(p: &mut Pilot, name: &str) {
    let mut v = p.observe();
    v.phase = "access";
    v.access_origin = Some(trace7_rules::observation::AccessOrigin::Deck);
    v.run = Some(Default::default());
    v.access_server = Some("rd".to_owned());
    v.access_index = 1;
    v.access_total = Some(1);
    v.focus = Some(Seen {
        id: id(name).ok(),
        uid: "rd/1".into(),
        ..Default::default()
    });
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    assert_eq!(p.memory.knowledge.top(), id(name).ok());
}

// rebootEvents:19
#[test]
fn four_funding_packages_enable_the_same_remote_steal_without_a_lucky_draw() {
    for (event, bank, clicks) in [
        ("reboot_market_disruption", 2, 2),
        ("reboot_bad_seed", 1, 2),
        ("reboot_blue_monday", 0, 3),
        ("reboot_stolen_contacts", 1, 4),
    ] {
        let mut pos = json!({"clicks":clicks,"runner":{"credits":bank,"hand":[event]},"servers":[{"id":"remote1","root":[{"id":"napd_contract","faceup":true}]}]});
        if event == "reboot_stolen_contacts" {
            pos["rig"] = json!(["corroder"]);
            pos["servers"][0]["ice"] = json!(["ice_wall"]);
        }
        let mut p = listed(pos, &[("napd_contract", 3)]);
        p.game.runner.points = p.game.goal - 2;
        assert_eq!(p.pick().id, id(event).ok(), "{event}");
        finish_turn(&mut p);
        assert_eq!(p.game.winner, Some(Runner), "{event}");
    }
    let p = listed(
        json!({"runner":{"hand":["reboot_blue_monday"]}}),
        &[("napd_contract", 3)],
    );
    assert_ne!(p.pick().id, id("reboot_blue_monday").ok());
}

// rebootEvents:48
#[test]
fn sell_spare_programs_without_selling_the_last_live_answer() {
    let mut p = setup(
        json!({"runner":{"credits":0,"hand":["corroder","corroder","corroder","reboot_freelance_coding_contract"]},
        "servers":[{"id":"rd","ice":["ice_wall"]}]}),
    );
    play(&mut p, "reboot_freelance_coding_contract");
    assert_eq!(p.game.runner.credits, 6);
    assert_eq!(
        p.game
            .runner
            .hand
            .iter()
            .map(|c| c.id.name())
            .collect::<Vec<_>>(),
        ["corroder"]
    );
}

// rebootEvents:58
#[test]
fn take_the_free_run_and_buy_one_missing_breaker_from_the_look() {
    let mut p = setup(
        json!({"runner":{"credits":3,"hand":["reboot_stakeout"],"deck":["gordian_blade","gordian_blade","inside_job","corroder","corroder"]},
        "rig":["gordian_blade"],"servers":[{"id":"rd","ice":["ice_wall"]}]}),
    );
    p.game.runner.deck.truncate(5);
    play(&mut p, "reboot_stakeout");
    let mut cards: Vec<_> = p.game.runner.hand.iter().map(|c| c.id.name()).collect();
    cards.sort();
    assert_eq!(cards, ["corroder", "inside_job"]);
    assert_eq!(p.game.runner.credits, 2);
}

// rebootEvents:70
#[test]
fn add_subtypes_to_the_layer_protecting_the_known_win_before_a_central() {
    let mut p = listed(
        json!({"clicks":2,"runner":{"hand":["tinkering"]},"rig":["corroder"],
        "servers":[{"id":"rd","ice":["enigma"]},{"id":"remote1","ice":["enigma"],"root":[{"id":"priority_requisition","faceup":true}]}]}),
        &[("priority_requisition", 3), ("enigma", 3)],
    );
    p.game.runner.points = p.game.goal - 3;
    assert_eq!(act(&mut p).id, id("tinkering").ok());
    act(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn add_subtypes_to_the_threat_inside_a_contested_remote_to_keep_the_rig() {
    let mut p = listed(
        json!({
            "clicks":2,"corp":{"credits":10},
            "runner":{"credits":6,"hand":["tinkering","magnum_opus"]},
            "rig":["reboot_torch",{"id":"cerberus_lady_h1","counters":{"power":2}},"magnum_opus"],
            "servers":[{"id":"remote1","ice":["wall_of_static","reboot_sagittarius","enigma"],
                "root":[{"id":"offworld_office","counters":{"advancement":1}}]}]
        }),
        &[("offworld_office", 3), ("hedge_fund", 3)],
    );
    p.game.runner.points = 4;
    p.game.corp.points = 4;
    p.game.runner.credits = 0;
    assert_ne!(p.pick().id, id("tinkering").ok());
    p.game.runner.credits = 6;
    assert_eq!(act(&mut p).id, id("tinkering").ok());
    assert_eq!(act(&mut p).server.as_deref(), Some("remote1"));
    assert_eq!(p.game.runner.points, 6);
    assert_eq!(p.game.rig.len(), 3);
}

// rebootEvents:86
#[test]
fn the_known_top_requires_a_top_access_and_payment_before_the_run_ends() {
    let mut p = listed(
        json!({"runner":{"credits":4,"hand":["reboot_showing_off","reboot_connect_the_dots"]}}),
        &[("napd_contract", 3)],
    );
    p.game.runner.points = p.game.goal - 2;
    // x.rd is the forecast for this quote only. The actual run starts
    // from fresh memory, and cannot learn the top by reading the bottom.
    let original = p.memory.clone();
    remember_top(&mut p, "napd_contract");
    decide(&p, |x| {
        let rd = x.server("rd");
        assert_eq!(x.known_rd_points(rd, Access::None, None, 4, 3, 2), Some(2));
        for name in ["reboot_showing_off", "reboot_connect_the_dots"] {
            let a = x
                .view
                .offers
                .iter()
                .find(|a| a.id == id(name).ok() && a.kind == "play")
                .unwrap();
            assert_eq!(
                x.known_rd_points(
                    rd,
                    crate::runs::run_plan(a).unwrap().extra_access,
                    a.id,
                    4 - cost(a),
                    3,
                    1
                ),
                None,
                "{name}"
            );
        }
    });
    p.memory = original;
    play(&mut p, "reboot_showing_off");
    p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
    assert!(p.memory.knowledge.prefix().next().is_none());
}

// rebootEvents:104
#[test]
fn a_replacement_install_reserves_tag_removal_and_the_exact_printed_discount() {
    let mut p = listed(
        json!({"clicks":1,"runner":{"credits":2},"servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["enigma"]}]}),
        &[("ice_wall", 3), ("enigma", 3)],
    );
    p.own = [
        (id("gordian_blade").unwrap(), 1),
        (id("sure_gamble").unwrap(), 7),
    ]
    .into();
    let value = |p: &Pilot, name: &str| {
        let mut v = p.observe();
        v.phase = "choice";
        let x = Seat::new(&v, &p.memory, p.context());
        let rule = definition(id(name).unwrap())
            .unwrap()
            .run_notes
            .instead
            .unwrap();
        let quote = rule
            .breach_quote(
                trace7_rules::cards::selection::breach::Budget {
                    ice: x.server("rd").ice.len(),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        x.program_replacement(quote.outcome).unwrap()
    };
    assert!(value(&p, "reboot_code_siphon") > value(&p, "code_siphon"));
    remember_top(&mut p, "priority_requisition");
    assert_eq!(value(&p, "reboot_code_siphon"), 0);
}

// rebootEvents:119
#[test]
fn recover_the_tag_removal_event_only_while_still_tagged() {
    let mut p = setup(json!({"runner":{"credits":1,"tags":2,"hand":["networking"]}}));
    let uid = p.game.runner.hand[0].uid;
    play(&mut p, "networking");
    assert!(p.game.runner.hand.iter().any(|c| c.uid == uid));
    p.game.runner.credits += 1;
    play(&mut p, "networking");
    assert!(p.game.runner.discard.iter().any(|c| c.uid == uid));
    assert_eq!((p.game.runner.tags, p.game.runner.credits), (0, 1));
}

// rebootEvents:133
#[test]
fn current_values_depend_on_bad_publicity_and_remaining_scoring_copies() {
    let p = listed(json!({}), &[("napd_contract", 2)]);
    let mut v = p.observe();
    let value = |v: &Observation, name: &str| {
        let d = definition(id(name).unwrap()).unwrap();
        Seat::new(v, &p.memory, p.context())
            .event_priority(d)
            .unwrap()
    };
    assert!(value(&v, "reboot_itinerant_protesters") < 10);
    v.corp.bad_pub = 2;
    assert!(value(&v, "reboot_itinerant_protesters") > 50);
    for (uid, desired) in [("one", true), ("two", false)] {
        v.corp.scored.push(Seen {
            uid: uid.into(),
            id: id("napd_contract").ok(),
            ..Default::default()
        });
        let score = value(&v, "reboot_traffic_jam");
        assert!(if desired { score > 50 } else { score < 10 });
    }
}

// rebootEvents:145
#[test]
fn take_the_tag_only_to_avoid_flatline_against_a_published_tag_kill() {
    for size in [1, 5] {
        let mut p = listed(
            json!({"clicks":1,"runner":{"hand":vec!["sure_gamble";size]},
            "corp":{"identity":"reboot_argus_security_protection_guaranteed","hand":["priority_requisition"]}}),
            &[("scorched_earth", 3)],
        );
        launch(&mut p, "hq");
        assert_eq!(p.game.runner.tags, u16::from(size == 1));
        assert_eq!(p.game.runner.hand.len(), if size == 1 { 1 } else { 3 });
        assert_eq!(p.game.runner.scored[0].id.name(), "priority_requisition");
    }
}

// rebootEvents:156
#[test]
fn order_the_top_only_if_the_return_attack_is_still_payable() {
    for bank in [1, 2] {
        let mut p = listed(
            json!({"clicks":2,"rig":["corroder"],"runner":{"credits":bank,"hand":["indexing"]},
            "corp":{"deck":["hedge_fund","priority_requisition","hedge_fund"]},"servers":[{"id":"rd","ice":["ice_wall"]}]}),
            &[
                ("priority_requisition", 1),
                ("hedge_fund", 2),
                ("ice_wall", 1),
            ],
        );
        p.game.corp.deck.truncate(3);
        play(&mut p, "indexing");
        assert_eq!(
            p.game.corp.deck[0].id.name(),
            if bank == 2 {
                "priority_requisition"
            } else {
                "hedge_fund"
            },
            "{bank}"
        );
        if bank == 2 {
            act(&mut p);
            assert_eq!(p.game.runner.scored[0].id.name(), "priority_requisition");
        }
    }
}

// rebootEvents:178
#[test]
fn a_second_trip_must_reserve_a_second_breaker_counter() {
    for power in [1, 2] {
        let p = listed(
            json!({"clicks":2,"runner":{"hand":["indexing"]},"rig":[{"id":"cerberus_lady_h1","counters":{"power":power}}],
            "servers":[{"id":"rd","ice":["ice_wall"]}]}),
            &[("priority_requisition", 2), ("ice_wall", 1)],
        );
        let premium = decide(&p, |x| {
            let offer = x
                .view
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == id("indexing").ok())
                .unwrap();
            x.offered_route(offer, "rd") - x.run("rd", 0)
        });
        assert!(
            if power == 1 { premium < 0 } else { premium > 0 },
            "{power}: {premium}"
        );
    }
}

#[test]
fn use_a_filtered_refill_to_find_cover_and_income() {
    let event = "reboot_express_delivery";
    let mut p = listed(
        json!({"runner":{"credits":6,"hand":[event],
            "deck":["mimic","mimic","sure_gamble","corroder","mimic","mimic"]},
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]}),
        &[("ice_wall", 3)],
    );
    let bid = |v: &Observation| {
        let d = definition(id(event).unwrap()).unwrap();
        Seat::new(v, &p.memory, p.context())
            .event_priority(d)
            .unwrap()
    };
    let mut v = p.observe();
    assert!(bid(&v) > 60);
    v.runner.deck = 1;
    assert_eq!(bid(&v), 0);
    play(&mut p, event);
    assert_eq!(p.game.runner.hand.len(), 2);
    for expected in ["corroder", "sure_gamble"] {
        assert!(
            p.game
                .runner
                .hand
                .iter()
                .any(|card| card.id == id(expected).unwrap())
        );
    }
}

#[test]
fn recurring_event_credits_need_enough_costly_events_to_pay_back() {
    let score = |events: &str| {
        let p = listed(
            json!({"runner":{"credits":8,"hand":[
            "prepaid_voicepad",events,events,events,events]}}),
            &[("ice_wall", 3)],
        );
        let v = p.observe();
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id("prepaid_voicepad").ok())
            .unwrap();
        Seat::new(&v, &p.memory, p.context()).play(a)
    };
    assert!(score("dirty_laundry") > 50);
    assert_eq!(score("diesel"), 0);
}

#[test]
fn event_rebates_stack_only_while_the_next_copy_can_pay_for_events() {
    for (held, affordable) in [("dirty_laundry", true), ("sure_gamble", false)] {
        let p = listed(
            json!({"runner":{"credits":9,"hand":["reboot_public_terminal",held,held,held,held]},
            "rig":["prepaid_voicepad"]}),
            &[("ice_wall", 3)],
        );
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id("reboot_public_terminal").ok())
            .unwrap();
        assert_eq!(seat.play(a) > 50, affordable);
    }
}

#[test]
fn invest_in_meat_armor_for_a_listed_attack_or_an_unknown_list() {
    for (threat, value) in [
        (Some("scorched_earth"), true),
        (Some("punitive_counterstrike"), true),
        (Some("neural_emp"), false),
        (None, true),
    ] {
        let mut p = listed(
            json!({"runner":{"credits":9,"hand":["plascrete_carapace","sure_gamble"]}}),
            &[("ice_wall", 3)],
        );
        if let Some(threat) = threat {
            p.opponent.insert(id(threat).unwrap(), 1);
        } else {
            p.opponent.clear();
        }
        let v = p.observe();
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id("plascrete_carapace").ok())
            .unwrap();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.play(a) > 50, value, "{threat:?}");
        assert_eq!(s.discard_from_grip(a) < 200, value, "{threat:?}");
    }
}
