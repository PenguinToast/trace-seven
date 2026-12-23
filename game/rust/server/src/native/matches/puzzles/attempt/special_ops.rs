use super::super::super::{events::Events, transcript};
use super::*;
use serde_json::json;

#[test]
fn side_channel_only_wins_on_the_named_upgrade_and_links_the_exact_trash() {
    for target in ["nico_campaign", "djupstad_grid"] {
        let mut g = start("side-channel");
        g.play([
            Play("pinhole_threading"),
            Server("archives"),
            Pass,
            Pick(target),
            TrashWith("carnivore"),
            Pick("jailbreak"),
        ]);
        assert!(g.runner.hand.is_empty());
        assert_eq!(g.corp.discard[0].id.name(), target);
        if target == "nico_campaign" {
            g.play([End]);
        } else {
            let mut end = trace7_live::manual::board(&g.game, Runner);
            let events = Events::capture(&g.game);
            let mut report = transcript::render(&g.game, Runner, Runner, "select", &events);
            report.project_result(&events, &g, Runner, &mut end);
            report.bind_result_line(&g, &end);
            report.write(&g, &mut end);
            let trash = end["events"]
                .as_array()
                .unwrap()
                .iter()
                .rfind(|e| e["kind"] == "trash" && e["id"] == target)
                .unwrap();
            let result = end["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .rfind(|e| e["kind"] == "result")
                .unwrap();
            assert!(trash["eventId"].is_string());
            assert_eq!(
                result["cause"],
                json!({"kind":"event","event":trash["eventId"]})
            );
        }
        assert_eq!(
            g.winner,
            Some(if target == "nico_campaign" {
                Corp
            } else {
                Runner
            })
        );
    }
}

#[test]
fn stress_fracture_needs_both_leech_counters_to_destroy_the_barrier() {
    let mut g = start("stress-fracture");
    let crew = "arruaceiras_crew";
    g.play([
        Run("archives"),
        Pass,
        Run("remote1"),
        Effect(crew, "weaken"),
        Ability("leech"),
    ]);
    assert!(
        !g.view()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == crew)
    );
    g.play([Ability("leech"), Ability(crew)]);
    assert_eq!(g.corp.discard[0].id.name(), "palisade");
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn stress_fracture_cannot_be_solved_by_trashing_the_same_print_in_rd() {
    let mut p = puzzle("stress-fracture").clone();
    p["clicks"] = 1.into();
    p["rig"] = json!(["stargate"]);
    p["corp"]["deck"] = json!(["palisade", "tithe", "hedge_fund"]);
    let mut g = Attempt::open(&p, 0);
    g.play([Ability("stargate"), Pass, Pick("palisade")]);
    assert_eq!(g.corp.discard[0].id.name(), "palisade");
    g.play([End]);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn controlled_burn_requires_all_five_installed_trashes_including_the_upgrade() {
    for gourmand in [false, true] {
        let mut g = start("controlled-burn");
        g.play([
            Play("charm_offensive"),
            Pass,
            Pick("the_red_room"),
            if gourmand {
                TrashWith("gourmand")
            } else {
                Leave
            },
            Pick("pharos"),
            Ability("light_the_fire"),
        ]);
        if !gourmand {
            assert_eq!(g.reason.as_deref(), Some("flatline"));
            assert_eq!(g.winner, Some(Corp));
            continue;
        }
        assert_eq!(g.runner.credits, 3);
        g.play([Break("cleaver"), Pass]);
        assert_eq!(g.corp.discard.len(), 6);
        assert_eq!(g.winner, Some(Runner));
    }
}

#[test]
fn paid_in_full_uses_the_identity_payout_for_retribution() {
    let mut g = start("paid-in-full");
    g.play([
        Advance("drago_ivanov"),
        Ability("drago_ivanov"),
        Mode("gain"),
        Play("retribution"),
        Pick("pennyshaver"),
    ]);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn margin_call_must_drain_both_credits_to_stop_the_hardware_rescue() {
    for both in [false, true] {
        let mut g = start("margin-call");
        g.play([
            Play("bigger_picture"),
            Mode("tag"),
            Play("bigger_picture"),
            Mode("take"),
            Amount(if both { 2 } else { 1 }),
            Play("game_over"),
            Mode("hardware"),
        ]);
        if !both {
            g.play([End]);
        }
        assert_eq!(g.winner, Some(if both { Corp } else { Runner }));
        assert_eq!(
            g.rig
                .iter()
                .any(|p| p.id.card().kind == trace7_live::manual::Kind::Hardware),
            !both
        );
    }
}

#[test]
fn open_pit_ignores_the_sacrificed_corp_ice_and_requires_both_colossus_targets() {
    for trade in ["cleaver", "carnivore"] {
        let mut g = start("open-pit");
        g.play([
            Play("trust_operation"),
            Pick("the_class_act"),
            Pick("ansel_2_0"),
            Server("hq"),
            Play("business_as_usual"),
            Mode("advance"),
            Pick("colossus"),
            Pick("kimberlite_field"),
            Score("kimberlite_field"),
            Pick("ansel_2_0"),
            Pick(trade),
            Play("unleash"),
            Row(1),
        ]);
        if trade == "carnivore" {
            g.play([Pick("cleaver")]);
        }
        g.play([Pick("red_team")]);
        if trade == "cleaver" {
            g.play([End]);
        }
        assert_eq!(
            g.winner,
            Some(if trade == "cleaver" { Runner } else { Corp })
        );
    }
}
