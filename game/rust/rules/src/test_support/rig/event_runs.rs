//! Costs, rewards and second runs from matches/eventRuns.
use super::runner_table::{Pick::*, Table};
use crate::{Action, Side};

#[test]
fn a_second_rd_run_has_no_click_cost_and_can_pay_a_success_bonus() {
    for print in ["data_breach", "mobius"] {
        for yes in [false, true] {
            let mut t = Table::new(print);
            t.top("project_atlas", 2);
            t.play_with(&[Answer(yes)]);
            assert_eq!(t.b.game.runner.points, if yes { 4 } else { 2 });
            assert_eq!(t.b.game.runner.clicks, 5);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance + if yes && print == "mobius" { 4 } else { 0 }
            );
        }
    }
}

#[test]
fn a_prohibited_follow_up_finishes_the_original_run_in_either_trigger_order() {
    const ID: &str = "zahya_sadeghi_versatile_smuggler";
    for first in [ID, "mobius"] {
        let mut t = Table::new("mobius");
        t.b.game.runner.identity.id = crate::id(ID).unwrap();
        t.put("excalibur", "rd", true);
        t.rig("red_team");
        t.top("project_atlas", 2);
        // The driver reopens each decision, including the blocked route.
        // If Mobius resolves first, Zahya must still have her opportunity.
        t.play_with(&[Print(first), Answer(true), Answer(true)]);
        assert!(t.b.game.run.is_none());
        assert!(t.discarded(t.source));
        assert_eq!(t.b.game.runner.points, 2);
        assert_eq!(t.b.game.runner.credits, t.balance + 1);
        assert!(t.b.game.runner_state.turn_effects.runs_blocked);

        t.end_turn();
        t.end_turn();
        t.b.card("red_team");
        t.b.choose(|a| a["mode"] == "hq");
        assert_eq!(t.b.game.run.as_ref().unwrap().server, "hq");
    }
}

#[test]
fn a_run_prohibition_warns_before_spending_the_click_but_cannot_launch_a_run() {
    let mut t = Table::new("sure_gamble");
    let team = t.rig("red_team");
    t.put("excalibur", "rd", true);
    t.top("project_atlas", 1);
    t.run("rd", &[]);
    let menu = t.b.offers();
    let row = menu.iter().find(|a| a["id"] == "red_team").unwrap();
    assert_eq!(row["secondary"], true);
    assert_eq!(row["runTargets"], serde_json::json!([]));
    assert!(!row["playWarningMessage"].is_null());
    assert!(!menu.iter().any(|a| a["kind"] == "run"));
    let before = t.b.game.runner.clicks;
    t.b.card("red_team");
    assert_eq!(
        t.b.game.actions(),
        [Action::Runner(crate::runner::Choice::Pass)]
    );
    t.finish(&[]);
    assert_eq!(t.b.game.runner.clicks, before - 1);
    assert_eq!(t.b.game.piece(team).unwrap().credits, 12);
    assert!(t.b.game.run.is_none());
    assert_eq!(t.b.game.this_turn.ran.servers(), ["rd"]);
}

#[test]
fn direct_access_can_shuffle_the_resolving_copy_back_on_success() {
    for yes in [false, true] {
        let mut t = Table::new("direct_access");
        t.add("project_atlas");
        t.play_with(&[Site("hq"), Answer(yes)]);
        assert_eq!(t.b.game.runner.points, 2);
        assert_eq!(t.in_stack(t.source), yes);
        assert_eq!(t.discarded(t.source), !yes);
    }
}

#[test]
fn unrezzed_ice_counts_for_the_run_and_the_printed_payout() {
    for (print, gain) in [
        ("bravado", 7),
        ("high_stakes_job", 12),
        ("blackmail", 0),
        ("dirty_laundry", 5),
        ("early_bird", 0),
        ("reboot_futureproofing", 0),
        ("clean_getaway", 6),
    ] {
        let mut t = Table::new(print);
        t.b.game.bad_pub = 1;
        t.put("ice_wall", "hq", false);
        t.put("ice_wall", "rd", false);
        t.add("project_atlas");
        if print == "blackmail" {
            t.event_start();
            t.b.choose(|a| a["mode"] == "hq" || a["server"] == "hq");
            t.deny_rez();
        } else {
            t.play_with(&[Site("hq")]);
        }
        assert_eq!(t.b.game.runner.points, 2, "{print}");
        assert_eq!(t.b.game.runner.credits, t.balance + gain, "{print}");
        assert_eq!(
            t.b.game.runner.clicks,
            if print == "early_bird" { 6 } else { 5 },
            "{print}"
        );
        if print == "reboot_futureproofing" {
            assert!(t.in_rig(t.source));
            assert_eq!(t.piece().credits, 7);
        }
    }
}

#[test]
fn bravado_never_pays_for_an_empty_board() {
    let mut t = Table::new("bravado");
    t.play();
    assert_eq!(t.b.game.runner.credits, t.balance);
    assert!(t.b.game.this_turn.successful.is_empty());
}

#[test]
fn bravado_skips_a_defended_remote_when_front_company_bars_it() {
    let mut t = Table::new("bravado");
    t.b.game.active = Side::Corp;
    t.put("front_company", "new", true);
    t.b.game.active = Side::Runner;
    let goal = t.put("project_atlas", "new", false);
    t.put("ice_wall", "remote2", false);
    t.event_with(&[], &[Mode("skip")]);
    assert_eq!(t.b.game.runner.credits, t.balance);
    assert!(t.b.game.this_turn.ran.is_empty());
    assert!(t.on_board(goal));
}

#[test]
fn marathon_returns_the_click_and_card_only_on_success_and_locks_the_site() {
    for success in [false, true] {
        let mut t = Table::new("marathon");
        t.put("project_atlas", "new", false);
        t.put("project_atlas", "new", false);
        t.put("ice_wall", "remote1", !success);
        t.play_with(&[Site("remote1")]);
        assert_eq!(t.b.game.runner.clicks, 5 + u8::from(success));
        assert_eq!(t.copies().contains(&t.source), success);
        assert_eq!(t.discarded(t.source), !success);
        assert_eq!(t.b.game.runner.points, if success { 2 } else { 0 });
        assert!(!t.b.game.actions().contains(&Action::Run("remote1".into())));
    }
}

#[test]
fn mad_dash_scores_itself_only_on_a_steal_and_otherwise_causes_meat_damage() {
    for steal in [false, true] {
        let mut t = Table::new("mad_dash");
        let card = t.add("diesel");
        if steal {
            t.add("project_atlas");
        }
        t.play_with(&[Site("hq")]);
        assert_eq!(t.copies().contains(&card), steal);
        assert_eq!(t.discarded(card), !steal);
        assert_eq!(t.b.game.runner.points, if steal { 3 } else { 0 });
        assert_eq!(
            t.b.game.runner.scored.iter().any(|p| p.uid == t.source),
            steal
        );
        assert_eq!(t.discarded(t.source), !steal);
    }
}

#[test]
fn bahia_bands_can_install_a_just_drawn_card_or_pay_for_a_trash() {
    for earn in [false, true] {
        let mut t = Table::new("bahia_bands");
        t.b.game.runner.tags = 1;
        let p = t.stack_top("cleaver");
        t.top("torch", 1);
        let target = t.put("pad_campaign", "new", false);
        let (first, second) = if earn {
            ("get-4-credits-for-trashing", "remove-1-tag")
        } else {
            ("draw-2-cards", "install-at-a-1-credit-discount")
        };
        t.event_with(
            &[Site("remote1"), Mode(first), Mode(second)],
            &[Card(p), Access("trash")],
        );
        assert!(t.in_archives(target));
        assert_eq!(t.in_stack(p), earn);
        assert_eq!(t.in_rig(p), !earn);
        assert_eq!(t.copies().len(), usize::from(!earn));
        assert_eq!(t.b.game.runner.tags, u16::from(!earn));
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if earn { 0 } else { 6 }
        );
    }
}

#[test]
fn into_the_depths_grants_three_distinct_rewards_after_three_ice() {
    for install in [false, true] {
        let mut t = Table::new("into_the_depths");
        let revolver = t.rig("revolver");
        let p = t.stack_top("cleaver");
        for _ in 0..3 {
            t.put("ice_wall", "hq", false);
        }
        t.play_with(&[
            Site("hq"),
            Mode("install-a-program-from-the-stack"),
            if install { Card(p) } else { Mode("decline") },
            Mode(if install {
                "charge-an-installed-card"
            } else {
                "gain-4-credits"
            }),
        ]);
        assert_eq!(t.b.game.piece(revolver).unwrap().power, 7);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + if install { 1 } else { 4 }
        );
        assert_eq!(t.in_stack(p), !install);
        assert_eq!(t.in_rig(p), install);
    }
}

#[test]
fn cold_read_funds_two_breakers_and_trashes_only_the_selected_user() {
    let mut t = Table::new("cold_read");
    let a = t.rig("cleaver");
    let b = t.rig("torch");
    t.rez("ice_wall");
    t.rez("enigma");
    t.add("project_atlas");
    t.play_with(&[
        Site("hq"),
        Kind("dynamic-ability"),
        Kind("dynamic-ability"),
        Select(a),
    ]);
    assert_eq!(t.b.game.runner.credits, t.balance);
    assert_eq!(t.b.game.runner.points, 2);
    assert!(t.discarded(a));
    assert!(t.in_rig(b));
}

#[test]
fn stimhack_spends_temporary_credits_then_deals_core_damage() {
    let mut t = Table::new("stimhack");
    let lost = t.add("diesel");
    t.rig("cleaver");
    t.rez("ice_wall");
    t.add("project_atlas");
    t.play_with(&[Site("hq"), Kind("dynamic-ability")]);
    assert_eq!(t.b.game.runner.credits, t.balance);
    assert_eq!(t.b.game.runner.points, 2);
    assert!(t.discarded(lost));
    assert_eq!(t.b.game.runner.core, 1);
}

#[test]
fn the_noble_path_survives_katana_with_an_empty_grip() {
    let mut t = Table::new("the_noble_path");
    t.add("diesel");
    t.rez("neural_katana");
    t.add("project_atlas");
    t.play_with(&[Site("hq")]);
    assert!(t.copies().is_empty());
    assert_eq!(t.b.game.runner.points, 2);
}

#[test]
fn leverage_blocks_damage_unless_the_corp_takes_two_bad_publicity() {
    for yes in [false, true] {
        let mut t = Table::new("leverage");
        for _ in 0..4 {
            t.add("diesel");
        }
        t.rez("neural_katana");
        t.all_centrals();
        t.play_with(&[Answer(yes)]);
        t.run("hq", &[]);
        assert_eq!(t.copies().len(), if yes { 1 } else { 4 });
        assert_eq!(t.b.game.bad_pub, if yes { 2 } else { 0 });
    }
}

#[test]
fn on_the_lam_can_prevent_part_or_all_of_the_damage_or_remain_hosted() {
    for n in [0, 2, 3] {
        let mut t = Table::new("on_the_lam");
        let host = t.rig("daily_casts");
        t.rig("daily_casts");
        for _ in 0..3 {
            t.add("diesel");
        }
        t.rez("neural_katana");
        t.play_with(&[Card(host)]);
        assert_eq!(t.piece().host, Some(host));
        t.run("hq", &[Number(n)]);
        assert_eq!(t.copies().len(), n as usize);
        if n == 0 {
            assert_eq!(t.piece().host, Some(host));
        } else {
            assert!(t.discarded(t.source));
        }
    }
}

#[test]
fn out_of_the_ashes_offers_a_second_run_from_the_heap_before_spending_clicks() {
    for again in [false, true] {
        let mut t = Table::new("out_of_the_ashes");
        t.top("project_atlas", 1);
        t.play_with(&[Site("archives")]);
        t.end_turn();
        if again {
            t.end_with(&[Answer(true), Site("hq")]);
        } else {
            t.end_with(&[Answer(false)]);
        }
        assert_eq!(t.b.game.runner.points, if again { 2 } else { 0 });
        assert_eq!(t.removed_source(), again);
        assert_eq!(t.b.game.runner.clicks, 4);
    }
}

#[test]
fn fixed_central_events_pay_up_front_and_reward_only_successful_runs() {
    for (print, server, points) in [
        ("the_makers_eye", "rd", 3),
        ("finality", "rd", 4),
        ("deep_data_mining", "rd", 5),
        ("legwork", "hq", 3),
        ("tailgate", "hq", 3),
        ("joy_ride", "rd", 1),
        ("hot_pursuit", "hq", 1),
        ("transfer_of_wealth", "hq", 1),
    ] {
        for stop in [false, true] {
            let mut t = Table::new(print);
            if print == "finality" {
                t.add("diesel");
            }
            if print == "transfer_of_wealth" {
                t.b.game.corp.credits = 1;
            }
            if server == "rd" {
                t.top("hostile_takeover", 6);
            } else {
                for _ in 0..6 {
                    t.add("hostile_takeover");
                }
            }
            t.put("ice_wall", server, stop);
            t.play();
            assert_eq!(
                t.b.game.runner.points,
                if stop { 0 } else { points },
                "{print}"
            );
            assert_eq!(
                t.b.game.runner.tags,
                u16::from(!stop && matches!(print, "hot_pursuit" | "transfer_of_wealth")),
                "{print}"
            );
            let gain = match print {
                "hot_pursuit" => 9,
                "transfer_of_wealth" => 2,
                _ => 0,
            };
            assert_eq!(
                t.b.game.runner.credits,
                t.balance + i16::from(print == "tailgate") + if stop { 0 } else { gain },
                "{print}"
            );
            if print == "transfer_of_wealth" {
                assert_eq!(t.b.game.corp.credits, i16::from(stop));
            }
            assert_eq!(
                t.copies().len(),
                if !stop && print == "joy_ride" { 5 } else { 0 },
                "{print}"
            );
            assert_eq!(
                t.b.game.runner.core,
                u8::from(print == "finality"),
                "{print}"
            );
        }
    }
}

#[test]
fn hosted_run_cash_pays_for_trash_without_retaining_the_change() {
    for print in ["overclock", "concerto"] {
        let mut t = Table::new(print);
        let target = t.put("pad_campaign", "new", false);
        let extra = t.stack_top("cleaver");
        t.play_with(&[Site("remote1"), Access("trash")]);
        assert!(t.in_archives(target));
        assert_eq!(t.copies().contains(&extra), print == "concerto");
        assert_eq!(t.in_stack(extra), print != "concerto");
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - i16::from(print == "concerto")
        );
    }
}

#[test]
fn by_popular_demand_runs_four_times_before_passing_the_turn() {
    let mut t = Table::new("reboot_by_popular_demand");
    for _ in 0..4 {
        t.add("hostile_takeover");
    }
    t.play_with(&[Site("hq"); 4]);
    assert_eq!(t.b.game.runner.points, 4);
    assert_eq!(t.b.game.active, Side::Corp);
}

#[test]
fn raindrops_cut_stone_counts_only_resolved_subroutines_including_the_last_one() {
    for pay in [false, true] {
        let mut t = Table::new("raindrops_cut_stone");
        t.rig("cleaver");
        t.rez("ice_wall");
        t.add("project_atlas");
        t.event_with(
            &[Site("hq")],
            if pay { &[Kind("dynamic-ability")] } else { &[] },
        );
        assert_eq!(t.copies().len(), usize::from(!pay));
        assert_eq!(t.b.game.runner.credits, t.balance + 3 - i16::from(pay));
        assert_eq!(t.b.game.runner.points, if pay { 2 } else { 0 });
    }
}

#[test]
fn maintenance_access_skips_hq_ice_and_never_breaches_archives() {
    let mut t = Table::new("maintenance_access");
    let a = t.archives("project_atlas");
    let b = t.add("project_atlas");
    t.rez("ice_wall");
    t.play();
    assert_eq!(t.b.game.runner.clicks, 4);
    assert!(t.in_archives(a));
    assert!(t.b.game.runner.scored.iter().any(|p| p.uid == b));
}

#[test]
fn trick_shot_retains_credits_for_a_remote_after_success_or_failure() {
    for stop in [false, true] {
        for again in [false, true] {
            let mut t = Table::new("trick_shot");
            if stop {
                t.put("ice_wall", "rd", true);
            }
            t.top("project_atlas", 2);
            let target = t.put("pad_campaign", "new", false);
            if again {
                t.play_with(&[Answer(true), Access("trash")]);
            } else {
                t.play_with(&[Answer(false)]);
            }
            assert_eq!(t.b.game.runner.points, if stop { 0 } else { 4 });
            assert_eq!(t.in_archives(target), again);
            assert_eq!(t.on_board(target), !again);
            assert_eq!(t.b.game.runner.credits, t.balance);
        }
    }
}

#[test]
fn aircheck_can_pay_for_a_remote_only_after_central_success() {
    for route in [None, Some(false), Some(true)] {
        let mut t = Table::new("aircheck");
        let target = t.put("pad_campaign", "new", false);
        if route.is_none() {
            t.rez("ice_wall");
        }
        let mut picks = vec![Site("hq")];
        if let Some(yes) = route {
            picks.push(Answer(yes));
            if yes {
                picks.push(Access("trash"));
            }
        }
        t.play_with(&picks);
        assert_eq!(t.b.game.runner.credits, t.balance);
        assert_eq!(t.in_archives(target), route == Some(true));
        assert_eq!(t.on_board(target), route != Some(true));
    }
}

#[test]
fn on_the_lam_keeps_the_account_siphon_payout_while_avoiding_tags() {
    for n in 0..=2 {
        let mut t = Table::new("on_the_lam");
        let event = t.add("account_siphon");
        let host = t.rig("daily_casts");
        t.play();
        t.play_card(event, &[Number(5), Number(n)]);
        assert_eq!(t.b.game.runner.credits, t.balance + 10);
        assert_eq!(t.b.game.runner.tags, 2 - n as u16);
        if n == 0 {
            assert_eq!(t.piece().host, Some(host));
        } else {
            assert!(t.discarded(t.source));
        }
    }
}

#[test]
fn into_the_depths_grants_only_the_selected_reward_for_one_ice() {
    for (mode, gain, power) in [
        ("gain-4-credits", 4, 6),
        ("charge-an-installed-card", 0, 7),
        ("install-a-program-from-the-stack", -3, 6),
    ] {
        let mut t = Table::new("into_the_depths");
        let revolver = t.rig("revolver");
        let p = t.stack_top("cleaver");
        t.put("ice_wall", "hq", false);
        t.event_with(&[Site("hq"), Mode(mode)], &[Card(p)]);
        assert_eq!(t.b.game.piece(revolver).unwrap().power, power);
        assert_eq!(t.b.game.runner.credits, t.balance + gain);
        assert_eq!(t.in_rig(p), gain < 0);
        assert_eq!(t.in_stack(p), gain >= 0);
    }
}
