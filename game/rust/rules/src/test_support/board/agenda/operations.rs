//! Paid operation regressions on a board with advanced cards and prior Runner interference.
use super::{Board, Value, amount, answer, finish_turn, installed, json, pick, table};

fn play_with(print: &str, change: impl FnOnce(&mut Value)) -> Board {
    let mut p = table(json!([
        {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}],"ice":["enigma"]},
        {"id":"remote2","root":["pad_campaign"],"ice":[{"id":"ice_wall","counters":{"advancement":1}}]}
    ]));
    p["runner"]["scored"] = json!(["offworld_office"]);
    p["corp"]["identity"] = "nisei_division_the_next_generation".into();
    change(&mut p);
    p["corp"]["hand"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!(print));
    let mut b = Board::open(p);
    let g = &mut b.game;
    g.successful_last_turn = true;
    g.ran_last_turn = true;
    g.failed_run = g.serial.checked_sub(1);
    g.stolen_last_turn = true;
    g.last_stolen_points = 2;
    g.interference_last_turn = true;
    g.runner_state.installed_resource = g.serial.checked_sub(1);
    g.runner_state.access_trash = g.serial.checked_sub(1);
    if matches!(print, "myoshu" | "neurospike") {
        b.kind("score");
    }
    b.choose(|a| a["kind"] == "play" && a["id"] == print);
    b
}

fn play(print: &str) -> Board {
    play_with(print, |_| {})
}

#[test]
fn conditional_operation_payouts_use_both_accounts_the_prior_turn_and_rezzed_cards() {
    for (print, net) in [
        ("successful_demonstration", 5),
        ("stock_buy_back", 2),
        ("sweeps_week", 4),
        ("diversified_portfolio", 1),
        ("mass_commercialization", 4),
        ("peak_efficiency", 1),
        ("your_digital_life", 1),
        ("restructure", 5),
        ("armed_asset_protection", 3),
        ("subliminal_messaging", 1),
        ("green_level_clearance", 2),
        ("violet_level_clearance", 3),
        ("medical_research_fundraiser", 5),
        ("market_forces", 6),
        ("vulture_fund", 7),
    ] {
        let b = play(print);
        assert_eq!(b.game.corp.credits, 20 + net, "{print}");
        match print {
            "medical_research_fundraiser" => assert_eq!(b.game.runner.credits, 15),
            "market_forces" => assert_eq!(b.game.runner.credits, 6),
            "subliminal_messaging" => assert_eq!(b.game.corp.clicks, 3),
            "vulture_fund" => assert_eq!(b.game.bad_pub, 1),
            "violet_level_clearance" => assert_eq!(b.game.corp.hand.len(), 7),
            _ => {}
        }
    }
    let bailout = play_with("too_big_to_fail", |p| p["corp"]["credits"] = 9.into());
    assert_eq!(bailout.game.corp.credits, 16);
    assert_eq!(bailout.game.bad_pub, 1);
    assert_eq!(play("economic_warfare").game.runner.credits, 8);
}

#[test]
fn operations_change_the_right_draw_click_score_purge_and_removal_zones() {
    for (print, n) in [
        ("corporate_shuffle", 5),
        ("election_day", 5),
        ("anonymous_tip", 6),
    ] {
        assert_eq!(play(print).game.corp.hand.len(), n);
    }
    for print in ["biotic_labor", "nanomanagement"] {
        assert_eq!(play(print).game.corp.clicks, 4);
    }
    let g = play("game_changer").game;
    assert_eq!(g.corp.clicks, 3);
    assert_eq!(g.corp.removed[0].id.name(), "game_changer");
    let mut b = play("load_testing");
    finish_turn(&mut b);
    assert_eq!(b.game.runner.clicks, 3);
    assert_eq!(
        play("myoshu").game.corp.scored.last().unwrap().id.name(),
        "myoshu"
    );
    let purge = play_with("cyberdex_trial", |p| {
        p["rig"] = json!([{"id":"leech","counters":{"virus":3}}])
    });
    assert_eq!(purge.game.rig[0].virus, 0);
}

#[test]
fn operation_damage_and_the_choice_to_pay_instead_of_taking_a_tag() {
    for (print, n) in [
        ("traffic_accident", 2),
        ("scorched_earth", 4),
        ("boom", 7),
        ("neural_emp", 1),
        ("high_profile_target", 4),
    ] {
        let b = play_with(print, |p| {
            p["runner"]["hand"] = json!(vec!["sure_gamble"; 8])
        });
        assert_eq!(b.game.runner.hand.len(), 8 - n, "{print}");
    }
    assert_eq!(play("distributed_tracing").game.runner.tags, 3);
    assert_eq!(play("big_brother").game.runner.tags, 4);
    for pay in [false, true] {
        let mut b = play("public_trail");
        answer(&mut b, !pay);
        assert_eq!(b.game.runner.tags, if pay { 2 } else { 3 });
        assert_eq!(b.game.runner.credits, if pay { 4 } else { 12 });
    }
}

fn contest(b: &mut Board, corp: i16, runner: i16) {
    amount(b, corp);
    amount(b, runner);
}

#[test]
fn operation_traces_apply_the_correct_margin_damage_or_penalty_for_failure() {
    for (print, added) in [
        ("hard_hitting_news", 4),
        ("sea_source", 1),
        ("midseason_replacements", 7),
        ("threat_level_alpha", 2),
    ] {
        let mut win = play(print);
        let mut loss = win.reopen();
        contest(&mut win, 2, 0);
        contest(&mut loss, 2, 8);
        assert_eq!(win.game.runner.tags, 2 + added, "{print}");
        assert_eq!(loss.game.runner.tags, 2, "{print}");
    }
    let mut punitive = play("punitive_counterstrike");
    contest(&mut punitive, 0, 0);
    assert_eq!(punitive.game.runner.hand.len(), 3);
    for print in [
        "invasion_of_privacy",
        "hellion_alpha_test",
        "hellion_beta_test",
    ] {
        let mut b = play(print);
        contest(&mut b, 0, 2);
        assert_eq!(b.game.bad_pub, 1, "{print}");
        assert_eq!(b.game.rig.len(), 3);
    }
}

#[test]
fn operation_placement_can_advance_a_card_recover_an_agenda_or_install_on_rd() {
    let mut b = play("flood_the_market");
    pick(&mut b, "ice_wall");
    assert_eq!(installed(&b, "ice_wall").unwrap().advancement, 3);
    let mut b = play("interns");
    pick(&mut b, "hostile_takeover");
    pick(&mut b, "new");
    assert!(installed(&b, "hostile_takeover").is_some());
    let mut b = play("top_down_solutions");
    for choice in ["ice_wall", "rd", "decline"] {
        pick(&mut b, choice);
    }
    assert_eq!(b.game.corp.hand.len(), 4);
    assert_eq!(b.game.server("rd").unwrap().ice[0].id.name(), "ice_wall");
}

#[test]
fn operation_subtypes_govern_action_costs_and_terminal_resolution() {
    assert_eq!(play("government_subsidy").game.corp.credits, 25);
    assert_eq!(play("beanstalk_royalties").game.corp.credits, 23);
    let b = play("blue_level_clearance");
    assert_eq!(b.game.corp.credits, 23);
    assert_eq!(b.game.corp.hand.len(), 5);
    assert_eq!(b.game.corp.clicks, 1);
    let b = play("ipo");
    assert_eq!(b.game.corp.credits, 25);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["kind"] == "credit" && b.game.active == crate::Side::Corp)
    );
}

#[test]
fn scoring_and_operation_damage_honor_the_paid_tag_and_recent_points() {
    let b = play("backroom_machinations");
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.corp.points, 2);
    let b = play("end_of_the_line");
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(play("neurospike").game.runner.hand.len(), 3);
}

#[test]
fn archive_only_click_refund_and_removal_are_distinct_from_an_hq_play() {
    let b = play("petty_cash");
    assert_eq!(b.game.corp.credits, 22);
    assert_eq!(b.game.corp.clicks, 2);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["kind"] == "play" && a["id"] == "petty_cash")
    );
    let mut p = table(json!([]));
    p["corp"]["discard"] = json!(["petty_cash"]);
    let mut b = Board::open(p);
    b.choose(|a| a["kind"] == "play" && a["id"] == "petty_cash");
    assert_eq!(b.game.corp.credits, 23);
    assert_eq!(b.game.corp.clicks, 3);
    assert!(b.game.corp.discard.is_empty());
}

#[test]
fn elective_ice_install_preserves_operation_income_and_charges_for_depth() {
    for install in [true, false] {
        let mut b = play("lateral_growth");
        if install {
            pick(&mut b, "ice_wall");
            pick(&mut b, "remote1");
        }
        pick(&mut b, "decline");
        assert_eq!(b.game.corp.credits, if install { 21 } else { 22 });
        assert_eq!(
            b.game.server("remote1").unwrap().ice.len(),
            if install { 2 } else { 1 }
        );
    }
}

#[test]
fn paying_the_additional_tag_cost_precedes_unleash_even_when_firing_is_declined() {
    let mut b = play_with(
        "unleash",
        |p| p["servers"] = json!([{"id":"remote1","ice":[{"id":"ice_wall","rezzed":false},{"id":"enigma","rezzed":false}]}]),
    );
    pick(&mut b, "ice_wall");
    pick(&mut b, "decline");
    assert_eq!(b.game.runner.tags, 1);
    assert!(installed(&b, "ice_wall").unwrap().rezzed);
}

#[test]
fn operation_draws_can_install_the_agenda_through_political_dealings() {
    let mut b =
        play_with(
            "anonymous_tip",
            |p| {
                p["servers"] =
                    json!([{"id":"remote1","root":[{"id":"political_dealings","rezzed":true}]}])
            },
        );
    answer(&mut b, true);
    pick(&mut b, "new");
    assert_eq!(b.game.corp.hand.len(), 5);
    assert!(installed(&b, "hostile_takeover").is_some());
}

#[test]
fn a_synapse_install_during_tag_payment_is_already_eligible_for_the_operation() {
    let mut b = play_with("unleash", |p| {
        p["corp"]["identity"] = "synapse_global_faster_than_thought".into();
        p["corp"]["hand"] = json!(["tithe"]);
        p["servers"] = json!([{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]}]);
    });
    for target in ["tithe", "hq", "tithe", "decline"] {
        pick(&mut b, target);
    }
    assert_eq!(b.game.runner.tags, 1);
    assert!(installed(&b, "tithe").unwrap().rezzed);
    assert!(!installed(&b, "ice_wall").unwrap().rezzed);
}

#[test]
fn the_first_hypoxia_in_the_turn_is_the_only_one_boosted_by_brainchips() {
    let mut b = play_with("defective_brainchips", |p| {
        p["corp"]["hand"] = json!(["hypoxia", "hypoxia"])
    });
    for n in [2, 3] {
        b.choose(|a| a["kind"] == "play" && a["id"] == "hypoxia");
        assert_eq!(b.game.runner.core, n);
    }
    assert_eq!(b.game.runner.hand.len(), 2);
    if b.game.active == crate::Side::Corp {
        finish_turn(&mut b);
    }
    assert_eq!(b.game.runner.clicks, 2);
}

fn approach_access(b: &mut Board, site: &str) {
    b.run(site);
    for _ in 0..20 {
        if b.offers()
            .iter()
            .any(|a| a["access"] == "leave" || a["access"] == "steal")
        {
            return;
        }
        b.kind("continue");
    }
    panic!("No access at {site}");
}

#[test]
fn current_and_lockdown_steal_fees_apply_only_to_confirmed_steals() {
    for (print, fee) in [("predictive_algorithm", 2), ("napd_cordon", 8)] {
        let mut b = play_with(
            print,
            |p| p["servers"] = json!([{"id":"remote1","root":[{"id":"hostile_takeover","counters":{"advancement":2}}]}]),
        );
        finish_turn(&mut b);
        approach_access(&mut b, "remote1");
        for pay in [false, true] {
            let mut resumed = b.reopen();
            resumed.choose(|a| a["access"] == if pay { "steal" } else { "leave" });
            assert_eq!(resumed.game.runner.credits, 12 - if pay { fee } else { 0 });
            assert_eq!(resumed.game.runner.points, 2 + i16::from(pay));
            assert_eq!(
                resumed
                    .game
                    .corp
                    .discard
                    .iter()
                    .any(|p| p.id.name() == print),
                pay && print == "predictive_algorithm"
            );
        }
    }
}

#[test]
fn first_run_taxes_change_only_the_first_basic_run() {
    for click in [false, true] {
        let print = if click {
            "enhanced_login_protocol"
        } else {
            "service_outage"
        };
        let mut b = play_with(print, |p| p["servers"] = json!([]));
        finish_turn(&mut b);
        for n in 1..=2 {
            approach_access(&mut b, "rd");
            assert_eq!(b.game.runner.credits, if click { 12 } else { 11 });
            assert_eq!(b.game.runner.clicks, 4 - n - u8::from(click));
            b.choose(|a| a["access"] == "leave");
            b.until_action();
        }
    }
}

#[test]
fn no_target_warning_still_allows_an_operation_to_be_played_without_a_target() {
    for print in ["mitosis", "retribution"] {
        let mut p = table(json!([]));
        p["corp"]["hand"] = json!([print]);
        p["rig"] = json!([]);
        let mut b = Board::open(p);
        b.kind("credit");
        assert!(
            b.offers()
                .iter()
                .any(|a| a["id"] == print && a["playWarningMessage"]["key"].is_string())
        );
        b.card(print);
        assert!(b.game.corp.discard.iter().any(|p| p.id.name() == print));
        assert_eq!(b.game.corp.clicks, if print == "mitosis" { 0 } else { 1 });
    }
}
