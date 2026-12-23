//! Listener effects after scoring, stealing, installing, and rezzing in rootsEvents.test.ts.
use super::*;
use super::{super::agenda::hold_agendas, actions::choose_remote};

#[test]
fn steal_effects_follow_the_accessed_copy_and_its_original_server() {
    for print in [
        "amani_senai",
        "amaze_amusements",
        "franchise_city",
        "perfect_recall",
        "phat_gioan_baotixita",
        "the_red_room",
        "tucana",
        "vera_ivanovna_shuyskaya",
    ] {
        let mut b = table();
        let root = live(
            &mut b,
            print,
            if print == "the_red_room" { "hq" } else { "new" },
        );
        let same = piece(&b, root).id.card().kind == trace7_catalog::Kind::Upgrade
            && print != "the_red_room";
        let server = site(&b, root);
        let agenda = install(&mut b, "project_atlas", if same { &server } else { "new" });
        install(&mut b, "cleaver", "");
        if print == "phat_gioan_baotixita" {
            edit(&mut b, root).power = 2;
        }
        attack(&mut b, agenda);
        if same {
            let handle = b.game.uid(agenda);
            during(&mut b, |a| a["card"] == handle);
        }
        during(&mut b, |a| a["access"] == "steal");
        match print {
            "amani_senai" | "vera_ivanovna_shuyskaya" | "tucana" => decline(&mut b, root),
            "phat_gioan_baotixita" => amount(&mut b, root, 1),
            _ => {}
        }
        finish(&mut b);
        let r = &b.game.runner;
        assert!(has(&r.scored, agenda), "{print}");
        assert_eq!(r.points, 2, "{print}");
        assert_eq!(
            r.tags,
            if print == "amaze_amusements" { 2 } else { 0 },
            "{print}"
        );
        assert_eq!(
            b.game.corp.points,
            if print == "franchise_city" { 1 } else { 0 },
            "{print}"
        );
        assert_eq!(
            r.hand.len(),
            if print == "phat_gioan_baotixita" {
                3
            } else {
                5
            },
            "{print}"
        );
        match print {
            "perfect_recall" => assert_eq!(piece(&b, root).power, 2),
            "the_red_room" => assert_eq!(piece(&b, root).power, 1),
            _ => {}
        }
    }
}

#[test]
fn score_reactions_resolve_after_priority_requisition_and_recover_the_selected_pad() {
    for print in [
        "perfect_recall",
        "djupstad_grid",
        "magistrate_revontulet",
        "the_red_room",
        "team_sponsorship",
        "the_powers_that_be",
    ] {
        let mut b = table();
        let root = live(
            &mut b,
            print,
            if print == "the_red_room" { "hq" } else { "new" },
        );
        let same = matches!(print, "djupstad_grid" | "perfect_recall");
        let server = site(&b, root);
        let agenda = install(
            &mut b,
            "priority_requisition",
            if same { &server } else { "new" },
        );
        let pad = archived(&mut b, "pad_campaign");
        edit(&mut b, agenda).advancement = 5;
        start(&mut b);
        let handle = b.game.uid(agenda);
        b.choose(|a| a["kind"] == "score" && a["card"] == handle);
        if matches!(
            b.game.prompt.map(|p| p.effect),
            Some(crate::Effect::Order(_))
        ) {
            b.choose(|a| a["card"] == handle);
        }
        let free = matches!(print, "team_sponsorship" | "the_powers_that_be");
        if free {
            select(&mut b, root, pad);
            choose_remote(&mut b);
        }
        finish(&mut b);
        assert_eq!(b.game.corp.points, 3, "{print}");
        assert_eq!(installed(&b, pad), free, "{print}");
        assert_eq!(has(&b.game.corp.discard, pad), !free, "{print}");
        match print {
            "perfect_recall" => assert_eq!(piece(&b, root).power, 2),
            "djupstad_grid" => assert_eq!(b.game.runner.core, 1),
            "the_red_room" => assert_eq!(piece(&b, root).power, 1),
            "magistrate_revontulet" => assert_eq!(b.game.runner.credits, 2),
            _ => {}
        }
    }
}

#[test]
fn oberth_doubles_only_the_first_advance_on_its_server() {
    let mut b = table();
    hold_agendas(&mut b, "project_atlas", 1, 0);
    let root = live(&mut b, "oberth_protocol", "new");
    let server = site(&b, root);
    let agenda = install(&mut b, "project_atlas", &server);
    start(&mut b);
    let handle = b.game.uid(agenda);
    for expected in [2, 3] {
        b.choose(|a| a["kind"] == "advance" && a["card"] == handle);
        assert_eq!(piece(&b, agenda).advancement, expected);
    }
}

#[test]
fn click_installs_reward_the_listeners_and_trash_server_diagnostics_for_ice() {
    for print in [
        "estelle_moon",
        "alix_t4lb07",
        "server_diagnostics",
        "turtlebacks",
    ] {
        let mut b = with_corp_card(print);
        let root = live(&mut b, print, "new");
        let card = hand(
            &mut b,
            if print == "server_diagnostics" {
                "ice_wall"
            } else {
                "pad_campaign"
            },
        );
        start(&mut b);
        let before = b.game.corp.credits;
        let handle = b.game.uid(card);
        b.choose(|a| a["server"] == "new" && a["card"] == handle);
        finish(&mut b);
        assert!(installed(&b, card), "{print}");
        match print {
            "estelle_moon" | "alix_t4lb07" => {
                assert_eq!(piece(&b, root).power, 1, "{print}");
                activate(&mut b, root);
                finish(&mut b);
                let c = &b.game.corp;
                assert!(has(&c.discard, root), "{print}");
                assert_eq!(
                    (c.credits, c.hand.len()),
                    (before + 2, if print == "estelle_moon" { 7 } else { 6 }),
                    "{print}"
                );
            }
            "turtlebacks" => assert_eq!(b.game.corp.credits, before + 1),
            _ => assert!(has(&b.game.corp.discard, root)),
        }
    }
}

#[test]
fn paying_to_rez_protecting_ice_triggers_income_or_charges_the_root() {
    for print in [
        "traffic_analyzer",
        "cybersand_harvester",
        "working_prototype",
        "lakshmi_smartfabrics",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let server = site(&b, root);
        let ice = install(&mut b, "ice_wall", &server);
        let before = piece(&b, root).power;
        attack(&mut b, root);
        let handle = b.game.uid(ice);
        during(&mut b, |a| a["kind"] == "rez" && a["card"] == handle);
        finish(&mut b);
        match print {
            "cybersand_harvester" => assert_eq!(piece(&b, root).credits, 2),
            "traffic_analyzer" => assert_eq!(b.game.corp.credits, 5),
            _ => assert_eq!(piece(&b, root).power, before + 1, "{print}"),
        }
    }
}

#[test]
fn indian_union_stock_exchange_rewards_its_own_rez_and_the_out_of_faction_operation() {
    let mut b = table();
    let root = install(&mut b, "indian_union_stock_exchange", "new");
    let operation = hand(&mut b, "beanstalk_royalties");
    b.game.corp.credits = 20;
    start(&mut b);
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
    finish(&mut b);
    let credits = b.game.corp.credits;
    assert_eq!(credits, 21 - piece(&b, root).id.card().cost.unwrap());
    let handle = b.game.uid(operation);
    b.choose(|a| a["kind"] == "play" && a["card"] == handle);
    finish(&mut b);
    assert_eq!(b.game.corp.credits, credits + 4);
}
