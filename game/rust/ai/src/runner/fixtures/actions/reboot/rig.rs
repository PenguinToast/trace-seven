use super::*;
use trace7_rules::run::strength;

#[test]
fn first_hq_success_exposes_the_unseen_remote_before_a_guard() {
    let mut p = setup(json!({
        "runner":{"identity":"reboot_silhouette_stealth_operative"},
        "corp":{"hand":["hedge_fund"]},
        "servers":[{"id":"remote1","root":[{"id":"priority_requisition","rezzed":false}],
            "ice":[{"id":"ice_wall","rezzed":false}]}]
    }));
    assert!(decide(&p, |s| s.first_hq_utility("hq")) > 0);
    launch(&mut p, "hq");
    assert!(p.game.server("remote1").unwrap().root[0].runner_seen);
    assert_eq!(decide(&p, |s| s.first_hq_utility("hq")), 0);
}

#[test]
fn a_successful_rd_event_finds_and_installs_the_discounted_interface() {
    let mut p = setup(json!({"runner":{"credits":4,
        "hand":["reboot_reverse_engineering","diesel","diesel","diesel"],
        "deck":["r_d_interface"]}}));
    let interface = id("r_d_interface").unwrap();
    let event = id("reboot_reverse_engineering").unwrap();
    p.own = List::from([
        (interface, 1),
        (event, 1),
        (id("sure_gamble").unwrap(), 8),
        (id("diesel").unwrap(), 3),
    ]);
    assert!(decide(&p, |s| s.install_after_access(event, 3, 1)) > 0);
    assert_eq!(decide(&p, |s| s.install_after_access(event, 3, 0)), 0);
    p.choose(|a| a.kind == "play" && a.id == Some(event));
    settle(&mut p);
    assert!(p.game.rig.iter().any(|c| c.id == interface));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn cover_access_before_spending_the_event_that_promises_a_discounted_install() {
    let rank = |cards: usize| {
        let mut hand = vec!["diesel"; cards];
        hand.push("reboot_reverse_engineering");
        let mut p =
            setup(json!({"clicks":3,"runner":{"credits":8,"hand":hand,"deck":["r_d_interface"]}}));
        let event = id("reboot_reverse_engineering").unwrap();
        p.own = List::from([
            (event, 1),
            (id("diesel").unwrap(), cards as u16),
            (id("r_d_interface").unwrap(), 1),
            (id("sure_gamble").unwrap(), 8),
        ]);
        p.opponent = List::from([(id("fetal_ai").unwrap(), 3), (id("hedge_fund").unwrap(), 3)]);
        decide(&p, |s| {
            s.rank(
                s.view
                    .offers
                    .iter()
                    .find(|a| a.kind == "play" && a.id == Some(event))
                    .unwrap(),
            )
        })
    };
    assert!(rank(1) <= 0);
    assert!(rank(2) > 0);
}

// rebootRig:11
#[test]
fn a_winning_steal_precedes_the_otherwise_lethal_run_end_hit() {
    let mut p = setup(json!({"clicks":1,"runner":{"credits":0},
        "rig":[{"id":"reboot_stim_graft","counters":{"power":6}},"corroder"],
        "servers":[{"id":"remote1","ice":["ice_wall"],"root":[{"id":"priority_requisition","faceup":true}]}]}));
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    let priority = decide(&p, |x| {
        let a = x
            .view
            .offers
            .iter()
            .find(|a| a.kind == "ability" && a.id == id("reboot_stim_graft").ok())
            .unwrap();
        x.offered_route(a, "remote1")
    });
    assert!(priority < 0, "{priority}");
    p.game.runner.points = p.game.goal - 3;
    finish_turn(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert!(scored(&p, prize));
}

#[test]
fn first_hq_success_offers_two_copies_that_each_restore_useful_income() {
    let mut p = setup(json!({
        "runner":{"identity":"steve_cambridge_master_grifter",
            "discard":["corroder","sure_gamble","sure_gamble"]},
        "rig":["corroder"], "corp":{"hand":["hedge_fund"]}
    }));
    launch(&mut p, "hq");
    let income = id("sure_gamble").unwrap();
    assert!(p.game.runner.hand.iter().any(|p| p.id == income));
    assert!(p.game.runner.removed.iter().any(|p| p.id == income));
    assert_eq!(decide(&p, |s| s.first_hq_utility("hq")), 0);
}

#[test]
fn use_an_hq_success_to_open_the_unaffordable_remote() {
    let mut p = setup(json!({
        "runner":{"hand":["emergency_shutdown","diesel","diesel","diesel"]},
        "corp":{"hand":["hedge_fund"],"credits":1},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
            {"id":"remote1","ice":[{"id":"wall_of_thorns","rezzed":true}],
                "root":[{"id":"priority_requisition","faceup":true}]}]
    }));
    assert!(decide(&p, |s| s.hq_derez("hq", 2)) > 0);
    launch(&mut p, "hq");
    p.choose(|a| a.kind == "play" && a.id == id("emergency_shutdown").ok());
    settle(&mut p);
    assert!(!p.game.server("remote1").unwrap().ice[0].rezzed);
    assert!(p.game.server("rd").unwrap().ice[0].rezzed);
    let target = p.game.server("remote1").unwrap().root[0].uid;
    launch(&mut p, "remote1");
    assert!(scored(&p, target));
}

#[test]
fn a_shutdown_must_open_the_whole_scoring_route_and_leave_the_steal_fee() {
    for (cash, scored_agenda, win) in [(5, false, true), (4, false, false), (5, true, false)] {
        let scored_cards = if scored_agenda {
            vec!["project_atlas"]
        } else {
            vec![]
        };
        let mut p = setup(json!({
            "clicks":3, "rig":["corroder"],
            "runner":{"credits":cash,"hand":["emergency_shutdown","diesel","diesel"]},
            "corp":{"credits":12,"scored":scored_cards,"hand":["hedge_fund"]},
            "servers":[{"id":"rd","ice":[{"id":"wall_of_thorns","rezzed":true}]},
                {"id":"remote1","ice":[{"id":"ice_wall","rezzed":true},{"id":"archer","rezzed":true}],
                 "root":[{"id":"napd_contract","faceup":true}]}]
        }));
        p.game.runner.points = p.game.goal - 2;
        if win {
            assert_eq!(act(&mut p).server.as_deref(), Some("hq"));
        } else {
            launch(&mut p, "hq");
        }
        let bid = decide(&p, |s| {
            let event = s
                .view
                .offers
                .iter()
                .find(|a| a.id == id("emergency_shutdown").ok())
                .unwrap();
            s.derez_target(Some(event)).unwrap().0
        });
        assert_eq!(
            bid > 72,
            win,
            "cash={cash} scored={scored_agenda} bid={bid}"
        );
        if win {
            assert_eq!(act(&mut p).id, id("emergency_shutdown").ok());
            assert!(!p.game.server("remote1").unwrap().ice[1].rezzed);
            let target = p.game.server("remote1").unwrap().root[0].uid;
            assert_eq!(act(&mut p).server.as_deref(), Some("remote1"));
            assert!(scored(&p, target));
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn a_corp_score_offers_a_free_stack_search_without_a_named_focus() {
    let mut p = setup(json!({
        "rig":["reboot_logos"],
        "runner":{"deck":["corroder"]},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
            {"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]}]
    }));
    p.game.side = trace7_rules::Side::Corp;
    p.game.active = p.game.side;
    p.game.phase = trace7_rules::Phase::Response;
    let source = p.game.server("remote1").unwrap().root[0].uid;
    p.apply(Action::Score(source));
    settle(&mut p);
    assert!(
        p.game
            .runner
            .hand
            .iter()
            .any(|p| Some(p.id) == id("corroder").ok())
    );
}

#[test]
fn exchange_the_stolen_card_only_for_a_better_score() {
    for (offered, stolen) in [
        ("priority_requisition", "project_atlas"),
        ("project_atlas", "priority_requisition"),
    ] {
        let mut p = setup(json!({
            "rig":["turntable"],"corp":{"scored":[offered],"hand":[stolen]}
        }));
        launch(&mut p, "hq");
        assert_eq!(p.game.runner.points, 3);
        assert_eq!(p.game.corp.points, 2);
    }
}

#[test]
fn pay_for_an_access_encounter_only_with_a_valuable_target() {
    for valuable in [false, true] {
        let mut p = setup(json!({
            "corp":{"credits":5,"hand":["archangel"]},
            "rig":if valuable{vec!["magnum_opus"]}else{vec![]}
        }));
        p.apply(Action::Run("hq".into()));
        for _ in 0..20 {
            if p.game.side == Runner {
                p.step();
            } else if p.game.actions().contains(&Action::Continue) {
                p.pass();
            } else {
                break;
            }
        }
        assert_eq!(p.game.side, trace7_rules::Side::Corp);
        let mut corp = Pilot::new(p.game);
        assert_eq!(corp.step().answer, Some(valuable));
        assert_eq!(corp.game.corp.credits, if valuable { 2 } else { 5 });
    }
}

#[test]
fn a_delayed_funded_run_prefers_a_stable_open_central() {
    let mut p = setup(json!({
        "runner":{"hand":["reboot_calling_card","diesel","diesel","diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
            {"id":"remote1","root":[{"id":"priority_requisition","faceup":true}]}]
    }));
    let card = id("reboot_calling_card").unwrap();
    assert!(decide(&p, |s| s.engine_install(card, definition(card).unwrap(), 0)) > 0);
    p.choose(|a| a.kind == "play" && a.id == Some(card));
    settle(&mut p);
    let uid = p
        .game
        .uid(p.game.rig.iter().find(|p| p.id == card).unwrap().uid);
    assert_eq!(p.memory.runs.marked(&uid), Some("rd"));
}

// rebootRig:29
#[test]
fn a_three_click_payout_uses_the_live_power_for_both_draws_and_cost() {
    for power in [4, 2] {
        let mut p = setup(
            json!({"clicks":3,"runner":{"credits":0},"rig":[{"id":"reboot_cartographer","counters":{"power":power}}]}),
        );
        let quote = decide(&p, |x| {
            let a = x
                .view
                .offers
                .iter()
                .find(|a| a.kind == "ability" && a.id == id("reboot_cartographer").ok())
                .unwrap();
            let pay = x.paid_draw(a).unwrap();
            (
                x.clicks - pay.clicks,
                x.credits + pay.credits - pay.cost,
                x.view.runner.hand_size as i64 + pay.draw,
            )
        });
        assert_eq!(quote, (0, 6 - power, power));
        finish_turn(&mut p);
        assert_eq!(p.game.runner.hand.len() as i64, power);
        assert_eq!(i64::from(p.game.runner.credits), 6 - power);
    }
}

// rebootRig:56
#[test]
fn a_salvaged_program_grants_access_from_its_installed_reverse() {
    let mut p = setup(
        json!({"clicks":1,"runner":{"identity":"reboot_sonia_nahar_steadfast_salvager","discard":["reboot_hype"]}}),
    );
    let uid = p.game.runner.discard[0].uid;
    finish_turn(&mut p);
    let installed = p.game.rig.iter().find(|c| c.uid == uid).unwrap();
    assert_eq!(installed.id.name(), "reboot_hope");
    assert_eq!(decide(&p, |x| x.installed_multiaccess(true, false)), 1);
}

// rebootRig:66
#[test]
fn a_third_central_success_requires_one_cover_card() {
    let mut p = setup(json!({"runner":{"identity":"reboot_the_horde_defiant_disenfrancistos"}}));
    p.game.runner.identity.power = 2;
    assert!(decide(&p, |x| x.run("rd", 0)) < 0);
    assert!(!decide(&p, |x| x.damage_at_success("archives", 0)));
    for power in [3, 4, 5] {
        p.game.runner.identity.power = power;
        assert!(!decide(&p, |x| x.damage_at_success("hq", 0)));
    }
    p.game.runner.identity.power = 2;
    let cover = p.game.runner.deck.remove(0);
    p.game.runner.hand.push(cover);
    assert!(decide(&p, |x| x.run("rd", 0)) > 0);
    p.game.this_turn.successful.push("hq".to_string());
    assert!(!decide(&p, |x| x.damage_at_success("rd", 0)));
}

// rebootRig:78
#[test]
fn no_install_can_safely_spend_the_last_cover_or_leave_a_negative_limit() {
    for tool in [
        "reboot_lab_rat",
        "reboot_gyrodrive_soles",
        "reboot_synaptic_remodulator",
        "reboot_brain_cage",
    ] {
        let mut p = setup(json!({"clicks":1,"runner":{"hand":[tool]}}));
        let uid = p.game.runner.hand[0].uid;
        p.game.runner.core = 1;
        finish_turn(&mut p);
        assert!(p.game.runner.hand.iter().any(|c| c.uid == uid), "{tool}");
    }
}

// rebootRig:89
#[test]
fn reserve_the_live_installer_price_and_a_matching_break() {
    for tool in ["savoir_faire", "reboot_savoir_faire"] {
        let mut p = setup(
            json!({"clicks":1,"runner":{"credits":4,"hand":["mimic","corroder"]},"rig":[tool],
            "servers":[{"id":"rd","ice":["ice_wall"]}]}),
        );
        let uid = p.game.runner.hand[1].uid;
        launch(&mut p, "rd");
        let cheaper = tool == "reboot_savoir_faire";
        assert_eq!(successful(&p, "rd"), usize::from(cheaper), "{tool}");
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), cheaper);
        assert_eq!(p.game.runner.hand.iter().any(|c| c.uid == uid), !cheaper);
    }
}

// rebootRig:105
#[test]
fn remove_each_visible_archive_hazard_before_claiming_the_remaining_agenda() {
    let mut p = setup(json!({"rig":["reboot_archives_interface"],
        "corp":{"discard":["shock","shock","shock","project_beale"]}}));
    for c in &mut p.game.corp.discard {
        c.faceup = true;
    }
    let traps: Vec<_> = p.game.corp.discard.iter().take(3).map(|p| p.uid).collect();
    let agenda = p.game.corp.discard[3].uid;
    launch(&mut p, "archives");
    assert!(scored(&p, agenda));
    assert!(
        traps
            .iter()
            .all(|uid| p.game.corp.removed.iter().any(|c| c.uid == *uid))
    );
}

// rebootRig:116
#[test]
fn strengthen_the_fixed_breaker_that_crosses_a_visible_threshold() {
    for tool in ["the_personal_touch", "reboot_the_personal_touch"] {
        let mut p = setup(
            json!({"rig":["corroder","mimic"],"runner":{"hand":[tool]},"servers":[{"id":"hq","ice":["hunter"]}]}),
        );
        let uid = p.game.runner.hand[0].uid;
        let killer = p.game.rig[1].uid;
        let ice = p.game.server("hq").unwrap().ice[0].uid;
        p.choose(|a| a.kind == "play" && a.id == id(tool).ok());
        settle(&mut p);
        assert_eq!(p.game.piece(uid).unwrap().host, Some(killer), "{tool}");
        assert_eq!(
            strength(&p.game, killer).unwrap(),
            strength(&p.game, ice).unwrap()
        );
    }
}

// rebootRig:128
#[test]
fn a_free_install_is_worth_replacing_an_empty_breach_but_never_a_known_steal() {
    for known in [true, false] {
        let discard = if known {
            vec![json!({"id":"project_beale","faceup":true})]
        } else {
            vec![]
        };
        let mut p = setup(json!({"runner":{"hand":["hades_shard"]},"corp":{"discard":discard}}));
        let uid = p.game.runner.hand[0].uid;
        launch(&mut p, "archives");
        assert_eq!(p.game.runner.hand.iter().any(|c| c.uid == uid), known);
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), !known);
        assert_eq!(p.game.runner.points, if known { 2 } else { 0 });
    }
}

// rebootRig:138
#[test]
fn convert_a_zero_point_asset_and_keep_the_actual_agenda() {
    let mut p = setup(
        json!({"clicks":1,"rig":["data_dealer"],"runner":{"credits":0,"scored":["project_beale"],"hand":["fan_site"]}}),
    );
    let mut zero = p.game.runner.hand.pop().unwrap();
    zero.faceup = true;
    zero.score_value = Some(0);
    p.game.runner.scored.push(zero);
    let agenda = p.game.runner.scored[0].uid;
    let points = p.game.runner.points;
    finish_turn(&mut p);
    assert_eq!(p.game.runner.credits, 9);
    assert_eq!(p.game.runner.points, points);
    assert_eq!(p.game.runner.scored.len(), 1);
    assert!(scored(&p, agenda));
}

#[test]
fn ordinary_income_is_not_worth_selling_scoring_progress() {
    for practice in [false, true] {
        let mut p = setup(json!({"clicks":1,"rig":["data_dealer"],
            "runner":{"credits":0,"scored":["project_beale"]}}));
        p.practice = practice;
        let dealer = |a: &Offer| a.kind == "ability" && a.id == id("data_dealer").ok();
        assert!(p.observe().offers.iter().any(dealer));
        assert!(!dealer(&p.pick()));
    }
}

#[test]
fn forfeit_the_copy_with_no_effective_points_even_when_the_titles_match() {
    for practice in [false, true] {
        let mut p = setup(json!({"clicks":1,"rig":["data_dealer"],
            "runner":{"credits":0,"scored":["project_beale","project_beale"]}}));
        p.practice = practice;
        let worth_two = p.game.runner.scored[0].uid;
        p.game.runner.scored[1].score_value = Some(0);
        p.game.runner.points = 2;
        finish_turn(&mut p);
        assert_eq!(p.game.runner.credits, 9);
        assert_eq!(p.game.runner.points, 2);
        assert!(scored(&p, worth_two));
    }
}

// rebootRig:154
#[test]
fn an_encounter_heap_install_opens_the_guarded_central() {
    let mut p = setup(
        json!({"runner":{"credits":3,"discard":["mimic","corroder"]},"rig":["reboot_clone_chip"],
        "servers":[{"id":"rd","ice":["ice_wall"]}]}),
    );
    let breaker = p.game.runner.discard[1].uid;
    launch(&mut p, "rd");
    assert!(p.game.rig.iter().any(|c| c.uid == breaker));
    assert_eq!(successful(&p, "rd"), 1);
}

// rebootRig:166
#[test]
fn forecast_encounter_only_modifiers_once_and_respect_cannot_lower() {
    let mut p = setup(
        json!({"rig":["ice_carver","mimic"],"servers":[{"id":"rd","ice":["hunter"]},{"id":"hq","ice":["lotus_field"]}]}),
    );
    let protected = p.game.server("hq").unwrap().ice[0].uid;
    let quoted = |p: &Pilot, site: &str| {
        decide(p, |x| {
            let ice = &x.view.servers.iter().find(|s| s.id == site).unwrap().ice[0];
            x.encounter_strength(ice)
        })
    };
    assert_eq!(quoted(&p, "rd"), 3);
    assert_eq!(
        quoted(&p, "hq"),
        i64::from(strength(&p.game, protected).unwrap())
    );
    p.apply(Action::Run("rd".to_owned()));
    let mut checked = false;
    for _ in 0..80 {
        if p.game.phase == Phase::Action || p.game.is_finished() {
            break;
        }
        if p.game.side == Runner {
            if p.observe()
                .run
                .as_ref()
                .is_some_and(|r| r.phase == "encounter-ice")
            {
                assert_eq!(quoted(&p, "rd"), 3);
                checked = true;
            }
            p.step();
        } else {
            p.pass()
        }
    }
    assert!(checked);
}

// rebootRig:189
#[test]
fn extra_capacity_can_cover_a_temporary_hand_limit_penalty() {
    let mut p = setup(
        json!({"clicks":1,"rig":["reboot_brain_cage"],"runner":{"credits":3,"hand":["easy_mark","femme_fatale","femme_fatale","femme_fatale","reboot_lab_rat"]}}),
    );
    // The hardware entered play before the fixture filled the grip.
    p.game.runner.core = 1;
    let uid = p.game.runner.hand[4].uid;
    finish_turn(&mut p);
    assert!(p.game.rig.iter().any(|c| c.uid == uid));
    assert_eq!(p.observe().runner.limit, 3);
}

#[test]
fn preserve_and_use_link_strength_when_it_saves_a_pump() {
    let mut p = setup(json!({
        "runner":{"identity":"sunny_lebeau_security_specialist","credits":6,
                  "hand":["security_chip","diesel","diesel","diesel"]},
        "corp":{"hand":["project_atlas"]},
        "servers":[{"id":"hq","ice":[{"id":"enigma","rezzed":true}]}],
        "rig":["gs_striker_m1"]
    }));
    let chip = id("security_chip").unwrap();
    decide(&p, |s| {
        let play = s.view.offers.iter().find(|a| a.id == Some(chip)).unwrap();
        assert!(s.play(play) > 50);
        assert!(s.discard_from_grip(play) <= 140);
    });
    p.choose(|a| a.kind == "play" && a.id == Some(chip));
    settle(&mut p);
    launch(&mut p, "hq");
    assert!(p.game.runner.discard.iter().any(|q| q.id == chip));
    assert!(!p.game.runner.scored.is_empty());
    assert_eq!(p.game.runner.credits, 4);
}

#[test]
fn trace_income_has_an_outlet_when_the_runner_initiates_a_bypass() {
    for nexus in [false, true] {
        let rig = if nexus {
            vec!["security_nexus"]
        } else {
            vec![]
        };
        let mut p = setup(json!({
            "runner":{"identity":"sunny_lebeau_security_specialist","credits":8,
                      "hand":["power_tap","diesel","diesel","diesel"]},
            "rig":rig
        }));
        let tap = id("power_tap").unwrap();
        let floor = decide(&p, |s| {
            let play = s.view.offers.iter().find(|a| a.id == Some(tap)).unwrap();
            assert_eq!(s.play(play) > 50, nexus);
            assert_eq!(s.discard_from_grip(play) <= 140, nexus);
            s.trace_floor(5)
        });
        if nexus {
            p.choose(|a| a.kind == "play" && a.id == Some(tap));
            settle(&mut p);
            assert_eq!(decide(&p, |s| s.trace_floor(5)), floor - 1);
        }
    }
}

#[test]
fn value_a_basic_draw_upgrade_only_with_a_stack_to_use_it() {
    for (card, extra, income) in [
        ("symmetrical_visage", 0, 1),
        ("laguna_velasco_district", 1, 0),
    ] {
        let mut p = setup(json!({
            "runner":{"credits":14,"hand":[card,"diesel","diesel"],
                      "deck":vec!["corroder";20]}
        }));
        let item = id(card).unwrap();
        let price = decide(&p, |s| {
            let play = s.view.offers.iter().find(|a| a.id == Some(item)).unwrap();
            assert!(s.play(play) > 50);
            assert!(s.discard_from_grip(play) <= 140);
            cost(play)
        });
        let mut depleted = p.observe();
        depleted.runner.deck = 0;
        let s = Seat::new(&depleted, &p.memory, p.context());
        assert_eq!(s.engine_install(item, definition(item).unwrap(), price), 0);
        p.choose(|a| a.kind == "play" && a.id == Some(item));
        settle(&mut p);
        p.choose(|a| a.kind == "draw");
        settle(&mut p);
        assert_eq!(p.game.runner.hand.len(), 3 + extra);
        assert_eq!(i64::from(p.game.runner.credits), 14 - price + income);
    }
}

#[test]
fn choose_the_attachment_host_that_avoids_a_pump() {
    let mut p = setup(json!({
        "runner":{"credits":10,"hand":["the_personal_touch","diesel","diesel","diesel"]},
        "corp":{"hand":["project_atlas"]},
        "servers":[{"id":"hq","ice":[{"id":"enigma","rezzed":true}]}],
        "rig":["corroder","gs_striker_m1"]
    }));
    let item = id("the_personal_touch").unwrap();
    decide(&p, |s| {
        let play = s.view.offers.iter().find(|a| a.id == Some(item)).unwrap();
        assert!(s.play(play) > 50);
    });
    p.choose(|a| a.kind == "play" && a.id == Some(item));
    settle(&mut p);
    let tool = p
        .game
        .rig
        .iter()
        .find(|q| Some(q.id) == id("gs_striker_m1").ok())
        .unwrap();
    assert_eq!(
        p.game.rig.iter().find(|q| q.id == item).unwrap().host,
        Some(tool.uid)
    );
}

#[test]
fn recover_a_profitable_hq_transfer_over_an_unusable_virus() {
    let mut p = setup(json!({
        "runner":{"credits":8,"hand":["deja_vu","surfer","surfer","surfer"],
            "discard":["parasite","account_siphon"]},
        "corp":{"credits":7, "hand":["hedge_fund"]}
    }));
    p.opponent = List::from([(id("hedge_fund").unwrap(), 3)]);
    let source = id("deja_vu").unwrap();
    let target = id("account_siphon").unwrap();
    decide(&p, |s| {
        let play = s.view.offers.iter().find(|a| a.id == Some(source)).unwrap();
        assert!(s.play(play) > 0);
    });
    p.choose(|a| a.kind == "play" && a.id == Some(source));
    settle(&mut p);
    assert!(p.game.runner.hand.iter().any(|q| q.id == target));
}
