//! Access replacements, selected targets and public choices from matches/eventAccess.
use super::runner_table::{Pick::*, Table};
use crate::{Side, Uid};

fn hq(t: &Table, p: Uid) -> bool {
    t.b.game.corp.hand.iter().any(|c| c.uid == p)
}
fn rd(t: &Table, p: Uid) -> bool {
    t.b.game.corp.deck.iter().any(|c| c.uid == p)
}
fn stolen(t: &Table, p: Uid) -> bool {
    t.b.game.runner.scored.iter().any(|c| c.uid == p)
}
fn removed(t: &Table, p: Uid) -> bool {
    t.b.game.corp.removed.iter().any(|c| c.uid == p)
}
fn prefix(t: &Table, n: usize) -> Vec<Uid> {
    t.b.game.corp.deck.iter().take(n).map(|c| c.uid).collect()
}

#[test]
fn breach_replacement_distinguishes_spending_zero_from_accessing_the_agenda() {
    for print in [
        "account_siphon",
        "diversion_of_funds",
        "vamp",
        "wanton_destruction",
    ] {
        for n in [0, 3, -1] {
            let mut t = Table::new(print);
            let agenda = t.add("project_atlas");
            let destroy = print == "wanton_destruction";
            let diversion = print == "diversion_of_funds";
            let siphon = print == "account_siphon";
            let vamp = print == "vamp";
            let pick = if n >= 0 { Number(n) } else { Branch(false) };
            t.play_with(&[pick]);
            let spend = n.max(0);
            assert_eq!(stolen(&t, agenda), n < 0, "{print} {n}");
            assert_eq!(t.in_archives(agenda), destroy && n > 0);
            assert_eq!(hq(&t, agenda), n >= 0 && (!destroy || n == 0));
            assert_eq!(t.b.game.runner.points, if n < 0 { 2 } else { 0 });
            assert_eq!(
                t.b.game.runner.tags,
                if siphon && n >= 0 {
                    2
                } else {
                    u16::from(vamp && n > 0)
                }
            );
            assert_eq!(
                t.b.game.runner.clicks,
                5 - if destroy {
                    spend as u8
                } else {
                    u8::from(diversion)
                }
            );
            assert_eq!(t.b.game.corp.credits, 30 - if destroy { 0 } else { spend });
            assert_eq!(
                t.b.game.runner.credits,
                t.balance
                    + spend
                        * if siphon {
                            2
                        } else if vamp {
                            -1
                        } else {
                            i16::from(diversion)
                        }
            );
        }
    }
}

#[test]
fn embezzle_pays_for_each_matching_hq_copy_only() {
    for value in [
        crate::Kind::Asset,
        crate::Kind::Ice,
        crate::Kind::Operation,
        crate::Kind::Upgrade,
    ] {
        let kind = value.name();
        let mut t = Table::new("embezzle");
        let a = t.add("hedge_fund");
        let b = t.add("ice_wall");
        t.play_with(&[CardType(value)]);
        for (p, expected) in [(a, "operation"), (b, "ice")] {
            assert_eq!(t.in_archives(p), kind == expected);
            assert_eq!(hq(&t, p), kind != expected);
        }
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + 4 * t.b.game.corp.discard.len() as i16
        );
    }
}

#[test]
fn burner_places_two_selected_hq_copies_at_opposite_ends_of_rd() {
    let mut t = Table::new("burner");
    let a = t.add("hedge_fund");
    let b = t.add("ice_wall");
    let held = t.add("project_atlas");
    t.play_with(&[
        Print("hedge_fund"),
        Branch(true),
        Print("ice_wall"),
        Branch(false),
    ]);
    assert_eq!(t.b.game.corp.deck[0].uid, a);
    assert_eq!(t.b.game.corp.deck.last().unwrap().uid, b);
    assert!(hq(&t, held));
}

#[test]
fn cbi_raid_places_the_hq_copies_in_the_corps_chosen_order() {
    let mut t = Table::new("cbi_raid");
    let a = t.add("ice_wall");
    let b = t.add("project_atlas");
    t.play_with(&[Card(a)]);
    assert_eq!(prefix(&t, 2), [a, b]);
    assert_eq!(t.b.game.runner.points, 0);
}

#[test]
fn chrysopoeian_skimming_rewards_an_agenda_reveal_without_moving_the_card() {
    for yes in [false, true] {
        let mut t = Table::new("chrysopoeian_skimming");
        let p = t.add("project_atlas");
        t.play_with(&[if yes { Card(p) } else { Mode("decline") }]);
        assert!(hq(&t, p));
        assert_eq!(t.b.game.runner.clicks, 5 + u8::from(yes));
        assert_eq!(t.copies().len(), usize::from(yes));
    }
}

#[test]
fn central_run_events_resolve_the_selected_server_and_its_own_rewards() {
    for print in ["jailbreak", "take_a_dive", "demolition_run", "aircheck"] {
        for server in ["hq", "rd"] {
            let mut t = Table::new(print);
            let card = if print == "demolition_run" {
                "hedge_fund"
            } else {
                "project_atlas"
            };
            let p = if server == "hq" {
                t.add(card)
            } else {
                t.stack_top(card)
            };
            if print == "jailbreak" {
                if server == "hq" {
                    t.add(card);
                } else {
                    t.top(card, 1);
                }
            }
            if print == "take_a_dive" && server == "rd" {
                t.put("pop_up_window", "rd", true);
            }
            t.event_with(&[Site(server)], &[Access("trash"), Mode("pay")]);
            assert_eq!(t.b.game.this_turn.successful.servers(), [server], "{print}");
            assert_eq!(
                t.b.game.runner.points,
                match print {
                    "demolition_run" => 0,
                    "jailbreak" => 4,
                    _ => 2,
                }
            );
            match print {
                "demolition_run" => assert!(t.in_archives(p)),
                "jailbreak" => assert_eq!(t.copies().len(), 1),
                "take_a_dive" => {
                    assert!(t.removed_source());
                    assert_eq!(t.b.game.bad_pub, u8::from(server == "rd"));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn rip_deal_recovers_a_chosen_heap_copy_instead_of_accessing_hq() {
    for yes in [false, true] {
        let mut t = Table::new("rip_deal");
        let p = t.heap_card("cleaver");
        t.heap_card("unity");
        t.add("project_atlas");
        t.event_with(&[Answer(yes)], &[Card(p)]);
        assert_eq!(t.copies().contains(&p), yes);
        assert_eq!(t.discarded(p), !yes);
        assert_eq!(t.b.game.runner.points, if yes { 0 } else { 2 });
        assert!(t.removed_source());
    }
}

#[test]
fn retrieval_run_offers_a_free_install_or_the_archives_breach() {
    for yes in [false, true] {
        let mut t = Table::new("retrieval_run");
        let p = t.heap_card("torch");
        t.archives("project_atlas");
        t.play_with(&[if yes { Card(p) } else { Mode("decline") }]);
        assert_eq!(t.b.game.runner.points, if yes { 0 } else { 2 });
        assert_eq!(t.in_rig(p), yes);
        assert_eq!(t.discarded(p), !yes);
        assert_eq!(t.b.game.runner.credits, t.balance);
    }
}

#[test]
fn code_siphon_replaces_the_breach_and_tags_even_on_a_failed_search() {
    for result in ["breach", "miss", "install"] {
        let mut t = Table::new("code_siphon");
        let p = t.stack_top("torch");
        t.top("project_atlas", 1);
        t.put("ice_wall", "rd", false);
        let breach = result == "breach";
        let install = result == "install";
        t.event_with(
            &[Answer(!breach)],
            &[if install { Card(p) } else { Mode("decline") }],
        );
        assert_eq!(t.b.game.runner.points, if breach { 2 } else { 0 });
        assert_eq!(t.in_rig(p), install);
        assert_eq!(t.in_stack(p), !install);
        assert_eq!(t.b.game.runner.tags, u16::from(!breach));
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if install { super::cost("torch") - 3 } else { 0 }
        );
    }
}

#[test]
fn because_i_can_can_shuffle_just_the_attacked_remote_instead_of_accessing() {
    for yes in [false, true] {
        let mut t = Table::new("because_i_can");
        let a = t.put("project_atlas", "new", false);
        let b = t.put("project_atlas", "new", false);
        t.play_with(&[Site("remote1"), Answer(yes)]);
        assert_eq!(rd(&t, a), yes);
        assert_eq!(stolen(&t, a), !yes);
        assert!(t.on_board(b));
    }
}

#[test]
fn singularity_trashes_an_agenda_and_upgrade_without_stealing() {
    let mut t = Table::new("singularity");
    let p = t.put("project_atlas", "new", false);
    let q = t.put("red_herrings", "remote1", false);
    t.put("project_atlas", "new", false);
    t.play_with(&[Site("remote1")]);
    assert!(t.in_archives(p) && t.in_archives(q));
    assert_eq!(t.b.game.runner.points, 0);
}

#[test]
fn pinhole_threading_allows_trashing_but_not_stealing_from_another_root() {
    for asset in [false, true] {
        let mut t = Table::new("pinhole_threading");
        t.add("project_atlas");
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
        t.event_with(&[Site("hq"), Card(p)], &[Access("trash")]);
        assert_eq!(t.in_archives(p), asset);
        assert_eq!(t.on_board(p), !asset);
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if asset { 4 } else { 0 }
        );
        assert_eq!(t.b.game.runner.points, 0);
    }
}

#[test]
fn credit_crash_allows_protecting_the_first_operation_for_its_printed_cost() {
    for yes in [false, true] {
        let mut t = Table::new("credit_crash");
        let p = t.add("hedge_fund");
        t.play_with(&[Site("hq"), Answer(yes)]);
        assert_eq!(hq(&t, p), yes);
        assert_eq!(t.in_archives(p), !yes);
        assert_eq!(t.b.game.corp.credits, if yes { 25 } else { 30 });
    }
}

#[test]
fn exploratory_romp_can_pass_or_remove_zero_to_three_advancement_counters() {
    for n in [-1, 0, 3] {
        let mut t = Table::new("exploratory_romp");
        let p = t.put("project_atlas", "new", false);
        t.b.game.piece_mut(p).unwrap().advancement = 4;
        t.event_with(
            &[
                Site("remote1"),
                if n >= 0 { Card(p) } else { Mode("decline") },
            ],
            &[Number(if n < 0 { 3 } else { n })],
        );
        assert_eq!(t.b.game.piece(p).unwrap().advancement, 4 - n.max(0));
        assert!(t.on_board(p));
    }
}

#[test]
fn queens_gambit_blocks_access_even_when_placing_no_counters() {
    for n in [0, 3] {
        let mut t = Table::new("queens_gambit");
        let p = t.put("project_atlas", "new", false);
        t.put("project_atlas", "new", false);
        t.play_with(&[Card(p), Number(n)]);
        assert_eq!(t.b.game.piece(p).unwrap().advancement, n);
        assert_eq!(t.b.game.runner.credits, t.balance + 2 * n);
        t.run("remote1", &[]);
        assert!(t.on_board(p));
        assert_eq!(t.b.game.runner.points, 0);
    }
}

#[test]
fn quest_completed_steals_directly_after_success_on_all_centrals() {
    let mut t = Table::new("quest_completed");
    let p = t.put("project_atlas", "new", false);
    t.put("pad_campaign", "new", false);
    t.all_centrals();
    t.play_with(&[Card(p)]);
    assert_eq!(t.b.game.runner.points, 2);
}

#[test]
fn an_archives_ice_match_can_be_spared_or_trashed() {
    for print in ["charm_offensive", "immolation_script"] {
        for yes in [false, true] {
            let mut t = Table::new(print);
            let p = t.rez("ice_wall");
            let copy = t.archives("ice_wall");
            t.b.game.piece_mut(copy).unwrap().faceup = true;
            t.play_with(&[if yes { Card(p) } else { Mode("decline") }]);
            assert_eq!(t.in_archives(p), yes);
            assert_eq!(t.on_board(p), !yes);
        }
    }
}

#[test]
fn reprise_returns_an_agenda_to_hq_and_can_run_to_steal_it() {
    for yes in [false, true] {
        let mut t = Table::new("reprise");
        let p = t.put("project_atlas", "new", false);
        t.put("pad_campaign", "new", false);
        t.b.game.this_turn.stole = true;
        t.event_with(&[Card(p), Answer(yes)], &[Site("hq")]);
        assert_eq!(t.b.game.runner.clicks, 5);
        assert_eq!(t.b.game.this_turn.ran.len(), usize::from(yes));
        assert_eq!(stolen(&t, p), yes);
        assert_eq!(hq(&t, p), !yes);
        assert_eq!(t.b.game.runner.points, if yes { 2 } else { 0 });
    }
}

#[test]
fn fear_the_masses_scales_sabotage_with_actually_revealed_copies() {
    for reveal in [false, true] {
        let mut t = Table::new("fear_the_masses");
        let p = t.add("fear_the_masses");
        t.add("project_atlas");
        t.play_with(&[if reveal { Card(p) } else { Mode("decline") }]);
        assert!(t.copies().contains(&p));
        assert_eq!(t.b.game.corp.discard.len(), 1 + usize::from(reveal));
        assert_eq!(t.b.game.runner.points, 0);
    }
}

#[test]
fn khusyuk_uses_matching_cost_depth_or_replaces_without_access() {
    for yes in [false, true] {
        let mut t = Table::new("khusyuk");
        t.rig("cleaver");
        t.rig("daily_casts");
        let p = t.stack_top("project_atlas");
        t.top("ice_wall", 1);
        t.event_with(
            &[if yes { Number(3) } else { Mode("unmatched") }],
            &[Card(p)],
        );
        assert_eq!(t.b.game.runner.points, if yes { 2 } else { 0 });
        assert_eq!(t.b.game.corp.deck.len(), if yes { 9 } else { 10 });
    }
}

#[test]
fn eye_for_an_eye_trashes_one_grip_card_for_one_access_and_leaves_the_other() {
    let mut t = Table::new("eye_for_an_eye");
    let a = t.add("diesel");
    let b = t.add("torch");
    t.add("hedge_fund");
    t.add("hedge_fund");
    t.play_with(&[Access("trash"), Card(b), Access("leave")]);
    assert_eq!(t.b.game.runner.tags, 1);
    assert_eq!(t.b.game.corp.discard.len(), 1);
    assert_eq!(t.copies(), [a]);
}

#[test]
fn watch_the_world_burn_removes_future_accessed_copies_after_ending_actions() {
    let mut t = Table::new("watch_the_world_burn");
    let a = t.put("pad_campaign", "new", false);
    let b = t.put("pad_campaign", "new", false);
    t.play_with(&[Site("remote1")]);
    assert!(removed(&t, a));
    assert_eq!(t.b.game.active, Side::Corp);
    t.end_turn();
    t.run("remote2", &[]);
    assert!(removed(&t, b));
}

#[test]
fn a_game_long_removal_and_turn_long_trash_compete_on_the_later_copy() {
    use crate::{Action, runner::Choice};
    let mut t = Table::new("watch_the_world_burn");
    let a = t.put("pad_campaign", "new", false);
    let b = t.put("pad_campaign", "new", false);
    t.play_with(&[Site("remote1")]);
    assert!(removed(&t, a));
    t.end_turn();
    let trash = t.add("by_any_means");
    t.add("diesel");
    t.play_card(trash, &[]);
    let grip = t.b.game.runner.hand.len();
    t.b = t.b.reopen();
    t.b.run("remote2");
    for _ in 0..12 {
        if t.b.game.accessed_card() == Some(b) {
            break;
        }
        t.b.kind("continue");
    }
    let order = |uid| Action::Runner(Choice::Order(uid));
    let choices = t.b.game.actions();
    assert_eq!(choices.len(), 2);
    assert!(choices.contains(&order(t.source)) && choices.contains(&order(trash)));
    let mut burn = t.b.reopen();
    burn.game.apply(order(t.source)).unwrap();
    assert!(burn.game.corp.removed.iter().any(|p| p.uid == b));
    assert_eq!(burn.game.runner.hand.len(), grip);
    t.b.game.apply(order(trash)).unwrap();
    assert!(t.in_archives(b));
    assert_eq!(t.b.game.runner.hand.len(), grip - 1);
}

#[test]
fn information_sifting_accesses_only_the_chosen_pile_even_when_shuffled() {
    for pile in [0, 1] {
        for shuffle in [false, true] {
            let mut t = Table::new("information_sifting");
            let a = t.add("project_atlas");
            let b = t.add("project_atlas");
            let c = t.add("hostile_takeover");
            let d = t.add("hostile_takeover");
            // The four typed pile offers encode the pile in the low bit and
            // randomizing its access order in the next bit.
            let mode = Number(pile + if shuffle { 2 } else { 0 });
            t.play_with(&[Card(a), Card(b), Mode("decline"), mode]);
            assert_eq!(t.b.game.runner.points, if pile == 0 { 4 } else { 2 });
            let mut actual = t.b.game.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
            actual.sort_unstable();
            let mut expected = if pile == 0 { [c, d] } else { [a, b] };
            expected.sort_unstable();
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn indexing_and_insight_reorder_exact_copies_or_decline_to_rearrange() {
    for print in ["indexing", "insight"] {
        for yes in [false, true] {
            let mut t = Table::new(print);
            let top = t.stack_top("project_atlas");
            let index = print == "indexing";
            let mut order = prefix(&t, if index { 5 } else { 4 });
            let picks = if index {
                vec![Position(5); 4]
            } else {
                order.iter().rev().take(3).copied().map(Card).collect()
            };
            t.event_with(&[Answer(yes)], &picks);
            if yes {
                order.reverse();
            }
            if yes || !index {
                assert_eq!(prefix(&t, order.len()), order);
            }
            assert_eq!(stolen(&t, top), !yes && index);
            assert_eq!(rd(&t, top), yes || !index);
        }
    }
}

#[test]
fn white_hat_shuffles_the_selected_hq_cards_after_the_trace() {
    for yes in [false, true] {
        let mut t = Table::new("white_hat");
        let a = t.add("project_atlas");
        let b = t.add("ice_wall");
        t.all_centrals();
        t.event_with(
            &[
                Number(0),
                Number(3),
                if yes { Card(a) } else { Mode("decline") },
            ],
            &[Card(b), Mode("decline")],
        );
        assert_eq!(t.b.game.runner.credits, t.balance - 3);
        assert_eq!(t.b.game.corp.hand.len(), if yes { 0 } else { 2 });
        assert_eq!(t.b.game.corp.deck.len(), if yes { 10 } else { 8 });
    }
}

#[test]
fn glut_cipher_returns_five_then_trashes_five_before_priority() {
    let mut t = Table::new("glut_cipher");
    let cards = [(); 6].map(|_| t.archives("hedge_fund"));
    t.add("ice_wall");
    t.play_with(&cards.map(Card)[..5]);
    assert!(t.in_archives(cards[5]));
    assert_eq!(t.b.game.corp.hand.len(), 1);
    assert_eq!(t.b.game.corp.discard.len(), 6);
}

#[test]
fn deep_data_mining_only_counts_unused_memory_for_extra_accesses() {
    let mut t = Table::new("deep_data_mining");
    t.rig("torch");
    t.rig("cleaver");
    t.top("hostile_takeover", 6);
    t.play();
    assert_eq!(t.b.game.runner.points, 3);
}

#[test]
fn showing_off_accesses_the_bottom_card_only() {
    let mut t = Table::new("showing_off");
    let a = t.stack_top("project_atlas");
    t.b.game.corp.deck.rotate_left(1);
    t.play();
    assert!(stolen(&t, a));
}

#[test]
fn divide_and_conquer_avoids_the_other_central_roots() {
    let mut t = Table::new("divide_and_conquer");
    t.archives("hostile_takeover");
    t.add("hostile_takeover");
    t.top("hostile_takeover", 1);
    t.put("ash_2x3zb9cy", "hq", false);
    t.put("ash_2x3zb9cy", "rd", false);
    t.play();
    assert_eq!(t.b.game.runner.points, 3);
}

#[test]
fn deep_dive_grants_one_free_access_then_charges_a_click_for_another() {
    for second in [false, true] {
        let mut t = Table::new("deep_dive");
        t.top("project_atlas", 1);
        t.top("hostile_takeover", 1);
        t.all_centrals();
        t.play_with(&[
            Print("project_atlas"),
            if second {
                Print("hostile_takeover")
            } else {
                Mode("decline")
            },
        ]);
        assert_eq!(t.b.game.runner.points, 2 + i16::from(second));
        assert_eq!(t.b.game.runner.clicks, 5 - u8::from(second));
        assert_eq!(t.b.game.corp.deck.len(), 9 - usize::from(second));
    }
}

#[test]
fn chastushka_sabotages_hq_then_rd_instead_of_accessing() {
    for split in [false, true] {
        let mut t = Table::new("chastushka");
        let a = t.add("project_atlas");
        t.play_with(&[if split { Card(a) } else { Mode("decline") }]);
        assert_eq!(t.in_archives(a), split);
        assert_eq!(hq(&t, a), !split);
        assert_eq!(t.b.game.corp.deck.len(), 4 + usize::from(split));
        assert_eq!(t.b.game.corp.discard.len(), 4);
        assert_eq!(t.b.game.runner.points, 0);
    }
}

#[test]
fn an_access_reaction_can_end_only_the_unstarted_siblings() {
    use crate::{Action, runner::Choice};
    for print in ["by_any_means", "power_to_the_people"] {
        let mut t = Table::new(print);
        let critic = t.rig("film_critic");
        let agenda = t.add("project_atlas");
        let loss = t.add("diesel");
        t.play();
        let balance = t.b.game.runner.credits;
        t.b.run("hq");
        for _ in 0..12 {
            if t.b.game.accessed_card() == Some(agenda) {
                break;
            }
            t.b.kind("continue");
        }
        let order = |uid| Action::Runner(Choice::Order(uid));
        let choices = t.b.game.actions();
        assert_eq!(choices.len(), 2, "{print}: {choices:?}");
        assert!(choices.contains(&order(critic)) && choices.contains(&order(t.source)));
        for mut b in [t.b.reopen(), t.b] {
            // Hosting first ends access. The unstarted damage or payout
            // expires with it, even though the source still exists.
            let mut host = b.reopen();
            host.game.apply(order(critic)).unwrap();
            assert_eq!(host.game.archives_tool_prompt(), Some((critic, agenda)));
            let mut host = host.reopen();
            host.game.apply(Action::Answer(true)).unwrap();
            assert_eq!(host.game.piece(agenda).unwrap().host, Some(critic));
            assert_eq!(host.game.runner.credits, balance);
            assert_eq!(host.game.runner.hand[0].uid, loss);
            assert!(host.game.accessed_card().is_none());

            // In reverse order an already started event finishes all of
            // its instructions. Only an unmoved agenda can still be hosted.
            b.game.apply(order(t.source)).unwrap();
            if print == "by_any_means" {
                assert!(b.game.corp.discard.iter().any(|p| p.uid == agenda));
                assert!(b.game.runner.discard.iter().any(|p| p.uid == loss));
                assert!(b.game.archives_tool_prompt().is_none());
                assert!(b.game.accessed_card().is_none());
            } else {
                assert_eq!(b.game.runner.credits, balance + 7);
                assert_eq!(b.game.archives_tool_prompt(), Some((critic, agenda)));
                b.game.apply(Action::Answer(false)).unwrap();
                assert_eq!(b.game.accessed_card(), Some(agenda));
                assert_eq!(b.game.runner.credits, balance + 7);
            }
        }
    }
}

#[test]
fn recovering_a_played_access_event_does_not_end_its_turn_long_effect() {
    let mut t = Table::new("by_any_means");
    let agenda = t.add("project_atlas");
    let recover = t.add("deja_vu");
    t.play();
    assert!(t.discarded(t.source));
    t.play_card(recover, &[Card(t.source)]);
    assert_eq!(t.copies(), [t.source]);
    let mut old = t.b.game.clone();
    old.runner_state.delayed.clear();
    old.runner_state.legacy_access.push(t.source);
    let loaded: crate::Game = serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
    assert!(loaded.runner_state.repeated_access_sources().eq([t.source]));
    assert!(loaded.runner_state.legacy_access.is_empty());
    t.b = t.b.reopen();
    t.run("hq", &[]);
    assert!(t.in_archives(agenda));
    assert_eq!(t.b.game.runner.points, 0);
    // Damage puts the event back in the heap. The same delayed ability
    // still applies on the next access and still excludes Archives.
    assert!(t.discarded(t.source));
    let next = t.add("ice_wall");
    let loss = t.add("diesel");
    t.run("hq", &[]);
    assert!(t.in_archives(next));
    assert!(t.discarded(loss));
    t.run("archives", &[]);
    assert!(stolen(&t, agenda));
    t.end_turn();
    assert!(
        t.b.game
            .runner_state
            .repeated_access_sources()
            .next()
            .is_none()
    );
}

#[test]
fn by_any_means_trashes_hq_cards_but_leaves_archives_agendas_stealable() {
    let mut t = Table::new("by_any_means");
    let a = t.add("ice_wall");
    let b = t.archives("project_atlas");
    let cost = t.add("diesel");
    t.play();
    t.run("hq", &[]);
    assert!(t.discarded(cost));
    assert!(t.in_archives(a));
    t.run("archives", &[]);
    assert!(stolen(&t, b));
}

#[test]
fn black_hat_adds_two_hq_accesses_only_when_the_trace_fails() {
    for beat in [false, true] {
        let mut t = Table::new("black_hat");
        for _ in 0..4 {
            t.add("hostile_takeover");
        }
        t.play_with(&[Number(0), Number(if beat { 4 } else { 0 })]);
        t.run("hq", &[]);
        assert_eq!(t.b.game.runner.points, if beat { 3 } else { 1 });
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - if beat { 4 } else { 0 }
        );
    }
}
