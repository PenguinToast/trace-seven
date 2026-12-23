use super::super::super::perspective;
use super::*;
use serde_json::json;

#[test]
fn fresh_coat_reinstalls_the_same_gauss_for_the_steal_with_no_credits_left() {
    let mut g = start("fresh-coat");
    let id = g.installed("gauss").uid;
    g.play([
        Play("rejig"),
        Pick("gauss"),
        Run("remote1"),
        Break("gauss"),
        Pass,
        Take("offworld_office"),
    ]);
    assert_eq!(g.installed("gauss").uid, id);
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn express_delivery_gives_vacheron_full_value_only_out_of_archives() {
    let mut g = start("express-delivery");
    let id = "project_vacheron";
    g.play([
        Ability("stargate"),
        Pass,
        Pick(id),
        Run("archives"),
        Pass,
        Take(id),
    ]);
    assert_eq!((g.winner, g.runner.points), (Some(Runner), 7));
    let mut g = start("express-delivery");
    g.play([Run("rd"), Pass, Take(id)]);
    assert_eq!(g.runner.scored.last().unwrap().agenda, 4);
    g.play([Credit, End]);
    assert_eq!((g.winner, g.runner.points), (Some(Corp), 4));
}

#[test]
fn silent_running_keeps_the_second_access_only_with_banner() {
    for prevent in [true, false] {
        let mut g = start("silent-running");
        g.play([Run("rd")]);
        if prevent {
            g.play([Ability("banner"), Pass]);
        } else {
            g.play([Break("cleaver")]);
        }
        g.play([Pass]);
        if prevent {
            g.play([Answer(true)]);
        }
        g.play([
            Leave,
            if prevent {
                Take("orbital_superiority")
            } else {
                End
            },
        ]);
        assert_eq!(g.winner, Some(if prevent { Runner } else { Corp }));
    }
}

fn remote(view: &Value) -> &[Value] {
    view["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "remote1")
        .unwrap()["root"]
        .as_array()
        .unwrap()
}

#[test]
fn cold_call_preserves_only_runner_memory_of_manegarm_and_pays_daniela_with_both_cards() {
    let mut g = start("cold-call");
    let id = "manegarm_skunkworks";
    let before = g.view();
    let source = remote(&before).iter().find(|p| p["id"] == id).unwrap();
    assert_eq!(source["rezzed"], true);
    g.play([
        Run("hq"),
        Pass,
        Pick("maglectric_rapid_748_mod"),
        Answer(true),
        Pick(id),
    ]);
    let [corp, runner] = [Corp, Runner].map(|side| trace7_live::manual::board(&g.game, side));
    let views = [corp, runner];
    let public = perspective::project(&views, "public").unwrap();
    for (v, known) in [(&views[1], true), (&public, false)] {
        let cards = remote(v);
        let face = cards.iter().find(|p| p["uid"] == source["uid"]).unwrap();
        let expected = if known {
            json!({"uid":source["uid"],"seenId":id})
        } else {
            json!({"uid":source["uid"]})
        };
        assert_eq!(*face, expected);
        assert!(
            cards
                .iter()
                .any(|p| p["id"] == "daniela_jorge_inacio" && p["rezzed"] == true)
        );
    }
    assert!(
        remote(&views[0])
            .iter()
            .any(|p| p["id"] == id && p["facedown"] == true)
    );
    g.play([Leave]);
    assert_eq!(g.runner.hand.len(), 2);
    g.play([Run("remote1"), Pass, Hidden, Take("project_ingatan")]);
    assert!(g.runner.hand.is_empty());
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn inside_job_installs_manuel_on_the_tag_and_prices_out_palisade() {
    let mut g = start("inside-job");
    g.play([
        Play("transfer_of_wealth"),
        Pass,
        Pick("manuel_lattes_de_moura"),
        Steal,
        Steal,
    ]);
    assert_eq!(
        (
            g.runner.points,
            g.runner.tags,
            g.runner.credits,
            g.corp.credits
        ),
        (4, 1, 6, 2)
    );
    g.play([Run("remote1"), Pass, Take("bellona")]);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn last_word_needs_fujii_second_to_win_before_damage() {
    for safe in [true, false] {
        let mut g = start("last-word");
        g.play([Run("rd"), Break("cleaver"), Pass, Answer(true)]);
        let mut order = ["offworld_office", "fujii_asset_retrieval"];
        if !safe {
            order.reverse();
        }
        g.play(order.map(Pick));
        g.play([Pick("hedge_fund"), Ability("cataloguer"), Amount(1), Steal]);
        if safe {
            g.play([Take("fujii_asset_retrieval")]);
        }
        assert_eq!(g.winner, Some(if safe { Runner } else { Corp }));
        if !safe {
            assert_eq!(g.reason.as_deref(), Some("flatline"));
            assert_eq!(g.view()["reason"], "Flatline");
        }
    }
}

#[test]
fn return_to_sender_reaches_both_remotes_with_three_hq_accesses() {
    let mut g = start("return-to-sender");
    g.play([Run("rd"), Pass, Answer(false), Take("above_the_law")]);
    for server in ["remote1", "remote2"] {
        if server == "remote2" {
            g.play([Play("reprise")]);
        }
        let v = g.view();
        let target = &v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == server)
            .unwrap()["root"][0]["uid"];
        g.choose(server, |a| a["kind"] == "select" && a["card"] == *target);
    }
    g.play([Answer(true), Server("hq"), Pass, Answer(true)]);
    for _ in 0..3 {
        g.choose("steal or leave", |a| Steal.matches(a) || Leave.matches(a));
    }
    assert_eq!((g.winner, g.runner.points), (Some(Runner), 7));
}

#[test]
fn six_of_a_kind_counts_full_costs_despite_illumination_discounts() {
    let mut g = start("six-of-a-kind");
    g.play([Play("in_the_groove"), Play("illumination"), Pass]);
    for id in ["docklands_pass", "poison_vial"] {
        g.play([Pick(id), Mode("draw-1-card")]);
    }
    g.play([
        Pick("euler"),
        Mode("gain-1-credit"),
        Leave,
        Play("t400_memory_diamond"),
        Mode("gain-1-credit"),
    ]);
    assert_eq!(g.runner.credits, 3);
    g.play([
        Play("khusyuk"),
        Pass,
        Amount(2),
        Pick("orbital_superiority"),
        Steal,
    ]);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn some_assembly_required_spends_the_last_five_then_waives_the_bellona_fee() {
    let mut g = start("some-assembly-required");
    g.play([
        Play("the_price"),
        Pick("strike_fund"),
        Answer(true),
        Answer(true),
        Pick("pantograph"),
        Play("trick_shot"),
    ]);
    for _ in 0..2 {
        g.play([Break("cleaver"), Pass]);
    }
    g.play([
        Take("offworld_office"),
        Pick("whistleblower"),
        Take("sds_drone_deployment"),
        Pick("cleaver"),
        Answer(true),
        Pass,
        Mode("pay"),
    ]);
    assert_eq!(
        (g.runner.points, g.runner.clicks, g.runner.credits),
        (5, 0, 0)
    );
    g.play([Answer(true), Pick("bellona"), Hidden]);
    assert_eq!(g.winner, Some(Runner));
}

#[test]
fn fourth_key_wins_with_a_refunded_run_or_a_free_steal() {
    for resource in ["hannah_wheels_pilintra", "whistleblower"] {
        let mut g = start("the-fourth-key");
        g.play([
            Run("hq"),
            Break("mayfly"),
            Pass,
            Take("sds_drone_deployment"),
            Pick("mayfly"),
            Run("rd"),
            Ability("endurance"),
            Row(0),
            Row(1),
            Pass,
            Take("greenmail"),
            Run("archives"),
            Pass,
            Pick("superconducting_hub"),
            Steal,
            Leave,
        ]);
        assert_eq!(
            (g.runner.points, g.runner.clicks, g.runner.credits),
            (5, 1, 0)
        );
        g.play([
            Ability("the_wizards_chest"),
            Mode("resource"),
            Pick(resource),
        ]);
        let agenda = "melies_city_luxury_line";
        if resource == "whistleblower" {
            g.play([Run("remote1"), Pass, Answer(true), Pick(agenda)]);
        } else {
            g.choose("resource run", |a| {
                a["id"] == resource && a["abilityMode"] == "run"
            });
            g.play([Pass, Take(agenda)]);
        }
        assert_eq!(
            (g.winner, g.runner.scored.len(), g.runner.clicks),
            (Some(Runner), 4, 0)
        );
    }
}
