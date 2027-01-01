//! tests/matches/hardwareRuns.test.ts. Helpers submit the current acting
//! seat's actual paid abilities and fail on unexpected optional prompts.
use super::{
    runner_table::{Pick::*, Table},
    *,
};

// hardwareRuns:9
#[test]
fn hardware_pays_at_its_printed_frequency_over_two_same_server_successes() {
    for print in [
        "desperado",
        "pan_weave",
        "zenit_chip_jz_2mj",
        "pennyshaver",
        "obelus",
        "endurance",
    ] {
        let mut t = Table::new(print);
        if matches!(print, "pan_weave" | "zenit_chip_jz_2mj") {
            t.add("diesel");
        }
        t.add("hedge_fund");
        t.play();
        t.run("hq", &[]);
        t.run("hq", &[]);
        assert_eq!(
            t.b.game.runner.core,
            u8::from(print == "zenit_chip_jz_2mj"),
            "{print}"
        );
        assert_eq!(
            t.b.game.runner.hand.len(),
            usize::from(matches!(print, "zenit_chip_jz_2mj" | "obelus")),
            "{print}"
        );
        if print == "pennyshaver" {
            assert_eq!(t.piece().credits, 2);
            t.finish(&[Use(print)]);
            assert_eq!(t.piece().credits, 0);
        }
        if print == "endurance" {
            assert_eq!(t.piece().power, 4);
        }
        assert_eq!(t.b.game.corp.credits, 30 - i16::from(print == "pan_weave"));
        let gain = match print {
            "pan_weave" => 1,
            "desperado" => 2,
            "pennyshaver" => 3,
            _ => 0,
        };
        assert_eq!(t.b.game.runner.credits, t.balance + gain, "{print}");
    }
}

// hardwareRuns:32
#[test]
fn choosing_how_many_hq_charges_to_spend_changes_the_number_of_rd_accesses() {
    for n in [0, 1, 2] {
        let mut t = Table::new("wake_implant_v2a_jrj");
        t.add("sure_gamble");
        t.top("hostile_takeover", 4);
        t.play();
        assert!(t.b.game.runner.hand.is_empty());
        t.run("hq", &[]);
        t.run("hq", &[]);
        t.run("rd", &[Number(n)]);
        assert_eq!(t.b.game.runner.points, 1 + n);
        assert_eq!(t.piece().power, 2 - n);
    }
}

// hardwareRuns:48
#[test]
fn only_one_break_rebate_applies_to_two_fully_broken_barriers() {
    for print in ["cyberdelia", "the_tungsten_tailor"] {
        let mut t = Table::new(print);
        t.rig("cleaver");
        t.rez("ice_wall");
        t.rez("ice_wall");
        t.play();
        t.run("hq", &[Kind("dynamic-ability"), Kind("dynamic-ability")]);
        assert_eq!(t.b.game.runner.credits, t.balance - 1);
        assert!(!t.b.game.this_turn.successful.is_empty());
    }
}

// hardwareRuns:59
#[test]
fn two_failed_protected_runs_only_draw_once() {
    let mut t = Table::new("daredevil");
    t.rez("ice_wall");
    t.rez("ice_wall");
    t.play();
    t.run("hq", &[]);
    t.run("hq", &[]);
    assert_eq!(t.b.game.runner.hand.len(), 2);
    assert!(t.b.game.this_turn.successful.is_empty());
}

// hardwareRuns:71
#[test]
fn only_the_first_paid_trash_applies_the_reward() {
    for print in ["demolisher", "solidarity_badge"] {
        let mut t = Table::new(print);
        let targets = [
            t.put("pad_campaign", "new", false),
            t.put("pad_campaign", "new", false),
        ];
        t.play();
        for uid in targets {
            let site =
                t.b.game
                    .servers
                    .iter()
                    .find(|s| s.root.iter().any(|p| p.uid == uid))
                    .unwrap()
                    .id
                    .clone();
            t.run(&site, &[Access("trash")]);
        }
        assert!(
            targets
                .iter()
                .all(|uid| t.b.game.corp.discard.iter().any(|p| p.uid == *uid))
        );
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if print == "demolisher" { 5 } else { 8 }
        );
        if print == "solidarity_badge" {
            assert_eq!(t.piece().power, 1);
        }
    }
}

// hardwareRuns:81
#[test]
fn skipping_two_accesses_only_trashes_one_random_hq_card() {
    let mut t = Table::new("maw");
    t.add("hedge_fund");
    t.add("hedge_fund");
    t.play();
    t.run("rd", &[]);
    t.run("rd", &[]);
    assert_eq!(t.b.game.corp.hand.len(), 1);
}

// hardwareRuns:91
#[test]
fn declining_an_archives_card_together_preserves_both_later_removals() {
    let mut t = Table::new("archives_interface");
    t.rig("archives_interface");
    let a = t.archives("hedge_fund");
    let b = t.archives("ice_wall");
    let c = t.archives("project_atlas");
    t.play();
    t.b.run("archives");
    t.finish_with(
        &[Card(c), Mode("skip-card")],
        &[Card(b), Answer(true), Answer(true)],
    );
    assert_eq!(t.b.game.runner.points, 2);
    assert!(
        [a, b]
            .iter()
            .all(|uid| t.b.game.corp.removed.iter().any(|p| p.uid == *uid))
    );
}

// hardwareRuns:104
#[test]
fn repeated_post_run_breaches_spend_remaining_counters_and_clicks() {
    let mut t = Table::new("cataloguer");
    t.top("hostile_takeover", 4);
    t.play();
    assert!(!t.known_ability());
    t.run("rd", &[Answer(false)]);
    t.finish(&[Use(t.print)]);
    assert_eq!(t.piece().power, 1);
    t.finish(&[Use(t.print)]);
    assert_eq!(pile(&t.b.game.runner.discard), [t.print]);
    assert_eq!(t.b.game.runner.points, 3);
    assert_eq!(t.b.game.runner.clicks, 2);
}

// hardwareRuns:118
#[test]
fn a_three_counter_rd_access_ignores_the_root() {
    let mut t = Table::new("minds_eye");
    t.put("ash_2x3zb9cy", "rd", false);
    t.top("project_atlas", 1);
    t.play();
    t.b.game.piece_mut(t.source).unwrap().power = 3;
    t.finish(&[Use(t.print)]);
    assert_eq!(t.piece().power, 0);
    assert_eq!(t.b.game.runner.points, 2);
}

// hardwareRuns:142
#[test]
fn a_mark_grants_an_extra_access_only_on_the_first_marked_hq_success() {
    for site in ["hq", "rd", "archives"] {
        let mut t = Table::new("virtuoso");
        t.top("hostile_takeover", 1);
        t.add("hostile_takeover");
        t.add("hostile_takeover");
        t.play();
        t.end_turn();
        t.end_turn();
        assert!(matches!(
            t.b.game.runner_state.this_turn.mark.as_deref(),
            Some("hq" | "rd" | "archives")
        ));
        t.b.game.runner_state.this_turn.mark = Some(site.into());
        t.run(site, &[]);
        t.run(site, &[]);
        assert_eq!(t.b.game.runner.points, if site == "hq" { 3 } else { 1 });
    }
}

// hardwareRuns:172
#[test]
fn tying_a_trace_bypasses_the_ice_and_permits_the_steal() {
    let mut t = Table::new("security_nexus");
    t.rez("ice_wall");
    t.add("project_atlas");
    t.play();
    t.run("hq", &[Answer(true), Number(0), Number(4)]);
    assert_eq!(t.b.game.runner.tags, 0);
    assert_eq!(t.b.game.runner.credits, t.balance - 4);
    assert_eq!(t.b.game.runner.points, 2);
}

// hardwareRuns:216
#[test]
fn hardware_breaks_without_an_installed_icebreaker() {
    let mut t = Table::new("endurance");
    t.rez("ice_wall");
    t.play();
    t.run("hq", &[Use(t.print)]);
    assert_eq!(t.piece().power, 2);
    assert!(!t.b.game.this_turn.successful.is_empty());
}

// hardwareRuns:225
#[test]
fn two_poison_activations_can_finish_a_partially_broken_barrier() {
    let mut t = Table::new("poison_vial");
    t.rig("corroder");
    t.rez("hive");
    t.play();
    t.run(
        "hq",
        &[
            Use("corroder"),
            Use("corroder"),
            Sub(0),
            Use(t.print),
            Sub(1),
            Sub(2),
            Use(t.print),
            Sub(3),
            Sub(4),
        ],
    );
    assert!(installed(&t.b, "corroder").is_some());
    assert_eq!(t.piece().power, 1);
    assert!(!t.b.game.this_turn.successful.is_empty());
}

// hardwareRuns:249
#[test]
fn each_interface_grants_its_extra_access_only_for_qualifying_runs() {
    for print in [
        "r_d_interface",
        "hq_interface",
        "docklands_pass",
        "the_gauntlet",
    ] {
        let mut t = Table::new(print);
        let gauntlet = print == "the_gauntlet";
        if gauntlet {
            t.rig("cleaver");
            t.rez("ice_wall");
            t.put("ice_wall", "hq", false);
        }
        let site = if print == "r_d_interface" {
            t.top("hostile_takeover", 4);
            "rd"
        } else {
            for _ in 0..4 {
                t.add("hostile_takeover");
            }
            "hq"
        };
        t.play();
        for _ in 0..2 {
            t.run(
                site,
                if gauntlet {
                    &[Kind("dynamic-ability")]
                } else {
                    &[]
                },
            );
        }
        assert_eq!(
            t.b.game.runner.points,
            if print == "docklands_pass" { 3 } else { 4 },
            "{print}"
        );
    }
}

// hardwareRuns:264
#[test]
fn only_two_available_stealth_credits_can_buy_an_extra_rd_access() {
    for n in [1, 2] {
        let mut t = Table::new("mu_safecracker");
        let uid = t.rig("ghost_runner");
        t.b.game.piece_mut(uid).unwrap().credits = n;
        t.top("hostile_takeover", 2);
        t.play();
        t.run("rd", if n == 2 { &[Answer(true)] } else { &[] });
        assert_eq!(t.b.game.runner.points, n);
        assert_eq!(t.b.game.runner.credits, t.balance);
        assert_eq!(installed(&t.b, "ghost_runner").is_some(), n == 1);
        assert_eq!(t.b.game.runner.discard.iter().any(|p| p.uid == uid), n == 2);
    }
}

// hardwareRuns:279
#[test]
fn a_trash_discount_reduces_the_price_by_one() {
    let mut t = Table::new("skulljack");
    let uid = t.put("pad_campaign", "new", false);
    t.add("sure_gamble");
    t.play();
    t.run("remote1", &[Access("trash")]);
    assert_eq!(t.b.game.runner.credits, t.balance - 3);
    assert!(t.b.game.corp.discard.iter().any(|p| p.uid == uid));
}

// hardwareRuns:289
#[test]
fn a_protected_run_cannot_pay_a_tag_to_bypass() {
    let mut t = Table::new("dorm_computer");
    t.rez("authenticator");
    t.add("project_atlas");
    t.play();
    t.finish(&[Use(t.print), Site("hq")]);
    assert_eq!(t.b.game.runner.tags, 0);
    assert_eq!(t.b.game.runner.points, 0);
    assert_eq!(t.b.game.corp.credits, 32);
    t.run("hq", &[Answer(true)]);
    assert_eq!(t.b.game.runner.points, 2);
    assert_eq!(t.b.game.runner.tags, 1);
}

// hardwareRuns:130
#[test]
fn a_hardware_jack_out_reveals_the_agenda_but_cannot_steal_it() {
    let mut t = Table::new("flip_switch");
    t.rig("reflection");
    t.add("project_atlas");
    t.rez("ice_wall");
    t.play();
    t.run("hq", &[Use(t.print)]);
    assert!(t.b.game.runner.discard.iter().any(|p| p.uid == t.source));
    assert_eq!(t.b.game.runner.points, 0);
    assert_eq!(super::reactions::public_reveals(&t.b), ["project_atlas"]);
}

// hardwareRuns:161
#[test]
fn tag_prevention_expires_after_the_run_started_by_the_hardware() {
    let mut t = Table::new("dorm_computer");
    t.rez("data_raven");
    t.play();
    t.finish_with(
        &[Use(t.print), Site("hq"), Mode("take-tag")],
        &[Number(0), Number(0)],
    );
    assert_eq!(t.piece().power, 3);
    assert_eq!(t.b.game.runner.tags, 0);
    t.b.run("hq");
    t.finish_with(&[Mode("take-tag")], &[Number(0), Number(0)]);
    assert_eq!(t.b.game.runner.tags, 1);
}

// hardwareRuns:183
#[test]
fn a_successful_run_trace_causes_core_damage_but_a_tie_does_not() {
    let mut t = Table::new("spinal_modem");
    t.add("diesel");
    t.rez("data_raven");
    t.play();
    t.run("hq", &[Mode("take-tag"), Number(0), Number(3)]);
    assert_eq!(t.b.game.runner.core, 0);
    t.b.run("hq");
    t.finish_with(&[Mode("take-tag")], &[Number(0), Number(0)]);
    assert_eq!(t.b.game.runner.core, 1);
}

// hardwareRuns:194
#[test]
fn a_single_ice_rez_limit_never_offers_the_inner_ice() {
    let mut t = Table::new("emp_device");
    let inner = t.put("ice_wall", "hq", false);
    let outer = t.put("pop_up_window", "hq", false);
    t.play();
    t.b.run("hq");
    for _ in 0..100 {
        if t.b.game.run.is_none() {
            break;
        }
        let menu = t.b.offers();
        let id = t.b.game.uid(inner);
        assert!(!menu.iter().any(|a| a["card"] == id && a["kind"] == "rez"));
        let i = menu
            .iter()
            .position(|a| a["id"] == t.print && a["kind"] == "ability")
            .or_else(|| {
                menu.iter()
                    .position(|a| a["kind"] == "rez" || a["mode"] == "pay")
            })
            .or_else(|| menu.iter().position(|a| a["kind"] == "continue"))
            .unwrap_or_else(|| panic!("missing next action in {menu:?}"));
        t.b.choose_index(i, None);
    }
    assert!(t.b.game.run.is_none());
    assert!(t.b.game.runner.discard.iter().any(|p| p.uid == t.source));
    assert!(t.b.game.piece(outer).unwrap().rezzed);
    assert!(!t.b.game.piece(inner).unwrap().rezzed);
    assert!(!t.b.game.this_turn.successful.is_empty());
}

// hardwareRuns:303
#[test]
fn prevented_damage_cannot_pay_for_passage_even_with_sufficient_cards() {
    let mut t = Table::new("the_noble_path");
    t.rig("daredevil");
    t.put("ice_wall", "hq", false);
    t.rez("formicary");
    t.add("project_atlas");
    t.play_with(&[Site("hq")]);
    assert_eq!(t.b.game.runner.hand.len(), 2);
    assert_eq!(t.b.game.runner.points, 0);
    t.run("hq", &[Answer(true)]);
    assert!(t.b.game.runner.hand.is_empty());
    assert_eq!(t.b.game.runner.points, 2);
}

// hardwareRuns:317
#[test]
fn a_trash_prohibition_allows_the_grip_payment_but_keeps_the_accessed_card() {
    for pay in [false, true] {
        let mut t = Table::new("carnivore");
        let diesel = t.add("diesel");
        t.add("diesel");
        let target = t.add("hedge_fund");
        t.rez("ansel_1_0");
        let breaker = t.rig("cleaver");
        t.play();
        if pay {
            t.run(
                "hq",
                &[Select(breaker), AccessSource(t.print), Card(diesel)],
            );
        } else {
            t.run("hq", &[Select(breaker), Access("leave")]);
        }
        assert!(t.b.game.corp.hand.iter().any(|p| p.uid == target));
        assert_eq!(t.b.game.runner.hand.len(), if pay { 0 } else { 2 });
    }
}

// hardwareRuns:337
#[test]
fn a_missing_target_warning_clears_and_the_link_follows_the_selected_copy() {
    let mut t = Table::new("boomerang");
    let source = t.b.game.runner.hand.remove(0);
    t.b.game.runner.deck.insert(0, source);
    t.b.kind("draw");
    t.b.until_action();
    let warning = |t: &Table| {
        let uid = t.b.game.uid(t.source);
        !t.b.offers().iter().find(|a| a["card"] == uid).unwrap()["playWarningMessage"].is_null()
    };
    assert!(warning(&t));
    let ice = t.put("ice_wall", "hq", false);
    let other = t.put("ice_wall", "rd", false);
    assert!(!warning(&t));
    t.play_with(&[Card(ice)]);
    let marks = &t.b.game.runner_state.marked_ice;
    assert!(marks.contains(&(t.source, Some(ice))));
    assert!(!marks.contains(&(t.source, Some(other))));
}

// hardwareRuns:352
#[test]
fn removing_an_archives_card_suppresses_the_reward_for_accessing_that_print() {
    for remove in [false, true] {
        let mut t = Table::new("charm_offensive");
        t.rig("archives_interface");
        let target = t.archives("ice_wall");
        t.archives("hedge_fund");
        let installed = t.put("ice_wall", "rd", true);
        if remove {
            t.play_with(&[Card(target), Answer(true)]);
        } else {
            t.play_with(&[Card(target), Answer(false), Answer(false), Card(installed)]);
        }
        let corp = &t.b.game.corp;
        assert_eq!(corp.removed.iter().any(|p| p.uid == target), remove);
        assert_eq!(corp.discard.iter().any(|p| p.uid == installed), !remove);
        assert_eq!(t.b.game.installed().any(|p| p.uid == installed), remove);
    }
}

// hardwareRuns:366
#[test]
fn a_link_bonus_targets_one_breaker_or_any_subset_of_cloud_programs_until_run_end() {
    for selection in [&[][..], &[0], &[1], &[2], &[1, 2]] {
        let mut t = Table::new("security_chip");
        let rig = ["corroder", "gs_striker_m1", "gs_shrike_m2"].map(|print| t.rig(print));
        t.rig("dyson_mem_chip");
        let strengths = |t: &Table| rig.map(|uid| run::strength(&t.b.game, uid).unwrap());
        let base = strengths(&t);
        t.rez("wall_of_static");
        t.play();
        t.b.run("hq");
        t.b.choose(|a| a["kind"] == "ability" && a["id"] == t.print);
        for &i in selection {
            let uid = t.b.game.uid(rig[i]);
            t.b.choose(|a| a["card"] == uid);
        }
        if selection.is_empty() || (selection.len() == 1 && selection[0] != 0) {
            t.b.decline();
        }
        assert!(t.b.game.runner.discard.iter().any(|p| p.uid == t.source));
        assert_eq!(
            strengths(&t),
            std::array::from_fn(|i| base[i] + i16::from(selection.contains(&i)))
        );
        t.finish(&[]);
        assert_eq!(strengths(&t), base);
    }
}
