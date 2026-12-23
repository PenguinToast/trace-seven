use super::*;

#[test]
fn paid_overtime_requires_wage_workers_before_the_third_advance() {
    for late in [false, true] {
        let mut g = start("paid-overtime");
        let id = "offworld_office";
        if !late {
            g.play([Rez("wage_workers")]);
        }
        g.play([Advance(id); 3]);
        if late {
            g.play([Rez("wage_workers")]);
        }
        assert_eq!(g.corp.clicks, u8::from(!late));
        if late {
            g.play([End]);
        } else {
            g.play([Advance(id), Score(id)]);
        }
        assert_eq!(g.winner, Some(if late { Runner } else { Corp }));
    }
}

#[test]
fn late_edition_draws_a_lethal_operation_and_pays_with_the_new_tag() {
    let mut g = start("late-edition");
    let id = "tomorrows_headline";
    g.play([Advance(id), Advance(id), Score(id), Mode("draw")]);
    assert_eq!((g.runner.tags, g.corp.credits, g.corp.clicks), (1, 3, 1));
    g.play([Play("end_of_the_line")]);
    assert_eq!((g.winner, g.runner.tags), (Some(Corp), 0));
}

#[test]
fn liquid_assets_requires_the_last_tag_for_a_point_before_big_deal() {
    for all in [false, true] {
        let mut g = start("liquid-assets");
        g.play([
            Play("bigger_picture"),
            Mode("take"),
            Amount(if all { 3 } else { 2 }),
        ]);
        assert_eq!(g.corp.credits, 19);
        if !all {
            g.play([Play("backroom_machinations")]);
        }
        g.play([Play("big_deal"), Answer(true)]);
        assert_eq!(
            (g.winner, g.corp.points),
            if all {
                (Some(Runner), 6)
            } else {
                (Some(Corp), 7)
            }
        );
    }
}

#[test]
fn coverage_map_needs_the_free_ice_on_the_remote_instead_of_hq() {
    for server in ["remote2", "hq"] {
        let mut g = start("coverage-map");
        g.play([
            Play("key_performance_indicators"),
            Mode("install-ice-for-free"),
            Server(server),
            Mode("place-1-advancement-counter"),
            Play("flood_the_market"),
        ]);
        if server == "remote2" {
            g.play([Score("project_vacheron")]);
        } else {
            g.play([End]);
        }
        assert_eq!(
            g.winner,
            Some(if server == "remote2" { Corp } else { Runner })
        );
    }
}

#[test]
fn foregone_conclusion_needs_a_single_credit_bid_for_core_damage_and_an_advance() {
    for bid in [1, 0, 2] {
        let mut g = start("foregone-conclusion");
        g.play([
            Advance("see_how_they_run"),
            Score("see_how_they_run"),
            Amount(bid),
        ]);
        assert_eq!(g.runner.core, u8::from(bid > 0));
        g.play([
            if bid == 2 {
                Credit
            } else {
                Advance("ontological_dependence")
            },
            if bid == 1 {
                Score("ontological_dependence")
            } else {
                End
            },
        ]);
        assert_eq!(g.winner, Some(if bid == 1 { Corp } else { Runner }));
    }
}

#[test]
fn third_strike_unlocks_angelique_only_after_the_empty_grip() {
    let mut g = start("third-strike");
    assert!(!g.offered(Kind("expend")));
    g.play([Advance("sting"), Advance("sting"), Score("sting")]);
    assert!(g.runner.hand.is_empty());
    g.choose("expend Angelique", |a| {
        a["kind"] == "expend" && a["id"] == "angelique_garza_correa"
    });
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn mixed_media_forbids_a_repeat_advance_but_allows_the_holo_man() {
    let mut g = start("mixed-media");
    let id = "send_a_message";
    g.play([
        Install(id, "remote1"),
        Decline,
        Advance(id),
        Kind("expend"),
        Mode("action"),
    ]);
    assert!(!g.offered(Kind("advance")));
    g.play([Ability("the_holo_man"), Pick(id), Score(id)]);
    assert_eq!((g.winner, g.corp.credits), (Some(Corp), 0));
}

#[test]
fn forfeit_clause_gives_greenmail_no_bonus_then_funds_plutus_and_penalizes_overdraw() {
    let score = |n| {
        let mut g = start("forfeit-clause");
        g.play([Advance("kingmaking"), Score("kingmaking"), Amount(n)]);
        g
    };
    let mut g = score(2);
    g.play([Pick("greenmail")]);
    assert_eq!((g.corp.points, g.corp.credits), (6, 0));
    g.play([Rez("plutus"), Pick("greenmail")]);
    assert_eq!((g.corp.points, g.corp.credits), (5, 4));
    g.play([
        Ability("the_holo_man"),
        Pick("project_ingatan"),
        Score("project_ingatan"),
    ]);
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(score(3).winner, Some(Runner));
}

#[test]
fn bad_press_requires_a_central_for_both_regulatory_captures() {
    for server in ["hq", "remote2"] {
        let mut g = start("bad-press");
        g.play([
            Advance("witch_hunt"),
            Score("witch_hunt"),
            Answer(true),
            Pick("reanimation_protocol"),
            Play("reanimation_protocol"),
            Server(server),
        ]);
        if server == "hq" {
            assert_eq!(g.bad_pub, 2);
            g.play([Score("regulatory_capture"); 2]);
            assert_eq!((g.winner, g.corp.points), (Some(Corp), 6));
        } else {
            assert_eq!(g.bad_pub, 1);
            g.play([End]);
            assert_eq!(g.winner, Some(Runner));
        }
    }
}

#[test]
fn dead_drop_uses_facedown_archives_for_the_four_credit_payout() {
    let mut g = start("dead-drop");
    let id = "stoke_the_embers";
    g.play([
        Play("seamless_launch"),
        Pick("hybrid_release"),
        Answer(true),
    ]);
    assert!(
        !g.corp
            .discard
            .iter()
            .find(|p| p.id.name() == id)
            .unwrap()
            .faceup
    );
    g.play([
        Score("hybrid_release"),
        Pick(id),
        Server("remote2"),
        Decline,
        Answer(true),
        Pick(id),
    ]);
    assert_eq!(g.corp.credits, 4);
    g.play([
        Rez("vladisibirsk_city_grid"),
        Ability("vladisibirsk_city_grid"),
        Advance(id),
        Score(id),
    ]);
    assert_eq!((g.winner, g.corp.credits), (Some(Corp), 0));
}

#[test]
fn perfect_pitch_needs_a_criminal_card_left_in_the_grip_to_charge_storgotic() {
    for events in [true, false] {
        let mut g = start("perfect-pitch");
        g.play([
            Play("touch_ups"),
            Mode(if events { "event" } else { "program" }),
            Pick(if events { "sure_gamble" } else { "carmen" }),
            Pick(if events { "jailbreak" } else { "cleaver" }),
        ]);
        assert_eq!(g.corp.credits, 5);
        let vera = "vera_ivanovna_shuyskaya";
        let resonator = "storgotic_resonator";
        g.play([
            Rez(vera),
            Rez(resonator),
            Score("fujii_asset_retrieval"),
            Pick(vera),
            Answer(true),
            Pick(if events { "carmen" } else { "jailbreak" }),
        ]);
        assert!(g.runner.hand.is_empty());
        if events {
            g.play([Ability(resonator)]);
        } else {
            assert!(
                !g.view()["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == resonator)
            );
            g.play([Credit, End]);
        }
        assert_eq!(g.winner, Some(if events { Corp } else { Runner }));
    }
}

#[test]
fn grand_opening_scores_at_zero_and_needs_the_second_hype_machine_for_the_final_click() {
    for install in [true, false] {
        let mut g = start("grand-opening");
        let melies = "melies_city_luxury_line";
        let remaster = "remastered_edition";
        let hype = "hype_machine";
        g.play([
            Rez("humanoid_resources"),
            Ability("humanoid_resources"),
            Pick(melies),
            Server("remote1"),
            Decline,
            Mode("gain"),
            Pick(remaster),
            Server("remote2"),
            Decline,
            Pick("shipment_from_vladisibirsk"),
        ]);
        for id in [melies, remaster] {
            g.play([Pick(id), Pick(id)]);
        }
        g.play([
            Rez("vladisibirsk_city_grid"),
            Ability("vladisibirsk_city_grid"),
        ]);
        assert_eq!(g.corp.clicks, 0);
        g.play([Score(remaster), Pick(remaster)]);
        if install {
            g.play([Pick(hype), Server("remote1")]);
        }
        g.play([
            Decline,
            Ability(remaster),
            Pick(melies),
            Rez(hype),
            Ability(hype),
        ]);
        if install {
            g.play([
                Rez(hype),
                Ability(hype),
                Score(melies),
                Pick(melies),
                Decline,
            ]);
            assert_eq!((g.corp.points, g.corp.clicks), (5, 1));
            g.play([Advance("offworld_office"), Score("offworld_office")]);
            assert_eq!((g.winner, g.corp.points), (Some(Corp), 7));
        } else {
            g.play([End]);
            assert_eq!(g.winner, Some(Runner));
        }
    }
}
