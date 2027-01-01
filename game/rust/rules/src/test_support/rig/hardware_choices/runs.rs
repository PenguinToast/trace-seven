//! Run routing, bypasses, breach replacements and the exact costs of
//! using installed cards while a run is still in progress.
use super::*;

// hardware:doppelganger
#[test]
fn the_extra_server_is_offered_only_after_accepting_the_second_run() {
    for yes in [true, false] {
        let mut plan = vec![Run("hq"), Answer(yes)];
        if yes {
            plan.push(Server("rd"));
        }
        let b = scenario("doppelganger", json!({}), &plan);
        assert_eq!(
            b.game.this_turn.ran.servers(),
            if yes { vec!["hq", "rd"] } else { vec!["hq"] }
        );
    }
}

// hardware:maglectric_rapid_748_mod,cataloguer
#[test]
fn optional_replacements_spend_only_on_acceptance() {
    for yes in [true, false] {
        let b = scenario(
            "maglectric_rapid_748_mod",
            json!({"root":[{"id":"pad_campaign","rezzed":true},{"id":"crisium_grid","rezzed":true}]}),
            &[Run("hq"), Answer(yes)],
        );
        assert_eq!(
            b.game
                .server("remote1")
                .unwrap()
                .root
                .iter()
                .filter(|p| p.rezzed)
                .count(),
            2 - usize::from(yes)
        );
        let b = scenario(
            "cataloguer",
            json!({"rig":[{"id":"cataloguer","counters":{"power":3}}]}),
            &[Run("rd"), Answer(yes)],
        );
        assert_eq!(
            installed(&b, "cataloguer").unwrap().power,
            3 - i16::from(yes)
        );
    }
}

// hardware:archives_interface,archives_interface orders two replacements
#[test]
fn one_and_two_replacements_leave_the_other_archive_copy_in_place() {
    for copies in [1, 2] {
        for yes in [true, false] {
            let b = scenario(
                "archives_interface",
                json!({"rig":vec!["archives_interface";copies],"archives":&CORP[..2]}),
                &[Run("archives"), Answer(yes)],
            );
            assert_eq!(b.game.corp.discard.len(), 2 - usize::from(yes));
        }
    }
}

// hardware:carnivore
#[test]
fn trashing_a_zero_access_cost_operation_requires_two_grip_copies() {
    let b = scenario(
        "carnivore",
        json!({}),
        &[Run("hq"), AccessSource("carnivore")],
    );
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(b.game.corp.discard[0].id.name(), "hedge_fund");
}

// hardware:dorm_computer,reboot_stim_graft,net_ready_eyes
#[test]
fn a_run_spends_one_power_or_boosts_a_specific_breaker() {
    for print in ["dorm_computer", "reboot_stim_graft"] {
        let b = scenario(
            print,
            json!({"rig":[{"id":print,"counters":{"power":3}}]}),
            &[Use(print), Server("hq")],
        );
        assert_eq!(installed(&b, print).unwrap().power, 2);
    }
    let b = scenario(
        "net_ready_eyes",
        json!({"rig":["net_ready_eyes","corroder","mimic"]}),
        &[Run("hq"), Card("corroder")],
    );
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}

// hardware:severnius_stim_implant
#[test]
fn both_centrals_can_take_one_or_two_more_accesses_for_two_cards_each() {
    for n in [2, 4] {
        for site in ["hq", "rd"] {
            let b = scenario(
                "severnius_stim_implant",
                json!({"hand":&DECK[..4]}),
                &[Use("severnius_stim_implant"), Count(n), Server(site)],
            );
            assert_eq!(b.game.this_turn.successful.servers(), [site]);
            assert_eq!(b.game.runner.discard.len(), n as usize);
        }
    }
}

// hardware:blackguard,zamba
#[test]
fn exposing_a_forfeit_rez_requires_corp_consent_and_exposure_income_is_optional() {
    for yes in [true, false] {
        for print in ["blackguard", "zamba"] {
            let b = scenario(
                print,
                json!({"flags":{"success:hq":1},"rig":[print,"lemuria_codecracker"],"ice":[{"id":"archer","rezzed":false}],"scored":["hostile_takeover"]}),
                &[Use("lemuria_codecracker"), Answer(yes)],
            );
            assert_eq!(
                b.game.runner.credits,
                29 + i16::from(print == "zamba" && yes)
            );
            let ice = &b.game.server("hq").unwrap().ice[0];
            let paid = print == "blackguard" && yes;
            assert_eq!(ice.rezzed, paid);
            assert_eq!(
                b.game.corp.credits,
                30 - if paid { ice.id.card().cost.unwrap() } else { 0 },
            );
            assert_eq!(
                b.game.corp.scored.len(),
                usize::from(!(print == "blackguard" && yes))
            );
        }
    }
}

// hardware:gpi_net_tap
#[test]
fn a_jack_out_trashes_the_hardware_but_only_exposure_records_the_ice() {
    for expose in [true, false] {
        for jack in [true, false] {
            let b = scenario(
                "gpi_net_tap",
                json!({"ice":[{"id":"ice_wall","rezzed":false}]}),
                &[Run("hq"), Answer(expose), Answer(jack)],
            );
            let ice = &b.game.server("hq").unwrap().ice[0];
            assert_eq!(ice.runner_seen, expose);
            assert!(!ice.rezzed);
            assert_eq!(installed(&b, "gpi_net_tap").is_some(), !jack);
            assert_eq!(b.game.this_turn.successful.is_empty(), jack);
        }
    }
}

// hardware:capybara reacts to a bypass,jeitinho reacts to a bypass
#[test]
fn after_bypass_hardware_can_leave_play_or_be_installed_from_the_heap() {
    for yes in [true, false] {
        for print in ["capybara", "jeitinho"] {
            let in_heap = print == "jeitinho";
            let b = scenario(
                print,
                json!({"rig":if in_heap{vec![]}else{vec![print]},"heap":[print],"hand":["inside_job"],"ice":["ice_wall"],"scored":["priority_requisition"]}),
                &[Play("inside_job"), Server("hq"), Answer(yes)],
            );
            assert_eq!(b.game.server("hq").unwrap().ice[0].rezzed, in_heap || !yes);
            assert_eq!(installed(&b, print).is_some(), in_heap == yes);
        }
    }
}

// hardware:flip_switch responds to a trace with 1 installed,flip_switch responds to a trace with 2 installed
#[test]
fn a_trace_response_trashes_exactly_one_selected_copy() {
    for copies in [1, 2] {
        for yes in [true, false] {
            let b = scenario(
                "flip_switch",
                json!({"rig":vec!["flip_switch";copies],"ice":["shadow"]}),
                &[Run("hq"), if copies == 1 { Answer(yes) } else { Take(yes) }],
            );
            assert_eq!(b.game.rig.len(), copies - usize::from(yes));
        }
    }
}

// hardware:security_chip
#[test]
fn the_chip_is_spent_even_when_declining_a_boost_or_stopping_at_one_cloud_breaker() {
    for choices in [
        vec![Take(false)],
        vec![Card("corroder")],
        vec![Card("gs_striker_m1"), Take(false)],
        vec![Card("gs_striker_m1"), Card("gs_shrike_m2")],
    ] {
        let mut plan = vec![Run("hq"), Use("security_chip")];
        plan.extend(choices);
        let b = scenario(
            "security_chip",
            json!({"rig":["security_chip","corroder","gs_striker_m1","gs_shrike_m2","rabbit_hole"],"ice":["ice_wall"]}),
            &plan,
        );
        assert!(installed(&b, "security_chip").is_none());
    }
}

// hardware:boomerang can shuffle a copy after use
#[test]
fn selecting_a_trash_breaker_after_use_puts_one_copy_in_the_stack() {
    for take in [true, false] {
        let b = scenario(
            "boomerang",
            json!({"rig":[],"ice":["ice_wall"],"hand":["boomerang"]}),
            &[Play("boomerang"), Run("hq"), ById("boomerang"), Take(take)],
        );
        assert_eq!(b.game.runner.deck.len(), DECK.len() + usize::from(take));
    }
}
