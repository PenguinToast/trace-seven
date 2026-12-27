//! tests/engine/auditIceChoices.test.ts
use super::*;

#[test]
fn aiki_only_draws_on_mismatched_bids() {
    let (mut g, ice) = setup("aiki", 0);
    row(&mut g, ice, 0, |g, a| bids(g, a, 1, 1));
    assert!(g.runner.hand.is_empty());
    row(&mut g, ice, 0, |g, a| bids(g, a, 0, 2));
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(g.runner.credits, 27);
}

#[test]
fn reversing_the_looked_at_prefix_preserves_all_other_copies() {
    for (print, n, i) in [
        ("anansi", 5, 0),
        ("shiro", 3, 0),
        ("sadaka", 3, 0),
        ("knowledge_seeker", 4, 1),
    ] {
        let (mut g, ice) = setup(print, 0);
        let mut expected = ids(&g.corp.deck);
        expected[..n].reverse();
        let mut k = 0;
        row(&mut g, ice, i, |g, a| {
            assert_eq!(g.side, Corp);
            if let Some(action) = pick(a, expected[k]) {
                k += 1;
                return Some(action);
            }
            if k == 0 && a.contains(&Action::Answer(true)) {
                return Some(Action::Answer(true));
            }
            decline(a)
        });
        assert_eq!(ids(&g.corp.deck), expected, "{print}");
    }
}

#[test]
fn boto_ends_the_run_only_after_a_paid_hq_trash() {
    for i in [1, 2] {
        let (mut g, ice) = setup("boto", 0);
        first(&mut g, ice, i);
        assert!(!ended(&g));
        let pay = add(&mut g, "hedge_fund");
        row(&mut g, ice, i, |_, a| pick(a, pay));
        assert!(has(&g.corp.discard, pay));
        assert!(ended(&g));
    }
}

#[test]
fn border_control_counts_only_local_ice_including_unrezzed() {
    let (mut g, ice) = setup("border_control", 0);
    put(&mut g, "ice_wall", "hq");
    put(&mut g, "ice_wall", "rd");
    let before = g.corp.credits;
    first(&mut g, ice, 0);
    assert_eq!(g.corp.credits, before + 2);
}

#[test]
fn both_builder_rows_only_advance_other_eligible_local_ice() {
    let (mut g, ice) = setup("builder", 0);
    let target = put(&mut g, "ice_wall", "hq");
    rez(&mut g, "ice_wall", "rd");
    for i in [0, 1] {
        row(&mut g, ice, i, |_, a| {
            assert_eq!(targets(a), [target]);
            pick(a, target)
        });
        assert_eq!(g.piece(target).unwrap().advancement as usize, i + 1);
    }
}

#[test]
fn datapike_mandates_full_payment_or_keeps_the_short_balance() {
    for credit in [1, 2] {
        let (mut g, ice) = setup("datapike", 0);
        g.runner.credits = credit;
        first(&mut g, ice, 0);
        assert_eq!(g.runner.credits, credit % 2);
        assert_eq!(ended(&g), credit < 2);
    }
}

#[test]
fn enforcer_trashes_every_virtual_resource_and_only_those() {
    let (mut g, ice) = setup("enforcer_1_0", 0);
    let [kati, program, dreamnet, carver] =
        ["kati_jones", "corroder", "dreamnet", "ice_carver"].map(|print| put(&mut g, print, ""));
    first(&mut g, ice, 3);
    assert!(has(&g.runner.discard, dreamnet) && has(&g.runner.discard, carver));
    assert_eq!(ids(&g.rig), [kati, program]);
}

#[test]
fn errand_boy_can_alternate_modes_or_repeat_one_on_every_row() {
    for choices in [[false, true, false], [true; 3], [false; 3]] {
        let (mut g, ice) = setup("errand_boy", 0);
        let before = g.corp.credits;
        let top = g.corp.deck[0].uid;
        let mut draws = 0;
        for (i, draw) in choices.into_iter().enumerate() {
            row(&mut g, ice, i, |_, _| Some(Action::Answer(!draw)));
            draws += usize::from(draw);
            assert_eq!(g.corp.hand.len(), draws);
            assert_eq!(g.corp.credits, before + (i + 1 - draws) as i16);
        }
        assert_eq!(has(&g.corp.hand, top), draws != 0);
    }
}

#[test]
fn fairchild_charges_per_row_and_requires_a_trash_when_broke() {
    for cost in 1..=3 {
        let (mut g, ice) = setup(&format!("fairchild_{cost}_0"), 0);
        let card = put(&mut g, "corroder", "");
        g.runner.credits = cost;
        row(&mut g, ice, 0, |_, _| {
            Some(Action::Encounter(Choice::Pay(cost)))
        });
        assert!(has(&g.rig, card));
        assert_eq!(g.runner.credits, 0);
        first(&mut g, ice, 1);
        assert!(has(&g.runner.discard, card));
    }
}

#[test]
fn fairchild_assigns_the_end_or_core_choice_to_the_printed_player() {
    for (print, i, side) in [("fairchild", 3, Runner), ("fairchild_3_0", 2, Corp)] {
        for end in [true, false] {
            let (mut g, ice) = setup(print, 1);
            row(&mut g, ice, i, |g, a| {
                assert_eq!(g.side, side);
                a.iter()
                    .find(|o| matches!(o, Action::Encounter(Choice::EndRun)) == end)
                    .cloned()
            });
            assert_eq!(ended(&g), end);
            assert_eq!(g.runner.core, u8::from(!end));
        }
    }
}

#[test]
fn harvester_discards_the_chosen_excess_on_both_rows() {
    let (mut g, ice) = setup("harvester", 4);
    for i in [0, 1] {
        let old = ids(&g.runner.hand);
        let drawn = ids(&g.runner.deck[..3]);
        let mut discards = vec![old[1]];
        discards.extend_from_slice(&drawn[1..2 + i]);
        let mut next = discards.iter();
        row(&mut g, ice, i, |g, a| {
            assert_eq!(g.side, Runner);
            next.next().and_then(|uid| pick(a, *uid))
        });
        assert_eq!(g.runner.deck.len(), 5 - i * 3);
        assert_eq!(g.runner.discard.len(), 2 + i * 3);
        assert_eq!(g.runner.hand.len(), 5);
        for uid in old.into_iter().chain(drawn) {
            assert_eq!(has(&g.runner.hand, uid), !discards.contains(&uid));
            assert_eq!(has(&g.runner.discard, uid), discards.contains(&uid));
        }
    }
}

#[test]
fn each_trash_row_leaves_the_correct_copies_with_the_chosen_player() {
    for (print, side, rows) in [
        ("bloop", Corp, &[1, 2][..]),
        ("stavka", Corp, &[0, 1]),
        ("grim", Corp, &[0]),
        ("anvil", Runner, &[1]),
        ("tribunal", Runner, &[0, 1, 2]),
        ("information_overload", Runner, &[0, 1]),
    ] {
        let mut g = table();
        if print == "bloop" {
            rez(&mut g, "echo", "rd");
        }
        if print == "information_overload" {
            g.runner.tags = 2;
        }
        let ice = rez(&mut g, print, "hq");
        let rig =
            ["corroder", "mimic", "gordian_blade", "cyberfeeder"].map(|id| put(&mut g, id, ""));
        encounter(&mut g, ice);
        let target = if side == Corp { &rig[1..3] } else { &rig[1..] };
        for (k, &i) in rows.iter().enumerate() {
            let uid = target[target.len() - 1 - k];
            row(&mut g, ice, i, |g, a| {
                assert_eq!(g.side, side);
                if side == Corp {
                    assert!(!targets(a).contains(&rig[3]));
                }
                pick(a, uid)
            });
            for card in rig {
                let discarded = target[target.len() - 1 - k..].contains(&card);
                assert_eq!(has(&g.rig, card), !discarded, "{print} row {i}");
                assert_eq!(has(&g.runner.discard, card), discarded);
            }
        }
    }
}

#[test]
fn hydra_checks_tags_again_after_each_resolution() {
    let (mut g, ice) = setup("hydra", 4);
    let before = g.corp.credits;
    first(&mut g, ice, 2);
    assert_eq!(g.runner.tags, 1);
    assert!(!ended(&g));
    first(&mut g, ice, 0);
    assert_eq!(g.runner.hand.len(), 1);
    first(&mut g, ice, 1);
    assert_eq!(g.corp.credits, before + 5);
    first(&mut g, ice, 2);
    assert!(ended(&g));
}

#[test]
fn kamali_only_offers_the_printed_type_and_deals_core_without_it() {
    let (mut g, ice) = setup("kamali_1_0", 3);
    let rig = ["kati_jones", "desperado", "corroder"].map(|id| put(&mut g, id, ""));
    for (i, p) in rig.into_iter().enumerate() {
        row(&mut g, ice, i, |g, a| {
            assert_eq!(g.side, Runner);
            assert_eq!(targets(a), [p]);
            pick(a, p)
        });
        assert!(has(&g.runner.discard, p));
        assert_eq!(g.runner.core, i as u8);
        first(&mut g, ice, i);
        assert_eq!(g.runner.core, i as u8 + 1);
    }
}

#[test]
fn mlinzi_cannot_take_a_partial_stack_payment() {
    ruling!([359], "Mlinzi needs the full stack payment to avoid damage");
    for i in 0..3 {
        let (mut g, ice) = setup("mlinzi", 3);
        let cost = i + 2;
        g.runner.deck.truncate(2 * cost - 1);
        first(&mut g, ice, i);
        assert_eq!(g.runner.deck.len(), cost - 1);
        assert_eq!(g.runner.hand.len(), 3);
        first(&mut g, ice, i);
        assert_eq!(g.runner.deck.len(), cost - 1);
        assert_eq!(g.runner.hand.len(), 3 - (i + 1));
    }
}

#[test]
fn mausolus_switches_all_three_effects_at_three_advancements() {
    for n in [2, 3] {
        let (mut g, ice) = setup("mausolus", 3);
        g.piece_mut(ice).unwrap().advancement = n;
        let before = g.corp.credits;
        for i in 0..3 {
            first(&mut g, ice, i);
        }
        assert_eq!(g.corp.credits, before + if n == 2 { 1 } else { 3 });
        assert_eq!(g.runner.hand.len(), if n == 2 { 2 } else { 0 });
        assert_eq!(g.runner.tags, 1);
        assert_eq!(ended(&g), n == 3);
    }
}

#[test]
fn macrophage_removes_only_the_virus_after_a_successful_trace() {
    let (mut g, ice) = setup("macrophage", 0);
    let virus = zone(&mut g, "datasucker", "discard");
    let keep = zone(&mut g, "corroder", "discard");
    row(&mut g, ice, 2, |g, a| bids(g, a, 0, 2));
    assert!(has(&g.runner.discard, virus));
    first(&mut g, ice, 2);
    assert!(has(&g.runner.removed, virus));
    assert!(has(&g.runner.discard, keep));
}

#[test]
fn returning_a_program_to_the_stack_trashes_its_hosted_hardware_once() {
    let (mut g, ice) = setup("reboot_sherlock_1_0", 0);
    let program = put(&mut g, "corroder", "");
    let hardware = crate::test_support::install(&mut g, "reboot_the_personal_touch");
    g.piece_mut(hardware).unwrap().host = Some(program);
    row(&mut g, ice, 0, |g, a| {
        pick(a, program).or_else(|| bids(g, a, 0, 0))
    });
    assert_eq!(g.runner.deck[0].uid, program);
    assert_eq!(ids(&g.runner.discard), [hardware]);
    assert!(!has(&g.rig, hardware));
    assert_eq!(g.runner.discard[0].host, None);
}

#[test]
fn program_return_rows_target_distinct_copies_after_resisted_traces() {
    for print in ["sherlock_1_0", "sherlock_2_0", "sandman"] {
        let (mut g, ice) = setup(print, 0);
        let pair = ["corroder", "gordian_blade"].map(|id| put(&mut g, id, ""));
        for (i, p) in pair.into_iter().enumerate() {
            if print != "sandman" {
                row(&mut g, ice, i, |g, a| bids(g, a, 0, 4));
                assert!(has(&g.rig, p));
            }
            row(&mut g, ice, i, |g, a| {
                pick(a, p).or_else(|| bids(g, a, 0, 0))
            });
            match print {
                "sandman" => assert!(has(&g.runner.hand, p)),
                "sherlock_1_0" => assert_eq!(g.runner.deck[0].uid, p),
                _ => assert_eq!(g.runner.deck.last().unwrap().uid, p),
            }
        }
    }
}

#[test]
fn each_searchlight_trace_reads_the_current_counters() {
    let (mut g, ice) = setup("searchlight", 0);
    g.piece_mut(ice).unwrap().advancement = 2;
    for i in [0, 1] {
        row(&mut g, ice, i, |g, a| bids(g, a, 0, 2));
        assert_eq!(g.runner.tags, i as u16);
        row(&mut g, ice, i, |g, a| bids(g, a, 0, 1));
        assert_eq!(g.runner.tags, i as u16 + 1);
    }
}

#[test]
fn copied_rows_target_only_the_permitted_active_ice() {
    for print in ["orion", "ravana_1_0"] {
        let (mut g, ice) = setup(print, 2);
        let target = rez(&mut g, "viktor_1_0", "rd");
        let other = rez(&mut g, "ice_wall", "archives");
        put(&mut g, "eli_1_0", "archives");
        for i in if print == "orion" { 1..2 } else { 0..2 } {
            let before = g.runner.core;
            row(&mut g, ice, i, |_, a| {
                let mut offered = targets(a);
                if offered.is_empty() {
                    return None;
                }
                let mut expected = if print == "orion" {
                    vec![target, other]
                } else {
                    vec![target]
                };
                expected.sort();
                offered.sort();
                assert_eq!(offered, expected);
                pick(a, target)
            });
            assert_eq!(g.runner.core, before + 1);
        }
    }
}

#[test]
fn whirlpool_still_prevents_a_jack_out_after_it_leaves_play() {
    let (mut g, ice) = setup("whirlpool", 0);
    first(&mut g, ice, 0);
    assert!(has(&g.corp.discard, ice));
    assert!(g.run.as_ref().unwrap().jack_locked());
    g.run.as_mut().unwrap().phase = Window::JackOut;
    run::jack_out(&mut g).unwrap();
    g.settle().unwrap();
    assert!(!ended(&g));
}

#[test]
fn labyrinth_and_lockdown_persist_for_the_runner_only() {
    let (mut g, ice) = setup("gyri_labyrinth", 0);
    first(&mut g, ice, 0);
    let other = rez(&mut g, "lockdown", "hq");
    first(&mut g, other, 0);
    g.run = None;
    g.phase = crate::Phase::Action;
    assert_eq!(g.hand_limit(Runner), 3);
    assert_eq!(g.hand_limit(Corp), 5);
    g.draw(Corp, 1).unwrap();
    g.draw(Runner, 1).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.hand.len(), 1);
    assert!(g.runner.hand.is_empty());
}

#[test]
fn architect_charges_the_normal_fee_for_a_single_archives_ice_install() {
    let (mut g, ice) = setup("architect", 0);
    let target = zone(&mut g, "ice_wall", "discard");
    let before = g.corp.credits;
    row(&mut g, ice, 1, |_, a| {
        pick(a, target).or_else(|| server(a, "hq"))
    });
    assert_eq!(ids(&g.server("hq").unwrap().ice), [ice, target]);
    assert_eq!(g.corp.credits, before - 1);
}
