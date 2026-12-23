//! Persistent effects and root visibility from tests/matches/rootsPassive.test.ts.
use super::*;

#[test]
fn advancing_facedown_assets_keeps_their_identity_private() {
    for print in [
        "aggressive_secretary",
        "allele_repression",
        "cerebral_overwriter",
        "charlotte_cacador",
        "chekist_scion",
        "clearinghouse",
        "contract_killer",
        "drago_ivanov",
        "expose",
        "false_flag",
        "gene_splicer",
        "ghost_branch",
        "grndl_refinery",
        "haas_arcology_ai",
        "idiosyncresis",
        "neurostasis",
        "ngo_front",
        "plan_b",
        "project_junebug",
        "reversed_accounts",
        "ronin",
        "shattered_remains",
        "test_ground",
        "thomas_haas",
        "toshiyuki_sakai",
        "ubiquitous_vig",
        "urtica_cipher",
    ] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        start(&mut b);
        let target = b.game.uid(root);
        let advance = |a: &Value| a["kind"] == "advance" && a["card"] == target;
        assert!(b.offers().iter().any(advance), "{print}");
        b.choose(advance);
        finish(&mut b);
        let p = piece(&b, root);
        assert_eq!(
            (p.advancement, b.game.corp.clicks, b.game.corp.credits),
            (1, 2, 4),
            "{print}"
        );
        assert!(!p.rezzed);
        let hidden = crate::view::view(&b.game, Runner, &b.game.actions()).to_string();
        assert!(
            !hidden.contains(p.id.card().title.as_str())
                && !hidden.contains(&format!("\"{print}\"")),
            "{print}"
        );
        if print == "haas_arcology_ai" {
            b.choose(|a| a["kind"] == "rez" && a["card"] == target);
            finish(&mut b);
            assert!(!b.offers().iter().any(advance));
        }
    }
}

#[test]
fn rd_reactions_belong_to_the_print_that_was_accessed() {
    for print in [
        "behold",
        "breached_dome",
        "byte",
        "esca",
        "honeyfarm",
        "news_team",
        "nightmare_archive",
        "shock",
        "snare",
        "space_camp",
        "pad_campaign",
    ] {
        let mut b = table();
        let root = top(&mut b, print);
        install(&mut b, "ice_wall", "hq");
        runner(&mut b);
        b.run("rd");
        match print {
            "behold" | "byte" | "snare" | "space_camp" => answer(&mut b, root, false),
            "news_team" | "nightmare_archive" => answer(&mut b, root, print == "news_team"),
            _ => {}
        }
        finish(&mut b);
        assert_eq!(b.accesses, ["rd"], "{print}");
        if print == "news_team" {
            assert_eq!(b.game.runner.tags, 2);
        }
        if print == "nightmare_archive" {
            assert_eq!(b.game.runner.core, 1);
        }
    }
}

#[test]
fn active_roots_adjust_only_the_affected_turn_and_discard_limit() {
    for (print, side, clicks, size) in [
        ("chairman_hiro", Runner, 4, 3),
        ("victoria_jenkins", Runner, 3, 5),
        ("director_haas", Corp, 4, 5),
        ("cybernetics_court", Corp, 3, 9),
        ("mental_health_clinic", Runner, 4, 6),
        ("dr_vientiane_keeling", Runner, 4, 4),
    ] {
        let mut b = table();
        live(&mut b, print, "new");
        if side == Runner {
            runner(&mut b);
        } else {
            start(&mut b);
        }
        assert_eq!(b.game.player(side).clicks, clicks, "{print}");
        assert_eq!(b.game.hand_limit(side), size, "{print}");
        let count = b.game.player(side).hand.len();
        for _ in 0..clicks {
            b.kind("credit");
        }
        b.kind("end-turn");
        assert_eq!(b.game.phase == Phase::Discard, count > size, "{print}");
        if count > size {
            assert_eq!(b.game.side, side);
        }
    }
}

#[test]
fn jeeves_returns_a_click_only_on_the_third_credit_action() {
    let mut b = with_corp_card("jeeves_model_bioroids");
    live(&mut b, "jeeves_model_bioroids", "new");
    start(&mut b);
    for left in [2, 1, 1, 0] {
        b.kind("credit");
        assert_eq!(b.game.corp.clicks, left);
    }
    assert_eq!(b.game.corp.credits, 9);
}

fn play(b: &mut Board, uid: Uid) {
    let handle = b.game.uid(uid);
    b.choose(|a| a["card"] == handle);
}

#[test]
fn genetics_pavilion_caps_diesel_at_two_draws() {
    let mut b = table();
    let event = hand(&mut b, "diesel");
    live(&mut b, "genetics_pavilion", "new");
    runner(&mut b);
    play(&mut b, event);
    finish(&mut b);
    assert_eq!(b.game.runner.hand.len(), 7);
}

#[test]
fn student_loans_surcharges_a_second_copy_of_sure_gamble() {
    let mut b = table();
    let event = hand(&mut b, "sure_gamble");
    live(&mut b, "student_loans", "new");
    super::super::identity::discard(&mut b, "sure_gamble");
    b.game.runner.credits = 7;
    runner(&mut b);
    play(&mut b, event);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, event));
    assert_eq!(b.game.runner.credits, 9);
}

#[test]
fn synchrocyclotron_waives_only_the_first_double_surcharge() {
    let mut b = table();
    live(&mut b, "synchrocyclotron", "new");
    let first = hand(&mut b, "blue_level_clearance");
    let second = hand(&mut b, "blue_level_clearance");
    start(&mut b);
    play(&mut b, first);
    assert_eq!(b.game.corp.clicks, 2);
    play(&mut b, second);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn trashing_the_board_restores_the_stolen_agendas_value() {
    let mut b = table();
    let root = live(&mut b, "the_board", "new");
    let agenda = install(&mut b, "project_atlas", "new");
    b.game.runner.credits = 20;
    attack(&mut b, agenda);
    during(&mut b, |a| a["access"] == "steal");
    finish(&mut b);
    assert_eq!(b.game.runner.points, 1);
    b.run(&site(&b, root));
    during(&mut b, |a| a["access"] == "trash");
    finish(&mut b);
    assert_eq!(b.game.runner.points, 4);
}

#[test]
fn magistrate_taxes_a_steal_from_another_remote() {
    let mut b = table();
    let agenda = install(&mut b, "project_atlas", "new");
    live(&mut b, "magistrate_revontulet", "new");
    attack(&mut b, agenda);
    during(&mut b, |a| a["access"] == "steal");
    finish(&mut b);
    assert_eq!((b.game.runner.points, b.game.runner.credits), (2, 2));
}

#[test]
fn daily_quest_remains_unrezzable_during_an_ice_rez_window() {
    let mut b = table();
    let root = install(&mut b, "daily_quest", "new");
    let server = site(&b, root);
    let ice = install(&mut b, "ice_wall", &server);
    b.game.corp.credits = 20;
    b.hold(Corp, "approach-ice");
    attack(&mut b, root);
    through(&mut b, |b| b.offers().iter().any(|a| a["kind"] == "rez"));
    assert!(
        b.offers()
            .iter()
            .any(|a| a["kind"] == "rez" && a["card"] == b.game.uid(ice))
    );
    assert!(!b.offers().iter().any(|a| a["card"] == b.game.uid(root)));
    finish(&mut b);
    assert!(!piece(&b, root).rezzed);
}

#[test]
fn franchise_city_scores_before_the_runner_can_steal_from_rd() {
    let mut b = table();
    let agenda = top(&mut b, "project_atlas");
    let root = live(&mut b, "franchise_city", "new");
    runner(&mut b);
    b.run("rd");
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["access"] == "steal")
    });
    assert_eq!(b.game.corp.points, 1);
    assert!(has(&b.game.corp.scored, root));
    assert_eq!(b.game.accessed_card(), Some(agenda));
    b.choose(|a| a["access"] == "steal");
    finish(&mut b);
    assert_eq!(b.game.runner.points, 2);
}

#[test]
fn the_first_faction_trash_charges_storgotic_once_for_both_milled_copies() {
    let mut b = table();
    let tracker = live(&mut b, "storgotic_resonator", "new");
    let root = live(&mut b, "fractal_threat_matrix", "new");
    identity(&mut b, "rene_loup_arcemont_party_animal");
    let first = top(&mut b, "cleaver");
    let second = top(&mut b, "cleaver");
    let breaker = install(&mut b, "corroder", "");
    let server = site(&b, root);
    live(&mut b, "ice_wall", &server);
    attack(&mut b, root);
    let handle = b.game.uid(breaker);
    during(&mut b, |a| {
        a["card"] == handle && a["breakQuote"].is_object()
    });
    finish(&mut b);
    assert!(has(&b.game.runner.discard, first));
    assert!(has(&b.game.runner.discard, second));
    assert_eq!(piece(&b, tracker).power, 1);
}

#[test]
fn hostile_architecture_triggers_once_for_both_light_the_fire_trashes() {
    let mut b = table();
    let pad = install(&mut b, "pad_campaign", "new");
    let server = site(&b, pad);
    let grid = install(&mut b, "hokusai_grid", &server);
    live(&mut b, "hostile_architecture", "new");
    let fire = install(&mut b, "light_the_fire", "");
    runner(&mut b);
    activate(&mut b, fire);
    b.choose(|a| a["server"] == server || a["mode"] == server);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, pad));
    assert!(has(&b.game.corp.discard, grid));
    assert_eq!((b.game.runner.core, b.game.runner.hand.len()), (1, 2));
}
