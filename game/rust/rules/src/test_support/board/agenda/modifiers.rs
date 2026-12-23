//! Scoring and access modifiers in tests/matches/agendaModifiers.test.ts.
use super::{
    Board, Side, Value, amount, finish_turn, installed, json, pick, score, score_position, setup,
    table,
};
use crate::{Action, Phase};

use super::super::identity as legacy;
use super::access::{bids, observer, proceed, rd, run, runner, steal, until};

#[track_caller]
fn end(b: &mut Board) {
    let active = b.game.active;
    for _ in 0..12 {
        proceed(b);
        let menu = b.game.actions();
        if b.game.active != active {
            return;
        }
        if menu.contains(&Action::Credit) {
            b.kind("credit");
        } else if menu.contains(&Action::EndTurn) {
            b.kind("end-turn");
        } else {
            return;
        }
    }
    panic!("turn did not end");
}

fn steal_rd(print: &str, scored: &[&str]) -> Board {
    let mut p = rd(print);
    p["corp"]["scored"] = json!(scored);
    let mut b = run(p, "rd");
    steal(&mut b);
    b
}

#[test]
fn stolen_value_depends_on_the_agenda_and_its_owner() {
    for (print, points) in [
        ("global_food_initiative", 2),
        ("merger", 3),
        ("let_them_dream", 1),
    ] {
        let b = steal_rd(print, &[]);
        assert_eq!(b.game.runner.points, points, "{print}");
        assert_eq!(b.game.runner.scored[0].id.name(), print);
    }
}

#[test]
fn corp_can_shuffle_a_stolen_agenda_back_from_runner_score() {
    let mut b = steal_rd("15_minutes", &[]);
    let stolen = b.game.runner.scored[0].uid;
    finish_turn(&mut b);
    let handle = b.game.uid(stolen);
    b.choose(|a| a["card"] == handle);
    assert_eq!(b.game.runner.points, 0);
    assert!(b.game.corp.deck.iter().any(|p| p.uid == stolen));
}

fn advanced(print: &str, n: i16) -> Value {
    table(json!([{"id":"remote1","root":[{"id":print,"counters":{"advancement":n}}]}]))
}

fn can_score(b: &Board) -> bool {
    b.game
        .actions()
        .iter()
        .any(|a| matches!(a, Action::Score(_)))
}

#[test]
fn final_advance_unlocks_scoring_after_all_modifiers() {
    for (print, need) in [
        ("vanity_project", 6),
        ("freedom_of_information", 2),
        ("blood_in_the_water", 5),
        ("medical_breakthrough", 3),
        ("regulatory_capture", 2),
        ("ontological_dependence", 3),
    ] {
        let mut p = advanced(print, need - 1);
        p["runner"]["scored"] = json!(["medical_breakthrough"]);
        let mut b = Board::open(p);
        b.game.bad_pub = 5;
        b.game.runner.core = 1;
        assert!(!can_score(&b), "{print}");
        b.kind("advance");
        b.kind("score");
        assert_eq!(b.game.corp.scored[1].id.name(), print);
    }
}

#[test]
fn charged_steal_can_be_declined_without_debit() {
    for pay in [true, false] {
        let mut b = Board::open(observer(
            "utopia_fragment",
            advanced("hostile_takeover", 2)["servers"].take(),
        ));
        b.run("remote1");
        proceed(&mut b);
        b.choose(|a| a["access"] == if pay { "steal" } else { "leave" });
        assert_eq!(b.game.runner.credits, if pay { 8 } else { 12 });
        assert_eq!(b.game.runner.points, i16::from(pay));
    }
}

#[test]
fn discard_applies_both_reduced_and_enlarged_hand_limits() {
    let mut b = Board::open(observer("self_destruct_chips", json!([])));
    end(&mut b);
    b.card("sure_gamble");
    assert_eq!(b.game.runner.hand.len(), 4);
    let mut p = setup("remote_data_farm");
    p["corp"]["hand"] = json!(vec!["ice_wall"; 7]);
    let mut farm = score_position(p);
    end(&mut farm);
    assert_eq!(farm.game.active, Side::Runner);
    assert_eq!(farm.game.corp.hand.len(), 7);
}

#[test]
fn extra_click_starts_next_corp_turn() {
    let mut b = score("mandatory_upgrades");
    assert_eq!(b.game.corp.clicks, 3);
    finish_turn(&mut b);
    finish_turn(&mut b);
    assert_eq!(b.game.corp.clicks, 4);
}

#[test]
fn only_first_ice_install_is_free_on_an_occupied_server() {
    let mut p = setup("eden_fragment");
    p["corp"]["hand"] = json!(["ice_wall", "enigma"]);
    let mut b = score_position(p);
    for (print, bank) in [("ice_wall", 20), ("enigma", 17)] {
        b.choose(|a| a["id"] == print && a["server"] == "hq");
        pick(&mut b, "decline");
        assert_eq!(b.game.corp.credits, bank);
    }
}

fn approach_rez(b: &mut Board, server: &str, print: &str) {
    b.run(server);
    let rez = |a: &Value| a["kind"] == "rez" && a["id"] == print;
    until(b, rez);
}

#[test]
fn excess_advancement_discounts_ice_rez() {
    let mut p = advanced("braintrust", 7);
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"hq","ice":[{"id":"enigma","rezzed":false}]}));
    let mut b = Board::open(p);
    b.kind("score");
    finish_turn(&mut b);
    let before = b.game.corp.credits;
    approach_rez(&mut b, "hq", "enigma");
    assert!(installed(&b, "enigma").unwrap().rezzed);
    assert_eq!(b.game.corp.credits, before - 1);
}

fn trace(b: &mut Board, bid: i16) {
    proceed(b);
    bids(b, 0, bid);
}

#[test]
fn tracer_bonus_increases_ice_strength_and_trace_base() {
    let mut b = Board::open(observer(
        "improved_tracers",
        json!([{"id":"hq","ice":["hunter"]}]),
    ));
    let hunter = installed(&b, "hunter").unwrap();
    assert_eq!(crate::run::strength(&b.game, hunter.uid), Some(5));
    b.run("hq");
    trace(&mut b, 2);
    assert_eq!(b.game.runner.tags, 3);
}

#[test]
fn first_trace_ignores_link_and_both_traces_pay_out() {
    let mut b = Board::open(observer(
        "net_quarantine",
        json!([{"id":"hq","ice":["hunter","hunter"]}]),
    ));
    b.run("hq");
    for _ in 0..2 {
        trace(&mut b, 2);
        assert_eq!(b.game.runner.tags, 3);
    }
    assert_eq!(b.game.corp.credits, 22);
}

#[test]
fn resource_tax_exempts_virtual_resources() {
    let mut p = observer("water_monopoly", json!([]));
    p["runner"]["hand"] = json!(["kati_jones", "the_turning_wheel"]);
    let mut b = Board::open(p);
    b.card("kati_jones");
    assert_eq!(b.game.runner.credits, 9);
    b.card("the_turning_wheel");
    assert_eq!(b.game.runner.credits, 7);
}

#[test]
fn additional_subtype_qualifies_asset_for_ad_blitz() {
    let mut p = setup("rebranding_team");
    p["corp"]["hand"] = json!(["ad_blitz", "jackson_howard"]);
    let mut b = score_position(p);
    b.card("ad_blitz");
    amount(&mut b, 1);
    b.card("jackson_howard");
    pick(&mut b, "new");
    assert!(installed(&b, "jackson_howard").unwrap().rezzed);
}

#[test]
fn same_turn_score_lock_survives_full_psychographics() {
    let mut p = table(json!([]));
    p["corp"]["hand"] = json!(["vulnerability_audit", "psychographics"]);
    p["runner"]["tags"] = 4.into();
    let mut b = Board::open(p);
    b.card("vulnerability_audit");
    b.card("psychographics");
    amount(&mut b, 4);
    let agenda = installed(&b, "vulnerability_audit").unwrap();
    let uid = agenda.uid;
    assert_eq!(agenda.advancement, 4);
    assert_eq!(b.game.corp.credits, 16);
    assert!(!can_score(&b));
    finish_turn(&mut b);
    finish_turn(&mut b);
    b.kind("score");
    assert!(b.game.corp.scored.iter().any(|p| p.uid == uid));
}

#[test]
fn score_requires_a_second_installed_card_for_trash_cost() {
    let mut b = Board::open(advanced("azef_protocol", 3));
    b.kind("credit");
    assert!(!can_score(&b));
    b.choose(|a| a["id"] == "ice_wall" && a["server"] == "hq");
    b.kind("score");
    if b.offers().iter().any(|a| a["kind"] == "select") {
        b.card("ice_wall");
    }
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(b.game.corp.scored[1].id.name(), "azef_protocol");
    assert!(installed(&b, "ice_wall").is_none());
}

#[test]
fn unpreventable_meat_damage_receives_the_bonus() {
    let mut p = observer("the_cleaners", json!([{"id":"hq","ice":["flare"]}]));
    p["rig"] = json!([]);
    let mut b = Board::open(p);
    b.run("hq");
    trace(&mut b, 0);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(b.game.run.is_none());
}
mod triggers;
