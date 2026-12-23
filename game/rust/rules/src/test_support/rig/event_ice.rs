//! Printed ice interactions, exposure costs and run choices from matches/eventIce.
use super::runner_table::{Pick::*, Table};
use crate::{Action, Occurrence, Uid, runner::Choice};

fn protects(t: &Table, uid: Uid, server: &str) -> bool {
    t.b.game
        .server(server)
        .unwrap()
        .ice
        .iter()
        .any(|p| p.uid == uid)
}

#[test]
fn falsified_credentials_pays_only_for_the_type_actually_exposed() {
    use crate::Kind::*;
    for kind in [
        Agenda, Asset, Event, Hardware, Ice, Identity, Operation, Program, Resource, Upgrade,
    ] {
        let mut t = Table::new("falsified_credentials");
        let target = t.put("pad_campaign", "new", false);
        t.put("project_atlas", "new", false);
        let index = crate::effects::pile::PREDICTIONS
            .iter()
            .position(|&k| k == kind)
            .unwrap();
        t.play_with(&[Number(index as i16), Card(target)]);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + if kind == Asset { 5 } else { 0 }
        );
        let card = t.b.game.piece(target).unwrap();
        assert!(card.runner_seen);
        assert!(!card.rezzed);
    }
}

#[test]
fn rigged_results_only_bypasses_the_chosen_ice_for_a_wrong_guess() {
    for n in 0..=2 {
        for correct in [false, true] {
            let mut t = Table::new("rigged_results");
            let ice = t.rez("ice_wall");
            t.put("ice_wall", "rd", true);
            t.add("project_atlas");
            t.event_start();
            for amount in [n, if correct { n } else { (n + 1) % 3 }] {
                t.choose_action(Action::Runner(Choice::Amount(amount)));
            }
            t.finish_with(&[], &[Card(ice)]);
            assert_eq!(t.b.game.runner.credits, t.balance - n);
            assert_eq!(t.b.game.runner.points, if correct { 0 } else { 2 });
        }
    }
}

#[test]
fn backup_plan_bypasses_the_ice_that_ended_the_first_attempt() {
    for yes in [false, true] {
        let mut t = Table::new("always_have_a_backup_plan");
        t.rez("ice_wall");
        t.add("project_atlas");
        t.play_with(&[Site("hq"), Answer(yes)]);
        assert_eq!(t.b.game.runner.points, if yes { 2 } else { 0 });
        assert_eq!(t.b.game.runner.clicks, 5);
    }
}

#[test]
fn shred_requires_a_real_hq_payment_to_stop_the_run() {
    for pay in [false, true] {
        let mut t = Table::new("shred");
        t.put("project_atlas", "new", false);
        let payment = t.add("hedge_fund");
        t.put("ice_wall", "remote1", true);
        t.play_with(&[Site("remote1"), Answer(pay)]);
        assert_eq!(t.in_archives(payment), pay);
        assert_eq!(t.b.game.corp.hand.iter().any(|p| p.uid == payment), !pay);
        assert_eq!(t.b.game.runner.points, if pay { 0 } else { 2 });
    }
}

#[test]
fn bypass_events_distinguish_success_from_access_and_paid_second_bypasses() {
    for print in ["inside_job", "spear_phishing", "s_dobrado", "feint"] {
        for pay in [false, true] {
            if print != "s_dobrado" && pay {
                continue;
            }
            let mut t = Table::new(print);
            t.add("project_atlas");
            t.rez("ice_wall");
            if matches!(print, "s_dobrado" | "feint") {
                t.rez("ice_wall");
                for _ in 0..2 {
                    let mut p =
                        t.b.game
                            .create_copy(crate::id("project_atlas").unwrap())
                            .unwrap();
                    p.faceup = true;
                    t.b.game.corp.scored.push(p);
                }
                t.b.game.corp.points = 4;
            }
            let mut answers = Vec::new();
            if print != "feint" {
                answers.push(Site("hq"));
            }
            if print == "s_dobrado" {
                answers.push(Answer(pay));
            }
            t.play_with(&answers);
            let success = print != "s_dobrado" || pay;
            assert_eq!(t.b.game.successful.len(), usize::from(success), "{print}");
            assert_eq!(
                t.b.game.runner.points,
                if success && print != "feint" { 2 } else { 0 },
                "{print}"
            );
            assert_eq!(t.b.game.runner.clicks, 5 - u8::from(pay), "{print}");
        }
    }
}

#[test]
fn recon_can_jack_out_before_paying_the_first_subroutine() {
    for yes in [false, true] {
        let mut t = Table::new("recon");
        t.rez("pop_up_window");
        t.add("project_atlas");
        t.event_with(&[Site("hq"), Answer(yes)], &[Mode("pay")]);
        assert_eq!(t.b.game.runner.points, if yes { 0 } else { 2 });
        assert_eq!(t.b.game.runner.credits, t.balance - i16::from(!yes));
    }
}

#[test]
fn kompromat_and_prey_resolve_against_the_just_passed_ice() {
    for print in ["kompromat", "prey"] {
        for yes in [false, true] {
            let mut t = Table::new(print);
            let ice = t.rez("pop_up_window");
            t.put("ice_wall", "rd", false);
            t.add("project_atlas");
            let answer = if print == "prey" {
                Answer(yes)
            } else if yes {
                Card(ice)
            } else {
                Mode("decline")
            };
            t.play_with(&[Site("hq"), Mode("pay"), answer]);
            assert_eq!(t.b.game.runner.points, 2);
            if print == "prey" {
                assert_eq!(t.in_archives(ice), yes);
                assert_eq!(t.on_board(ice), !yes);
            } else {
                assert_eq!(t.b.game.piece(ice).unwrap().rezzed, !yes);
                assert_eq!(t.b.game.bad_pub, u8::from(!yes));
                assert!(t.removed_source());
            }
        }
    }
}

#[test]
fn cyber_threat_allows_a_paid_rez_instead_of_a_central_run() {
    for server in ["hq", "rd", "archives"] {
        for yes in [false, true] {
            let mut t = Table::new("cyber_threat");
            let ice = t.put("ice_wall", server, false);
            t.event_start();
            t.choose_action(Action::Runner(Choice::Assign(Some(server.into()))));
            t.finish(&[if yes { Card(ice) } else { Branch(false) }]);
            assert_eq!(t.b.game.piece(ice).unwrap().rezzed, yes);
            assert_eq!(
                t.b.game
                    .successful
                    .servers()
                    .iter()
                    .filter(|s| s.as_str() == server)
                    .count(),
                usize::from(!yes)
            );
            assert_eq!(t.b.game.corp.credits, 30 - i16::from(yes));
        }
    }
}

#[test]
fn forged_activation_orders_charges_for_rez_or_trashes_only_the_target() {
    for yes in [false, true] {
        let mut t = Table::new("forged_activation_orders");
        let selected = t.put("ice_wall", "hq", false);
        let other = t.put("ice_wall", "rd", false);
        t.play_with(&[Card(selected), Answer(yes)]);
        assert_eq!(t.b.game.corp.credits, 30 - i16::from(yes));
        assert_eq!(t.on_board(selected), yes);
        assert_eq!(t.in_archives(selected), !yes);
        assert_eq!(t.b.game.piece(selected).unwrap().rezzed, yes);
        assert!(t.on_board(other));
        assert!(!t.b.game.piece(other).unwrap().rezzed);
    }
}

#[test]
fn first_rez_modifiers_set_costs_and_settle_cleanup_after_end_the_run() {
    for (print, price) in [
        ("bribery", 4),
        ("running_interference", 2),
        ("leave_no_trace", 1),
        ("tread_lightly", 4),
        ("run_amok", 1),
        ("reboot_blackmail", 1),
    ] {
        let mut t = Table::new(print);
        t.b.game.bad_pub = 1;
        let ice = t.put("ice_wall", "hq", false);
        let mut picks = vec![];
        if print == "bribery" {
            picks.push(Number(3));
        }
        picks.extend([Site("hq"), Kind("rez")]);
        t.play_with(&picks);
        assert_eq!(t.b.game.corp.credits, 30 - price, "{print}");
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if print == "bribery" { 3 } else { 0 },
            "{print}"
        );
        if print == "run_amok" {
            assert!(t.in_archives(ice));
        } else {
            assert!(t.on_board(ice));
            assert_eq!(
                t.b.game.piece(ice).unwrap().rezzed,
                print != "leave_no_trace"
            );
        }
        assert!(t.b.game.successful.is_empty());
    }
}

#[test]
fn temporary_strength_lets_cleaver_break_before_expiring() {
    for print in ["lean_and_mean", "pushing_the_envelope", "injection_attack"] {
        let mut t = Table::new(print);
        let p = t.rig("cleaver");
        t.rig("unity");
        t.rez("wall_of_static");
        t.add("project_atlas");
        let mut picks = vec![];
        if print == "injection_attack" {
            picks.push(Card(p));
        }
        picks.extend([Site("hq"), BreakWith(p)]);
        t.play_with(&picks);
        assert_eq!(t.b.game.runner.points, 2);
        assert_eq!(t.b.game.runner.credits, t.balance - 1);
        assert_eq!(
            super::strength(&t.b, "cleaver"),
            t.b.game.piece(p).unwrap().id.card().strength.unwrap()
        );
    }
}

#[test]
fn fully_broken_ice_is_trashed_only_by_the_matching_cutlery() {
    for (print, ice, breaker) in [
        ("knifed", "ice_wall", "cleaver"),
        ("spooned", "enigma", "torch"),
        ("forked", "rototurret", "garrote"),
    ] {
        let mut t = Table::new(print);
        t.rig(breaker);
        let target = t.rez(ice);
        t.add("project_atlas");
        t.play_with(&[Site("hq"), Kind("dynamic-ability")]);
        assert_eq!(t.b.game.runner.points, 2);
        assert!(t.in_archives(target));
    }
}

#[test]
fn drive_by_exposes_an_agenda_in_place_but_trashes_an_asset() {
    for asset in [false, true] {
        let mut t = Table::new("drive_by");
        let p = t.put(
            if asset {
                "pad_campaign"
            } else {
                "project_atlas"
            },
            "new",
            false,
        );
        t.put("pad_campaign", "new", false);
        t.play_with(&[Card(p)]);
        assert_eq!(t.in_archives(p), asset);
        if !asset {
            assert!(t.on_board(p));
            assert!(t.b.game.piece(p).unwrap().runner_seen);
        }
        assert_eq!(t.b.game.runner.points, 0);
    }
}

#[test]
fn infiltration_keeps_the_ice_unrezzed_whether_exposing_or_collecting() {
    for expose in [false, true] {
        let mut t = Table::new("infiltration");
        let p = t.put("ice_wall", "hq", false);
        t.put("ice_wall", "rd", false);
        t.event_with(&[Branch(!expose)], &[Card(p)]);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + if expose { 0 } else { 2 }
        );
        let card = t.b.game.piece(p).unwrap();
        assert_eq!(card.runner_seen, expose);
        assert!(!card.rezzed);
    }
}

#[test]
fn satellite_uplink_exposes_up_to_two_distinct_physical_copies() {
    for n in 0..=2 {
        let mut t = Table::new("satellite_uplink");
        let targets = ["hq", "rd", "archives"].map(|s| t.put("ice_wall", s, false));
        let mut picks = targets.map(Card)[..n].to_vec();
        if n < 2 {
            picks.push(Mode("decline"));
        }
        t.play_with(&picks);
        assert_eq!(
            targets.map(|p| t.b.game.piece(p).unwrap().runner_seen),
            [n >= 1, n == 2, false]
        );
    }
}

#[test]
fn spot_the_prey_can_run_a_different_server_after_exposing_a_root() {
    let mut t = Table::new("spot_the_prey");
    let p = t.put("pad_campaign", "new", false);
    t.put("pad_campaign", "new", false);
    t.add("project_atlas");
    t.play_with(&[Card(p), Site("hq")]);
    assert!(t.b.game.piece(p).unwrap().runner_seen);
    assert!(t.on_board(p));
    assert_eq!(t.b.game.runner.points, 2);
}

#[test]
fn careful_planning_denies_rez_throughout_the_following_run() {
    let mut t = Table::new("careful_planning");
    t.put("project_atlas", "new", false);
    let p = t.put("ice_wall", "remote1", false);
    t.play_with(&[Card(p)]);
    t.b.run("remote1");
    t.deny_rez();
    assert_eq!(t.b.game.runner.points, 2);
}

#[test]
fn social_engineering_pays_only_when_the_target_is_rezzed() {
    for yes in [false, true] {
        let mut t = Table::new("social_engineering");
        let p = t.put("ice_wall", "hq", false);
        t.put("ice_wall", "rd", false);
        t.play_with(&[Card(p)]);
        t.b.run("hq");
        if yes {
            t.choose_rez(p);
        }
        t.finish(&[]);
        assert_eq!(t.b.game.runner.credits, t.balance + i16::from(yes));
        assert_eq!(t.b.game.piece(p).unwrap().rezzed, yes);
    }
}

#[test]
fn chain_reaction_resolves_the_two_corp_losses_and_the_corp_reply_by_copy() {
    let mut t = Table::new("chain_reaction");
    let a = t.put("ice_wall", "hq", false);
    let b = t.put("pad_campaign", "new", false);
    let c = t.put("ice_wall", "rd", false);
    let x = t.rig("unity");
    let y = t.rig("cleaver");
    t.all_centrals();
    t.play_with(&[Card(b), Card(a), Card(y)]);
    assert!(t.in_archives(a) && t.in_archives(b));
    assert!(t.on_board(c) && t.in_rig(x));
    assert!(t.discarded(y));
}

#[test]
fn kraken_leaves_a_choice_of_physical_ice_on_each_central() {
    for server in ["rd", "archives", "hq"] {
        let mut t = Table::new("kraken");
        let a = t.put("ice_wall", server, false);
        let b = t.put("ice_wall", server, false);
        t.b.game.stolen_this_turn = true;
        t.event_with(&[Site(server)], &[Card(b)]);
        assert!(t.in_archives(b));
        assert!(t.on_board(a));
    }
}

#[test]
fn derez_events_leave_unselected_ice_rezzed_and_pay_the_chosen_amount() {
    for print in ["emergency_shutdown", "brute_force_hack", "exploit"] {
        for yes in [false, true] {
            if !yes && print != "exploit" {
                continue;
            }
            let mut t = Table::new(print);
            let a = t.rez("ice_wall");
            let b = t.rez("wall_of_static");
            t.all_centrals();
            let mut picks = vec![];
            if print == "brute_force_hack" {
                picks.push(Number(3));
            }
            if yes {
                picks.push(Card(b));
            }
            t.event_with(&picks, &[Mode("decline")]);
            assert_eq!(t.b.game.piece(b).unwrap().rezzed, !yes);
            assert!(t.b.game.piece(a).unwrap().rezzed);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance - if print == "brute_force_hack" { 3 } else { 0 }
            );
        }
    }
}

#[test]
fn en_passant_can_trash_one_of_two_ice_just_passed() {
    let mut t = Table::new("en_passant");
    let a = t.put("ice_wall", "hq", false);
    let b = t.put("ice_wall", "hq", false);
    t.run("hq", &[]);
    t.play_with(&[Card(a)]);
    assert!(t.in_archives(a));
    assert!(t.on_board(b));
}

#[test]
fn reshape_swaps_unrezzed_ice_across_servers() {
    let mut t = Table::new("reshape");
    let a = t.put("ice_wall", "hq", false);
    let b = t.put("enigma", "rd", false);
    t.put("ice_wall", "archives", false);
    t.play_with(&[Card(a), Card(b)]);
    assert!(protects(&t, a, "rd"));
    assert!(protects(&t, b, "hq"));
}

#[test]
fn tinkering_allows_a_fracter_to_break_a_code_gate() {
    let mut t = Table::new("tinkering");
    let p = t.rez("enigma");
    t.put("ice_wall", "rd", true);
    t.add("project_atlas");
    t.rig("cleaver");
    t.play_with(&[Card(p)]);
    assert!(t.b.game.ice_has_type(t.b.game.piece(p).unwrap(), "sentry"));
    t.run("hq", &[Kind("dynamic-ability")]);
    assert_eq!(t.b.game.runner.points, 2);
}

#[test]
fn escher_can_stop_at_either_selection_or_swap_without_changing_rez_state() {
    for n in 0..=2 {
        let mut t = Table::new("escher");
        let a = t.put("ice_wall", "rd", false);
        let b = t.put("enigma", "archives", true);
        t.add("project_atlas");
        t.event_with(
            &[if n == 0 { Mode("decline") } else { Card(a) }],
            &[
                if n == 1 { Mode("decline") } else { Card(b) },
                Mode("decline"),
            ],
        );
        assert_eq!(t.b.game.runner.points, 0);
        assert!(protects(&t, a, if n == 2 { "archives" } else { "rd" }));
        assert!(protects(&t, b, if n == 2 { "rd" } else { "archives" }));
        assert!(t.b.game.piece(b).unwrap().rezzed);
        assert!(!t.b.game.piece(a).unwrap().rezzed);
    }
}

#[test]
fn prey_allows_choosing_which_install_to_sacrifice() {
    let mut t = Table::new("prey");
    let breaker = t.rig("cleaver");
    let cost = t.rig("daily_casts");
    let ice = t.rez("ice_wall");
    t.play_with(&[
        Site("hq"),
        Kind("dynamic-ability"),
        Answer(true),
        Card(cost),
    ]);
    assert!(t.in_archives(ice));
    assert!(t.discarded(cost));
    assert!(t.in_rig(breaker));
}

#[test]
fn executive_wiretaps_reveals_hq_in_order_without_stealing() {
    let mut t = Table::new("executive_wiretaps");
    t.add("project_atlas");
    t.add("ice_wall");
    t.play();
    assert_eq!(t.b.game.runner.clicks, 4);
    assert_eq!(t.b.game.corp.hand.len(), 2);
    let ids =
        t.b.game
            .activity()
            .events
            .iter()
            .find_map(|entry| match &entry.fact {
                Occurrence::Reveal { ids, .. } => {
                    Some(ids.iter().map(|p| p.name()).collect::<Vec<_>>())
                }
                _ => None,
            })
            .unwrap();
    assert_eq!(ids, ["ice_wall", "project_atlas"]);
}
