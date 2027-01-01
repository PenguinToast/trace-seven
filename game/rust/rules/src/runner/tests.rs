use super::*;
use crate::{
    id,
    test_support::{install, restore, table},
};

mod hosts;
mod protection;
mod reboot_tools;
mod reveals;

#[test]
fn spree_requires_a_protector_that_can_host_the_trojan() {
    use crate::cards::eligibility::RunnerTiming;
    let mut g = table();
    let center = install(&mut g, "awakening_center");
    let guest = crate::test_support::hosted_ice(&mut g, center, "viktor_1_0", false);
    let hush = install(&mut g, "hush");
    g.piece_mut(hush).unwrap().host = Some(guest);
    let wall = install(&mut g, "ice_wall");
    let blocked = install(&mut g, "tithonium");
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(g.attacked_ice().map(|p| p.uid).collect::<Vec<_>>(), [wall]);
    g.run.as_mut().unwrap().ice = Some(blocked);
    assert!(!g.trojan_before_encounter());
    g.run.as_mut().unwrap().ice = Some(wall);
    assert!(g.trojan_before_encounter());
}

#[test]
fn runner_turn_end_orders_resolve_before_the_corp_derezzes_ice() {
    let mut g = table();
    let ice = install(&mut g, "reboot_chimera");
    let one = install(&mut g, "reboot_grifter");
    let two = install(&mut g, "reboot_grifter");
    g.runner.clicks = 0;
    g.apply(Action::EndTurn).unwrap();
    while g.phase == Phase::End {
        g.apply(Action::Continue).unwrap();
    }
    let order = |id| Action::Runner(Choice::Order(id));
    assert_eq!(g.actions(), [order(one), order(two)]);
    assert!(g.piece(ice).unwrap().rezzed);
    for first in [one, two] {
        let mut resumed = restore(&g);
        resumed.apply(order(first)).unwrap();
        assert_eq!(resumed.runner.discard[0].uid, first);
        assert!(resumed.runner.discard.iter().any(|p| p.uid == one));
        assert!(resumed.runner.discard.iter().any(|p| p.uid == two));
        assert!(!resumed.piece(ice).unwrap().rezzed);
    }
}

#[test]
fn a_standing_event_counts_only_active_taxes_and_credits_for_that_play() {
    let mut g = table();
    let tax = install(&mut g, "student_loans");
    let bank = install(&mut g, "prepaid_voicepad");
    let run_only = install(&mut g, "public_terminal");
    for uid in [bank, run_only] {
        g.piece_mut(uid).unwrap().credits = 1;
    }
    g.runner.credits = 5;
    let uid = g.runner.hand[0].uid;
    let action = |cost| Action::Play { uid, cost };
    let quote = |g: &Game| g.hand_quote(g.piece(uid).unwrap());
    assert_eq!(quote(&g).cost, Some(5));
    let other = g.runner.hand.pop().unwrap();
    g.runner.discard.push(other);
    g.piece_mut(tax).unwrap().rezzed = false;
    assert!(g.actions().contains(&action(5)));
    assert_eq!(quote(&g).cost, Some(5));
    g.piece_mut(tax).unwrap().rezzed = true;
    assert_eq!(quote(&g).cost, Some(7));
    assert_eq!(
        quote(&g).blocker,
        Some(crate::play::HandBlock::Credits {
            required: 7,
            available: 6
        })
    );
    assert!(!g.actions().contains(&action(7)));
    g.runner.credits = 6;
    let mut g = restore(&g);
    assert!(quote(&g).blocker.is_none());
    assert!(g.actions().contains(&action(7)));
    g.apply(action(7)).unwrap();
    assert_eq!(g.runner.credits, 9);
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.piece(run_only).unwrap().credits, 1);
}

#[test]
fn the_opening_forecast_prices_public_taxes_after_discounts_and_counts_each_account_once() {
    let mut g = table();
    let first = install(&mut g, "student_loans");
    let second = install(&mut g, "student_loans");
    install(&mut g, "ghosttongue");
    let terminal = install(&mut g, "public_terminal");
    let voice = install(&mut g, "prepaid_voicepad");
    let other = install(&mut g, "urban_art_vernissage");
    for uid in [first, second] {
        g.piece_mut(uid).unwrap().rezzed = true;
    }
    for uid in [terminal, voice, other] {
        g.piece_mut(uid).unwrap().credits = 1;
    }
    let print = id("jailbreak").unwrap();
    g.runner.hand[0].id = print;
    let mut copy = g.runner.hand.pop().unwrap();
    copy.id = print;
    copy.faceup = true;
    g.runner.discard.push(copy);
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("reboot_oddly_specific_horoscope").unwrap();
    g.named_cards.push((agenda.uid, print));
    g.corp.scored.push(agenda);
    g.runner.credits = 4;
    let card = g.runner.hand[0].clone();
    // Ordinary zero-credit price floors at zero. Two repeat taxes and
    // the named title add seven. Installation credits cannot pay it.
    assert_eq!(g.hand_quote(&card).cost, Some(7));
    assert_eq!(
        g.hand_quote(&card).blocker,
        Some(crate::play::HandBlock::Credits {
            required: 7,
            available: 6,
        })
    );
    for seat in [Side::Corp, Side::Runner] {
        g.side = seat;
        let v = g.observe(seat, &[]).unwrap();
        let q = v.opening_event(print, None).unwrap();
        assert_eq!((q.price, q.debit.pool, q.clicks), (7, 5, 1));
        let ordinary = v.opening_event(id("sure_gamble").unwrap(), None).unwrap();
        assert_eq!(ordinary.price - ordinary.debit.pool, 1);
    }
    g.runner.credits = 5;
    assert_eq!(g.hand_quote(&card).blocker, None);
    let play = Action::Play {
        uid: card.uid,
        cost: 7,
    };
    assert!(g.actions().contains(&play));
    let mut restored = restore(&g);
    restored.apply(play).unwrap();
    assert_eq!(restored.runner.credits, 0);
    assert_eq!(restored.piece(terminal).unwrap().credits, 0);
    assert_eq!(restored.piece(voice).unwrap().credits, 0);
    assert_eq!(restored.piece(other).unwrap().credits, 1);
}

#[test]
fn trashing_another_card_is_required_only_when_the_full_price_is_unaffordable() {
    for (funds, optional) in [(3, false), (5, true)] {
        let mut g = table();
        let source = install(&mut g, "patchwork");
        let sacrifice = g.runner.hand[1].uid;
        g.runner.credits = funds;
        let target = play(&mut g, "sure_gamble");
        let skip = Action::Runner(Choice::Pass);
        assert_eq!(g.actions().contains(&skip), optional);
        assert!(!g.actions().contains(&Action::Runner(Choice::Pick(target))));
        let mut restored = restore(&g);
        restored
            .apply(Action::Runner(Choice::Pick(sacrifice)))
            .unwrap();
        assert_eq!(restored.runner.credits, funds - 3 + 9);
        assert!(restored.runner.discard.iter().any(|p| p.uid == sacrifice));
        assert_eq!(restored.piece(source).unwrap().used, Some(restored.serial));
        if optional {
            g.apply(skip).unwrap();
            assert_eq!(g.runner.credits, 9);
            assert!(g.runner.hand.iter().any(|p| p.uid == sacrifice));
            assert_ne!(g.piece(source).unwrap().used, Some(g.serial));
        }
    }
}

#[test]
fn recording_after_a_saved_discount_choice_does_not_change_the_play_or_price() {
    use crate::ModifierChange;

    // Pair one ordinary discount with a tax. The event's repeat tax is
    // additional, while the technology tax is part of the install price.
    for (name, discount, tax, base, surcharge, income) in [
        ("gordian_blade", "dzmz_optimizer", "technoco", 4, 1, 0),
        ("sure_gamble", "ghosttongue", "student_loans", 5, 2, 9),
    ] {
        let mut g = table();
        let source = install(&mut g, "patchwork");
        let reducer = install(&mut g, discount);
        let levy = install(&mut g, tax);
        g.runner.discard.push(g.runner.deck.pop().unwrap());
        g.runner.credits = base - 1 + surcharge;
        let sacrifice = g.runner.hand[1].uid;
        let target = play(&mut g, name);
        for use_discount in [false, true] {
            let answer = Action::Runner(if use_discount {
                Choice::Pick(sacrifice)
            } else {
                Choice::Pass
            });
            let mut plain = g.clone();
            let mut logged = restore(&g);
            logged.begin_recording();
            assert!(plain.actions().contains(&answer));
            plain.apply(answer.clone()).unwrap();
            logged.apply(answer).unwrap();
            let paid = base - 1 + surcharge - if use_discount { 2 } else { 0 };
            for branch in [&plain, &logged] {
                assert_eq!(branch.runner.credits, g.runner.credits - paid + income);
                assert_eq!(branch.runner.clicks, 3);
                assert_eq!(branch.rig.iter().any(|p| p.uid == target), income == 0);
                assert_eq!(
                    branch.runner.discard.iter().any(|p| p.uid == sacrifice),
                    use_discount
                );
            }
            assert_eq!(logged.actions(), plain.actions());
            assert_eq!(
                (logged.phase, logged.side, logged.random_index),
                (plain.phase, plain.side, plain.random_index)
            );
            let mut expected = vec![(reducer, -1), (levy, surcharge)];
            if use_discount {
                expected.push((source, -2));
            }
            let mut changes: Vec<_> = logged
                .activity()
                .modifiers
                .iter()
                .filter_map(|m| {
                    let ModifierChange::Price {
                        source: Some(s),
                        amount,
                        base: b,
                        paid: n,
                        ..
                    } = *m
                    else {
                        return None;
                    };
                    assert_eq!((b, n), (base, paid));
                    Some((s.uid, amount))
                })
                .collect();
            changes.sort_unstable();
            expected.sort_unstable();
            assert_eq!(changes, expected);
        }
    }
}

#[test]
fn a_discounted_install_carries_its_sacrifice_through_the_reaction_queue() {
    let mut g = table();
    let source = install(&mut g, "patchwork");
    g.runner.credits = 1;
    let sacrifice = g.runner.hand[1].uid;
    let target = play(&mut g, "daily_casts");
    assert!(!g.actions().contains(&Action::Runner(Choice::Pass)));
    g.apply(Action::Runner(Choice::Pick(sacrifice))).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == target));
    assert_eq!(g.piece(source).unwrap().used, Some(g.serial));
}

#[test]
fn scavenge_leaves_the_selected_program_in_its_pile_until_patchwork_resolves() {
    use trace7_cards::selection::GripInstall;

    for heap in [false, true] {
        let mut g = table();
        install(&mut g, "patchwork");
        let mut event = g.runner.deck.pop().unwrap();
        event.id = id("scavenge").unwrap();
        let source = event.uid;
        g.runner.resolving.push(event);
        let sacrifice = g.runner.hand[0].uid;
        g.runner.hand[1].id = id("gordian_blade").unwrap();
        let program = g.runner.hand[1].uid;
        if heap {
            let mut p = g.runner.hand.remove(1);
            p.faceup = true;
            g.runner.discard.push(p);
        }
        // Scavenge already trashed a two-credit program as its play cost.
        effect(
            &mut g,
            source,
            RunnerEffect::DiscountInstall {
                cards: GripInstall::ReinstallProgram,
                amount: 2,
                review_target: false,
            },
        )
        .unwrap();
        g.apply(Action::Runner(Choice::Pick(program))).unwrap();
        let targets = g.actions();
        assert!(!targets.contains(&Action::Runner(Choice::Pick(program))));
        assert!(targets.contains(&Action::Runner(Choice::Pick(sacrifice))));
        let contains = |pile: &[Piece]| pile.iter().any(|p| p.uid == program);
        assert_eq!(contains(&g.runner.hand), !heap);
        assert_eq!(contains(&g.runner.discard), heap);
        for (choice, cost) in [(Choice::Pass, 2), (Choice::Pick(sacrifice), 0)] {
            let mut resumed = restore(&g);
            resumed.apply(Action::Runner(choice)).unwrap();
            assert!(contains(&resumed.rig));
            assert!(!contains(&resumed.runner.hand));
            assert!(!contains(&resumed.runner.discard));
            assert_eq!(resumed.runner.credits, g.runner.credits - cost);
        }
    }
}

#[test]
fn an_install_grant_waits_with_its_copy_through_a_grip_cost_and_its_reward() {
    use trace7_cards::selection::GripInstall;
    for heap in [false, true] {
        let mut g = table();
        let hardware = install(&mut g, "patchwork");
        let earned_by = crate::Source::from(g.piece(hardware).unwrap());
        let mut event = g.runner.deck.pop().unwrap();
        event.id = id("scavenge").unwrap();
        let granted_by = crate::Source::from(&event);
        let source = event.uid;
        g.runner.resolving.push(event);
        g.runner.hand[0].id = id("strike_fund").unwrap();
        let sacrifice = g.runner.hand[0].uid;
        g.runner.hand[1].id = id("gordian_blade").unwrap();
        let program = g.runner.hand[1].uid;
        g.runner.hand[2].id = g.runner.hand[1].id;
        let other = g.runner.hand[2].uid;
        if heap {
            let mut p = g.runner.hand.remove(1);
            p.faceup = true;
            g.runner.discard.push(p);
        }
        let pool = g.runner.credits;
        let caller = (g.phase, g.side);
        effect(
            &mut g,
            source,
            RunnerEffect::DiscountInstall {
                cards: GripInstall::ReinstallProgram,
                amount: 1,
                review_target: false,
            },
        )
        .unwrap();
        g.apply(Action::Runner(Choice::Pick(program))).unwrap();
        g.apply(Action::Runner(Choice::Pick(sacrifice))).unwrap();
        assert!(
            g.actions()
                .contains(&Action::Runner(Choice::Confirm(false)))
        );
        for accept in [false, true] {
            let mut next = restore(&g);
            // A different copy quoted during this window gets no part
            // of the grant or the accepted Patchwork reduction.
            assert_eq!(next.runner_state.install_discount(), 0);
            assert_eq!(next.runner_hand_cost(next.piece(other).unwrap()), 4);
            // Isolate a change of handles during the sacrifice's reaction.
            // Neither the granting event nor the paid hardware can be rebound.
            if accept {
                for uid in [source, hardware] {
                    next.piece_mut(uid).unwrap().handle = next.next_handle;
                    next.next_handle += 1;
                }
                next = restore(&next);
            }
            next.begin_recording();
            next.apply(Action::Runner(Choice::Confirm(accept))).unwrap();
            let parts: Vec<_> = next
                .activity()
                .modifiers
                .iter()
                .filter_map(|m| match *m {
                    crate::ModifierChange::Price {
                        source,
                        amount,
                        base: 4,
                        paid: 1,
                        ..
                    } => Some((source, amount)),
                    _ => None,
                })
                .collect();
            assert_eq!(parts, [(Some(granted_by), -1), (Some(earned_by), -2)]);
            assert_eq!((next.phase, next.side), caller);
            assert_eq!(next.runner.credits, pool - 1 + if accept { 2 } else { 0 });
            assert_eq!(next.runner_state.install_discount(), 0);
            assert_eq!(next.rig.iter().filter(|p| p.uid == program).count(), 1);
            assert_eq!(
                next.runner
                    .discard
                    .iter()
                    .filter(|p| p.uid == sacrifice)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn a_program_and_the_play_grant_share_one_install_price_after_a_successful_run() {
    use crate::{ModifierChange, Occurrence};

    let mut g = table();
    g.manual_windows = [false; 2];
    g.this_turn.successful.push("rd".into());
    g.runner.hand[1].id = id("carmen").unwrap();
    let program = g.runner.hand[1].uid;
    g.begin_recording();
    let event = play(&mut g, "modded");
    let journal = g.activity();
    let installed = journal
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Installed { card, .. } if card.uid == program))
        .unwrap();
    assert!(journal.events.iter().any(|e| matches!(
        e.fact, Occurrence::ForcedChoice { side: Runner, id: selected, .. }
            if selected == id("carmen").unwrap()
    )));
    let parts: Vec<_> = journal
        .modifiers
        .iter()
        .filter_map(|m| match *m {
            ModifierChange::Price {
                receipt,
                source: Some(source),
                base: 5,
                paid: 0,
                amount,
            } if receipt == installed.id => Some((source.uid, amount)),
            _ => None,
        })
        .collect();
    assert_eq!(parts, [(program, -2), (event, -3)]);
}

#[test]
fn variable_install_prices_retain_discounts_and_survive_restoration() {
    for (name, rate) in [("angel_arena", 1), ("reboot_angel_arena", 2)] {
        let mut g = table();
        g.runner.credits = 2;
        g.runner_state.offer_install_discount(2);
        let uid = play(&mut g, name);
        let choice = |n| Action::Runner(Choice::Amount(n));
        assert!(g.actions().contains(&choice(4)));
        assert!(!g.actions().contains(&choice(5)));
        let mut restored = restore(&g);
        restored.apply(choice(4)).unwrap();
        assert_eq!(restored.runner.credits, 0);
        assert_eq!(restored.piece(uid).unwrap().power, 4 * rate);
        g.apply(choice(2)).unwrap();
        assert_eq!(g.runner.credits, 2);
        assert_eq!(g.piece(uid).unwrap().power, 2 * rate);
    }
}

#[test]
fn zero_counter_installation_keeps_only_cards_without_a_depletion_trigger() {
    for (name, remains) in [("angel_arena", false), ("bug_out_bag", true)] {
        let mut g = table();
        let uid = play(&mut g, name);
        g.apply(Action::Runner(Choice::Amount(0))).unwrap();
        assert_eq!(g.rig.iter().any(|p| p.uid == uid), remains);
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == uid), !remains);
    }
}

#[test]
fn empty_grip_is_observed_once_after_a_batch_and_resets_on_the_next_turn() {
    let mut g = table();
    let uid = install(&mut g, "respirocytes");
    g.trash_hand(Runner).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.piece(uid).unwrap().power, 1);
    let mut g = restore(&g);
    g.trash_hand(Runner).unwrap();
    g.settle().unwrap();
    assert!(g.runner.hand.is_empty());
    g.serial += 1;
    g.active = Side::Corp;
    notify(&mut g, Event::OpponentTurnStarted).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.piece(uid).unwrap().power, 2);
}

#[test]
fn hosted_install_pays_before_selection_and_observes_the_discarded_event_on_every_catalog() {
    for pool in [6, 7] {
        let mut g = table();
        g.pool_version = pool;
        g.runner.credits = 30;
        let host = install(&mut g, "street_peddler");
        let [console, event, spare] = ["aniccam", "sure_gamble", "daily_casts"].map(|name| {
            let uid = g.runner.deck[0].uid;
            g.runner.deck[0].id = id(name).unwrap();
            g.host_hidden(host, uid).unwrap();
            uid
        });
        g.runner.deck[0].id = id("wildcat_strike").unwrap();
        let draw = g.runner.deck[0].uid;
        g.phase = Phase::Response;
        g.apply(Action::Ability {
            uid: host,
            index: 0,
        })
        .unwrap();
        let mut g = restore(&g);
        assert!(g.runner.discard.iter().any(|p| p.uid == host));
        let other = crate::view::view(&g, Side::Corp, &[]);
        assert!(
            other["runner"]["other"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p.get("id").is_none())
        );
        for uid in [console, event, spare] {
            assert!(
                g.hosted
                    .iter()
                    .any(|p| p.uid == uid && p.host.is_none() && !p.faceup)
            );
        }
        g.apply(Action::Runner(Choice::Pick(console))).unwrap();
        assert!(g.rig.iter().any(|p| p.uid == console));
        assert_eq!(g.runner.credits, 28);
        for uid in [event, spare] {
            assert!(g.runner.discard.iter().any(|p| p.uid == uid));
        }
        assert_eq!(g.runner.hand.last().unwrap().uid, draw);
    }
}

#[test]
fn private_hosted_install_survives_the_trash_payment_and_only_discards_leftovers_after_selection() {
    let mut g = table();
    let resource = id("daily_casts").unwrap();
    g.runner.deck[0].id = resource;
    let program = id("corroder").unwrap();
    g.runner.deck[1].id = program;
    let chosen = g.runner.deck[0].uid;
    let leftovers = [g.runner.deck[1].uid, g.runner.deck[2].uid];
    let host = play(&mut g, "street_peddler");
    g.phase = Phase::Response;
    let credits = g.runner.credits;
    let before = crate::view::view(&g, Side::Corp, &[]);
    assert!(!before.to_string().contains("daily_casts"));
    for seat in [Side::Corp, Side::Runner] {
        let mut seen = restore(&g);
        seen.side = seat;
        let observation = seen.observe(seat, &seen.actions()).unwrap();
        let card = observation
            .rig
            .iter()
            .find(|q| q.uid == seen.uid(host))
            .unwrap();
        assert!(card.hosted.is_empty());
        assert_eq!(card.held.len(), 3);
        if seat == Side::Runner {
            assert_eq!(card.stored_count, 3);
            assert_eq!(card.stored, [(resource, 2), (program, 1)]);
        } else {
            assert_eq!(card.stored_count, 0);
            assert!(card.stored.is_empty());
        }
        assert_eq!(card.held[0].id, (seat == Side::Runner).then_some(resource));
        assert!(
            card.held
                .iter()
                .all(|c| c.id.is_some() == (seat == Side::Runner))
        );
    }
    g.apply(Action::Ability {
        uid: host,
        index: 0,
    })
    .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == host));
    assert!(!g.runner.discard.iter().any(|p| leftovers.contains(&p.uid)));
    let mut g = restore(&g);
    assert!(
        !crate::view::view(&g, Side::Corp, &[])
            .to_string()
            .contains("daily_casts")
    );
    for seat in [Side::Runner, Side::Corp] {
        let mut seen = restore(&g);
        seen.side = seat;
        let v = seen.observe(seat, &seen.actions()).unwrap();
        let board = crate::view::view(&seen, seat, &[]);
        let released = board["runner"]["other"].as_array().unwrap();
        assert_eq!(v.runner.other.len(), 3);
        assert_eq!(released.len(), 3);
        for (copy, face) in v.runner.other.iter().zip(released) {
            assert_eq!(face["otherZone"], "aside");
            assert_eq!(face["uid"], copy.uid);
            assert_eq!(copy.id.is_some(), seat == Side::Runner);
            assert_eq!(face.get("id").is_some(), seat == Side::Runner);
        }
    }
    g.apply(Action::Runner(Choice::Pick(chosen))).unwrap();
    assert_eq!(g.runner.credits, credits - 2);
    assert!(
        g.rig
            .iter()
            .any(|p| p.uid == chosen && p.faceup && p.host.is_none())
    );
    assert!(
        leftovers
            .into_iter()
            .all(|uid| g.runner.discard.iter().any(|p| p.uid == uid))
    );
}

#[test]
fn playing_an_event_from_the_heap_uses_only_the_extra_clicks_and_pays_its_price() {
    let mut g = table();
    let source = install(&mut g, "same_old_thing");
    let mut event = g.runner.deck.pop().unwrap();
    event.id = id("sure_gamble").unwrap();
    event.faceup = true;
    let uid = event.uid;
    g.runner.discard.push(event);
    let credits = g.runner.credits;
    g.runner.clicks = 2;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
    let mut g = restore(&g);
    g.apply(Action::Select(uid)).unwrap();
    assert_eq!(g.runner.credits, credits + 4);
    assert_eq!(g.runner.clicks, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

fn directive(tax: &str) -> Game {
    let mut g = table();
    install(&mut g, "always_be_running");
    operation(&mut g, tax);
    g.begin_turn(Runner).unwrap();
    for _ in 0..8 {
        if g.phase == Phase::Action {
            return g;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Runner never got the first click");
}

#[test]
fn first_action_can_decline_an_additional_price_without_consuming_the_first_run() {
    for (tax, clicks, credits) in [("service_outage", 1, 1), ("enhanced_login_protocol", 2, 0)] {
        let mut g = directive(tax);
        g.runner.credits = credits;
        let hq = Action::Run("hq".into());
        for mut branch in [g.clone(), restore(&g)] {
            assert!(branch.actions().contains(&Action::Draw));
            assert!(branch.actions().contains(&hq));
            branch.apply(Action::Credit).unwrap();
            advance(&mut branch);
            assert_eq!(
                (branch.runner.clicks, branch.runner.credits),
                (3, credits + 1)
            );
            assert!(branch.this_turn.ran.is_empty());
            let mut branch = restore(&branch);
            branch.apply(hq.clone()).unwrap();
            assert_eq!(
                (branch.runner.clicks, branch.runner.credits),
                (3 - clicks, 1)
            );
        }
    }
}

#[test]
fn an_ordinary_run_event_is_still_an_alternative_when_basic_runs_cost_extra() {
    let mut g = directive("enhanced_login_protocol");
    let card = &mut g.runner.hand[0];
    card.id = id("dirty_laundry").unwrap();
    let play = Action::Play {
        uid: card.uid,
        cost: 2,
    };
    let offered = restore(&g).actions();
    assert!(offered.contains(&play));
    assert!(offered.contains(&Action::Run("hq".into())));
    assert!(!offered.contains(&Action::Credit));
    g.runner.credits = 1;
    assert!(g.actions().contains(&Action::Credit));
}

#[test]
fn a_run_directive_limits_the_first_action_without_locking_out_other_actions_afterward() {
    let mut g = table();
    install(&mut g, "always_be_running");
    assert!(!g.actions().contains(&Action::Credit));
    assert!(g.actions().contains(&Action::Run("hq".into())));
    g.this_turn.acted = true;
    assert!(g.actions().contains(&Action::Credit));
}
mod reverse;
mod stack;

fn play(g: &mut Game, name: &str) -> Uid {
    let p = &mut g.runner.hand[0];
    p.id = id(name).unwrap();
    let uid = p.uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:id,..}|Action::Play{uid:id,..} if *id==uid))
        .unwrap();
    g.apply(action).unwrap();
    uid
}

#[test]
fn cataloguer_and_hiram_keep_the_inspection_in_both_install_orders() {
    for manual in [false, true] {
        let mut g = table();
        g.manual_windows[Runner as usize] = manual;
        g.runner.identity.id = id("hiram_0mission_svensson_shadow_of_the_past").unwrap();
        let top = g.corp.deck[0].id;
        g.begin_recording();
        let installed = play(&mut g, "cataloguer");
        let check = |g: &Game| {
            assert_eq!(g.phase, Phase::Response);
            assert_eq!(g.piece(installed).unwrap().power, 2);
            assert_eq!(
                g.activity()
                    .events
                    .iter()
                    .filter(|e| matches!(&e.fact, crate::Occurrence::Look {
                        side: Runner, deck: Side::Corp, ids, ..
                    } if ids.as_slice() == [top]))
                    .count(),
                1
            );
        };
        if manual {
            assert_eq!(g.actions().len(), 2);
            for first in [installed, g.runner.identity.uid] {
                let mut resumed = restore(&g);
                resumed.begin_recording();
                resumed.apply(Action::Runner(Choice::Order(first))).unwrap();
                check(&resumed);
            }
        } else {
            check(&g);
        }
    }
}

#[test]
fn smart_install_resolves_both_virus_placements_but_only_rewards_the_first_program() {
    let mut g = table();
    g.manual_windows[Runner as usize] = false;
    let owner = install(&mut g, "the_nihilist");
    for i in 0..2 {
        if i == 1 {
            advance(&mut g);
        }
        let program = play(&mut g, "fermenter");
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.piece(program).unwrap().virus, 1);
        assert_eq!(g.piece(owner).unwrap().virus, 2);
    }
}

fn advance(g: &mut Game) {
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.phase, Phase::Action);
}

#[test]
fn forfeit_is_committed_before_the_ability_pays_out() {
    let mut g = table();
    let dealer = install(&mut g, "data_dealer");
    let sell = Action::Ability {
        uid: dealer,
        index: 0,
    };
    assert!(!g.actions().contains(&sell));
    let agenda = install(&mut g, "offworld_office");
    g.steal(agenda).unwrap();
    g.settle().unwrap();
    let credits = g.runner.credits;
    let points = g.runner.points;
    assert!(points > 0);
    g.apply(sell.clone()).unwrap();
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.runner.points, points);
    let mut g = restore(&g);
    g.apply(Action::Select(agenda)).unwrap();
    assert_eq!(g.runner.credits, credits + 9);
    assert!(g.runner.scored.is_empty());
    assert!(g.corp.removed.iter().any(|p| p.uid == agenda));
    assert_eq!(g.runner.points, 0);
    advance(&mut g);
    assert!(!g.actions().contains(&sell));
}

#[test]
fn an_exchanged_penalty_stays_protected_beside_a_forfeitable_zero_pointer() {
    let mut g = table();
    let dealer = install(&mut g, "data_dealer");
    let penalty = install(&mut g, "word_on_the_street");
    g.resolve_card(
        crate::Side::Runner,
        penalty,
        crate::Event::BeforeScore,
        None,
    )
    .unwrap();
    let agenda = install(&mut g, "offworld_office");
    g.steal(agenda).unwrap();
    g.settle().unwrap();
    g.swap_scores(penalty, agenda).unwrap();
    let sell = Action::Ability {
        uid: dealer,
        index: 0,
    };
    assert_eq!(g.runner.points, -1);
    assert!(!g.actions().contains(&sell));

    let fan = install(&mut g, "fan_site");
    let mut card = g.detach(fan).unwrap();
    card.score_value = Some(0);
    g.enter_score_area(card, Runner, false).unwrap();
    let credits = g.runner.credits;
    g.apply(sell).unwrap();
    let mut g = restore(&g);
    let pay = Action::Select;
    assert_eq!(g.actions(), [pay(fan)]);
    assert!(g.apply(pay(penalty)).is_err());
    assert_eq!(g.runner.credits, credits);
    g.apply(pay(fan)).unwrap();
    assert_eq!(g.runner.credits, credits + 9);
    assert_eq!(g.runner.points, -1);
    assert!(g.runner.scored.iter().any(|p| p.uid == penalty));
    assert!(g.runner.removed.iter().any(|p| p.uid == fan));
}

#[test]
fn removing_tags_triggers_the_corp_once_only_for_runner_removals() {
    let mut g = table();
    install(&mut g, "net_analytics");
    let draw = g.corp.hand.len();
    g.runner.tags = 3;
    g.remove_tags_by(Side::Corp, 1).unwrap();
    g.settle().unwrap();
    assert_eq!(g.side, Runner);
    g.remove_tags_by(Runner, 2).unwrap();
    g.settle().unwrap();
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.runner.tags, 0);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.hand.len(), draw + 1);
    assert_eq!(g.side, Runner);
}

#[test]
fn paid_trash_observers_keep_the_cost_copy_across_order_and_restore() {
    let mut g = table();
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    let trader = install(&mut g, "tech_trader");
    let paid = install(&mut g, "all_nighter");
    let duplicate = install(&mut g, "all_nighter");
    let (credits, grip) = (g.runner.credits, g.runner.hand.len());
    g.apply(Action::Ability {
        uid: paid,
        index: 0,
    })
    .unwrap();
    let menu = g.actions();
    assert_eq!(menu.len(), 2);
    for source in [g.runner.identity.uid, trader] {
        let mut branch = restore(&g);
        let order = Action::Runner(Choice::Order(source));
        assert!(menu.contains(&order));
        assert_eq!(branch.order_subject(&order), Some(paid));
        assert!(branch.ordered_trigger_subject(&order).is_none());
        branch.apply(order).unwrap();
        assert_eq!(branch.runner.hand.len(), grip + 1);
        assert_eq!(branch.runner.credits, credits + 1);
        assert!(branch.runner.discard.iter().any(|p| p.uid == paid));
        assert!(branch.rig.iter().any(|p| p.uid == duplicate));
    }

    // A recovered cost card must not expose a new private pile handle.
    let returned = g.take(paid).unwrap();
    g.runner.hand.push(returned);
    assert!(menu.iter().all(|a| g.order_subject(a).is_none()));
}

#[test]
fn paying_a_trash_cost_is_distinct_from_trashing_a_spent_card() {
    let mut g = table();
    let trader = install(&mut g, "tech_trader");
    let waste = install(&mut g, "wasteland");
    let uid = install(&mut g, "all_nighter");
    let before = g.runner.credits;
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    for source in [trader, waste] {
        assert!(g.actions().contains(&Action::Runner(Choice::Order(source))));
    }
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Order(waste))).unwrap();
    assert_eq!(g.runner.credits, before + 2);
    assert_eq!(g.runner.clicks, 5);

    // An emptied campaign trashes itself as an effect, not as a cost.
    let hotel = install(&mut g, "earthrise_hotel");
    g.piece_mut(hotel).unwrap().power = 1;
    let hand = g.runner.hand.len();
    g.trigger(hotel, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == hotel));
    assert_eq!(g.runner.hand.len(), hand + 2);
    assert_eq!(g.runner.credits, before + 2);

    advance(&mut g);
    let uid = install(&mut g, "all_nighter");
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.runner.credits, before + 3);
}

#[test]
fn adding_power_does_not_spend_the_once_per_turn_paid_ability() {
    let mut g = table();
    let uid = install(&mut g, "temple_of_the_liberated_mind");
    let gain = Action::Ability { uid, index: 1 };
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert!(g.actions().contains(&gain));
    let mut g = restore(&g);
    g.apply(gain.clone()).unwrap();
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.piece(uid).unwrap().power, 0);
    g.piece_mut(uid).unwrap().power = 1;
    g.side = Runner;
    assert!(!g.actions().contains(&gain));
}

#[test]
fn two_click_draws_spend_counters_and_trash_the_source_on_the_last_payment() {
    let mut g = table();
    let uid = install(&mut g, "dr_nuka_vrolyck");
    g.trigger(uid, Event::Installed).unwrap();
    g.settle().unwrap();
    let before = g.runner.hand.len();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 1);
    advance(&mut g);
    let mut g = restore(&g);
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner.hand.len(), before + 6);
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
}

#[test]
fn genetics_counts_damage_instances_across_a_saved_checkpoint() {
    let mut g = table();
    install(&mut g, "synthetic_blood");
    install(&mut g, "gene_conditioning_shoppe");
    for (n, draws) in [(2, 1), (1, 1), (1, 0)] {
        let before = g.runner.hand.len();
        g.damage(n, trace7_cards::behavior::Damage::Net).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), before - n + draws);
        g = restore(&g);
    }
}

#[test]
fn stack_search_replays_the_shuffled_result_and_discounted_install_without_an_extra_click() {
    fn revealed(g: &Game, seat: Side) -> Option<Uid> {
        let board = crate::visibility::Board { g, seat };
        assert!(board.revealed_search(Side::Corp).is_none());
        board.revealed_search(Runner).map(|p| p.uid)
    }
    let mut g = table();
    install(&mut g, "dzmz_optimizer");
    g.this_turn.successful.push("archives".into());
    let mut ids = Vec::new();
    for (p, name) in g.runner.deck.iter_mut().zip(["unity", "carmen", "carmen"]) {
        p.id = id(name).unwrap();
        ids.push(p.uid);
    }
    g.begin_recording();
    let event = play(&mut g, "mutual_favor");
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Reveal(ids[1])),
            Action::Runner(Choice::Reveal(ids[2])),
            Action::Runner(Choice::Reveal(ids[0])),
            Action::Runner(Choice::Decline),
        ]
    );
    assert!(g.runner.discard.is_empty());
    assert_eq!(g.runner.resolving[0].uid, event);
    assert_eq!(revealed(&g, Side::Corp), None);
    let random = g.random_index;
    g = restore(&g);
    g.begin_recording();
    g.apply(Action::Runner(Choice::Reveal(ids[2]))).unwrap();
    let reveal = g
        .activity()
        .events
        .iter()
        .find(|entry| matches!(entry.fact, crate::Occurrence::Reveal { .. }))
        .unwrap()
        .id;
    assert!(g.random_index > random);
    let random = g.random_index;
    let credits = g.runner.credits;
    let old_handle = g.piece(ids[2]).unwrap().handle;
    g = restore(&g);
    assert!(
        g.pending_receipts()
            .any(|key| key == crate::Receipt::Event(reveal))
    );
    for seat in [Side::Corp, Runner] {
        assert_eq!(revealed(&g, seat), Some(ids[2]));
    }
    let other = g.observe(Runner, &g.actions()).unwrap().runner.other;
    assert_eq!(
        other.last().unwrap().uid,
        g.handle(g.piece(ids[2]).unwrap())
    );
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Install(true)),
            Action::Runner(Choice::Install(false))
        ]
    );
    let mut declined = g.clone();
    declined.begin_recording();
    declined
        .apply(Action::Runner(Choice::Install(false)))
        .unwrap();
    assert!(declined.activity().events.iter().any(|entry| {
        matches!(entry.fact, crate::Occurrence::ToHand { card, revealed: true, .. } if card.uid == ids[2])
            && entry.parent == Some(reveal)
    }));
    assert!(
        declined
            .runner
            .hand
            .iter()
            .any(|p| p.uid == ids[2] && !p.faceup)
    );
    assert_eq!(declined.runner.credits, credits);
    assert_eq!(revealed(&declined, Side::Corp), None);
    // Revealing the set-aside breaker cannot consume the first disclosure
    // of the top card of the newly shuffled stack.
    let mut next = restore(&declined);
    let before = next.runner_state.stack.changes;
    next.reveal_top(Runner, Runner, 1);
    assert_ne!(next.runner_state.stack.changes, before);
    let shown = next.runner_state.stack.changes;
    next.reveal_top(Runner, Runner, 1);
    assert_eq!(next.runner_state.stack.changes, shown);
    g.apply(Action::Runner(Choice::Install(true))).unwrap();
    assert_eq!(revealed(&g, Side::Corp), None);
    assert_eq!(g.runner.discard[0].uid, event);
    assert!(g.runner.resolving.is_empty());
    let program = g.rig.last().unwrap();
    assert_eq!(program.uid, ids[2]);
    assert_eq!(program.handle, old_handle);
    let printed = program.id.card().cost.unwrap();
    assert_eq!(g.runner.credits, credits - (printed - 3).max(0));
    assert_eq!(printed_cost(&g, program.id), printed - 2);
    assert_eq!(g.random_index, random);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn selected_programs_and_payment_wait_for_commit() {
    let mut g = table();
    let old: Vec<_> = (0..4).map(|_| install(&mut g, "unity")).collect();
    assert_eq!(memory(&g), max_memory(&g));
    let before = g.runner.credits;
    let incoming = play(&mut g, "cleaver");
    assert!(!g.actions().contains(&Action::Runner(Choice::Keep)));
    assert!(g.apply(Action::Runner(Choice::Keep)).is_err());
    g.apply(Action::Runner(Choice::Replace(old[0]))).unwrap();
    g = restore(&g);
    assert_eq!(g.rig.len(), old.len());
    assert_eq!(g.runner.credits, before);
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(old[0])))
    );
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    let p = g.rig.last().unwrap();
    assert_eq!(p.uid, incoming);
    assert_eq!(g.runner.credits, before - p.id.card().cost.unwrap());
    assert_eq!(g.runner.discard[0].uid, old[0]);
    assert_eq!(g.runner.clicks, 3);
}

#[test]
fn only_unattempted_centrals_are_offered_on_the_paid_run() {
    let mut g = table();
    g.this_turn.ran.push("rd".into());
    let uid = play(&mut g, "red_team");
    advance(&mut g);
    let activation = Action::Ability { uid, index: 0 };
    let mut exhausted = g.clone();
    exhausted
        .this_turn
        .ran
        .extend(["hq".into(), "archives".into()]);
    assert!(!exhausted.actions().contains(&activation));
    g.apply(activation).unwrap();
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Run("hq".into())),
            Action::Runner(Choice::Run("archives".into()))
        ]
    );
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Run("hq".into()))).unwrap();
    assert_eq!(g.run.as_ref().unwrap().source, Some(uid));
    assert_eq!(g.piece(uid).unwrap().credits, 12);
    assert_eq!(g.runner.clicks, 2);
}

#[test]
fn hosted_credit_payout_is_once_per_turn_and_trashes_only_when_empty() {
    let mut g = table();
    let uid = play(&mut g, "telework_contract");
    let credits = g.runner.credits;
    assert_eq!(g.piece(uid).unwrap().credits, 9);
    let payout = Action::Ability { uid, index: 0 };
    for turn in 1..=3 {
        advance(&mut g);
        g.apply(payout.clone()).unwrap();
        g = restore(&g);
        assert_eq!(g.runner.credits, credits + turn * 3);
        assert_eq!(g.piece(uid).unwrap().credits, 9 - turn * 3);
        assert_eq!(g.runner.discard.iter().any(|p| p.uid == uid), turn == 3);
        if turn < 3 {
            advance(&mut g);
            assert!(!g.actions().contains(&payout));
            g.serial += 2;
            g.phase = Phase::Response;
        }
    }
}

#[test]
fn grip_based_memory_checks_nonprograms_after_install_and_programs_before() {
    let mut g = table();
    install(&mut g, "reboot_ekomind");
    let breaker = install(&mut g, "unity");
    let virus = install(&mut g, "datasucker");
    g.runner.hand.truncate(2);
    assert_eq!((memory(&g), max_memory(&g)), (2, 2));

    // A chip replaces the lost MU before there is any need to trash.
    let mut with_chip = restore(&g);
    let chip = play(&mut with_chip, "akamatsu_mem_chip");
    assert!(with_chip.rig.iter().any(|p| p.uid == chip));
    assert_eq!((memory(&with_chip), max_memory(&with_chip)), (2, 2));
    assert_eq!(with_chip.phase, Phase::Response);

    // A program needs space before it can enter play.
    let mut with_program = restore(&g);
    let program = play(&mut with_program, "cleaver");
    assert_eq!(with_program.program_under_review().unwrap().uid, program);
    assert!(!with_program.rig.iter().any(|p| p.uid == program));
    assert!(
        !with_program
            .actions()
            .contains(&Action::Runner(Choice::Keep))
    );

    let resource = play(&mut g, "reboot_fester");
    assert!(g.rig.iter().any(|p| p.uid == resource));
    assert_eq!((memory(&g), max_memory(&g)), (2, 1));
    assert_eq!(g.runner.clicks, 3);
    let trash = |uid| Action::Runner(Choice::Trash(uid));
    assert_eq!(g.actions(), [trash(breaker), trash(virus)]);
    let mut g = restore(&g);
    g.apply(trash(virus)).unwrap();
    assert_eq!((memory(&g), max_memory(&g)), (1, 1));
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.runner.clicks, 3);
    assert!(g.rig.iter().any(|p| p.uid == resource));
    assert!(g.runner.discard.iter().any(|p| p.uid == virus));
}

#[test]
fn hardware_loss_interrupts_other_seat_until_a_minimal_set_is_committed() {
    let mut g = table();
    let old: Vec<_> = (0..6).map(|_| install(&mut g, "unity")).collect();
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Response;
    assert!(enforce_memory(&mut g));
    g.apply(Action::Runner(Choice::Trash(old[0]))).unwrap();
    g = restore(&g);
    assert_eq!(g.rig.len(), 6);
    assert!(!g.actions().contains(&Action::Runner(Choice::Trash(old[0]))));
    g.apply(Action::Runner(Choice::Trash(old[1]))).unwrap();
    assert_eq!(g.rig.len(), 4);
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn virus_install_orders_survive_interrupt_and_derez_only_after_the_third_counter() {
    use crate::{CounterKind, Occurrence};
    for own_first in [false, true] {
        let mut g = table();
        let ice = install(&mut g, "palisade");
        let resource = install(&mut g, "cookbook");
        let program = play(&mut g, "tranquilizer");
        g = restore(&g);
        g.begin_recording();
        g.apply(Action::Runner(Choice::Host(ice))).unwrap();
        let install_id = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Installed { card, .. } if card.uid == program))
            .unwrap()
            .id;
        let mut g = restore(&g);
        g.begin_recording();
        let first = if own_first { program } else { resource };
        assert_eq!(
            g.actions(),
            vec![
                Action::Runner(Choice::Order(program)),
                Action::Runner(Choice::Order(resource))
            ]
        );
        g.apply(Action::Runner(Choice::Order(first))).unwrap();
        assert_eq!(g.piece(program).unwrap().virus, i16::from(own_first));
        let load = |g: &Game| {
            g.activity()
                .events
                .iter()
                .filter_map(|e| match e.fact {
                    Occurrence::Counter {
                        card,
                        kind: CounterKind::Virus,
                        delta: 1,
                        ..
                    } if card.uid == program => Some(e.parent == Some(install_id)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(load(&g), vec![true; usize::from(own_first)]);
        g = restore(&g);
        g.begin_recording();
        g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
        // Cookbook adds its own virus, even when Tranquilizer's
        // opening counter was deferred until after the confirmation.
        let expected = if own_first {
            vec![false]
        } else {
            vec![false, true]
        };
        assert_eq!(load(&g), expected);
        assert_eq!(g.piece(program).unwrap().virus, 2);
        assert!(g.piece(ice).unwrap().rezzed);
        assert_eq!(g.phase, Phase::Response);
        g.phase = Phase::Start;
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.piece(program).unwrap().virus, 3);
        assert!(!g.piece(ice).unwrap().rezzed);
        g.trash(ice).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == program));
    }
}

#[test]
fn score_can_suspend_corp_priority_through_grip_install_host_and_memory() {
    let mut g = table();
    install(&mut g, "pantograph");
    install(&mut g, "unity");
    let ice = install(&mut g, "palisade");
    g.runner.hand[0].id = id("botulus").unwrap();
    let incoming = g.runner.hand[0].uid;
    let cost = g.runner.hand[0].id.card().cost.unwrap();
    g.runner.credits = cost - 1;
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.phase = Phase::Response;
    notify(&mut g, Event::Scored).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.credits, cost);
    assert_eq!(
        g.actions(),
        vec![
            Action::Runner(Choice::Pick(incoming)),
            Action::Runner(Choice::Pass)
        ]
    );
    for choice in [Choice::Pick(incoming), Choice::Host(ice), Choice::Keep] {
        g = restore(&g);
        g.apply(Action::Runner(choice)).unwrap();
    }
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.piece(incoming).unwrap().host, Some(ice));
    assert_eq!(g.piece(incoming).unwrap().virus, 1);
}

#[test]
fn swapping_ice_across_servers_preserves_the_physical_host_and_its_counters() {
    let mut g = table();
    g.runner.identity.id = id("tao_salonga_telepresence_magician").unwrap();
    let a = install(&mut g, "palisade");
    let b = install(&mut g, "bran_1_0");
    let outer = g.servers[0].ice.pop().unwrap();
    g.servers[1].ice.push(outer);
    let program = install(&mut g, "botulus");
    g.piece_mut(program).unwrap().host = Some(a);
    g.piece_mut(program).unwrap().virus = 2;
    g.phase = Phase::Response;
    notify(&mut g, Event::Stolen).unwrap();
    g.settle().unwrap();
    let mut smart = g.clone();
    smart.manual_windows = [false; 2];
    smart.apply(Action::Runner(Choice::Pick(a))).unwrap();
    assert!(smart.runner_pending.is_none());
    assert_eq!(smart.servers[0].ice[0].uid, b);
    assert_eq!(smart.servers[1].ice[0].uid, a);
    g.apply(Action::Runner(Choice::Pick(a))).unwrap();
    g = restore(&g);
    assert_eq!(g.actions(), vec![Action::Runner(Choice::Pick(b))]);
    g.apply(Action::Runner(Choice::Pick(b))).unwrap();
    assert_eq!(g.servers[0].ice[0].uid, b);
    assert_eq!(g.servers[1].ice[0].uid, a);
    assert_eq!(g.piece(program).unwrap().host, Some(a));
    assert_eq!(g.piece(program).unwrap().virus, 2);
}

#[test]
fn declining_access_income_preserves_the_once_per_turn_offer() {
    let mut g = table();
    g.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    install(&mut g, "docklands_pass");
    let initial = g.runner.credits;
    for (round, yes) in [false, true, false].into_iter().enumerate() {
        if round != 0 {
            advance(&mut g);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass_run(&mut g);
        if round < 2 {
            g = restore(&g);
            assert!(
                matches!(g.runner_pending,Some(Pending::AccessCredits{amount,..}) if usize::try_from(amount).unwrap()==2-round)
            );
            if round == 0 {
                let mut accept = g.clone();
                accept.apply(Action::Runner(Choice::Confirm(true))).unwrap();
                assert_eq!(accept.runner.credits, initial + 2);
            }
            g.apply(Action::Runner(Choice::Confirm(yes))).unwrap();
        }
        assert_eq!(g.runner.credits, initial + i16::from(round != 0));
        assert_eq!(
            g.runner.identity.used,
            if round == 0 { None } else { Some(g.serial) }
        );
        assert_eq!(g.phase, Phase::Response);
    }
}

#[test]
fn one_camera_records_the_private_look_before_smart_confirms_the_only_order() {
    for manual in [true, false] {
        let mut g = table();
        g.manual_windows[Runner as usize] = manual;
        let uid = install(&mut g, "spy_camera");
        let (top, print) = (g.runner.deck[0].uid, g.runner.deck[0].id);
        let before = g.runner.clicks;
        let disclosure = g.disclosure();
        g.begin_recording();
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert!(!g.reversible_since(disclosure));
        assert_eq!(g.looks[Runner as usize], [(Runner, print)]);
        assert!(g.looks[crate::Side::Corp as usize].is_empty());
        let mut facts = g.activity().events.iter().map(|e| &e.fact);
        let look = crate::Occurrence::Look {
            side: Runner,
            deck: Runner,
            ids: vec![print],
            public_count: true,
            revealed: false,
        };
        let confirmation = crate::Occurrence::ForcedChoice {
            side: Runner,
            id: print,
            prompt: crate::ForcedPrompt::OrderHand,
        };
        assert!(facts.any(|fact| fact == &look));
        assert_eq!(facts.any(|fact| fact == &confirmation), !manual);
        if manual {
            g = restore(&g);
            assert_eq!(g.actions(), [Action::Select(top)]);
            assert_eq!(g.side, Runner);
            g.apply(Action::Select(top)).unwrap();
        }
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.runner.deck[0].uid, top);
        assert_eq!(g.runner.clicks, before - 1);
    }
}

#[test]
fn the_last_camera_pick_survives_restore_and_smart_commits_the_same_stack_order() {
    let mut g = table();
    let uid = install(&mut g, "spy_camera");
    install(&mut g, "spy_camera");
    g.runner.deck[0].id = id("borrowed_goods").unwrap();
    g.runner.deck[1].id = id("corroder").unwrap();
    let stack = |g: &Game| g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    let mut expected = stack(&g);
    let (first, second) = (expected[0], expected[1]);
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    smart.begin_recording();
    for game in [&mut g, &mut smart] {
        game.apply(Action::Ability { uid, index: 0 }).unwrap();
    }
    assert_eq!(g.actions().len(), 2);
    assert_eq!(g.actions(), smart.actions());
    g.apply(Action::Select(second)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.picks_remaining(), Some(1));
    assert_eq!(g.actions(), [Action::Select(first)]);
    assert_eq!(stack(&g), expected);
    assert!(g.apply(Action::Select(second)).is_err());
    g.apply(Action::Select(first)).unwrap();
    smart.apply(Action::Select(second)).unwrap();
    expected.swap(0, 1);
    assert_eq!(stack(&g), expected);
    assert_eq!(stack(&smart), expected);
    assert_eq!(g.runner.clicks, smart.runner.clicks);
    assert_eq!(g.actions(), smart.actions());
    assert!(smart.activity().events.iter().any(|e| matches!(
        e.fact,
        crate::Occurrence::ForcedChoice {
            side: Runner,
            id: print,
            prompt: crate::ForcedPrompt::OrderHand
        } if print.name() == "borrowed_goods"
    )));
}

#[test]
fn single_program_review_survives_host_choice_then_expires() {
    let mut g = table();
    g.manual_windows[Runner as usize] = false;
    g.runner_state.review_programs = true;
    // Smart timing automatically selects a lone host.
    let other = install(&mut g, "tithe");
    let ice = install(&mut g, "palisade");
    let old = install(&mut g, "unity");
    let old_handle = g.runner.hand[0].handle;
    let uid = play(&mut g, "botulus");
    assert_eq!(
        g.actions(),
        [other, ice].map(|host| Action::Runner(Choice::Host(host)))
    );
    assert!(g.runner_state.review_programs);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Host(ice))).unwrap();
    assert!(!g.runner_state.review_programs);
    g.apply(Action::Runner(Choice::Replace(old))).unwrap();
    assert_eq!(g.phase, Phase::Response);
    assert_eq!(g.piece(uid).unwrap().handle, old_handle);
    assert_eq!(g.piece(uid).unwrap().host, Some(ice));
    advance(&mut g);
    play(&mut g, "cleaver");
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn an_older_targeted_marketing_menu_and_defenses_cannot_expand_on_restore() {
    let mut current = table();
    operation(&mut current, "targeted_marketing");
    let added = Action::Name(id("emp_device").unwrap());
    assert!(current.actions().contains(&added));
    assert_eq!(restore(&current).pool_version, crate::CURRENT_CARD_POOL);
    let mut earlier = table();
    earlier.pool_version = 3;
    operation(&mut earlier, "targeted_marketing");
    let before = earlier.actions();
    let mut branch = restore(&earlier);
    assert_eq!(branch.actions(), before);
    assert!(!before.contains(&added));
    let pool = branch.pool_scope().unwrap();
    assert!(!pool.subtypes().contains(&"subsidiary"));
    let later = id("ben_musashi").unwrap();
    assert!(!pool.has(later));
    assert!(!pool.defense(later, branch.corp.identity.id));
    assert!(pool.root_price() < 100);
    branch.pool_version = 255;
    assert!(
        branch
            .bind_recording("production-rules", ["starter"; 2])
            .is_err()
    );
}

#[test]
fn damage_trash_draw_resolves_before_the_next_name_is_requested() {
    let mut g = table();
    let print = id("steelskin_scarring").unwrap();
    g.runner.hand.truncate(1);
    g.runner.hand[0].id = print;
    g.runner.points = 3;
    g.last_runner.successful.ensure_total(1);
    g.corp.credits = 12;
    let operation = operation(&mut g, "complete_image");
    assert!(g.corp.discard.is_empty());
    assert_eq!(g.corp.resolving[0].uid, operation);
    g.apply(Action::Name(print)).unwrap();
    assert_eq!(g.side, Runner);
    assert!(g.runner.hand.is_empty());
    assert!(matches!(
        g.runner_pending,
        Some(Pending::TrashReward {
            reward: trace7_cards::economy::TrashReward::Draw(2),
            ..
        })
    ));
    g = restore(&g);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    assert_eq!(g.side, Side::Corp);
    assert_eq!(g.runner.hand.len(), 2);
    g.apply(Action::Name(print)).unwrap();
    assert!(g.winner.is_none());
    // Complete Image is Terminal. Its final naming choice ends the action phase.
    assert_eq!(g.phase, Phase::End);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.corp.clicks, 0);
    assert_eq!(g.corp.discard[0].uid, operation);
    assert!(g.corp.resolving.is_empty());
}

fn continue_without_run(g: &Game, reason: &str) -> Game {
    let mut game = restore(g);
    let menu = game.actions();
    assert_eq!(menu, [Action::Runner(Choice::Pass)]);
    let v = crate::view::view(&game, Runner, &menu);
    assert_eq!(v["promptMessage"]["key"], reason);
    assert_eq!(
        v["actions"][0]["labelMessage"]["key"],
        "Continue without running"
    );
    assert!(crate::view::view(&game, Side::Corp, &menu)["promptMessage"].is_null());
    game.begin_recording();
    game.apply(menu[0].clone()).unwrap();
    assert!(game.run.is_none() && game.runner_pending.is_none() && game.this_turn.ran.is_empty());
    assert!(
        !game
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::RunRefused { .. }))
    );
    game
}

#[test]
fn blocked_destination_does_not_override_a_card_target_or_allow_a_basic_run() {
    let mut g = table();
    g.runner_state.turn_effects.runs_blocked = true;
    let source = g.runner.hand[0].uid;
    let spec = trace7_cards::Run {
        target: trace7_cards::Target::Hq,
        ..trace7_cards::Run::ANY
    };
    assert_eq!(
        run::start(&mut g, "rd", Some(source), spec),
        Err("Invalid run target")
    );
    assert_eq!(
        run::start(&mut g, "hq", None, spec),
        Err("Invalid run target")
    );
    assert!(g.run.is_none() && g.runner_pending.is_none());
}

#[test]
fn blocked_destination_on_a_saved_mark_keeps_both_answers_and_the_income() {
    let mut g = table();
    g.runner_state.turn_effects.runs_blocked = true;
    let before = g.runner.credits;
    let event = play(&mut g, "carpe_diem");
    let mut g = restore(&g);
    let answer = |yes| Action::Runner(Choice::Confirm(yes));
    assert_eq!(g.actions(), [answer(true), answer(false)]);
    assert_eq!(
        g.runner.credits,
        before - id("carpe_diem").unwrap().card().cost.unwrap() + 4
    );
    let mut declined = g.clone();
    declined.apply(answer(false)).unwrap();
    g.apply(answer(true)).unwrap();
    let continued = continue_without_run(&g, "No more runs this turn.");
    assert_eq!(continued.runner.credits, declined.runner.credits);
    assert_eq!(continued.runner.clicks, declined.runner.clicks);
    assert_eq!(
        continued.runner_state.this_turn.mark,
        declined.runner_state.this_turn.mark
    );
    assert!(continued.runner.discard.iter().any(|p| p.uid == event));
}

#[test]
fn blocked_destination_on_a_designated_server_never_redirects_or_charges_a_toll() {
    let mut g = table();
    let program = install(&mut g, "tracker");
    g.trigger(program, crate::Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Choice::Assign(Some("hq".into()))))
        .unwrap();
    g.runner_state
        .turn_effects
        .blocked_servers
        .push("hq".into());
    g.apply(Action::Ability {
        uid: program,
        index: 0,
    })
    .unwrap();
    let continued = continue_without_run(&g, "Cannot run this server again this turn.");
    assert_eq!((continued.runner.clicks, continued.runner.credits), (3, 10));
}

#[test]
fn blocked_destination_on_a_selected_ice_keeps_the_bid_spent() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    g.runner_state.turn_effects.runs_blocked = true;
    let event = play(&mut g, "rigged_results");
    let before = g.runner.credits;
    g.apply(Action::Runner(Choice::Amount(1))).unwrap();
    g.apply(Action::Runner(Choice::Amount(0))).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(ice)).unwrap();
    let continued = continue_without_run(&g, "No more runs this turn.");
    assert_eq!(continued.runner.credits, before - 1);
    assert!(continued.runner.discard.iter().any(|p| p.uid == event));
}

#[test]
fn repeated_mark_is_public_reused_and_consumes_only_one_random_draw() {
    let mut g = table();
    let before = g.random_index;
    play(&mut g, "carpe_diem");
    let mark = g.runner_state.this_turn.mark.clone().unwrap();
    assert!(matches!(mark.as_str(), "hq" | "rd" | "archives"));
    assert_eq!(g.random_index, before + 1);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Confirm(false))).unwrap();
    advance(&mut g);
    let event = play(&mut g, "carpe_diem");
    assert_eq!(g.random_index, before + 1);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    let run = g.run.as_ref().unwrap();
    assert_eq!(run.server, mark);
    assert_eq!(run.source, Some(event));
    assert_eq!(g.runner.resolving[0].uid, event);
    g = restore(&g);
    pass_run(&mut g);
    assert!(g.run.is_none());
    assert!(g.runner.resolving.is_empty());
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
}

#[test]
fn retained_breakers_fund_the_install_after_program_replacement() {
    let mut g = table();
    let breaker = install(&mut g, "unity");
    let others: Vec<_> = (0..3).map(|_| install(&mut g, "fermenter")).collect();
    let print = id("principia").unwrap();
    g.runner.credits = print.card().cost.unwrap() - 1;
    g.begin_recording();
    let incoming = play(&mut g, "principia");
    let mut g = restore(&g);
    g.begin_recording();
    // Installation reveals the incoming copy before memory is available.
    // Both seats see it out of the grip, without activating another breaker.
    for side in [Runner, Side::Corp] {
        let v = crate::view::view(&g, side, &[]);
        assert_eq!(v["runner"]["other"][0]["uid"], g.uid(incoming));
        assert_eq!(v["runner"]["other"][0]["id"], "principia");
    }
    assert!(!g.rig.iter().any(|p| p.uid == incoming));
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Replace(breaker)))
    );
    assert!(g.apply(Action::Runner(Choice::Replace(breaker))).is_err());
    g.apply(Action::Runner(Choice::Replace(others[1]))).unwrap();
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    assert!(g.activity().events.iter().any(|entry| {
        matches!(entry.fact, crate::Occurrence::Trash { card, .. } if card.uid == others[1])
            && entry.origin.cause == crate::Cause::Rule(crate::Rule::Install)
    }));
    assert_eq!(g.runner.credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == breaker));
    let [install] = g.activity().events.iter().filter(|event| {
        matches!(event.fact, crate::Occurrence::Installed {card, ..} if card.uid == incoming)
    }).collect::<Vec<_>>()[..] else { panic!("expected a single installation") };
    assert_eq!(g.activity().modifiers.iter().filter(|m| matches!(m,
        crate::ModifierChange::Price { receipt, base: 4, paid: 3, source: Some(card), amount: -1 }
            if *receipt == install.id && card.uid == incoming
    )).count(), 1);
}

#[test]
fn run_start_threshold_pays_out_and_trashes_before_drawing() {
    use crate::{Occurrence, Pool};
    let mut g = table();
    let uid = play(&mut g, "side_hustle");
    assert_eq!(g.piece(uid).unwrap().credits, 1);
    advance(&mut g);
    g.piece_mut(uid).unwrap().credits = 5;
    let (hand, credits) = (g.runner.hand.len(), g.runner.credits);
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(g.runner.hand.len(), hand + 1);
    assert_eq!(g.runner.credits, credits + 6);
    assert_eq!(g.runner.discard.last().unwrap().uid, uid);
    assert!(g.run.is_some());
    let effects: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| match &e.fact {
            Occurrence::Credits(t) => {
                matches!(t.pool, Pool::Payout { card, .. } if card.uid == uid)
            }
            Occurrence::Trash { card, .. } => card.uid == uid,
            Occurrence::Draw { side: Runner, .. } => true,
            _ => false,
        })
        .collect();
    assert_eq!(effects.len(), 3);
    let Occurrence::Credits(payout) = &effects[0].fact else {
        panic!("missing payout")
    };
    assert_eq!(payout.delta, 6);
    assert!(matches!(payout.pool, Pool::Payout { remaining: 0, .. }));
    assert!(matches!(effects[1].fact, Occurrence::Trash { .. }));
    assert!(matches!(effects[2].fact, Occurrence::Draw { .. }));
    let cause = effects[0].origin;
    assert_eq!(cause.cause.source().unwrap().uid, uid);
    assert!(
        effects
            .iter()
            .all(|e| e.origin.invocation == cause.invocation)
    );
}

#[test]
fn double_events_require_two_clicks_and_a_grip_discard_is_not_a_trash() {
    let mut g = table();
    g.runner.clicks = 1;
    g.runner.hand[0].id = id("lucky_find").unwrap();
    let uid = g.runner.hand[0].uid;
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Play{uid:offered,..} if *offered==uid))
    );
    g.runner.clicks = 2;
    play(&mut g, "lucky_find");
    assert_eq!(g.runner.clicks, 0);
    advance(&mut g);
    let credits = g.runner.credits;
    g.draw(Runner, 2).unwrap();
    g.runner.hand[0].id = id("strike_fund").unwrap();
    let uid = g.runner.hand[0].uid;
    g.apply(Action::EndTurn).unwrap();
    g.apply(Action::Discard(uid)).unwrap();
    assert_eq!(g.phase, Phase::End);
    assert_eq!(g.runner.credits, credits);
}

fn operation(g: &mut Game, name: &str) -> Uid {
    g.active = Side::Corp;
    g.side = Side::Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    let p = &mut g.corp.hand[0];
    p.id = id(name).unwrap();
    let uid = p.uid;
    let cost = p.id.card().cost.unwrap();
    g.apply(Action::Play { uid, cost }).unwrap();
    uid
}

#[test]
fn publicity_funds_each_run_without_increasing_the_runner_pool() {
    let mut g = table();
    g.corp.credits = 9;
    let uid = operation(&mut g, "vulture_fund");
    assert_eq!(g.corp.discard[0].uid, uid);
    assert_eq!(g.corp.credits, 16);
    assert_eq!(g.bad_pub, 1);
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    let pool = g.runner.credits;
    for action in 0..2 {
        if action != 0 {
            advance(&mut g);
        }
        g.apply(Action::Run("hq".into())).unwrap();
        assert_eq!(g.run.as_ref().unwrap().credits, 1);
        run::payment(&mut g, 1).unwrap();
        assert_eq!(g.runner.credits, pool);
        pass_run(&mut g);
        assert!(g.run.is_none());
    }
}

fn pass_run(g: &mut Game) {
    for _ in 0..32 {
        if g.phase != Phase::Run {
            return;
        }
        let leave = Action::Encounter(run::Choice::Leave);
        let action = if g.actions().contains(&leave) {
            leave
        } else {
            Action::Continue
        };
        g.apply(action).unwrap();
    }
    panic!("run did not reach a decision")
}

#[test]
fn returning_ice_trashes_hosted_programs_then_allows_a_separate_run() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    let host = g.piece(ice).unwrap().handle;
    let p = install(&mut g, "botulus");
    g.piece_mut(p).unwrap().host = Some(ice);
    let root = install(&mut g, "pad_campaign");
    g.runner.hand[0].id = id("reprise").unwrap();
    assert!(!g.can_play(g.runner.hand[0].id));
    g.this_turn.stole = true;
    let event = play(&mut g, "reprise");
    assert_eq!(g.runner_state.this_turn.played_run, Some(g.serial));
    assert_eq!(
        g.actions(),
        [ice, root].map(|uid| Action::Runner(Choice::Pick(uid)))
    );
    g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(ice))).unwrap();
    let moved = g.corp.hand.last().unwrap();
    assert_eq!(moved.uid, ice);
    assert_ne!(moved.handle, host);
    assert!(!moved.rezzed && !moved.runner_seen);
    assert_eq!(g.runner.discard[0].uid, p);
    assert!(!g.this_turn.trashed_corp);
    g = restore(&g);
    let mut declined = g.clone();
    declined
        .apply(Action::Runner(Choice::Confirm(false)))
        .unwrap();
    assert_eq!(declined.runner.discard.last().unwrap().uid, event);
    g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
    g.apply(Action::Runner(Choice::Run("archives".into())))
        .unwrap();
    assert_eq!(g.run.as_ref().unwrap().source, Some(event));
    assert_eq!(g.runner.clicks, 3);
    pass_run(&mut g);
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
}

#[test]
fn uninstall_cost_resolves_memory_before_reinstalling_with_the_printed_discount() {
    let mut g = table();
    assert!(!g.can_play(id("rejig").unwrap()));
    let hw = install(&mut g, "t400_memory_diamond");
    let old = install(&mut g, "unity");
    for _ in 0..4 {
        install(&mut g, "unity");
    }
    assert_eq!(memory(&g), max_memory(&g));
    let original = g.piece(hw).unwrap().handle;
    g.runner.credits = 0;
    g.begin_recording();
    let event = play(&mut g, "rejig");
    let announced = |g: &Game| {
        g.activity().events.iter().any(|entry|
        matches!(entry.fact, crate::Occurrence::Played { card, .. } if card.uid == event))
    };
    assert!(!announced(&g));
    g = restore(&g);
    g.begin_recording();
    g.apply(Action::Runner(Choice::Pick(hw))).unwrap();
    assert!(!announced(&g));
    assert!(matches!(g.runner_pending, Some(Pending::OverMemory { .. })));
    assert_ne!(g.piece(hw).unwrap().handle, original);
    g = restore(&g);
    g.begin_recording();
    g.apply(Action::Runner(Choice::Trash(old))).unwrap();
    assert!(announced(&g));
    assert_eq!(g.actions(), [Action::Runner(Choice::Pick(hw))]);
    g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(hw))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == hw));
    assert_eq!((g.runner.clicks, g.runner.credits), (3, 0));
    assert_eq!(g.runner.discard.last().unwrap().uid, event);
    assert_eq!(printed_cost(&g, id("t400_memory_diamond").unwrap()), 2);
}

#[test]
fn equal_hand_draw_interrupts_an_ending_turn_only_when_eligible() {
    let mut g = table();
    g.runner.identity.id = id("lat_ethical_freelancer").unwrap();
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    let mut unequal = g.clone();
    unequal.corp.hand.pop();
    unequal.apply(Action::Continue).unwrap();
    assert_eq!(unequal.active, Side::Corp);
    let cards = g.runner.hand.len();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.active, Runner);
    assert_eq!(g.side, Runner);
    g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), cards + 1);
    assert_eq!(g.active, Side::Corp);
}

#[test]
fn first_draw_selection_resumes_at_turn_end_and_remains_private() {
    let mut g = table();
    let source = install(&mut g, "the_class_act");
    let serial = g.serial;
    g.piece_mut(source).unwrap().installed = serial;
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.phase, Phase::Choice);
    let mut g = restore(&g);
    let choices = g.actions();
    assert_eq!(choices.len(), 5);
    let private = crate::view::view(&g, Runner, &choices);
    assert_eq!(
        private["pickHintMessage"],
        serde_json::json!({"key":"Draw the other {0} cards.","args":{"0":4}})
    );
    let public = crate::view::view(&g, Side::Corp, &[]);
    assert!(public["actions"].as_array().unwrap().is_empty());
    assert!(public.get("pickHintMessage").is_none());
    let chosen = g.runner.deck[1].uid;
    g.apply(Action::Select(chosen)).unwrap();
    assert_eq!(g.runner.deck.last().unwrap().uid, chosen);
    assert_eq!(g.runner.hand.len(), 9);
    assert_eq!(g.active, Side::Corp);
    assert_eq!(g.phase, Phase::Start);
}

mod depths;
mod ordering;

#[test]
fn clone_chip_recovers_the_selected_copy_and_exile_draws_after_payment() {
    let mut g = table();
    g.phase = Phase::Response;
    g.runner.identity.id = id("exile_streethawk").unwrap();
    let chip = install(&mut g, "clone_chip");
    let use_chip = Action::Ability {
        uid: chip,
        index: 0,
    };
    assert!(!g.actions().contains(&use_chip));
    let mut program = g.runner.deck.pop().unwrap();
    program.id = id("unity").unwrap();
    program.faceup = true;
    let cost = program.id.card().cost.unwrap();
    let uid = program.uid;
    g.runner.discard.push(program);
    let credits = g.runner.credits;
    g.runner.credits = 0;
    assert!(!g.actions().contains(&use_chip));
    g.runner.credits = credits;
    let draw = g.runner.deck[0].uid;
    g.apply(use_chip).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == chip));
    assert_eq!(g.actions(), [Action::Runner(Choice::Pick(uid))]);
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(uid))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == uid));
    assert_eq!(g.runner.credits, credits - cost);
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.runner.hand.last().unwrap().uid, draw);
}

#[test]
fn event_play_and_disposal_are_separate_occurrences_before_the_next_batch() {
    let mut g = table();
    install(&mut g, "aniccam");
    let source = install(&mut g, "touchstone");
    let hand = g.runner.hand.len();
    play(&mut g, "sure_gamble");
    assert_eq!(g.piece(source).unwrap().credits, 1);
    assert_eq!(g.runner.hand.len(), hand);
    assert!(g.runner_state.this_turn.first_trash.is_none());
    g.damage(2, crate::cards::behavior::Damage::Net).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), hand - 2);
    let mut g = restore(&g);
    g.damage(1, crate::cards::behavior::Damage::Net).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), hand - 3);
    assert_eq!(g.piece(source).unwrap().credits, 1);
}

#[test]
fn losing_an_installed_program_trashes_the_chip_even_when_the_corp_did_it() {
    let mut g = table();
    let chip = install(&mut g, "q_coherence_chip");
    let body = install(&mut g, "unity");
    g.trash_by(Side::Corp, body).unwrap();
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == chip));
    // The Corp trashed the program. The Runner then trashed the chip.
    assert_eq!(g.runner_state.this_turn.trashed_own, Some(g.serial));
}

#[test]
fn trading_a_program_can_reinstall_the_same_copy_after_the_self_trash_draw() {
    let mut g = table();
    g.phase = Phase::Response;
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    let chip = install(&mut g, "simulchip");
    let use_chip = Action::Ability {
        uid: chip,
        index: 0,
    };
    assert!(!g.actions().contains(&use_chip));
    let program = install(&mut g, "unity");
    g.runner.credits = 0;
    let hand = g.runner.hand.len();
    g.apply(use_chip).unwrap();
    let pick = Action::Runner(Choice::Pick(program));
    assert_eq!(g.actions().as_slice(), std::slice::from_ref(&pick));
    assert!(g.rig.iter().any(|p| p.uid == chip));
    let mut g = restore(&g);
    g.apply(pick.clone()).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == chip));
    assert_eq!(g.runner.hand.len(), hand + 1);
    assert_eq!(g.actions().as_slice(), std::slice::from_ref(&pick));
    let mut g = restore(&g);
    g.apply(pick).unwrap();
    assert_eq!(g.runner.clicks, 4);
    assert_eq!(g.runner.credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == program));
    assert_eq!(g.runner_state.install_discount(), 0);
}

#[test]
fn signed_trash_activations_keep_the_original_request_across_the_timing_change() {
    let mut g = table();
    for (name, index, mode, cost, steps) in [
        (
            "bookmark",
            2,
            Some("trash-retrieve"),
            Cost::Pay(0),
            vec![Effect::RetrieveStored, Effect::TrashSourceAsCost],
        ),
        (
            "dean_lister",
            0,
            None,
            Cost::TrashAndPay(0),
            vec![Effect::Runner(RunnerEffect::RunBoost(
                trace7_cards::selection::RunBoost::Bind(Event::Activated),
            ))],
        ),
    ] {
        let source = install(&mut g, name);
        let card = g.piece(source).unwrap();
        let ability = definition(card.id).unwrap().ability(index).unwrap();
        assert_eq!(ability.cost, Cost::TrashAndPay(0));
        assert_eq!(
            serde_json::to_value(ability.contract(g.ability_counters(card))).unwrap(),
            serde_json::json!([index, mode, false, cost, { "Resolve": steps }, null, null])
        );
    }
}

#[test]
fn bookmark_sets_its_cards_aside_until_the_trash_reaction_has_finished() {
    let mut g = table();
    g.phase = Phase::Response;
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    install(&mut g, "the_class_act");
    let uid = install(&mut g, "bookmark");
    let mut cards = Vec::new();
    for name in ["daily_casts", "mimic"] {
        let p = &mut g.runner.hand[0];
        p.id = id(name).unwrap();
        let target = p.uid;
        g.host_hidden(uid, target).unwrap();
        cards.push(crate::Source::from(g.piece(target).unwrap()));
    }
    let grip = g.runner.hand.len();
    let clicks = g.runner.clicks;
    g.apply(Action::Ability { uid, index: 2 }).unwrap();
    assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    assert_eq!(g.runner.hand.len(), grip);
    for mut paused in [g.clone(), restore(&g)] {
        for stored in &cards {
            assert!(paused.piece(stored.uid).is_none());
        }
        let peer = crate::view::view(&paused, Side::Corp, &[]).to_string();
        assert!(!peer.contains("daily_casts") && !peer.contains("mimic"));
        paused
            .apply(Action::Select(paused.runner.deck[0].uid))
            .unwrap();
        assert_eq!(paused.runner.hand.len(), grip + 3);
        assert_eq!(paused.runner.clicks, clicks);
        for stored in &cards {
            let returned = paused
                .runner
                .hand
                .iter()
                .find(|p| p.uid == stored.uid)
                .unwrap();
            assert_ne!(returned.handle, stored.handle);
            assert_eq!(returned.host, None);
        }
        let peer = crate::view::view(&paused, Side::Corp, &[]).to_string();
        assert!(!peer.contains("daily_casts") && !peer.contains("mimic"));
    }
}

#[test]
fn maxwell_pays_before_the_remote_ice_choice_and_an_old_choice_still_owes_the_cost() {
    let mut g = table();
    g.phase = Phase::Response;
    let source = install(&mut g, "maxwell_james");
    install(&mut g, "tech_trader");
    let first = install(&mut g, "ice_wall");
    let second = install(&mut g, "enigma");
    let ice = std::mem::take(&mut g.server_mut("hq").unwrap().ice);
    g.servers.push(crate::Server {
        id: "remote1".into(),
        root: vec![],
        ice,
    });
    g.runner_state.run_responses.push(source);
    let credits = g.runner.credits;
    for old in [false, true] {
        let mut branch = g.clone();
        if old {
            targets::start(&mut branch, source).unwrap();
            assert_eq!(branch.runner.credits, credits);
        } else {
            branch
                .apply(Action::Ability {
                    uid: source,
                    index: 0,
                })
                .unwrap();
            assert!(branch.runner.discard.iter().any(|p| p.uid == source));
            assert_eq!(branch.runner.credits, credits + 1);
        }
        let mut resumed = restore(&branch);
        resumed.apply(Action::Runner(Choice::Pick(second))).unwrap();
        assert!(resumed.piece(first).unwrap().rezzed);
        assert!(!resumed.piece(second).unwrap().rezzed);
        assert_eq!(resumed.runner.credits, credits + 1);
    }
}

#[test]
fn credit_and_trash_reactions_share_one_window_even_when_the_corp_observes_the_spend() {
    let mut g = table();
    install(&mut g, "enigma");
    install(&mut g, "shackleton_grid");
    let bank = install(&mut g, "cezve");
    g.piece_mut(bank).unwrap().credits = 3;
    let twin = install(&mut g, "the_twinning");
    let trader = install(&mut g, "tech_trader");
    let uid = install(&mut g, "self_modifying_code");
    g.runner.deck[0].id = id("corroder").unwrap();
    let credits = g.runner.credits;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let order = |uid| Action::Runner(Choice::Order(uid));
    for active in [Runner, Side::Corp] {
        // In addition to the normal run, isolate the ordering rule on
        // the other player's turn, with the same costs and observers.
        let mut branch = restore(&g);
        branch.active = active;
        branch.apply(Action::Funding(2)).unwrap();
        assert!(branch.runner.discard.iter().any(|p| p.uid == uid));
        assert_eq!(branch.piece(bank).unwrap().credits, 1);
        assert_eq!(branch.side, active);
        if active == Side::Corp {
            branch = restore(&branch);
            branch.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(branch.runner.credits, credits);
        assert_eq!(branch.piece(twin).unwrap().power, 0);
        assert_eq!(branch.actions().len(), 2);
        for first in [trader, twin] {
            let mut paid = restore(&branch);
            paid.apply(order(first)).unwrap();
            if active == Runner {
                assert_eq!(paid.side, Side::Corp);
                paid = restore(&paid);
                paid.apply(Action::Answer(false)).unwrap();
            }
            assert_eq!(paid.piece(twin).unwrap().power, 1);
            assert_eq!(paid.runner.credits, credits + 1);
            assert!(
                matches!(paid.runner_pending, Some(Pending::StackInstall { source, .. }) if source == uid)
            );
        }
    }
}

#[test]
fn simulchip_commits_both_cards_before_offering_one_window_for_their_observers() {
    let mut g = table();
    g.phase = Phase::Response;
    g.runner.credits = 0;
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    let geist = g.runner.identity.uid;
    let trader = install(&mut g, "tech_trader");
    let waste = install(&mut g, "wasteland");
    let guard = install(&mut g, "sacrificial_construct");
    let chip = install(&mut g, "simulchip");
    let program = install(&mut g, "unity");
    let grip = g.runner.hand.len();
    g.apply(Action::Ability {
        uid: chip,
        index: 0,
    })
    .unwrap();
    let pick = Action::Runner(Choice::Pick(program));
    let mut g = restore(&g);
    g.apply(pick.clone()).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == guard));
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [program, chip]
    );
    assert_eq!((g.runner.credits, g.runner.hand.len()), (0, grip));
    let order = |uid| Action::Runner(Choice::Order(uid));
    let menu = g.actions();
    assert_eq!(menu.len(), 3);
    assert!(menu.contains(&order(waste)));
    for source in [trader, geist] {
        assert!(menu.contains(&order(source)));
        assert_eq!(g.order_subject(&order(source)), Some(chip));
    }
    for first in [waste, geist] {
        let mut branch = restore(&g);
        branch.apply(order(first)).unwrap();
        branch.apply(order(trader)).unwrap();
        assert_eq!(
            (branch.runner.credits, branch.runner.hand.len()),
            (2, grip + 1)
        );
        assert_eq!(branch.actions().as_slice(), std::slice::from_ref(&pick));
        branch.apply(pick.clone()).unwrap();
        assert!(branch.rig.iter().any(|p| p.uid == program));
        assert_eq!(
            (branch.runner.credits, branch.runner.hand.len()),
            (2, grip + 1)
        );
    }
}

#[test]
fn a_legacy_simulchip_pause_pays_only_the_remaining_symbol_after_the_program_observer() {
    let mut g = table();
    g.phase = Phase::Response;
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    install(&mut g, "the_class_act");
    install(&mut g, "reaver");
    let chip = install(&mut g, "simulchip");
    let program = install(&mut g, "unity");
    let grip = g.runner.hand.len();
    // A former writer left PayTrade below the program's own reactions.
    g.queue.push(crate::effects::Task::PayTrade {
        source: chip,
        index: 0,
        retired: false,
    });
    g.trash_as_cost(program).unwrap();
    g.settle().unwrap();
    assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
    assert!(g.rig.iter().any(|p| p.uid == chip));
    let mut moved = restore(&g);
    let copy = moved.take(chip).unwrap();
    moved.rig.push(copy);
    let mut moved = restore(&moved);
    moved
        .apply(Action::Select(moved.runner.deck[0].uid))
        .unwrap();
    assert!(moved.rig.iter().any(|p| p.uid == chip));
    assert!(
        !moved
            .actions()
            .contains(&Action::Runner(Choice::Pick(program)))
    );
    let mut resumed = restore(&g);
    resumed
        .apply(Action::Select(resumed.runner.deck[0].uid))
        .unwrap();
    assert_eq!(resumed.runner.hand.len(), grip + 2);
    assert_eq!(
        resumed
            .runner
            .discard
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [program, chip]
    );
    assert_eq!(resumed.actions(), [Action::Runner(Choice::Pick(program))]);
}

#[test]
fn losing_a_program_to_the_corp_waives_the_trade_without_firing_runner_trash_observers() {
    let mut g = table();
    g.phase = Phase::Response;
    let chip = install(&mut g, "simulchip");
    let program = install(&mut g, "unity");
    install(&mut g, "reaver");
    let hand = g.runner.hand.len();
    g.trash_by(Side::Corp, program).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), hand);
    let mut g = restore(&g);
    g.apply(Action::Ability {
        uid: chip,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.runner.hand.len(), hand + 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == chip));
    assert_eq!(g.actions(), [Action::Runner(Choice::Pick(program))]);
}

#[test]
fn damage_as_an_action_cost_is_unpreventable_and_requires_a_card_in_grip() {
    let mut g = table();
    let source = install(&mut g, "zer0");
    install(&mut g, "net_shield");
    let action = Action::Ability {
        uid: source,
        index: 0,
    };
    let mut grip = std::mem::take(&mut g.runner.hand);
    assert!(!g.actions().contains(&action));
    let last = grip.pop().unwrap();
    let lost = last.uid;
    g.runner.hand.push(last);
    g.runner.deck.append(&mut grip);
    let credits = g.runner.credits;
    g.apply(action.clone()).unwrap();
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(g.runner.discard.last().unwrap().uid, lost);
    assert_eq!(g.runner.credits, credits + 1);
    assert!(!restore(&g).actions().contains(&action));
}

#[test]
fn first_matching_install_and_first_run_event_have_separate_turn_limits() {
    let mut g = table();
    g.runner.identity.id = id("az_mccaffrey_mechanical_prodigy").unwrap();
    let console = id("swift").unwrap();
    let credit = g.runner.credits;
    let discounted = printed_cost(&g, console);
    assert_eq!(discounted, console.card().cost.unwrap() - 1);
    play(&mut g, "swift");
    assert_eq!(g.runner.credits, credit - discounted);
    assert_eq!(printed_cost(&g, console), discounted + 1);
    let mut g = restore(&g);
    advance(&mut g);
    play(&mut g, "sure_gamble");
    assert_eq!(g.runner.clicks, 2);
    advance(&mut g);
    play(&mut g, "jailbreak");
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner_state.this_turn.played_run, Some(g.serial));
}

#[test]
fn identity_click_pays_and_draws_before_the_tag_is_removed() {
    let mut g = table();
    g.runner.identity.id = id("virtual_intelligence_p_i_you_can_call_me_vic").unwrap();
    let action = Action::Ability {
        uid: g.runner.identity.uid,
        index: 0,
    };
    g.runner.tags = 2;
    let hand = g.runner.hand.len();
    g.runner.credits = 0;
    assert!(!g.actions().contains(&action));
    g.runner.credits = 1;
    g.apply(action.clone()).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.hand.len(), hand + 1);
    assert_eq!(g.runner.tags, 1);
    g.runner.credits = 2;
    assert!(!restore(&g).actions().contains(&action));
}

#[test]
fn tag_removal_by_the_corp_cannot_spend_the_runners_power_or_grant_a_draw() {
    let mut g = table();
    let uid = install(&mut g, "amanuensis");
    g.piece_mut(uid).unwrap().power = 1;
    g.runner.tags = 2;
    let grip = g.runner.hand.len();
    g.remove_tags_by(Side::Corp, 1).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    g.remove_tags_by(Side::Runner, 1).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 0);
    assert_eq!(g.runner.hand.len(), grip + 2);
}

#[test]
fn a_saved_tag_window_preserves_what_was_paid_and_what_remains() {
    for card in ["decoy", "forger"] {
        let mut g = table();
        install(&mut g, "tech_trader");
        let protector = install(&mut g, "fall_guy");
        let source = install(&mut g, card);
        let before = g.runner.credits;
        g.tag(2).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.tags, 0);
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.runner.credits, before + 1);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        assert!(g.rig.iter().any(|p| p.uid == protector));
        assert!(g.runner_state.tag_windows.is_empty());
    }
}

#[test]
fn a_shield_covers_one_batch_and_cannot_pay_an_unavoidable_tag() {
    let mut g = table();
    let source = install(&mut g, "qianju_pt");
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.clicks, 3);
    g.unpreventable_tag(1).unwrap();
    g.serial += 1;
    g.tag(2).unwrap();
    g.tag(1).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.tags, 3);
}

#[test]
fn equipment_deposits_can_be_cashed_after_the_source_leaves_play() {
    let mut g = table();
    let writer = install(&mut g, "technical_writer");
    play(&mut g, "sure_gamble");
    advance(&mut g);
    assert_eq!(g.piece(writer).unwrap().credits, 0);
    play(&mut g, "cleaver");
    advance(&mut g);
    assert_eq!(g.piece(writer).unwrap().credits, 1);
    let before = g.runner.credits;
    g.apply(Action::Ability {
        uid: writer,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.runner.credits, before + 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == writer));
}

#[test]
fn removing_the_last_defender_waives_the_outermost_ice_surcharge() {
    let mut g = table();
    install(&mut g, "network_exchange");
    let first = install(&mut g, "palisade");
    g.corp.credits = 0;
    let print = id("palisade").unwrap();
    g.corp.hand[0].id = print;
    let incoming = &g.corp.hand[0];
    let uid = incoming.uid;
    let (_, price) = g
        .install_destinations(incoming)
        .find(|(id, _)| *id == "hq")
        .unwrap();
    assert_eq!(price, 2);
    assert!(g.affordable_site(print, "hq", price));
    g.install_corp(uid, "hq".into(), price).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.server("hq").unwrap().ice[0].uid, uid);
}

#[test]
fn purge_counts_each_holder_once_and_protects_only_one_physical_counter() {
    let mut g = table();
    let parent = install(&mut g, "progenitor");
    let hive = install(&mut g, "hivemind");
    let a = install(&mut g, "conduit");
    let b = install(&mut g, "cache");
    g.piece_mut(hive).unwrap().host = Some(parent);
    g.piece_mut(hive).unwrap().virus = 3;
    g.piece_mut(b).unwrap().virus = 1;
    g.runner.identity.virus = 2;
    assert_eq!(g.viruses(g.piece(a).unwrap()), 3);
    assert_eq!(g.viruses(g.piece(b).unwrap()), 4);
    assert_eq!(virus::board(&g).map(|p| p.virus).sum::<i16>(), 6);
    let mut g = restore(&g);
    g.purge().unwrap();
    assert_eq!(g.runner_state.purged_counters, 5);
    assert_eq!(g.runner.identity.virus, 0);
    assert_eq!(g.piece(hive).unwrap().virus, 1);
    assert_eq!(g.piece(b).unwrap().virus, 0);
    assert_eq!(g.viruses(g.piece(a).unwrap()), 1);
    assert_eq!(g.viruses(g.piece(b).unwrap()), 1);
    let mut g = restore(&g);
    g.purge().unwrap();
    assert_eq!(g.runner_state.purged_counters, 0);
    assert_eq!(g.piece(hive).unwrap().virus, 1);
}

#[test]
fn a_saved_virus_transfer_is_optional_and_a_purge_pays_only_removed_counters() {
    let mut g = table();
    let donor = install(&mut g, "friday_chip");
    let virus = install(&mut g, "datasucker");
    let host = install(&mut g, "progenitor");
    g.piece_mut(virus).unwrap().host = Some(host);
    g.piece_mut(donor).unwrap().virus = 3;
    g.trigger(donor, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut declined = restore(&g);
    declined.apply(Action::Runner(Choice::Pass)).unwrap();
    assert_eq!(declined.piece(donor).unwrap().virus, 3);
    g.apply(Action::Runner(Choice::Pick(virus))).unwrap();
    assert_eq!(g.piece(donor).unwrap().virus, 2);
    assert_eq!(g.piece(virus).unwrap().virus, 1);
    let acacia = install(&mut g, "acacia");
    let before = g.runner.credits;
    g.purge().unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 1);
    assert_eq!(g.runner.credits, before + 2);
    assert!(g.runner.discard.iter().any(|p| p.uid == acacia));
}

#[test]
fn first_run_trade_pays_the_printed_price_without_using_a_trash_ability() {
    let mut g = table();
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    let source = install(&mut g, "knickknack_obrian");
    let sale = install(&mut g, "daily_casts");
    let trader = install(&mut g, "tech_trader");
    let start = (g.runner.credits, g.runner.hand.len());
    g.apply(Action::Run("hq".into())).unwrap();
    let pick = |uid| Action::Runner(Choice::Pick(uid));
    assert!(!g.actions().contains(&pick(source)));
    assert!(g.actions().contains(&pick(trader)));
    let mut g = restore(&g);
    g.apply(pick(sale)).unwrap();
    assert_eq!(g.runner.credits, start.0 + 3);
    assert_eq!(g.runner.hand.len(), start.1 + 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == sale));
    assert!(g.run.is_some());
}

#[test]
fn optional_self_trash_checks_the_paid_cost_separately_from_installed_trash() {
    let mut g = table();
    g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
    install(&mut g, "tech_trader");
    install(&mut g, "wasteland");
    let router = install(&mut g, "hijacked_router");
    let (credits, grip) = (g.runner.credits, g.runner.hand.len());
    g.corp.credits = 5;
    g.trigger(router, Event::SuccessfulArchives).unwrap();
    g.settle().unwrap();
    for yes in [false, true] {
        let mut branch = restore(&g);
        branch.apply(Action::Answer(yes)).unwrap();
        assert_eq!(branch.corp.credits, if yes { 2 } else { 5 });
        assert_eq!(branch.runner.credits, credits + i16::from(yes));
        assert_eq!(branch.runner.hand.len(), grip);
        assert_eq!(branch.runner.discard.iter().any(|p| p.uid == router), yes);
    }
}

#[test]
fn councilman_cannot_derez_or_lock_a_reinstalled_copy_after_a_trash_reaction() {
    let mut g = table();
    let source = install(&mut g, "councilman");
    let root = install(&mut g, "oaktown_grid");
    install(&mut g, "reaver");
    install(&mut g, "the_class_act");
    let price = g.derez_lock_price(root).unwrap();
    let credits = g.runner.credits;
    g.effects(Runner, source, &[Effect::OfferDerezLock(root)])
        .unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
    assert_eq!(g.runner.credits, credits - price);
    let original = crate::Source::from(g.piece(root).unwrap());
    let mut g = restore(&g);
    g.return_to_hand(root).unwrap();
    let mut replacement = g.take(root).unwrap();
    replacement.rezzed = true;
    g.server_mut("hq").unwrap().root.push(replacement);
    assert_ne!(crate::Source::from(g.piece(root).unwrap()), original);
    let mut g = restore(&g);
    g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
    assert!(g.piece(root).unwrap().rezzed);
    assert!(!g.runner_state.turn_effects.no_rez.contains(&root));
    assert_eq!(g.runner.credits, credits - price);
}

#[test]
fn councilman_pays_one_nested_cost_even_when_a_legacy_save_has_only_trash_left() {
    for resumed in [false, true] {
        let mut g = table();
        g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
        install(&mut g, "tech_trader");
        let source = install(&mut g, "councilman");
        let root = install(&mut g, "oaktown_grid");
        let price = g.derez_lock_price(root).unwrap();
        let (credits, grip) = (g.runner.credits, g.runner.hand.len());
        if resumed {
            g.pay(Runner, price).unwrap();
            g.effects(
                Runner,
                source,
                &[Effect::TrashSourceAsCost, Effect::DerezAndLock(root)],
            )
            .unwrap();
            g = restore(&g);
            g.settle().unwrap();
        } else {
            g.effects(Runner, source, &[Effect::OfferDerezLock(root)])
                .unwrap();
            g.settle().unwrap();
            g = restore(&g);
            g.apply(Action::Answer(true)).unwrap();
        }
        assert_eq!(g.runner.credits, credits - price);
        assert_eq!(g.runner.hand.len(), grip);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        assert!(!g.piece(root).unwrap().rezzed);
        assert!(g.runner_state.turn_effects.no_rez.contains(&root));
    }
}

#[test]
fn blocked_agenda_victory_resumes_after_final_power_counter_removes_the_blocker() {
    let mut g = table();
    let source = install(&mut g, "the_black_file");
    g.corp.points = g.goal_for(Side::Corp);
    assert!(!g.has_winning_score(Side::Corp));
    for _ in 0..2 {
        g.trigger(source, Event::TurnStarted).unwrap();
        g.settle().unwrap();
        assert_eq!(g.winner, None);
    }
    let mut g = restore(&g);
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    assert!(g.runner.removed.iter().any(|p| p.uid == source));
    assert_eq!(g.winner, Some(Side::Corp));
}

#[test]
fn intrinsic_tag_status_cannot_be_removed_and_prevention_does_not_count_as_damage() {
    use trace7_cards::behavior::Damage;
    let mut g = table();
    install(&mut g, "paparazzi");
    install(&mut g, "first_responders");
    let source = g.corp.identity.uid;
    let size = g.runner.hand.len();
    g.damage_from(source, 3, Damage::Meat).unwrap();
    assert!(g.is_tagged());
    assert_eq!(g.runner.tags, 0);
    assert_eq!(g.runner.hand.len(), size);
    assert_eq!(g.runner_state.this_turn.damaged_by_corp, None);
    let mut g = restore(&g);
    g.damage_from(source, 1, Damage::Net).unwrap();
    assert_eq!(g.runner.hand.len(), size - 1);
    assert_eq!(g.runner_state.this_turn.damaged_by_corp, Some(g.serial));
}

#[test]
fn a_standalone_hq_breach_excludes_the_root_and_resumes_the_granting_ability() {
    let mut g = table();
    let sign = install(&mut g, "gang_sign");
    let mut upgrade = g.corp.deck.pop().unwrap();
    upgrade.id = id("manegarm_skunkworks").unwrap();
    g.servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .root
        .push(upgrade);
    g.bad_pub = 2;
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.phase = Phase::Response;
    let before = g.runner.credits;
    g.effects(Runner, sign, &[Effect::Gain(3)]).unwrap();
    g.trigger(sign, Event::Scored).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let breach = g.run.as_ref().unwrap();
    assert!(breach.is_interruption());
    assert_eq!((breach.credits, g.runner.credits), (0, before));
    assert!(
        g.corp
            .hand
            .iter()
            .any(|p| Some(p.uid) == breach.breach.access)
    );
    g.apply(Action::Encounter(crate::run::Choice::Leave))
        .unwrap();
    assert!(g.run.is_none());
    assert!(g.this_turn.ran.is_empty() && g.this_turn.successful.is_empty());
    assert_eq!(g.runner.credits, before + 3);
    assert_eq!((g.side, g.phase), (Side::Corp, Phase::Response));
}

#[test]
fn a_gang_sign_breach_gives_the_active_player_first_access_priority() {
    for (active, damage_before_host) in [(Side::Corp, 2), (Runner, 0)] {
        let mut g = table();
        let sign = install(&mut g, "gang_sign");
        let critic = install(&mut g, "film_critic");
        g.corp.hand.truncate(1);
        g.corp.hand[0].id = id("fetal_ai").unwrap();
        let agenda = g.corp.hand[0].uid;
        g.active = active;
        g.side = active;
        g.phase = Phase::Response;
        let grip = g.runner.hand.len();
        let credits = g.runner.credits;
        // Keep the same parent below the breach while varying only turn priority.
        g.effects(Runner, sign, &[Effect::Gain(3)]).unwrap();
        g.trigger(sign, Event::Scored).unwrap();
        g.settle().unwrap();
        for pending in [restore(&g), g] {
            assert_eq!(pending.side, Runner);
            assert_eq!(pending.archives_tool_prompt(), Some((critic, agenda)));
            assert_eq!(pending.runner.hand.len(), grip - damage_before_host);
            assert_eq!(pending.runner.credits, credits);
            for host in [true, false] {
                let mut branch = pending.clone();
                branch.apply(Action::Answer(host)).unwrap();
                if !host {
                    assert_eq!(branch.accessed_card(), Some(agenda));
                    assert_eq!(branch.runner.hand.len(), grip - 2);
                    assert_eq!(branch.runner.credits, credits);
                    branch = restore(&branch);
                    branch.apply(Action::Encounter(run::Choice::Leave)).unwrap();
                }
                let damage = if host { damage_before_host } else { 2 };
                assert_eq!(branch.runner.hand.len(), grip - damage);
                assert_eq!(branch.piece(agenda).unwrap().host, host.then_some(critic));
                assert!(!branch.this_turn.stole);
                assert!(branch.run.is_none());
                assert_eq!((branch.side, branch.phase), (active, Phase::Response));
                assert_eq!(branch.runner.credits, credits + 3);
            }
        }
    }
}

#[test]
fn click_refunds_count_instances_but_never_include_spending() {
    let mut g = table();
    install(&mut g, "adjusted_chronotype");
    install(&mut g, "gene_conditioning_shoppe");
    g.spend(Runner, 1).unwrap();
    assert_eq!(g.runner.clicks, 3);
    g.lose_clicks(Runner, 2).unwrap();
    assert_eq!(g.runner.clicks, 2);
    let mut g = restore(&g);
    g.lose_clicks(Runner, 1).unwrap();
    assert_eq!(g.runner.clicks, 2);
    g.lose_clicks(Runner, 1).unwrap();
    assert_eq!(g.runner.clicks, 1);
}

#[test]
fn the_last_credit_triggers_debt_even_when_a_refund_refills_the_pool() {
    let mut g = table();
    install(&mut g, "order_of_sol");
    let debtor = install(&mut g, "dadiana_chacon");
    let hand = g.runner.hand.len();
    g.pay(Runner, g.runner.credits).unwrap();
    assert_eq!(g.runner.credits, 1);
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == debtor));
    assert_eq!(g.runner.hand.len(), hand - 3);
    g.lose_credits(Runner, 1);
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn trash_protection_checks_the_discard_type_and_reoffers_after_a_saved_decline() {
    let mut g = table();
    let payment = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("unity").unwrap();
    let construct = install(&mut g, "sacrificial_construct");
    install(&mut g, "dummy_box");
    let target = install(&mut g, "corroder");
    g.trash_by(Side::Corp, target).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Choice::Pick(construct))).unwrap();
    g.apply(Action::Runner(Choice::Pass)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Pick(target))).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Runner(Choice::Pick(payment))]);
    g.apply(Action::Runner(Choice::Pick(payment))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == target));
    assert!(g.runner.discard.iter().any(|p| p.uid == payment));
    g.trash_as_cost(target).unwrap();
    g.settle().unwrap();
    assert!(g.runner_pending.is_none());
    assert!(g.runner.discard.iter().any(|p| p.uid == target));
}

#[test]
fn paying_to_protect_one_direct_target_leaves_other_targets_pending() {
    let mut g = table();
    let protector = install(&mut g, "fall_guy");
    let protected = install(&mut g, "daily_casts");
    let other = install(&mut g, "telework_contract");
    g.trash_by(Side::Corp, protected).unwrap();
    g.trash_by(Side::Corp, other).unwrap();
    g.settle().unwrap();
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Pick(protector)))
    );
    assert!(g.actions().contains(&Action::Runner(Choice::Pick(other))));
    g.apply(Action::Runner(Choice::Pick(protected))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == protected));
    assert!(g.runner.discard.iter().any(|p| p.uid == protector));
    assert!(g.runner.discard.iter().any(|p| p.uid == other));
}

#[test]
fn the_first_grip_install_can_chain_one_more_of_the_same_kind() {
    let mut g = table();
    g.runner.identity.id = id("hayley_kaplan_universal_scholar").unwrap();
    g.runner.hand[1].id = id("corroder").unwrap();
    let second = g.runner.hand[1].uid;
    g.runner.hand[2].id = id("daily_casts").unwrap();
    let different = g.runner.hand[2].uid;
    play(&mut g, "unity");
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Runner(Choice::Pick(second))));
    assert!(
        !g.actions()
            .contains(&Action::Runner(Choice::Pick(different)))
    );
    g.apply(Action::Runner(Choice::Pick(second))).unwrap();
    // The second program still grants the normal replacement window.
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Keep)).unwrap();
    assert_eq!(g.runner.clicks, 3);
    assert!(g.rig.iter().any(|p| p.uid == second));
    assert!(g.runner_pending.is_none());
}

#[test]
fn successive_heap_installs_increase_only_the_heap_price() {
    let mut g = table();
    g.runner.identity.id = id("reboot_sonia_nahar_steadfast_salvager").unwrap();
    let program = id("unity").unwrap();
    let price = program.card().cost.unwrap();
    g.runner.hand[0].id = program;
    let grip = g.runner.hand[0].uid;
    let heap = [0, 1].map(|_| {
        let mut p = g.runner.deck.pop().unwrap();
        p.id = program;
        let uid = p.uid;
        g.runner.discard.push(p);
        uid
    });
    let action = |uid, cost| Action::Install {
        uid,
        cost,
        server: None,
    };
    g.apply(action(heap[0], price)).unwrap();
    assert_eq!(g.runner.identity.power, 1);
    advance(&mut g);
    assert!(g.actions().contains(&action(heap[1], price + 1)));
    assert!(!g.actions().contains(&action(heap[1], price)));
    assert!(g.actions().contains(&action(grip, price)));
}

#[test]
fn identity_change_rechecks_the_pinned_pool_and_preserves_lingering_protection() {
    let mut g = table();
    let old = id("andromeda_dispossessed_ristie").unwrap();
    let next = id("gabriel_santiago_consummate_professional").unwrap();
    g.runner.identity.id = old;
    g.runner.identity.power = 2;
    g.runner.identity.used = Some(g.serial);
    let previous = g.runner.identity.uid;
    g.runner_state.prevent_damage = true;
    g.runner_state.tag_shield = Some((g.serial, 1));
    let event = play(&mut g, "rebirth");
    let mut g = restore(&g);
    let menu = g.actions();
    assert!(menu.contains(&Action::Name(next)));
    assert!(menu.iter().all(|a| matches!(a, Action::Name(card)
        if *card != old && card.card().faction == old.card().faction
            && card.card().kind == Kind::Identity && !card.name().starts_with("boris"))));
    let invalid = Action::Name(id("noise_hacker_extraordinaire").unwrap());
    assert!(g.apply(invalid).is_err());
    assert_eq!(g.runner.identity.uid, previous);
    g.apply(Action::Name(next)).unwrap();
    let g = restore(&g);
    assert_ne!(g.runner.identity.uid, previous);
    assert_eq!(g.runner.identity.id, next);
    assert_eq!(g.runner.identity.power, 0);
    assert!(g.runner.identity.used.is_none());
    assert!(g.runner_state.prevent_damage);
    assert_eq!(g.runner_state.tag_shield, Some((g.serial, 1)));
    assert!(g.runner.removed.iter().any(|p| p.uid == event));
    assert!(g.runner.resolving.is_empty());
}

#[test]
fn a_singleton_faction_still_plays_and_removes_identity_change() {
    for identity in [
        "adam_compulsive_hacker",
        "apex_invasive_predator",
        "sunny_lebeau_security_specialist",
    ] {
        let mut g = table();
        g.runner.identity.id = id(identity).unwrap();
        let before = crate::Source::from(&g.runner.identity);
        let event = play(&mut g, "rebirth");
        assert!(g.prompt.is_none());
        assert_eq!(crate::Source::from(&g.runner.identity), before);
        assert!(g.runner.removed.iter().any(|p| p.uid == event));
    }
}

#[test]
fn stakeout_reveals_top_five_but_offers_only_unclaimed_copies() {
    let mut g = table();
    g.runner.credits = 1;
    let names = [
        "dirty_laundry",
        "sure_gamble",
        "jailbreak",
        "cleaver",
        "cleaver",
        "jailbreak",
    ];
    let mut top = Vec::new();
    for (card, name) in g.runner.deck.iter_mut().zip(names) {
        card.id = id(name).unwrap();
        top.push(card.uid);
    }
    g.begin_recording();
    let event = play(&mut g, "reboot_stakeout");
    let ids = names[..5].iter().map(|name| id(name).unwrap()).collect();
    let expected = crate::Occurrence::Reveal {
        side: Runner,
        ids,
        from: Some(crate::Location::Deck),
        by_source: true,
    };
    assert!(
        g.activity()
            .events
            .iter()
            .any(|entry| entry.fact == expected)
    );
    assert_eq!(g.runner.resolving[0].uid, event);
    for i in [0, 2] {
        assert!(g.runner.hand.iter().any(|p| p.uid == top[i]));
    }
    assert!(g.runner.deck.iter().any(|p| p.uid == top[5]));
    assert_eq!(
        g.actions(),
        [
            Action::Runner(Choice::Reveal(top[3])),
            Action::Runner(Choice::Reveal(top[4])),
            Action::Runner(Choice::Reveal(top[1])),
            Action::Runner(Choice::Decline),
        ]
    );
    let random = g.random_index;
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Reveal(top[4]))).unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == top[4]));
    assert!(g.runner.deck.iter().any(|p| p.uid == top[3]));
    assert_eq!(g.runner.credits, 0);
    assert!(g.random_index > random);
    assert!(g.runner.discard.iter().any(|p| p.uid == event));
}

#[test]
fn stakeout_funds_before_moving_each_copy_and_stops_on_decline() {
    let mut g = table();
    let wallet = install(&mut g, "net_mercur");
    g.piece_mut(wallet).unwrap().credits = 1;
    g.manual_funding[Runner as usize] = true;
    let credits = g.runner.credits;
    let top: Vec<_> = g.runner.deck.iter().map(|p| p.uid).collect();
    let source = play(&mut g, "reboot_stakeout");
    let random = g.random_index;
    g.apply(Action::Runner(Choice::Reveal(top[3]))).unwrap();
    assert!(g.funding.is_some());
    assert!(g.runner.deck.iter().any(|p| p.uid == top[3]));
    let mut g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.piece(wallet).unwrap().credits, 0);
    assert_eq!(g.random_index, random);
    assert!(g.runner.hand.iter().any(|p| p.uid == top[3]));
    assert_eq!(
        g.actions(),
        [
            Action::Runner(Choice::Reveal(top[0])),
            Action::Runner(Choice::Reveal(top[1])),
            Action::Runner(Choice::Reveal(top[2])),
            Action::Runner(Choice::Reveal(top[4])),
            Action::Runner(Choice::Decline),
        ]
    );
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Decline)).unwrap();
    assert!(g.random_index > random);
    assert_eq!(g.runner.credits, credits);
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
}

#[test]
fn announced_pool_controls_complete_image_even_for_absent_cards() {
    for (format, announced) in [
        ("standard", true),
        ("open", true),
        ("unlimited", true),
        ("standard", false),
    ] {
        let mut g = table();
        g.formats = [format.into(), format.into()];
        g.announced = announced;
        g.runner.points = 3;
        g.last_runner.successful.ensure_total(1);
        g.corp.credits = 12;
        let grip = g.runner.hand.len();
        let hedge = id("hedge_fund").unwrap();
        assert!(g.runner.hand.iter().all(|p| p.id != hedge));
        operation(&mut g, "complete_image");
        let mut g = restore(&g);
        let menu = g.actions();
        let rows: Vec<_> = menu
            .iter()
            .map(|action| crate::view::action(&g, action))
            .collect();
        assert!(rows.iter().all(|v| v["kind"] == "choice"
            && v["cardPick"] == true
            && v["id"].is_string()
            && v.get("card").is_none()));
        assert!(
            rows.iter()
                .any(|row| row["id"] == g.runner.hand[0].id.name())
        );
        assert!(rows.iter().any(|row| row["id"] == hedge.name()));
        let offers = |print| menu.contains(&Action::Name(id(print).unwrap()));
        assert_eq!(offers("bellona"), format != "standard" || !announced);
        assert_eq!(offers("emp_device"), format == "unlimited");
        let illegal = Action::Name(id("bellona").unwrap());
        if !offers("bellona") {
            assert!(g.apply(illegal).is_err());
            assert_eq!(g.actions(), menu);
        }
        g.apply(Action::Name(hedge)).unwrap();
        assert_eq!(g.runner.hand.len(), grip - 1);
        assert_eq!(g.corp.clicks, 0);
    }
}
