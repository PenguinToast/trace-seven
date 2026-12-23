//! tests/matches/rigBoard.ts starts each branch from a variant of Pressure
//! Test. Keep the explicit defaults here so a puzzle edit cannot move a test.
use super::board::Board;
use crate::{CounterKind, Piece, id, run};
use serde_json::{Value, json};

mod boosts;
mod branches;
mod breaks;
mod designations;
mod encounters;
mod event_access;
mod event_economy;
mod event_ice;
mod event_installs;
mod event_outcomes;
mod event_runs;
mod event_table;
mod event_turns;
mod exchanges;
mod hardware_choices;
mod hardware_outcomes;
mod hardware_payments;
mod hardware_runs;
mod hardware_turns;
mod installs;
mod interactions;
mod passage;
mod programs;
mod reactions;
mod resource_breach;
mod resource_economy;
mod resource_ice;
mod resource_interrupts;
mod resource_passives;
mod resource_rig;
mod resource_score;
pub(super) mod resource_table;
mod rewards;
pub(super) mod runner_table;

pub(super) fn starter() -> crate::Game {
    crate::Game::new("rules", starter_decks()).unwrap()
}

pub(super) fn starter_decks() -> [crate::Deck; 2] {
    let decks: Value = serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
    let starter = |key: &str| {
        let list = &decks[key];
        crate::Deck {
            identity: id(list["identity"].as_str().unwrap()).unwrap(),
            format: "starter".into(),
            copies: list["cards"]
                .as_object()
                .unwrap()
                .iter()
                .flat_map(|(name, count)| {
                    std::iter::repeat_n(id(name).unwrap(), count.as_u64().unwrap() as usize)
                })
                .collect(),
        }
    };
    [starter("starter-corp"), starter("starter-runner")]
}

fn table(rig: Value, hand: &[&str], ice: Value, scored: &[&str]) -> Board {
    Board::open(position(rig, hand, ice, scored))
}

pub(super) fn position(rig: Value, hand: &[&str], ice: Value, scored: &[&str]) -> Value {
    json!({
        "id":"rig", "side":"runner", "target":{"kind":"points"}, "clicks":4, "turns":3,
        "corp":{
            "identity":"weyland_consortium_built_to_last", "credits":12,
            "hand":["hedge_fund"], "deck":["hedge_fund","ice_wall","beanstalk_royalties"],
            "scored":scored
        },
        "runner":{
            "identity":"chaos_theory_wunderkind", "credits":24, "hand":hand,
            "deck":["sure_gamble","diesel","dirty_laundry"], "scored":["send_a_message"]
        },
        "rig":rig, "servers":[{"id":"hq", "ice":ice}]
    })
}

fn corp(rig: Value, clicks: u8) -> Value {
    let mut p = position(rig, &[], json!([]), &[]);
    p["active"] = "corp".into();
    p["clicks"] = clicks.into();
    p
}

fn cost(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap()
}

fn pile(cards: &[Piece]) -> Vec<&str> {
    cards.iter().map(|p| p.id.name()).collect()
}

fn strength(b: &Board, print: &str) -> i16 {
    run::strength(&b.game, installed(b, print).unwrap().uid).unwrap()
}

fn installed<'a>(board: &'a Board, print: &str) -> Option<&'a Piece> {
    board.game.rig.iter().find(|p| p.id.name() == print)
}

// rigPrograms.test.ts:16
#[test]
fn a_paid_install_charges_the_printed_cost_and_loads_the_initial_counters() {
    use CounterKind::{Power, Virus};
    for (print, kind, expected) in [
        ("botulus", Virus, 1),
        ("cache", Virus, 3),
        ("cordyceps", Virus, 2),
        ("fermenter", Virus, 1),
        ("hantu", Virus, 2),
        ("hivemind", Virus, 1),
        ("imp", Virus, 2),
        ("tranquilizer", Virus, 1),
        ("coalescence", Power, 2),
        ("malandragem", Power, 2),
        ("cerberus_cuj_0_h3", Power, 4),
        ("cerberus_lady_h1", Power, 4),
        ("cerberus_rex_h2", Power, 4),
        ("d4v1d", Power, 3),
        ("devadatta_drone", Power, 2),
        ("hyperbaric", Power, 1),
        ("lampades", Power, 3),
        ("lobisomem", Power, 1),
        ("nga", Power, 3),
        ("nyashia", Power, 3),
        ("overmind", Power, 4),
        ("propeller", Power, 4),
        ("revolver", Power, 6),
    ] {
        let mut b = table(json!([]), &[print], json!(["ice_wall"]), &[]);
        let price = id(print).unwrap().card().cost.unwrap();
        b.card(print);
        assert_eq!(b.game.runner.credits, 24 - price, "{print}");
        let p = installed(&b, print).unwrap();
        let actual = match kind {
            Virus => p.virus,
            Power => p.power,
            _ => unreachable!(),
        };
        assert_eq!(actual, expected, "{print}");
        if print == "tranquilizer" {
            assert_eq!(p.host, Some(b.game.servers[0].ice[0].uid));
        }
    }
}

// rigModifiers.test.ts:9
#[test]
fn installed_trojans_keep_the_chosen_host_without_disclosing_the_unrezzed_face() {
    for print in [
        "chisel",
        "physarum_entangler",
        "pichacao",
        "kyuban",
        "saci",
        "stowaway",
        "slap_vandal",
        "trypano",
        "parasite",
        "egret",
        "chromatophores",
        "monkeywrench",
        "flux_capacitor",
    ] {
        let mut b = table(
            json!([]),
            &[print],
            json!(["wall_of_static", {"id":"ice_wall","rezzed":false}]),
            &[],
        );
        let rezzed_only = matches!(print, "egret" | "parasite");
        let ice = &b.game.servers[0].ice;
        let (first, second) = (ice[0].uid, ice[1].uid);
        let outer = b.game.uid(second);
        let install = b.offers().into_iter().find(|a| a["id"] == print).unwrap();
        let expected = if rezzed_only {
            json!([b.game.uid(first)])
        } else {
            json!([b.game.uid(first), outer])
        };
        assert_eq!(install["iceHosts"], expected, "{print}");
        b.card(print);
        if !rezzed_only {
            assert!(!b.offers().iter().any(|a| a["id"] == "ice_wall"), "{print}");
            let mut branch = b.reopen();
            branch.choose(|a| a["card"] == outer);
            assert_eq!(
                installed(&branch, print).unwrap().host,
                Some(second),
                "{print}"
            );
            b.card("wall_of_static");
        }
        assert_eq!(installed(&b, print).unwrap().host, Some(first), "{print}");
    }
}

// rigPrograms.test.ts:24
#[test]
fn core_damage_and_threat_count_for_the_installed_breakers() {
    let mut b = table(
        json!([]),
        &["living_mural", "begemot", "diesel"],
        json!(["rototurret"]),
        &["send_a_message", "project_atlas"],
    );
    b.card("living_mural");
    b.card("begemot");
    for (print, strength) in [("living_mural", 4), ("begemot", 3)] {
        assert_eq!(
            run::strength(&b.game, installed(&b, print).unwrap().uid),
            Some(strength)
        );
    }
    assert_eq!(
        b.game
            .runner
            .discard
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>(),
        ["diesel"]
    );
}

// rigPrograms.test.ts:37
#[test]
fn a_cash_out_spends_the_loaded_counters_and_only_the_printed_action_costs() {
    for (print, counter, rate, trash, click) in [
        ("consume", "virus", 2, false, true),
        ("fermenter", "virus", 2, true, true),
        ("bankroll", "credit", 1, true, false),
        ("gorman_drip_v1", "virus", 1, true, true),
    ] {
        let rig = json!([{"id":print, "counters":{(counter):3}}]);
        let mut b = table(rig, &[], json!([]), &[]);
        b.card(print);
        assert_eq!(b.game.runner.credits, 24 + 3 * rate, "{print}");
        assert_eq!(b.game.runner.clicks, if click { 3 } else { 4 }, "{print}");
        assert_eq!(installed(&b, print).is_none(), trash, "{print}");
        if let Some(p) = installed(&b, print) {
            assert_eq!((p.virus, p.credits), (0, 0), "{print}");
        }
    }
}

// rigPrograms.test.ts:46
#[test]
fn a_net_click_from_power_can_pay_another_program_after_reopening() {
    let mut b = table(
        json!([{"id":"upya", "counters":{"power":3}}, "magnum_opus"]),
        &[],
        json!([]),
        &[],
    );
    b.card("upya");
    b.card("magnum_opus");
    assert_eq!(b.game.runner.credits, 26);
    assert_eq!(b.game.runner.clicks, 4);
    assert_eq!(installed(&b, "upya").unwrap().power, 0);
}

// rigPrograms.test.ts:54
#[test]
fn permanent_power_changes_strength_while_the_click_places_only_a_virus() {
    for (print, paid) in [
        ("study_guide", true),
        ("hyperbaric", true),
        ("crypsis", false),
    ] {
        let mut b = table(json!([print]), &[], json!([]), &[]);
        let uid = installed(&b, print).unwrap().uid;
        let before = run::strength(&b.game, uid).unwrap();
        b.choose(|a| a["id"] == print && (paid || a["dynamic"] != "pump"));
        let p = installed(&b, print).unwrap();
        assert_eq!(if paid { p.power } else { p.virus }, 1, "{print}");
        assert_eq!(
            run::strength(&b.game, uid),
            Some(before + i16::from(paid)),
            "{print}"
        );
        assert_eq!(b.game.runner.credits, if paid { 22 } else { 24 }, "{print}");
        assert_eq!(b.game.runner.clicks, if paid { 4 } else { 3 }, "{print}");
    }
}

// rigPrograms.test.ts:66
#[test]
fn each_saved_virus_payment_spends_only_the_selected_copy() {
    let mut b = table(
        json!([{"id":"cache", "counters":{"virus":1}}, {"id":"hivemind", "counters":{"virus":1}}]),
        &[],
        json!([]),
        &[],
    );
    b.card("cache");
    for source in ["cache", "hivemind"] {
        let mut branch = b.reopen();
        branch.card(source);
        assert_eq!(branch.game.runner.credits, 25);
        for print in ["cache", "hivemind"] {
            assert_eq!(
                installed(&branch, print).unwrap().virus,
                i16::from(source != print)
            );
        }
    }
}

// rigModifiers.test.ts:27
#[test]
fn both_mythic_hosts_gain_every_interface_subtype_during_the_run() {
    for print in ["egret", "chromatophores"] {
        let mut b = table(json!(["corroder"]), &[print], json!(["excalibur"]), &[]);
        b.card(print);
        b.choose(|a| a["kind"] == "run" && a["server"] == "hq");
        let ice = &b.game.servers[0].ice[0];
        for kind in ["barrier", "code gate", "sentry"] {
            assert!(b.game.ice_has_type(ice, kind), "{print}: {kind}");
        }
    }
}
