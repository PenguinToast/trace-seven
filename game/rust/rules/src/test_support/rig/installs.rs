//! Cost, memory and hosting checks from tests/matches/rigModifiers.test.ts.
use super::*;
use crate::runner;

// :66
#[test]
fn a_recurring_install_source_pays_the_entire_second_program_with_an_empty_pool() {
    let mut p = position(json!([]), &["sahasrara", "corroder"], json!([]), &[]);
    p["runner"]["credits"] = cost("sahasrara").into();
    let mut b = Board::open(p);
    b.card("sahasrara");
    b.card("corroder");
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(installed(&b, "sahasrara").unwrap().credits, 0);
    assert!(installed(&b, "corroder").is_some());
}

// :89
#[test]
fn accepting_or_declining_a_host_applies_its_discount_and_memory_waiver_independently() {
    for host in ["baba_yaga", "dhegdheer", "leprechaun", "progenitor"] {
        let print = if host == "progenitor" {
            "cache"
        } else {
            "mimic"
        };
        let mut start = table(json!([host]), &[print], json!([]), &[]);
        let uid = installed(&start, host).unwrap().uid;
        let memory = runner::memory(&start.game);
        start.card(print);
        for attach in [true, false] {
            let mut b = start.reopen();
            if attach {
                b.card(host);
            } else {
                b.choose(|a| a["mode"] == "decline");
            }
            assert_eq!(
                installed(&b, print).unwrap().host,
                attach.then_some(uid),
                "{host}"
            );
            let increase = i16::from(!attach || host == "baba_yaga");
            assert_eq!(runner::memory(&b.game), memory + increase, "{host}");
            let discount = i16::from(attach && host == "dhegdheer");
            assert_eq!(b.game.runner.credits, 24 - cost(print) + discount, "{host}");
        }
    }
}

// :103
#[test]
fn a_purge_keeps_exactly_one_hosted_virus_counter() {
    let mut b = Board::open(corp(
        json!(["progenitor", {"id":"imp","counters":{"virus":2}}]),
        3,
    ));
    // The puzzle loader accepts only top-level placements. Finish the
    // pre-existing host relationship before the driver takes its checkpoint.
    let host = installed(&b, "progenitor").unwrap().uid;
    b.game.rig[1].host = Some(host);
    b.until_action();
    b.kind("purge");
    assert_eq!(installed(&b, "imp").unwrap().virus, 1);
}

// :110
#[test]
fn each_link_discount_changes_memory_only_when_the_runners_printed_link_is_high_enough() {
    for print in [
        "creeper",
        "crowbar",
        "spike",
        "shiv",
        "gs_sherman_m3",
        "gs_shrike_m2",
        "gs_striker_m1",
        "zu_13_key_master",
    ] {
        for linked in [true, false] {
            let mut p = position(json!([]), &[print], json!([]), &[]);
            if linked {
                p["runner"]["identity"] = "sunny_lebeau_security_specialist".into();
            }
            let mut b = Board::open(p);
            b.card(print);
            let memory = id(print).unwrap().card().memory.unwrap();
            assert_eq!(
                runner::memory(&b.game),
                if linked { 0 } else { memory },
                "{print}"
            );
            assert!(installed(&b, print).is_some(), "{print}");
        }
    }
}

// :120
#[test]
fn an_hq_success_unlocks_two_installs_and_cuts_the_breaker_price() {
    let hand = ["bug", "tapwrm", "carmen"];
    let mut b = table(json!([]), &hand, json!([]), &[]);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["id"] == "bug" || a["id"] == "tapwrm")
    );
    let mut full = b.reopen();
    full.card("carmen");
    b.run("hq");
    b.kind("continue");
    b.choose(|a| a["access"] == "leave");
    for print in hand {
        b.card(print);
    }
    assert_eq!(pile(&b.game.rig), hand);
    assert_eq!(b.game.runner.credits, full.game.runner.credits + 2);
}

// :131
#[test]
fn non_ai_strength_bonus_and_all_breaker_install_discount_use_distinct_counts() {
    let mut b = table(
        json!(["corroder", "eater"]),
        &["k2cp_turbine", "principia"],
        json!([]),
        &[],
    );
    let ordinary = strength(&b, "corroder");
    let ai = strength(&b, "eater");
    b.card("k2cp_turbine");
    assert_eq!(strength(&b, "corroder"), ordinary + 2);
    assert_eq!(strength(&b, "eater"), ai);
    let credits = b.game.runner.credits;
    b.card("principia");
    assert_eq!(b.game.runner.credits, credits - cost("principia") + 2);
}

// :144
#[test]
fn purging_before_scoring_clears_both_installed_this_turn_and_advancement_restrictions() {
    for print in ["clot", "chakana"] {
        let mut p = corp(json!([{"id":print,"counters":{"virus":3}}]), 4);
        p["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote1","root":[
                {"id":"project_atlas","installed":9,"counters":{"advancement":3}}
            ]}));
        let mut b = Board::open(p);
        b.kind("credit");
        assert!(!b.offers().iter().any(|a| a["kind"] == "score"), "{print}");
        b.kind("purge");
        b.kind("score");
        assert_eq!(b.game.corp.points, 2);
        assert_eq!(installed(&b, print).is_some(), print == "chakana");
    }
}

// :155
#[test]
fn a_designated_install_tax_follows_the_server_across_restore() {
    let mut p = corp(json!(["diwan"]), 1);
    p["corp"]["hand"] = json!(["ice_wall"]);
    let mut start = Board::open(p);
    let source = installed(&start, "diwan").unwrap().uid;
    start
        .game
        .runner_state
        .designated
        .push((source, "hq".to_owned()));
    for site in ["hq", "rd"] {
        let mut b = start.reopen();
        b.choose(|a| a["id"] == "ice_wall" && a["server"] == site);
        assert_eq!(b.game.corp.credits, if site == "hq" { 11 } else { 12 });
        assert_eq!(b.game.server(site).unwrap().ice[0].id.name(), "ice_wall");
    }
}

// :164
#[test]
fn hosted_and_passive_rez_cost_increases_stack_on_a_code_gate() {
    let mut b = table(
        json!(["cats_cradle", "rook"]),
        &[],
        json!([{"id":"yagura","rezzed":false}]),
        &[],
    );
    b.game.rig[1].host = Some(b.game.servers[0].ice[0].uid);
    b.run("hq");
    b.card("yagura");
    assert_eq!(b.game.corp.credits, 8);
    assert!(b.game.servers[0].ice[0].rezzed);
}

// :170
#[test]
fn origami_copies_multiply_each_others_hand_size_bonus() {
    let mut b = table(json!([]), &["origami", "origami"], json!([]), &[]);
    b.card("origami");
    assert_eq!(runner::hand_size(&b.game), 6);
    b.card("origami");
    assert_eq!(runner::hand_size(&b.game), 9);
}

// :192
#[test]
fn weakening_the_host_and_neighboring_ice_stops_at_the_server_boundary() {
    let mut p = position(
        json!([]),
        &["monkeywrench"],
        json!(["ice_wall", "wall_of_static"]),
        &[],
    );
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"rd","ice":["ice_wall"]}));
    let mut b = Board::open(p);
    b.card("monkeywrench");
    b.card("wall_of_static");
    let strengths = |site| {
        b.game
            .server(site)
            .unwrap()
            .ice
            .iter()
            .map(|p| run::strength(&b.game, p.uid).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(strengths("hq"), [0, 1]);
    assert_eq!(strengths("rd"), [1]);
}
