//! Runner installations, heap choices and stack searches from matches/eventInstalls.
use super::{
    cost,
    runner_table::{Pick::*, Table},
};
use crate::{Action, Uid, id};

fn bottom(t: &Table, uid: Uid) -> bool {
    t.b.game.runner.deck.last().is_some_and(|p| p.uid == uid)
}
fn in_grip(t: &Table, p: Uid) -> bool {
    t.copies().contains(&p)
}
fn threat_three(t: &mut Table) {
    for print in ["project_atlas", "hostile_takeover"] {
        let mut agenda = t.b.game.create_copy(id(print).unwrap()).unwrap();
        agenda.faceup = true;
        t.b.game.corp.points += agenda.id.card().points.unwrap();
        t.b.game.corp.scored.push(agenda);
    }
}

#[test]
fn discounted_installs_leave_the_matching_grip_copy_untouched() {
    for print in ["career_fair", "modded", "credit_kiting"] {
        let mut t = Table::new(print);
        t.all_centrals();
        let target = if print == "career_fair" {
            "daily_casts"
        } else {
            "torch"
        };
        let p = t.add(target);
        let held = t.add(target);
        t.play_with(&[Card(p)]);
        assert!(t.in_rig(p));
        assert!(in_grip(&t, held));
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - cost(target) + if print == "credit_kiting" { 8 } else { 3 }
        );
        assert_eq!(t.b.game.runner.tags, u16::from(print == "credit_kiting"));
    }
}

#[test]
fn optional_installs_from_the_stack_preserve_the_disposition_of_every_unchosen_copy() {
    for (print, target, discount, trashed) in [
        ("spark_of_inspiration", "torch", 10, 0),
        ("frantic_coding", "torch", 5, 8),
        ("the_price", "torch", 3, 3),
        ("eureka", "torch", 10, 0),
        ("beta_build", "torch", 10, 0),
        ("reboot_cloudburst", "creeper", 0, 0),
        ("reboot_reverse_engineering", "hq_interface", 1, 0),
    ] {
        for install in [false, true] {
            let mut t = Table::new(print);
            let p = t.stack_top(target);
            if print == "spark_of_inspiration" {
                t.top("diesel", 1);
            }
            let rest =
                t.b.game
                    .runner
                    .deck
                    .iter()
                    .map(|c| c.uid)
                    .filter(|&u| u != p)
                    .collect::<Vec<_>>();
            let mut picks = vec![if install { Card(p) } else { Mode("decline") }];
            if print == "beta_build" {
                picks.push(Site("hq"));
            }
            t.play_with(&picks);
            if install && print != "beta_build" {
                assert!(t.in_rig(p), "{print}");
            } else if matches!(print, "the_price" | "eureka" | "frantic_coding") {
                assert!(t.discarded(p), "{print}");
            } else {
                assert!(t.in_stack(p), "{print}");
            }
            if print == "beta_build" {
                assert_eq!(t.b.installs.contains(&p), install);
                if install {
                    assert_eq!(t.b.game.runner.deck[0].uid, p);
                }
            }
            assert_eq!(
                rest.iter().filter(|&&u| t.discarded(u)).count(),
                trashed,
                "{print}"
            );
            if print == "reboot_cloudburst" && install {
                assert_eq!(t.piece().host, Some(p));
                assert_eq!(super::strength(&t.b, target), 3);
            }
            assert_eq!(
                t.b.game.runner.credits,
                t.balance
                    - if install {
                        (cost(target) - discount).max(0)
                    } else {
                        0
                    },
                "{print}"
            );
        }
    }
}

#[test]
fn search_events_distinguish_a_failed_search_from_keeping_or_installing_a_copy() {
    for print in ["hostage", "mutual_favor", "special_order"] {
        for destination in ["deck", "hand", "installed"] {
            let install = destination == "installed";
            if print == "special_order" && install {
                continue;
            }
            let mut t = Table::new(print);
            t.all_centrals();
            let target = if print == "hostage" {
                "kati_jones"
            } else {
                "torch"
            };
            let p = t.stack_top(target);
            let answer = if print != "hostage" {
                Answer(install)
            } else if install {
                Card(p)
            } else {
                Mode("decline")
            };
            t.event_with(
                &[if destination == "deck" {
                    Mode("decline")
                } else {
                    Card(p)
                }],
                &[answer],
            );
            assert_eq!(t.in_stack(p), destination == "deck");
            assert_eq!(in_grip(&t, p), destination == "hand");
            assert_eq!(t.in_rig(p), install);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance - if install { cost(target) } else { 0 }
            );
        }
    }
}

#[test]
fn rigging_up_grants_the_discount_independently_of_the_power_choice() {
    for yes in [false, true] {
        let mut t = Table::new("rigging_up");
        let p = t.add("revolver");
        t.add("torch");
        t.play_with(&[Card(p), Answer(yes)]);
        assert_eq!(t.b.game.piece(p).unwrap().power, 6 + i16::from(yes));
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - (cost("revolver") - 3).max(0)
        );
    }
}

#[test]
fn scrounge_installs_one_heap_copy_and_can_bottom_another() {
    for yes in [false, true] {
        let mut t = Table::new("scrounge");
        let a = t.heap_card("cleaver");
        let b = t.heap_card("torch");
        t.play_with(&[Card(a), if yes { Card(b) } else { Mode("decline") }]);
        assert_eq!(t.b.game.runner.credits, t.balance - cost("cleaver"));
        assert!(t.in_rig(a));
        if yes {
            assert!(bottom(&t, b));
        } else {
            assert!(t.discarded(b));
        }
    }
}

#[test]
fn exchanging_an_install_discounts_the_replacement_by_its_printed_cost() {
    for print in ["rejig", "scavenge"] {
        let mut t = Table::new(print);
        let p = t.rig("cleaver");
        let target = if print == "rejig" {
            t.add("torch")
        } else {
            t.heap_card("torch")
        };
        t.rig("unity");
        t.play_with(&[Card(p), Card(target)]);
        assert_eq!(in_grip(&t, p), print == "rejig");
        assert_eq!(t.discarded(p), print == "scavenge");
        assert!(t.in_rig(target));
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - cost("torch") + cost("cleaver")
        );
    }
}

#[test]
fn multiple_install_events_can_stop_before_or_after_the_first_install() {
    for print in ["mass_install", "illumination"] {
        for yes in [false, true] {
            let mut t = Table::new(print);
            let p = t.add("cleaver");
            let held = t.add("torch");
            t.event_with(
                &[if yes { Card(p) } else { Mode("decline") }],
                &[Mode("decline")],
            );
            assert_eq!(t.in_rig(p), yes);
            assert_eq!(in_grip(&t, p), !yes);
            assert!(in_grip(&t, held));
            assert_eq!(
                t.b.game.runner.credits,
                t.balance
                    - if yes {
                        cost("cleaver") - i16::from(print == "illumination")
                    } else {
                        0
                    }
            );
        }
    }
}

#[test]
fn compile_returns_temporary_installs_to_the_bottom_at_run_end() {
    for source in ["stack", "heap", "none", "miss"] {
        let mut t = Table::new("compile");
        let p = if source == "heap" {
            t.heap_card("cleaver")
        } else {
            t.stack_top("cleaver")
        };
        t.rez("ice_wall");
        t.add("project_atlas");
        let install = matches!(source, "heap" | "stack");
        let mode = match source {
            "heap" => Area(trace7_cards::selection::ProgramArea::Heap),
            "none" => Decline,
            _ => Area(trace7_cards::selection::ProgramArea::Stack),
        };
        t.event_with(
            &[Site("hq"), mode],
            &[
                if source == "miss" {
                    Mode("decline")
                } else {
                    Card(p)
                },
                BreakWith(p),
                Mode("decline"),
            ],
        );
        assert_eq!(
            t.b.game.runner.points,
            if install { 2 } else { 0 },
            "{source}"
        );
        assert_eq!(t.b.installs.contains(&p), install, "{source}");
        assert!(t.in_stack(p));
        if install {
            assert!(bottom(&t, p));
        }
        assert_eq!(t.b.game.runner.credits, t.balance - i16::from(install));
    }
}

#[test]
fn dianas_hunt_trashes_only_the_program_installed_on_encounter() {
    for yes in [false, true] {
        let mut t = Table::new("dianas_hunt");
        let p = t.add("cleaver");
        t.rez("ice_wall");
        t.add("project_atlas");
        t.event_with(
            &[Site("hq"), if yes { Card(p) } else { Mode("decline") }],
            &[BreakWith(p)],
        );
        assert_eq!(t.discarded(p), yes);
        assert_eq!(in_grip(&t, p), !yes);
        assert_eq!(t.b.game.runner.points, if yes { 2 } else { 0 });
        assert_eq!(t.b.game.runner.credits, t.balance - i16::from(yes));
    }
}

#[test]
fn deja_vu_can_recover_up_to_two_viruses_but_only_one_other_card() {
    for n in [-1, 0, 1, 2] {
        let mut t = Table::new("deja_vu");
        let a = t.heap_card("grimoire");
        let b = t.heap_card("datasucker");
        let c = t.heap_card("conduit");
        t.event_with(
            &[match n {
                -1 => Card(a),
                0 => Mode("decline"),
                _ => Card(b),
            }],
            &[if n == 2 { Card(c) } else { Mode("decline") }],
        );
        if n < 0 {
            assert_eq!(t.copies(), [a]);
        } else {
            assert_eq!(t.copies(), [b, c][..n as usize]);
        }
    }
}

#[test]
fn uninstall_returns_the_selected_physical_copies_in_order() {
    for print in ["uninstall", "reboot_uninstall"] {
        for n in 0..=2 {
            if print == "uninstall" && n != 1 {
                continue;
            }
            let mut t = Table::new(print);
            let rig = [t.rig("cleaver"), t.rig("akamatsu_mem_chip")];
            let mut picks = rig.map(Card)[..n].to_vec();
            if print != "uninstall" && n < 2 {
                picks.push(Mode("decline"));
            }
            t.play_with(&picks);
            assert_eq!(t.copies(), rig[..n]);
        }
    }
}

#[test]
fn multitasking_discounts_zero_one_or_two_successful_run_installs() {
    for n in 0..=2 {
        let mut t = Table::new("reboot_multitasking");
        let cards = [t.add("daily_casts"), t.add("hq_interface")];
        let mut picks = vec![Site("hq")];
        picks.extend_from_slice(&cards.map(Card)[..n]);
        if n < 2 {
            picks.push(Mode("decline"));
        }
        t.play_with(&picks);
        assert_eq!(t.b.game.runner.credits, t.balance - [0, 1, 3][n]);
        assert_eq!(t.b.game.rig.len(), n);
    }
}

#[test]
fn reboot_installs_a_heap_card_facedown_instead_of_breaching() {
    for yes in [false, true] {
        let mut t = Table::new("reboot");
        let p = t.heap_card("cleaver");
        t.archives("project_atlas");
        t.play_with(&[if yes { Card(p) } else { Mode("decline") }]);
        assert_eq!(t.in_rig(p), yes);
        assert_eq!(t.discarded(p), !yes);
        if yes {
            assert!(!t.b.game.piece(p).unwrap().faceup);
        }
        assert_eq!(t.b.game.runner.credits, t.balance);
        assert_eq!(t.b.game.runner.points, 0);
        assert!(t.removed_source());
    }
}

#[test]
fn virus_placement_targets_the_selected_copy_even_when_both_already_have_counters() {
    for print in ["reboot_bad_seed", "contaminate", "surge"] {
        let mut t = Table::new(print);
        let bad = print == "reboot_bad_seed";
        let (a, b) = if bad {
            (
                t.put("ice_wall", "hq", false),
                t.put("ice_wall", "rd", false),
            )
        } else {
            (t.rig("datasucker"), t.rig("datasucker"))
        };
        if print == "surge" {
            t.run("archives", &[]);
        }
        t.play_with(&[Card(a)]);
        assert_eq!(t.b.game.piece(a).unwrap().virus, if bad { 1 } else { 3 });
        assert_eq!(
            t.b.game.piece(b).unwrap().virus,
            i16::from(print == "surge")
        );
        assert_eq!(t.b.game.runner.credits, t.balance + if bad { 4 } else { 0 });
    }
}

#[test]
fn emergent_creativity_keeps_the_payment_independent_of_finding_a_program() {
    for trash in [false, true] {
        for install in [false, true] {
            let mut t = Table::new("emergent_creativity");
            let p = t.add("cleaver");
            let target = t.stack_top("torch");
            t.play_with(&[
                if trash { Card(p) } else { Mode("decline") },
                if install {
                    Card(target)
                } else {
                    Mode("decline")
                },
            ]);
            assert_eq!(t.discarded(p), trash);
            assert_eq!(in_grip(&t, p), !trash);
            assert_eq!(t.in_rig(target), install);
            assert_eq!(t.in_stack(target), !install);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance - if install { 9 - 3 * i16::from(trash) } else { 0 }
            );
        }
    }
}

#[test]
fn trade_in_refunds_half_rounded_down_even_when_the_search_fails() {
    for yes in [false, true] {
        let mut t = Table::new("trade_in");
        let p = t.rig("dyson_mem_chip");
        t.rig("akamatsu_mem_chip");
        let target = t.stack_top("hq_interface");
        t.play_with(&[Card(p), if yes { Card(target) } else { Mode("decline") }]);
        assert_eq!(t.b.game.runner.credits, t.balance + 1);
        assert!(t.discarded(p));
        assert_eq!(in_grip(&t, target), yes);
        assert_eq!(t.in_stack(target), !yes);
    }
}

#[test]
fn planned_assault_pays_the_nested_diversion_price_but_skips_its_extra_click() {
    for yes in [false, true] {
        let mut t = Table::new("planned_assault");
        let target = t.stack_top("diversion_of_funds");
        t.event_with(
            &[if yes { Card(target) } else { Mode("decline") }],
            &[Number(4)],
        );
        assert_eq!(t.b.game.runner.clicks, 4);
        assert_eq!(t.b.game.corp.credits, 30 - if yes { 4 } else { 0 });
        assert_eq!(
            t.b.game.runner.credits,
            t.balance
                + if yes {
                    4 - cost("diversion_of_funds")
                } else {
                    0
                }
        );
        assert_eq!(t.discarded(target), yes);
        assert_eq!(t.in_stack(target), !yes);
    }
}

#[test]
fn meeting_of_minds_can_skip_miss_or_reveal_both_matching_copies() {
    for (kind, print) in [("virtual", "dreamnet"), ("connection", "kati_jones")] {
        for n in 0..=2 {
            let mut t = Table::new("meeting_of_minds");
            let a = t.add(print);
            let b = t.stack_top(print);
            t.event_with(
                &[Branch(kind == "virtual"), Answer(n > 0)],
                &[
                    if n == 2 { Card(b) } else { Mode("decline") },
                    Card(a),
                    Card(b),
                    Mode("decline"),
                ],
            );
            assert_eq!(t.b.game.runner.credits, t.balance + n);
            assert_eq!(in_grip(&t, b), n == 2);
            assert_eq!(t.in_stack(b), n != 2);
        }
    }
}

#[test]
fn in_the_groove_chooses_a_reward_for_each_installation() {
    let mut t = Table::new("in_the_groove");
    let a = t.add("akamatsu_mem_chip");
    let b = t.add("cleaver");
    t.play();
    t.play_card(a, &[Mode("gain-1-credit")]);
    t.play_card(b, &[Mode("draw-1-card")]);
    assert_eq!(t.b.game.runner.credits, t.balance - 3);
    assert_eq!(t.copies().len(), 1);
}

#[test]
fn window_of_opportunity_keeps_the_optional_install_and_free_rez_independent() {
    for install in [false, true] {
        for rez in [false, true] {
            let mut t = Table::new("window_of_opportunity");
            let p = t.add("cleaver");
            let ice = t.rez("ping");
            t.rez("ice_wall");
            t.play_with(&[
                if install { Card(p) } else { Mode("decline") },
                Site("hq"),
                Card(ice),
                Answer(rez),
            ]);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance - if install { 3 } else { 0 }
            );
            assert_eq!(t.b.game.piece(ice).unwrap().rezzed, rez);
            // A run-end rez cannot retrigger a during-the-run penalty.
            assert_eq!(t.b.game.runner.tags, 0);
            assert!(t.b.game.run.is_none());
            assert_eq!(t.b.game.corp.credits, 30);
            assert_eq!(t.in_rig(p), install);
            assert_eq!(in_grip(&t, p), !install);
        }
    }
}

#[test]
fn test_run_returns_the_free_install_to_the_top_of_the_stack_at_turn_end() {
    for (source, yes) in [("heap", true), ("stack", false), ("stack", true)] {
        let mut t = Table::new("test_run");
        let a = t.heap_card("torch");
        let b = t.stack_top("cleaver");
        t.heap_card("unity");
        let p = if source == "heap" { a } else { b };
        t.event_with(
            &[Area(if source == "heap" {
                trace7_cards::selection::ProgramArea::Heap
            } else {
                trace7_cards::selection::ProgramArea::Stack
            })],
            &[
                if yes { Card(p) } else { Mode("decline") },
                Card(a),
                Card(b),
            ],
        );
        assert_eq!(t.b.game.runner.credits, t.balance);
        assert_eq!(t.in_rig(p), yes);
        if !yes {
            assert!(t.in_stack(p));
        }
        t.end_turn();
        if yes {
            assert_eq!(t.b.game.runner.deck[0].uid, p);
        } else {
            assert!(t.in_stack(p));
        }
    }
}

#[test]
fn privileged_access_offers_both_install_choices_independently_at_threat_three() {
    for resource in [false, true] {
        for program in [false, true] {
            let mut t = Table::new("privileged_access");
            threat_three(&mut t);
            let r = t.heap_card("daily_casts");
            let p = t.heap_card("cleaver");
            let pick = if resource { Card(r) } else { Mode("decline") };
            if program {
                t.play_with(&[Mode("install-a-program"), Card(p), pick]);
            } else {
                t.play_with(&[Mode("install-a-resource"), pick, Mode("decline")]);
            }
            assert_eq!(t.b.game.runner.tags, 1);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance - i16::from(resource) - 3 * i16::from(program)
            );
            assert_eq!(t.in_rig(p), program);
            assert_eq!(t.discarded(p), !program);
            assert_eq!(t.in_rig(r), resource);
            assert_eq!(t.discarded(r), !resource);
        }
    }
}

#[test]
fn rebirth_replaces_the_identity_while_retaining_damage_prevention() {
    let mut t = Table::new("rebirth");
    t.b.game.runner.identity.id = id("noise_hacker_extraordinaire").unwrap();
    t.b.game.runner_state.prevent_damage = true;
    let target = id("alice_merchant_clan_agitator").unwrap();
    t.event_start();
    t.choose_action(Action::Name(target));
    t.finish(&[]);
    assert_eq!(t.b.game.runner.identity.id, target);
    assert!(t.b.game.runner_state.prevent_damage);
    assert!(t.removed_source());
}

#[test]
fn spree_moves_only_the_selected_trojan_and_preserves_its_counters() {
    let mut t = Table::new("spree");
    let a = t.put("ice_wall", "rd", true);
    let p = t.rig("botulus");
    let q = t.rig("botulus");
    let target = t.put("ice_wall", "hq", false);
    t.put("enigma", "hq", false);
    t.play_with(&[Site("hq"), Use("spree"), Card(p), Card(target)]);
    assert_eq!(t.b.game.piece(p).unwrap().host, Some(target));
    assert_eq!(t.b.game.piece(q).unwrap().host, Some(a));
    assert_eq!(t.b.game.piece(p).unwrap().virus, 1);
}

#[test]
fn the_last_spree_counter_does_not_follow_the_event_to_the_heap() {
    let mut t = Table::new("spree");
    t.put("ice_wall", "rd", true);
    let trojan = t.rig("botulus");
    let other = t.rig("botulus");
    let inner = t.put("ice_wall", "hq", false);
    let outer = t.put("enigma", "hq", false);
    t.play_with(&[
        Site("hq"),
        Use("spree"),
        Card(trojan),
        Card(inner),
        Use("spree"),
        Card(trojan),
        Card(outer),
        Use("spree"),
        Card(trojan),
        Card(inner),
    ]);
    assert!(t.discarded(t.source));
    let event = t.b.game.piece(t.source).unwrap();
    assert_eq!(event.counter(crate::CounterKind::Power), None);
    assert_eq!(t.b.game.piece(trojan).unwrap().host, Some(inner));
    assert_ne!(t.b.game.piece(other).unwrap().host, Some(inner));
}

#[test]
fn privileged_access_spends_scarce_credits_on_the_first_install() {
    for program in [false, true] {
        let mut t = Table::new("privileged_access");
        threat_three(&mut t);
        let a = t.heap_card("daily_casts");
        let b = t.heap_card("cleaver");
        t.b.game.runner.credits = cost(t.print) + 3;
        t.event_with(
            &[Mode(if program {
                "install-a-program"
            } else {
                "install-a-resource"
            })],
            &[Card(a), Card(b)],
        );
        assert_eq!(t.b.game.runner.tags, 1);
        assert_eq!(t.b.game.runner.credits, if program { 0 } else { 2 });
        assert_eq!(t.discarded(a), program);
        assert_eq!(t.in_rig(a), !program);
        assert_eq!(t.in_rig(b), program);
        assert_eq!(t.discarded(b), !program);
    }
}
