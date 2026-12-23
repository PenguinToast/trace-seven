use super::*;

#[test]
fn pocket_change_only_refunds_the_click_for_the_copy_in_archives() {
    for zone in ["hand", "discard"] {
        let mut g = start("pocket-change");
        let v = g.view();
        g.choose(zone, |a| {
            Play("petty_cash").matches(a)
                && v["corp"][zone]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["uid"] == a["card"])
        });
        g.play([
            Play("nanomanagement"),
            Install("project_ingatan", "new"),
            Advance("project_ingatan"),
            Advance("project_ingatan"),
        ]);
        if zone == "hand" {
            g.play([End]);
            assert_eq!(g.winner, Some(Runner));
        } else {
            g.play([Advance("project_ingatan"), Score("project_ingatan")]);
            assert_eq!(g.winner, Some(Corp));
        }
    }
}

#[test]
fn impulse_control_trades_damage_for_three_credits_only_once_to_flatline() {
    for prevent in [true, false] {
        let mut g = start("impulse-control");
        g.play([
            Advance("fujii_asset_retrieval"),
            Advance("fujii_asset_retrieval"),
            Score("fujii_asset_retrieval"),
            Answer(true),
        ]);
        assert_eq!(g.corp.credits, 3);
        g.play([Play("neurospike"), Answer(prevent)]);
        if prevent {
            g.play([End]);
        }
        assert_eq!(g.winner, Some(if prevent { Runner } else { Corp }));
    }
}

#[test]
fn replacement_cost_needs_a_large_enough_sacrifice_to_install_and_rez_the_holo_man() {
    let score = |sacrifice| {
        let mut g = start("replacement-cost");
        g.play([
            Advance("azef_protocol"),
            Advance("azef_protocol"),
            Score("azef_protocol"),
            Pick(sacrifice),
            Answer(true),
        ]);
        g
    };
    assert!(
        !score("tithe").view()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "the_holo_man")
    );
    let mut g = score("palisade");
    g.play([
        Pick("the_holo_man"),
        Server("remote2"),
        Decline,
        Ability("the_holo_man"),
        Pick("off_the_books"),
        Score("off_the_books"),
    ]);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn chain_of_title_must_score_before_recovering_stoke_spends_both_tags() {
    let mut early = start("chain-of-title");
    early.play([
        Advance("freedom_of_information"),
        Play("ip_enforcement"),
        Amount(2),
        Server("new"),
        Answer(true),
        Pick("stoke_the_embers"),
    ]);
    assert!(!early.offered(Kind("score")));
    let mut g = start("chain-of-title");
    g.play([
        Advance("freedom_of_information"),
        Score("freedom_of_information"),
        Rez("hype_machine"),
        Play("ip_enforcement"),
        Amount(2),
        Server("remote1"),
        Decline,
        Answer(true),
        Pick("stoke_the_embers"),
        Ability("hype_machine"),
        Advance("stoke_the_embers"),
        Score("stoke_the_embers"),
    ]);
    assert_eq!(g.winner, Some(Corp));
}

#[test]
fn low_tide_needs_split_counter_placement_for_both_issuaq_discounts() {
    let fujii = "fujii_asset_retrieval";
    let blood = "blood_in_the_water";
    for split in [false, true] {
        let mut g = start("low-tide");
        g.play([Rez("moon_pool"), Ability("moon_pool")]);
        for _ in 0..2 {
            g.play([Pick("sericulture_expansion"), Pick("send_a_message")]);
        }
        g.play([
            Pick(if split { blood } else { fujii }),
            Pick(fujii),
            Play("business_as_usual"),
            Mode("advance"),
            Pick(blood),
            Pick(fujii),
            Play("seamless_launch"),
            Pick(fujii),
            Score(fujii),
            Pick(fujii),
        ]);
        if split {
            g.play([Score(blood)]);
            assert_eq!(g.corp.points, 5);
            assert_eq!(g.winner, Some(Corp));
        } else {
            g.play([End]);
            assert_eq!(g.winner, Some(Runner));
        }
    }
}
