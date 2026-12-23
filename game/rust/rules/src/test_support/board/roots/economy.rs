use super::*;

fn paid_rez(print: &str, credits: i16, bad_pub: u8) -> (Board, Uid, i16) {
    let mut b = table();
    let root = install(&mut b, print, "new");
    b.game.corp.credits = credits;
    b.game.bad_pub = bad_pub;
    start(&mut b);
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
    finish(&mut b);
    assert!(piece(&b, root).rezzed);
    let remaining = credits - piece(&b, root).id.card().cost.unwrap();
    (b, root, remaining)
}

#[test]
fn rezzing_loads_the_printed_reserve_after_paying() {
    for (print, credits, power, publicity) in [
        ("adonis_campaign", 12, 0, 0),
        ("eve_campaign", 16, 0, 0),
        ("marilyn_campaign", 8, 0, 0),
        ("anthill_excavation_contract", 8, 0, 0),
        ("otto_campaign", 6, 0, 0),
        ("private_contracts", 14, 0, 0),
        ("regolith_mining_license", 15, 0, 0),
        ("dr_vientiane_keeling", 0, 1, 0),
        ("nico_campaign", 9, 0, 0),
        ("launch_campaign", 6, 0, 0),
        ("public_support", 0, 3, 0),
        ("rex_campaign", 0, 3, 0),
        ("drudge_work", 0, 3, 0),
        ("nihilo_agent", 0, 3, 0),
        ("perfect_recall", 0, 1, 0),
        ("urban_renewal", 0, 3, 0),
        ("superdeep_borehole", 0, 0, 6),
    ] {
        let (b, root, remaining) = paid_rez(print, 30, 0);
        assert_eq!(b.game.corp.credits, remaining, "{print}");
        let p = piece(&b, root);
        assert_eq!(
            (p.credits, p.power, p.publicity),
            (credits, power, publicity),
            "{print}"
        );
    }
}

#[test]
fn immediate_rez_effects_resolve_once() {
    for (print, bp, gain, draw) in [
        ("spin_doctor", 1, 0, 2),
        ("elizabeth_mills", 0, 0, 0),
        ("reality_threedee", 2, 0, 0),
        ("advanced_assembly_lines", 1, 3, 0),
        ("lily_lockwell", 1, 0, 3),
    ] {
        let (b, _, remaining) = paid_rez(print, 5, 1);
        assert_eq!(
            (b.game.bad_pub, b.game.corp.credits, b.game.corp.hand.len()),
            (bp, remaining + gain, 6 + draw),
            "{print}"
        );
    }
}

#[test]
fn final_payouts_and_turn_triggers_include_the_separate_mandatory_draw() {
    for (print, gain, draw, grip) in [
        ("adonis_campaign", 3, 0, 5),
        ("eve_campaign", 2, 0, 5),
        ("anthill_excavation_contract", 4, 1, 5),
        ("nico_campaign", 3, 1, 5),
        ("pad_campaign", 1, 0, 5),
        ("refuge_campaign", 2, 0, 5),
        ("ubiquitous_vig", 3, 0, 5),
        ("public_health_portal", 2, 0, 5),
        ("otto_campaign", 2, 0, 5),
        ("launch_campaign", 2, 0, 5),
        ("commercial_bankers_group", 3, 0, 5),
        ("bio_ethics_association", 0, 0, 4),
        ("bladderwort", 1, 0, 4),
        ("expo_grid", 1, 0, 5),
        ("illegal_arms_factory", 1, 1, 5),
        ("mental_health_clinic", 1, 0, 5),
        ("palana_agroplex", 0, 1, 6),
        ("public_access_plaza", 1, 0, 5),
        ("reality_threedee", 2, 0, 5),
        ("server_diagnostics", 2, 0, 5),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        match print {
            "expo_grid" => {
                let server = site(&b, root);
                live(&mut b, "regolith_mining_license", &server);
            }
            "reality_threedee" => b.game.runner.tags = 1,
            "ubiquitous_vig" => edit(&mut b, root).advancement = 3,
            _ => {}
        }
        let last = piece(&b, root).credits > 0;
        if last {
            edit(&mut b, root).credits = gain;
        }
        b.game.corp.credits = 3;
        start(&mut b);
        assert_eq!(
            (
                b.game.corp.credits,
                b.game.corp.hand.len(),
                b.game.runner.hand.len()
            ),
            (3 + gain, 6 + draw, grip),
            "{print}"
        );
        assert_eq!(has(&b.game.corp.discard, root), last, "{print}");
        assert_eq!(installed(&b, root), !last, "{print}");
        assert_eq!(
            b.game.corp.clicks,
            if print == "otto_campaign" { 5 } else { 3 },
            "{print}"
        );
    }
}

#[test]
fn start_of_turn_updates_the_correct_counter() {
    for (print, adv, power, credits, publicity) in [
        ("anson_rose", 1, 0, 0, 0),
        ("cold_site_server", 0, 0, 0, 0),
        ("janaina_jk_dumont_kindelan", 0, 0, 3, 0),
        ("dr_vientiane_keeling", 0, 2, 0, 0),
        ("superdeep_borehole", 0, 0, 0, 5),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        if print == "cold_site_server" {
            edit(&mut b, root).power = 3;
        }
        start(&mut b);
        let p = piece(&b, root);
        assert_eq!(
            (p.advancement, p.power, p.credits, p.publicity),
            (adv, power, credits, publicity),
            "{print}"
        );
        if print == "superdeep_borehole" {
            assert_eq!(b.game.bad_pub, 1);
        }
    }
}

#[test]
fn last_power_counter_scores_support_or_detonates_renewal() {
    for print in ["public_support", "urban_renewal"] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        edit(&mut b, root).power = 1;
        start(&mut b);
        if print == "public_support" {
            assert!(has(&b.game.corp.scored, root));
        } else {
            assert!(has(&b.game.corp.discard, root));
            assert_eq!(b.game.runner.hand.len(), 1);
        }
    }
}

#[test]
fn activated_economy_charges_the_right_cost_and_spends_the_right_copy() {
    for (print, clicks, gain, draw, spent, power) in [
        ("calvin_b4l3y", 1, 0, 2, false, 0),
        ("jackson_howard", 1, 0, 2, false, 0),
        ("nanoetching_matrix", 1, 2, 0, false, 0),
        ("regolith_mining_license", 1, 3, 0, false, 0),
        ("it_department", 1, 0, 0, false, 1),
        ("mark_yale", 0, 2, 0, true, 0),
        ("working_prototype", 1, 3, 0, false, 0),
        ("capital_investors", 1, 2, 0, false, 0),
        ("private_contracts", 1, 2, 0, true, 0),
        ("cold_site_server", 1, 0, 0, false, 1),
        ("docklands_crackdown", 2, 0, 0, false, 1),
        ("melange_mining_corp", 3, 7, 0, false, 0),
        ("bass_ch1r180g4", -1, 0, 0, true, 0),
        ("haas_arcology_ai", -1, 0, 0, false, 0),
        ("nasx", 1, 4, 0, true, 0),
        ("c_i_fund", 0, 6, 0, true, 0),
        ("echo_chamber", 3, 0, 0, false, 0),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        match print {
            "haas_arcology_ai" => edit(&mut b, root).advancement = 1,
            "private_contracts" => edit(&mut b, root).credits = 2,
            "nasx" => edit(&mut b, root).power = 2,
            _ => {}
        }
        begin(&mut b);
        if print == "c_i_fund" {
            amount(&mut b, root, 0);
            finish(&mut b);
            edit(&mut b, root).credits = 8;
        } else {
            finish(&mut b);
        }
        let before = b.game.corp.credits;
        if print == "jackson_howard" {
            ability(&mut b, root, 0);
        } else {
            activate(&mut b, root);
        }
        assert_eq!(
            (
                i16::from(b.game.corp.clicks),
                b.game.corp.credits,
                b.game.corp.hand.len()
            ),
            (3 - clicks, before + gain, 6 + draw),
            "{print}"
        );
        assert_eq!(has(&b.game.corp.discard, root), spent, "{print}");
        if print == "echo_chamber" {
            assert!(has(&b.game.corp.scored, root));
        }
        if power > 0 {
            assert_eq!(piece(&b, root).power, power, "{print}");
        }
    }
}
