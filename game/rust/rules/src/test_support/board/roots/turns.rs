use super::*;
use crate::{Kind, Occurrence, corp_extra::orders::Choice};

#[test]
fn optional_start_effects_settle_before_one_mandatory_draw() {
    for (print, credits, draw, damage, trashed) in [
        ("rashida_jaheem", 3, 3, 0, true),
        ("reaper_function", 0, 0, 2, true),
        ("clearinghouse", 0, 0, 2, true),
        ("charlotte_cacador", 4, 1, 0, false),
        ("idiosyncresis", 6, 0, 0, true),
        ("luana_campos", 3, 1, 0, false),
        ("embolus", -1, 0, 0, false),
        ("sensie_actors_union", 0, 2, 0, false),
        ("siu", 0, 0, 0, true),
        ("kuwinda_k4h1u3", 0, 0, 1, true),
        ("personalized_portal", 3, 0, 0, false),
    ] {
        for accept in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let bottom = b.game.corp.hand[0].uid;
            b.game.bad_pub = 1;
            match print {
                "clearinghouse" | "idiosyncresis" | "charlotte_cacador" => {
                    edit(&mut b, root).advancement = 2
                }
                "kuwinda_k4h1u3" => edit(&mut b, root).power = 2,
                _ => {}
            }
            begin(&mut b);
            answer(&mut b, root, accept);
            if print == "sensie_actors_union" && accept {
                select(&mut b, root, bottom);
            }
            finish(&mut b);
            assert_eq!(
                b.game.corp.credits,
                5 + if accept { credits } else { 0 },
                "{print}"
            );
            assert_eq!(
                b.game.corp.hand.len(),
                6 + if accept { draw } else { 0 },
                "{print}"
            );
            assert_eq!(
                b.game.runner.hand.len(),
                5 + usize::from(print == "personalized_portal") - if accept { damage } else { 0 },
                "{print}"
            );
            assert_eq!(
                has(&b.game.corp.discard, root),
                accept && trashed,
                "{print}"
            );
            assert_eq!(installed(&b, root), !(accept && trashed), "{print}");
            match print {
                "idiosyncresis" => assert_eq!(b.game.runner.credits, if accept { 1 } else { 5 }),
                "siu" => assert_eq!(b.game.runner.tags, u8::from(accept)),
                "embolus" => assert_eq!(piece(&b, root).power, i16::from(accept)),
                "luana_campos" => assert_eq!(b.game.bad_pub, u8::from(!accept)),
                "sensie_actors_union" => {
                    assert_eq!(b.game.corp.deck.last().unwrap().uid == bottom, accept)
                }
                _ => {}
            }
        }
    }
}

#[test]
fn personalized_portal_draws_before_either_answer_and_pays_for_the_new_grip() {
    for accept in [true, false] {
        let mut b = table();
        b.game.runner.hand.clear();
        for _ in 0..3 {
            hand(&mut b, "sure_gamble");
        }
        let drawn = top(&mut b, "diesel");
        let portal = live(&mut b, "personalized_portal", "new");
        let before = b.game.corp.credits;
        begin(&mut b);
        question(&mut b, portal);
        assert!(has(&b.game.runner.hand, drawn));
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(b.game.corp.credits, before);
        answer(&mut b, portal, accept);
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(b.game.corp.credits, before + if accept { 2 } else { 0 });
    }
}

#[test]
fn optional_start_targets_leave_unselected_cards_untouched() {
    for print in [
        "clone_suffrage_movement",
        "plutus",
        "museum_of_history",
        "corporate_town",
        "svyatogor_excavator",
        "early_premiere",
        "executive_boot_camp",
        "api_s_keeper_isobel",
    ] {
        for take in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let op = archived(&mut b, "hedge_fund");
            let ramp = install(&mut b, "project_junebug", "new");
            let pad = install(&mut b, "pad_campaign", "new");
            let rig = install(&mut b, "daily_casts", "new");
            edit(&mut b, ramp).advancement = 1;
            let target = match print {
                "corporate_town" => rig,
                "executive_boot_camp" => pad,
                "svyatogor_excavator" | "early_premiere" | "api_s_keeper_isobel" => ramp,
                _ => op,
            };
            begin(&mut b);
            if take {
                select(&mut b, root, target);
            } else {
                decline(&mut b, root);
            }
            finish(&mut b);
            assert_eq!(
                has(&b.game.corp.discard, op),
                !take || target != op,
                "{print}"
            );
            assert_eq!(
                has(&b.game.runner.discard, rig),
                take && print == "corporate_town",
                "{print}"
            );
            assert_eq!(
                has(&b.game.corp.discard, ramp),
                take && print == "svyatogor_excavator",
                "{print}"
            );
            if print == "executive_boot_camp" {
                assert!(!piece(&b, ramp).rezzed);
            }
            assert_eq!(
                piece(&b, pad).rezzed,
                take && print == "executive_boot_camp"
            );
            match print {
                "early_premiere" => assert_eq!(piece(&b, ramp).advancement, 1 + i16::from(take)),
                "api_s_keeper_isobel" => {
                    assert_eq!(piece(&b, ramp).advancement, 1 - i16::from(take))
                }
                "clone_suffrage_movement" => assert_eq!(has(&b.game.corp.hand, op), take),
                "plutus" => assert_eq!(b.game.corp.credits, if take { 9 } else { 5 }),
                _ => {}
            }
        }
    }
}

#[test]
fn declining_search_preserves_handles_but_a_failed_search_also_shuffles() {
    for print in ["gaslight", "tech_startup"] {
        for result in ["skip", "fail", "take"] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let target = top(
                &mut b,
                if print == "tech_startup" {
                    "pad_campaign"
                } else {
                    "hedge_fund"
                },
            );
            let marker = b.game.corp.deck[2].uid;
            let old = b.game.uid(marker);
            let size = b.game.corp.deck.len();
            begin(&mut b);
            answer(&mut b, root, result != "skip");
            assert_eq!(installed(&b, root), result == "skip");
            match result {
                "take" => {
                    select(&mut b, root, target);
                    if print == "tech_startup" {
                        actions::choose_remote(&mut b);
                    }
                }
                "fail" => decline(&mut b, root),
                _ => {}
            }
            finish(&mut b);
            assert_eq!(installed(&b, root), result == "skip");
            assert_eq!(b.game.uid(marker) == old, result == "skip");
            assert_eq!(
                b.game.corp.deck.len(),
                size - 1 - usize::from(result == "take")
            );
            if result == "take" {
                if print == "gaslight" {
                    assert!(has(&b.game.corp.hand, target));
                } else {
                    assert!(installed(&b, target));
                }
            }
        }
    }
}

#[test]
fn prediction_and_grip_inspection_preserve_all_chosen_card_types_and_private_targets() {
    use Kind::*;
    let types = [
        Agenda, Asset, Event, Hardware, Ice, Identity, Operation, Program, Resource, Upgrade,
    ];
    for print in ["balanced_coverage", "ibrahim_salem"] {
        let predict = print == "balanced_coverage";
        let options = types.into_iter().map(|kind| (Some(kind), true)).chain(
            [(None, false), (Some(Operation), false)]
                .into_iter()
                .filter(|_| predict),
        );
        for (selection, reveal) in options {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let player = &mut b.game.runner;
            player.discard.append(&mut player.hand);
            let victim = hand(&mut b, "sure_gamble");
            let keep = hand(&mut b, "diesel");
            let drawn = top(&mut b, "hedge_fund");
            begin(&mut b);
            question(&mut b, root);
            if let Some(kind) = selection {
                let choice = if predict {
                    Choice::Predict(kind)
                } else {
                    let crate::Effect::Inspect(step) = b.game.prompt.unwrap().effect else {
                        panic!("missing type declaration")
                    };
                    let slot = crate::effects::inspect::types(step)
                        .iter()
                        .position(|k| *k == kind)
                        .unwrap();
                    Choice::Amount(slot as i16)
                };
                choose_action(&mut b, Action::CorpChoice(choice));
            } else {
                decline(&mut b, root);
            }
            let correct = predict && selection == Some(Operation);
            if correct {
                answer(&mut b, drawn, reveal);
            }
            let hit = !predict && selection == Some(Event);
            if hit {
                assert!(b.game.actions().contains(&Action::Select(keep)));
                choose_action(&mut b, Action::Select(victim));
            }
            finish(&mut b);
            assert!(has(&b.game.corp.hand, drawn));
            assert_eq!(b.game.corp.credits, if correct && reveal { 7 } else { 5 });
            assert_eq!(has(&b.game.runner.discard, victim), hit);
            assert!(has(&b.game.runner.hand, keep));
        }
    }
}

#[test]
fn clyde_can_spare_the_stack_and_kala_ghoda_can_look_privately() {
    for print in ["clyde_van_rite", "kala_ghoda_real_tv"] {
        for accept in [true, false] {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let top = b.game.runner.deck[0].uid;
            let print_id = b.game.runner.deck[0].id;
            begin(&mut b);
            answer(&mut b, root, accept);
            if print == "kala_ghoda_real_tv" {
                for seat in [Runner, Corp] {
                    let shown = b.game.activity().events.iter().any(|e| {
                        matches!(&e.fact,
                            Occurrence::Look { side, deck: Runner, ids, .. }
                            if *side == seat && ids.as_slice() == [print_id]
                        )
                    });
                    assert_eq!(shown, accept && seat == Corp);
                    assert_eq!(
                        b.game.looks[seat as usize].contains(&(Runner, print_id)),
                        accept && seat == Corp
                    );
                }
                assert!(!b.game.revealed.contains(&print_id));
            }
            finish(&mut b);
            if print == "clyde_van_rite" {
                assert_eq!(b.game.runner.credits, 5 - i16::from(accept));
                assert_eq!(has(&b.game.runner.deck, top), accept);
                assert_eq!(has(&b.game.runner.discard, top), !accept);
            } else {
                assert_eq!(b.game.runner.deck[0].uid, top);
            }
        }
    }
}

#[test]
fn cohort_guidance_allows_one_cost_or_neither_but_never_both() {
    for outcome in ["decline", "trash-hq", "reveal-archives"] {
        let mut b = table();
        let root = live(&mut b, "cohort_guidance_program", "new");
        let old = archived(&mut b, "ice_wall");
        edit(&mut b, old).faceup = false;
        install(&mut b, "project_junebug", "new");
        let hq = b.game.corp.hand[0].uid;
        begin(&mut b);
        match outcome {
            "trash-hq" => select(&mut b, root, hq),
            "reveal-archives" => {
                select(&mut b, root, old);
                select(&mut b, root, root);
            }
            _ => decline(&mut b, root),
        }
        finish(&mut b);
        assert_eq!(
            b.game.corp.credits,
            if outcome == "trash-hq" { 7 } else { 5 }
        );
        assert_eq!(b.game.corp.hand.len(), 6);
        assert_eq!(piece(&b, old).faceup, outcome == "reveal-archives");
        assert_eq!(
            piece(&b, root).advancement,
            i16::from(outcome == "reveal-archives")
        );
    }
}

#[test]
fn transfer_holds_the_two_selected_ice_and_the_chosen_amount() {
    for print in [
        "hearts_and_minds",
        "constellation_protocol",
        "reboot_constellation_protocol",
    ] {
        let amounts: &[i16] = if print.starts_with("reboot") {
            &[-1, 0, 3]
        } else {
            &[-1, 1]
        };
        for &n in amounts {
            let mut b = table();
            let root = live(&mut b, print, "new");
            let from = install(&mut b, "ice_wall", "hq");
            let to = install(&mut b, "ice_wall", "rd");
            let untouched = install(&mut b, "ice_wall", "archives");
            edit(&mut b, from).advancement = 3;
            begin(&mut b);
            if n < 0 {
                decline(&mut b, root);
            } else {
                select(&mut b, root, from);
                select(&mut b, root, to);
                if print.starts_with("reboot") {
                    amount(&mut b, root, n);
                }
            }
            if print == "hearts_and_minds" {
                if n < 0 {
                    decline(&mut b, root);
                } else {
                    select(&mut b, root, to);
                }
            }
            finish(&mut b);
            assert_eq!(piece(&b, from).advancement, 3 - n.max(0));
            assert_eq!(
                piece(&b, to).advancement,
                if n < 0 {
                    0
                } else {
                    n + i16::from(print == "hearts_and_minds")
                }
            );
            assert_eq!(piece(&b, untouched).advancement, 0);
        }
    }
}

#[test]
fn wall_to_wall_can_stop_return_or_chain_three_distinct_benefits() {
    for result in ["done", "return", "draw"] {
        let mut b = table();
        let root = live(&mut b, "wall_to_wall", "new");
        let ice = install(&mut b, "ice_wall", "rd");
        install(&mut b, "ice_wall", "hq");
        begin(&mut b);
        question(&mut b, root);
        b.choose(|a| a["mode"] == result);
        if result == "draw" {
            assert!(!b.offers().iter().any(|a| a["mode"] == "draw"));
            b.choose(|a| a["mode"] == "gain");
            b.choose(|a| a["mode"] == "advance");
            select(&mut b, root, ice);
        }
        if b.offers().iter().any(|a| a["mode"] == "done") {
            b.choose(|a| a["mode"] == "done");
        }
        finish(&mut b);
        assert_eq!(has(&b.game.corp.hand, root), result == "return");
        assert_eq!(installed(&b, root), result != "return");
        assert_eq!(b.game.corp.credits, if result == "draw" { 6 } else { 5 });
        assert_eq!(piece(&b, ice).advancement, i16::from(result == "draw"));
        assert_eq!(b.game.corp.hand.len(), if result == "done" { 6 } else { 7 });
    }
}

#[test]
fn federal_fundraising_draws_from_the_committed_order() {
    for yes in [true, false] {
        let mut b = table();
        let root = live(&mut b, "federal_fundraising", "new");
        let [first, second, third] = std::array::from_fn(|i| b.game.corp.deck[i].uid);
        begin(&mut b);
        answer(&mut b, root, yes);
        if yes {
            select(&mut b, root, third);
            select(&mut b, root, second);
        }
        answer(&mut b, root, yes);
        finish(&mut b);
        assert_eq!(b.game.corp.hand.len(), if yes { 7 } else { 6 });
        assert!(has(&b.game.corp.hand, if yes { third } else { first }));
        assert_eq!(b.game.corp.deck[0].uid, if yes { first } else { second });
    }
}

#[test]
fn turn_start_transfers_keep_the_selected_destination_and_cost() {
    for print in [
        "reboot_recycling_plant",
        "reboot_kampala_city_grid",
        "rex_campaign",
        "marilyn_campaign",
        "c_i_fund",
        "warm_reception",
    ] {
        for yes in [true, false] {
            let mut b = table();
            let bin = b.game.corp.hand[0].uid;
            let root = if print == "reboot_kampala_city_grid" {
                archived(&mut b, print)
            } else {
                live(&mut b, print, "new")
            };
            let wall = live(&mut b, "ice_wall", "rd");
            b.game.runner.tags = 1;
            b.game.bad_pub = 1;
            if print == "rex_campaign" {
                edit(&mut b, root).power = 1;
            }
            if print == "marilyn_campaign" {
                edit(&mut b, root).credits = 2;
            }
            begin(&mut b);
            if print == "warm_reception" {
                decline(&mut b, root);
            }
            match print {
                "c_i_fund" => amount(&mut b, root, i16::from(yes)),
                "reboot_recycling_plant" | "warm_reception" => {
                    if yes {
                        select(
                            &mut b,
                            root,
                            if print == "warm_reception" { wall } else { bin },
                        );
                    } else {
                        decline(&mut b, root);
                    }
                }
                _ => answer(&mut b, root, yes),
            }
            finish(&mut b);
            match print {
                "reboot_kampala_city_grid" => {
                    assert_eq!(has(&b.game.corp.hand, root), yes);
                    assert_eq!(has(&b.game.corp.discard, root), !yes);
                }
                "reboot_recycling_plant" => {
                    assert_eq!(has(&b.game.corp.discard, bin), yes);
                    assert_eq!(has(&b.game.corp.hand, bin), !yes);
                    assert_eq!(b.game.corp.credits, 5 + i16::from(yes));
                }
                "rex_campaign" => {
                    assert_eq!(
                        (b.game.corp.credits, b.game.bad_pub),
                        (if yes { 10 } else { 5 }, u8::from(yes))
                    );
                    assert!(has(&b.game.corp.discard, root));
                }
                "marilyn_campaign" => assert_eq!(has(&b.game.corp.discard, root), !yes),
                "warm_reception" => assert_eq!(
                    (piece(&b, wall).rezzed, piece(&b, root).rezzed),
                    (!yes, !yes)
                ),
                "c_i_fund" => assert_eq!(b.game.corp.credits, 5 - i16::from(yes)),
                _ => unreachable!(),
            }
        }
    }
}
