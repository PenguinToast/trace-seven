//! tests/matches/resourcesIce.test.ts — encounters opened from real turns.
use super::{resource_table::*, *};
use crate::{
    Action::{Answer, Runner as Pick, Select},
    Side::Runner,
    runner::Choice,
};

fn walls() -> Value {
    json!([{"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]},{"id":"archives","ice":["ice_wall"]}])
}
fn rez_ice(b: &mut Board) {
    until(b, |b| b.offers().iter().any(|a| a["kind"] == "rez"));
    b.kind("rez");
}
fn success(b: &Board) -> bool {
    !b.game.this_turn.successful.is_empty()
}

// resourcesIce:27
#[test]
fn voluntary_passage_pays_the_printed_cost_and_checks_the_same_wall() {
    for print in [
        "backstitching",
        "fransofia_ward",
        "charlatan",
        "baklan_bochkin",
    ] {
        for yes in [true, false] {
            let ready_ice = (print == "charlatan").then_some("rd");
            let mut b = deal(
                &[print],
                &[],
                json!({"servers":walls(),"corp":{"credits":20,"readyIce":ready_ice}}),
            );
            ready(&mut b, Runner);
            if print == "charlatan" {
                ability(&mut b, print);
                pick(&mut b, Pick(Choice::Run("rd".into())));
            } else {
                let site = if print == "backstitching" {
                    b.game.runner_state.this_turn.mark.clone().unwrap()
                } else {
                    "rd".to_owned()
                };
                b.run(&site);
                rez_ice(&mut b);
            }
            if print == "baklan_bochkin" {
                ability(&mut b, print);
                pick(&mut b, Pick(Choice::Amount(i16::from(yes))));
            } else {
                pick(&mut b, Answer(yes));
            }
            ready(&mut b, Runner);
            assert_eq!(success(&b), yes, "{print}");
            assert_eq!(b.game.runner.tags, u16::from(print == "baklan_bochkin"));
            assert_eq!(
                b.game.runner.credits,
                if yes && print == "charlatan" { 19 } else { 20 }
            );
            assert_eq!(
                installed(&b, print).is_some(),
                print == "charlatan" || (!yes && print != "baklan_bochkin")
            );
        }
    }
}

// resourcesIce:51
#[test]
fn only_the_nominated_server_replaces_the_stop_with_damage() {
    for site in ["hq", "rd", "archives", "remote1", "decline"] {
        let target = (site != "decline").then_some(site);
        let server = target.unwrap_or("hq");
        let mut servers = walls();
        servers
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote1","root":["pad_campaign"],"ice":["ice_wall"]}));
        let mut b = deal(
            &["tsakhia_bankhar_gantulga"],
            &[],
            json!({"servers":servers,"corp":{"readyIce":server}}),
        );
        pick(&mut b, Pick(Choice::Assign(target.map(String::from))));
        run_at(&mut b, server);
        ready(&mut b, Runner);
        assert_eq!(success(&b), target.is_some());
        assert_eq!(
            b.game.runner.hand.len(),
            if target.is_some() { 4 } else { 5 }
        );
    }
}

// resourcesIce:67
#[test]
fn preventing_the_toll_does_not_prevent_the_stop() {
    for prevent in [true, false] {
        let mut b = deal(
            &["hunting_grounds"],
            &[],
            json!({"servers":[{"id":"rd","ice":["tollbooth"]}],"corp":{"readyIce":"rd"}}),
        );
        run_at(&mut b, "rd");
        pick(&mut b, Answer(prevent));
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, if prevent { 20 } else { 17 });
        assert!(!success(&b));
    }
}

// resourcesIce:78
#[test]
fn a_transfer_after_passing_ice_preserves_damage_and_can_end_at_either_central() {
    for path in ["rd", "hq", "jack-out"] {
        let mut b = deal(
            &["slipstream"],
            &[],
            json!({"servers":[{"id":"rd","ice":["neural_katana"]},{"id":"hq","ice":["ice_wall"]}],"corp":{"readyIce":"rd"}}),
        );
        run_at(&mut b, "rd");
        let ice = b.game.server("hq").unwrap().ice[0].uid;
        until(&mut b, |b| b.game.actions().contains(&Select(ice)));
        pick(
            &mut b,
            if path == "rd" {
                Answer(false)
            } else {
                Select(ice)
            },
        );
        assert_eq!(installed(&b, "slipstream").is_some(), path == "rd");
        if path != "rd" {
            pick(&mut b, Answer(path == "jack-out"));
        }
        ready(&mut b, Runner);
        for name in ["rd", "hq"] {
            assert_eq!(
                b.game
                    .this_turn
                    .successful
                    .servers()
                    .iter()
                    .any(|s| s == name),
                path == name
            );
        }
        assert_eq!(b.game.runner.hand.len(), 2);
    }
}

// resourcesIce:95
#[test]
fn rezzing_during_a_run_unlocks_either_end_of_action_phase_reward() {
    for draw in [true, false] {
        let mut b = deal(
            &["underdome_irregulars"],
            &["jarogniew_mercs"],
            json!({"servers":walls()}),
        );
        play(&mut b, "jarogniew_mercs");
        run_at(&mut b, "hq");
        rez_ice(&mut b);
        end_runner(&mut b);
        reward(
            &mut b,
            if draw {
                crate::runner::Mode::Draw
            } else {
                crate::runner::Mode::RemoveTags
            },
        );
        assert_eq!(b.game.runner.tags, u16::from(draw));
        assert_eq!(b.game.runner.hand.len(), if draw { 6 } else { 4 });
    }
}

// resourcesIce:109
#[test]
fn breaker_bonuses_expire_at_the_end_of_the_correct_run_or_turn() {
    for print in ["dean_lister", "the_helpful_ai"] {
        let mut b = deal(
            &[print, "cleaver", "unity"],
            &[],
            json!({"servers":walls(),"corp":{"readyIce":"rd"}}),
        );
        let a = installed(&b, "cleaver").unwrap().uid;
        let other = installed(&b, "unity").unwrap().uid;
        let first = run::strength(&b.game, a).unwrap();
        let second = run::strength(&b.game, other).unwrap();
        run_at(&mut b, "rd");
        ability(&mut b, print);
        let uid = b.game.uid(a);
        b.choose(|o| o["card"] == uid);
        assert_eq!(
            run::strength(&b.game, a),
            Some(first + if print == "dean_lister" { 5 } else { 2 })
        );
        assert_eq!(run::strength(&b.game, other), Some(second));
        ready(&mut b, Runner);
        assert_eq!(
            run::strength(&b.game, a),
            Some(first + if print == "dean_lister" { 0 } else { 2 })
        );
        end_runner(&mut b);
        ready(&mut b, Runner);
        assert_eq!(run::strength(&b.game, a), Some(first));
    }
}

// resourcesIce:127
#[test]
fn a_failed_toll_run_still_rewards_the_first_stealth_payment() {
    for draw in [false, true] {
        let mut b = deal(
            &["net_mercur"],
            &["ghost_runner"],
            json!({"servers":[{"id":"rd","ice":["tollbooth"]}],"corp":{"readyIce":"rd"},"runner":{"credits":1}}),
        );
        play(&mut b, "ghost_runner");
        run_at(&mut b, "rd");
        reward(
            &mut b,
            if draw {
                crate::runner::Mode::Draw
            } else {
                crate::runner::Mode::Load
            },
        );
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, 0);
        assert!(installed(&b, "ghost_runner").is_none());
        assert_eq!(b.game.runner.hand.len(), if draw { 5 } else { 4 });
        assert_eq!(
            installed(&b, "net_mercur").unwrap().credits,
            i16::from(!draw)
        );
    }
}

// resourcesIce:145
#[test]
fn the_hq_success_unlocks_a_derez_on_one_of_two_remote_walls() {
    let mut b = deal(
        &["maxwell_james", "keros_mcintyre"],
        &[],
        json!({"servers":[{"id":"remote1","ice":["ice_wall","ice_wall"]}],"corp":{"readyIce":"remote1"}}),
    );
    let target = b.game.server("remote1").unwrap().ice[0].uid;
    run_at(&mut b, "hq");
    ability(&mut b, "maxwell_james");
    let uid = b.game.uid(target);
    b.choose(|o| o["card"] == uid);
    ready(&mut b, Runner);
    let ice = &b.game.server("remote1").unwrap().ice;
    assert_eq!(b.game.runner.credits, 22);
    assert!(!ice[0].rezzed && ice[1].rezzed);
    assert!(installed(&b, "maxwell_james").is_none());
}

// resourcesIce:161
#[test]
fn two_different_resources_break_the_first_and_last_modified_subroutines() {
    let mut b = deal(
        &["stick_and_poke", "kongamato", "gbahali"],
        &[],
        json!({"servers":walls(),"corp":{"readyIce":"hq"}}),
    );
    run_at(&mut b, "hq");
    ability(&mut b, "kongamato");
    assert_eq!(
        b.game
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [true, false]
    );
    ability(&mut b, "gbahali");
    ready(&mut b, Runner);
    assert!(success(&b));
    assert_eq!(b.game.runner.discard.len(), 2);
}

// resourcesIce:176
#[test]
fn passage_through_hq_spends_the_right_clicks_and_can_forbid_rez() {
    for print in ["logic_bomb", "always_be_running", "ddos"] {
        let mut b = deal(
            &[print],
            &[],
            json!({"servers":walls(),"corp":{"readyIce":(print!="ddos").then_some("hq")}}),
        );
        if print == "ddos" {
            ready(&mut b, Runner);
            ability(&mut b, print);
        }
        run_at(&mut b, "hq");
        if print != "ddos" {
            ability(&mut b, print);
        }
        until(&mut b, |b| {
            if print == "ddos" {
                assert!(!b.offers().iter().any(|a| a["kind"] == "rez"));
            }
            success(b)
        });
        assert_eq!(
            b.game.runner.clicks,
            match print {
                "logic_bomb" => 0,
                "ddos" => 3,
                _ => 1,
            }
        );
    }
}

// resourcesIce:188
#[test]
fn spending_to_weaken_then_trash_the_encountered_wall_takes_a_tag() {
    let print = "arruaceiras_crew";
    let mut b = deal(
        &[print],
        &[],
        json!({"servers":walls(),"corp":{"readyIce":"hq"}}),
    );
    run_at(&mut b, "hq");
    ability(&mut b, print);
    let wall = b.game.run.as_ref().unwrap().ice.unwrap();
    assert!(run::strength(&b.game, wall).unwrap() <= 0);
    ability(&mut b, print);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 18);
    assert_eq!(b.game.runner.tags, 1);
    assert!(b.game.corp.discard.iter().any(|p| p.uid == wall));
    assert!(success(&b));
}

// resourcesIce:202
#[test]
fn the_failed_facecheck_and_successful_follow_up_receive_distinct_rewards() {
    let wheel = "the_turning_wheel";
    let mut b = deal(
        &[
            "john_masanori",
            "compromised_employee",
            "ice_analyzer",
            wheel,
        ],
        &[],
        json!({"servers":walls()}),
    );
    run_at(&mut b, "rd");
    rez_ice(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, 21);
    assert_eq!(installed(&b, "ice_analyzer").unwrap().credits, 1);
    assert_eq!(installed(&b, wheel).unwrap().power, 1);
    run_at(&mut b, "hq");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.hand.len(), 6);
    assert_eq!(installed(&b, wheel).unwrap().power, 2);
}
