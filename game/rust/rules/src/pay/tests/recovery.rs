use super::*;
use crate::runner::Choice::Pick;

fn search(manual: bool, running: bool) -> Game {
    let mut g = table();
    g.runner.credits = 3;
    g.corp.credits = 8;
    g.corp.identity.id = crate::id("gamenet_where_dreams_are_real").unwrap();
    for _ in 0..2 {
        loaded(&mut g, "mantle", 1);
    }
    let code = put(&mut g, "self_modifying_code");
    g.runner.deck[0].id = crate::id("mantle").unwrap();
    g.manual_funding[Runner as usize] = manual;
    if running {
        g.apply(Action::Run("hq".into())).unwrap();
        assert_eq!(g.run.as_ref().unwrap().server, "hq");
    } else {
        g.phase = crate::Phase::Response;
    }
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    g
}

fn assert_search(g: &Game, first: i16, second: i16) {
    assert_eq!(g.rig.len(), 2);
    assert_eq!(
        (g.rig[0].credits, g.rig[1].credits),
        (1 - first, 1 - second)
    );
    assert_eq!(g.runner.credits, 1 + first + second);
    assert_eq!(g.corp.credits, 8);
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "self_modifying_code");
    assert!(
        g.actions()
            .contains(&Action::Runner(Pick(g.runner.deck[0].uid)))
    );
}

#[test]
fn automatic_search_uses_both_recurring_credits_before_the_pool() {
    let g = search(false, false);
    assert_search(&restore(&g), 1, 1);
}

#[test]
fn search_commits_the_shuffle_before_split_funding_and_never_repeats_it() {
    let mut g = table();
    let bank = loaded(&mut g, "paladin_poemu", 1);
    let code = put(&mut g, "self_modifying_code");
    let found = g.runner.deck[0].uid;
    g.runner.deck[0].id = crate::id("afterimage").unwrap();
    g.runner.credits = 8;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    let mut expected = g.clone();
    expected.take(found).unwrap();
    expected.shuffle(Runner);
    let stack = |g: &Game| g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    g.apply(Action::Runner(Pick(found))).unwrap();
    assert_eq!(stack(&g), stack(&expected));
    assert_eq!(
        g.funding.as_ref().unwrap().detached_install().unwrap().uid,
        found
    );
    assert_eq!(g.runner.credits, 6);
    for amount in [0, 1] {
        let mut next = restore(&g);
        next.apply(Action::Funding(amount)).unwrap();
        assert_eq!(stack(&next), stack(&expected));
        assert!(next.rig.iter().any(|p| p.uid == found));
        assert_eq!(next.piece(bank).unwrap().credits, 1 - amount);
        assert_eq!(next.runner.credits, 2 + amount);
    }
}

#[test]
fn searched_event_funds_after_the_shuffle_and_keeps_the_grant_across_restore() {
    let mut g = table();
    let bank = loaded(&mut g, "mystic_maemi", 1);
    let parent = hand_card(&mut g, 0, crate::id("planned_assault").unwrap());
    g.runner.deck[1].id = crate::id("dirty_laundry").unwrap();
    let target = crate::Source::from(&g.runner.deck[1]);
    g.manual_funding[Runner as usize] = true;
    g.begin_recording();
    g.apply(Action::Play {
        uid: parent.uid,
        cost: parent.print.card().cost.unwrap(),
    })
    .unwrap();
    if g.funding.is_some() {
        g.apply(Action::Funding(0)).unwrap();
    }
    let before = (g.runner.credits, g.runner.clicks);
    let mut expected = g.clone();
    expected.take(target.uid).unwrap();
    expected.shuffle(Runner);
    g.begin_recording();
    g.apply(Action::Runner(runner::Choice::Reveal(target.uid)))
        .unwrap();
    assert_eq!(g.random_index, expected.random_index);
    assert_eq!(
        g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>(),
        expected
            .runner
            .deck
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    );
    let grant = g
        .activity()
        .events
        .iter()
        .find(|entry| matches!(entry.fact, crate::Occurrence::Shuffled { .. }))
        .unwrap()
        .origin;
    assert_eq!(grant.cause, crate::Cause::Play(parent));
    assert_eq!((g.runner.credits, g.runner.clicks), before);
    let pending = g.funding.as_ref().unwrap();
    assert_eq!(pending.target(&g).unwrap().uid, target.uid);
    assert_eq!(pending.cost, 2);
    assert!(g.payment_v1().is_some());
    validate_commitment(&g).unwrap();
    for spend in [0, 1] {
        let mut resumed = restore(&g);
        resumed.begin_recording();
        resumed.apply(Action::Funding(spend)).unwrap();
        assert_eq!(resumed.random_index, expected.random_index);
        assert_eq!(resumed.runner.clicks, before.1);
        assert_eq!(resumed.runner.credits, before.0 - 2 + spend);
        assert_eq!(resumed.piece(bank).unwrap().credits, 1 - spend);
        assert!(resumed.funding.is_none());
        assert!(
            resumed
                .actions()
                .contains(&Action::Runner(runner::Choice::Run("hq".into())))
        );
        let played = resumed.activity().events.iter().find(|e| matches!(e.fact,
            crate::Occurrence::Played { card, from: crate::Location::Other, grant: Some(origin), .. }
                if card == target && origin == grant)).unwrap();
        let debits = payments(&resumed);
        assert_eq!(debits.len(), 1 + spend as usize);
        for (entry, tx) in debits {
            assert_eq!(entry.origin, played.origin);
            assert_eq!(tx.purpose, Some(PaymentReason::Play(target)));
        }
    }
}

#[test]
fn granted_heap_events_choose_their_price_before_funding_and_pay_once() {
    use crate::corp_extra::orders::Choice::Amount;
    for variable in [false, true] {
        let mut g = table();
        let source = put(&mut g, "same_old_thing");
        let bank = loaded(&mut g, "mystic_maemi", 1);
        let mut target = g.runner.deck.pop().unwrap();
        target.id = crate::id(if variable { "bribery" } else { "dirty_laundry" }).unwrap();
        target.faceup = true;
        let uid = target.uid;
        g.runner.discard.push(target);
        g.manual_funding[Runner as usize] = true;
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        let prior = (g.runner.credits, g.runner.clicks);
        g.apply(Action::Select(uid)).unwrap();
        if variable {
            assert!(g.funding.is_none());
            g = restore(&g);
            g.apply(Action::CorpChoice(Amount(2))).unwrap();
        }
        let mut g = restore(&g);
        assert_eq!(g.funding.as_ref().unwrap().cost, 2);
        assert_eq!(g.funding.as_ref().unwrap().target(&g).unwrap().uid, uid);
        assert_eq!((g.runner.credits, g.runner.clicks), prior);
        g.begin_recording();
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!((g.runner.credits, g.runner.clicks), (prior.0 - 1, prior.1));
        assert_eq!(g.piece(bank).unwrap().credits, 0);
        assert!(g.funding.is_none());
        assert!(g.activity().events.iter().any(|e| matches!(e.fact,
            crate::Occurrence::Played {card, from: crate::Location::Discard, ..}
                if card.uid == uid)));
        assert_eq!(
            g.runner.discard.iter().filter(|p| p.uid == source).count(),
            1
        );
    }
}

#[test]
fn variable_events_resolve_the_grip_cost_before_x_and_fund_the_adjusted_price_once() {
    use crate::corp_extra::orders::Choice::Amount;
    use runner::Choice::Pass;

    for granted in [false, true] {
        let mut g = table();
        let bank = loaded(&mut g, "mystic_maemi", 1);
        let hardware = put(&mut g, "patchwork");
        let event = hand_card(&mut g, 0, crate::id("bribery").unwrap()).uid;
        let sacrifice = g.runner.hand[1].uid;
        g.manual_funding[Runner as usize] = true;
        if granted {
            let source = put(&mut g, "same_old_thing");
            let mut card = g.take(event).unwrap();
            card.faceup = true;
            g.runner.discard.push(card);
            g.apply(Action::Ability {
                uid: source,
                index: 0,
            })
            .unwrap();
            g.apply(Action::Select(event)).unwrap();
        } else {
            g.apply(Action::Play {
                uid: event,
                cost: 0,
            })
            .unwrap();
        }
        let pool = g.runner.credits;
        let clicks = g.runner.clicks;
        assert_eq!(clicks, if granted { 2 } else { 3 });
        let choose = |n| Action::CorpChoice(Amount(n));
        assert!(g.actions().contains(&Action::Runner(Pick(sacrifice))));
        assert!(!g.actions().contains(&choose(0)));
        for accepted in [false, true] {
            let mut fork = restore(&g);
            fork.apply(Action::Runner(if accepted {
                Pick(sacrifice)
            } else {
                Pass
            }))
            .unwrap();
            let mut fork = restore(&fork);
            let reduction = if accepted { 2 } else { 0 };
            let max = pool + 1 + reduction;
            let menu = fork.actions();
            assert!(menu.contains(&choose(max)));
            assert!(!menu.contains(&choose(max + 1)));
            let visible = fork.observe(Runner, &menu).unwrap();
            for x in [0, 1, 2, 4, max] {
                let cost = (x - reduction).max(0);
                let action = choose(x);
                let i = menu.iter().position(|a| a == &action).unwrap();
                assert_eq!(visible.offers[i].credit_cost, i64::from(cost));
                assert_eq!(view::action(&fork, &action)["amountOffer"]["pay"], cost);
            }
            let owner = crate::Source::from(fork.piece(hardware).unwrap());
            if accepted {
                let mut legacy = fork.clone();
                let mut prompt = serde_json::to_value(legacy.prompt).unwrap();
                let earned = prompt["event_reduction"].as_object_mut().unwrap();
                assert!(earned.remove("earned_at").is_some());
                legacy.prompt = Some(serde_json::from_value(prompt).unwrap());
                assert_eq!(
                    serde_json::to_vec(&legacy.decision_scope()).unwrap(),
                    serde_json::to_vec(&fork.decision_scope()).unwrap()
                );
                legacy.apply(choose(4)).unwrap();
                assert_eq!(legacy.funding.as_ref().unwrap().cost, 2);
                // A paid reduction keeps its public source through the X
                // question, including if that copy's handle has since changed.
                fork.piece_mut(hardware).unwrap().handle = fork.next_handle;
                fork.next_handle += 1;
                fork = restore(&fork);
            }
            fork.apply(choose(4)).unwrap();
            let mut paid = restore(&fork);
            let cost = 4 - reduction;
            assert_eq!(paid.funding.as_ref().unwrap().cost, cost);
            assert_eq!((paid.runner.credits, paid.runner.clicks), (pool, clicks));
            paid.begin_recording();
            paid.apply(Action::Funding(1)).unwrap();
            assert_eq!(
                (paid.runner.credits, paid.runner.clicks),
                (pool - cost + 1, clicks)
            );
            assert_eq!(paid.piece(bank).unwrap().credits, 0);
            assert_eq!(
                paid.piece(hardware).unwrap().used == Some(paid.serial),
                accepted
            );
            assert_eq!(
                paid.runner.discard.iter().any(|c| c.uid == sacrifice),
                accepted
            );
            assert_eq!(
                paid.activity()
                    .events
                    .iter()
                    .filter(|e| matches!(e.fact,
                crate::Occurrence::Played {card, ..} if card.uid == event))
                    .count(),
                1
            );
            assert_eq!(
                paid.activity().modifiers.iter().any(|m| matches!(m,
                crate::ModifierChange::Price { source: Some(c), base:4, paid:2, amount:-2, .. }
                    if *c == owner)),
                accepted
            );
        }
    }
}

#[test]
fn a_grip_reward_can_enable_a_payment_but_the_runner_can_still_decline_it() {
    use runner::Choice::{Confirm, Pass};
    for (event, reward) in [
        ("sure_gamble", "strike_fund"),
        ("moshing", "steelskin_scarring"),
    ] {
        let mut g = table();
        let hardware = put(&mut g, "patchwork");
        g.runner.credits = 1;
        // Moshing also needs three other cards after paying the grip cost.
        let mut removed = g.runner.hand.split_off(3);
        g.runner.deck.append(&mut removed);
        let target = hand_card(&mut g, 0, crate::id(event).unwrap()).uid;
        let sacrifice = hand_card(&mut g, 1, crate::id(reward).unwrap()).uid;
        let action = g
            .actions()
            .into_iter()
            .find(|a| {
                matches!(
                    a, Action::Play { uid, .. } if *uid == target
                )
            })
            .unwrap();
        g.apply(action).unwrap();
        assert!(!g.actions().contains(&Action::Runner(Pass)));
        g.apply(Action::Runner(Pick(sacrifice))).unwrap();
        let menu = g.actions();
        assert!(menu.contains(&Action::Runner(Confirm(true))));
        assert!(menu.contains(&Action::Runner(Confirm(false))));
        assert_eq!(g.runner.credits, 1);
        let mut declined = restore(&g);
        declined.apply(Action::Runner(Confirm(false))).unwrap();
        assert_eq!(declined.runner.hand.len(), 2);
        assert!(declined.runner.hand.iter().any(|c| c.uid == target));
        assert_eq!(declined.runner.credits, 1);
        assert_eq!(declined.runner.clicks, 3);
        assert!(declined.runner.discard.iter().any(|c| c.uid == sacrifice));
        assert_eq!(
            declined.piece(hardware).unwrap().used,
            Some(declined.serial)
        );
        let mut accepted = restore(&g);
        accepted.apply(Action::Runner(Confirm(true))).unwrap();
        assert!(!accepted.runner.hand.iter().any(|c| c.uid == target));
        assert_eq!(accepted.runner.clicks, 3);
        if event == "sure_gamble" {
            assert_eq!(accepted.runner.credits, 9);
            assert!(accepted.runner.discard.iter().any(|c| c.uid == target));
        } else {
            assert_eq!(accepted.runner.hand.len(), 3);
            assert!(accepted.runner.resolving.iter().any(|c| c.uid == target));
        }
    }
}

#[test]
fn a_paid_heap_grant_does_not_reserve_a_grip_slot_for_the_incoming_event() {
    let mut g = table();
    let source = put(&mut g, "same_old_thing");
    put(&mut g, "patchwork");
    let event = hand_card(&mut g, 0, crate::id("moshing").unwrap()).uid;
    let draw = hand_card(&mut g, 1, crate::id("steelskin_scarring").unwrap()).uid;
    let mut card = g.take(event).unwrap();
    card.faceup = true;
    g.runner.discard.push(card);
    let mut removed = g.runner.hand.split_off(2);
    g.runner.deck.append(&mut removed);
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    assert!(g.actions().contains(&Action::Select(event)));
    g.apply(Action::Select(event)).unwrap();
    assert_eq!(g.actions(), [Action::Runner(Pick(draw))]);
    g.apply(Action::Runner(Pick(draw))).unwrap();
    let mut declined = restore(&g);
    declined
        .apply(Action::Runner(runner::Choice::Confirm(false)))
        .unwrap();
    assert_eq!(declined.runner.hand.len(), 1);
    assert!(declined.runner.discard.iter().any(|c| c.uid == event));
    assert_eq!(declined.runner.credits, g.runner.credits);
    let mut paid = restore(&g);
    paid.apply(Action::Runner(runner::Choice::Confirm(true)))
        .unwrap();
    assert_eq!(paid.runner.hand.len(), 3);
    assert!(paid.runner.resolving.iter().any(|c| c.uid == event));
    let cost = paid.runner.hand.iter().map(|c| c.uid).collect::<Vec<_>>();
    for uid in cost {
        paid.apply(Action::Select(uid)).unwrap();
    }
    assert!(paid.runner.discard.iter().any(|c| c.uid == event));
    assert_eq!(paid.runner.credits, g.runner.credits + 3);
    assert_eq!(paid.runner.hand.len(), 3);
}

#[test]
fn event_payment_follows_a_declined_or_accepted_discount_without_repeating_the_sacrifice() {
    let mut g = table();
    let bank = loaded(&mut g, "mystic_maemi", 1);
    put(&mut g, "patchwork");
    let target = g.runner.hand[0].uid;
    let other = g.runner.hand[1].uid;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Play {
        uid: target,
        cost: 5,
    })
    .unwrap();
    let clicks = g.runner.clicks;
    let pool = g.runner.credits;
    for use_discount in [false, true] {
        let mut offered = restore(&g);
        offered
            .apply(Action::Runner(if use_discount {
                Pick(other)
            } else {
                runner::Choice::Pass
            }))
            .unwrap();
        let mut resumed = restore(&offered);
        let price = if use_discount { 3 } else { 5 };
        assert_eq!(resumed.funding.as_ref().unwrap().cost, price);
        assert!(resumed.runner.hand.iter().all(|p| p.uid != target));
        resumed.apply(Action::Funding(1)).unwrap();
        assert!(resumed.funding.is_none());
        assert_eq!(resumed.runner.clicks, clicks);
        assert_eq!(resumed.runner.credits, pool - price + 1 + 9);
        assert_eq!(resumed.piece(bank).unwrap().credits, 0);
        assert_eq!(
            resumed
                .runner
                .discard
                .iter()
                .filter(|p| p.uid == other)
                .count(),
            usize::from(use_discount)
        );
        assert_eq!(
            resumed
                .runner
                .discard
                .iter()
                .filter(|p| p.uid == target)
                .count(),
            1
        );
    }
}

#[test]
fn paid_stack_picks_preserve_search_order_and_already_committed_splits() {
    use trace7_cards::selection::ProgramArea;

    let stack = |g: &Game| g.runner.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    for (source, target, hosted) in [
        ("rabbit_hole", "rabbit_hole", false),
        ("muse", "corroder", true),
    ] {
        let mut g = table();
        let bank = loaded(&mut g, "paladin_poemu", 1);
        g.manual_funding[Runner as usize] = true;
        let first = hand_card(&mut g, 0, crate::id(source).unwrap());
        let incoming = g.runner.deck[1].uid;
        let print = crate::id(target).unwrap();
        g.runner.deck[1].id = print;
        g.apply(Action::Install {
            uid: first.uid,
            server: None,
            cost: first.print.card().cost.unwrap(),
        })
        .unwrap();
        g.apply(Action::Funding(0)).unwrap();
        g.apply(Action::Runner(if hosted {
            runner::Choice::Area(ProgramArea::Stack)
        } else {
            runner::Choice::Confirm(true)
        }))
        .unwrap();
        g.look_at_top(Runner, Runner, 3, false);
        let before = g.runner.credits;
        let pick = Action::Runner(Pick(incoming));
        let (purpose, cost) = quote(&g, &pick).unwrap().full();
        assert_eq!(purpose, Purpose::Install(print));
        let mut expected = g.clone();
        if hosted {
            // Muse shuffles the whole stack, including the chosen program.
            expected.shuffle_then_take(Runner, incoming).unwrap();
        } else {
            expected.take(incoming).unwrap();
            expected.shuffle(Runner);
        }
        for legacy in [false, true] {
            let mut split = restore(&g);
            if legacy {
                // Earlier saves could already have allocated an account
                // before committing the search. Finish that same action once.
                assert!(review(&mut split, purpose, cost, Some(&pick)).unwrap());
                assert_eq!(stack(&split), stack(&g));
            } else {
                split.apply(pick.clone()).unwrap();
                assert_eq!(stack(&split), stack(&expected));
                assert!(split.runner_state.stack.for_seat(Runner).top.is_empty());
                let placement = split.funded_placement().unwrap();
                assert!(placement.detached);
                assert_eq!(placement.incoming.uid, incoming);
                assert_eq!(placement.host, hosted.then_some(first.uid));
            }
            assert_eq!(split.runner.credits, before);
            assert_eq!(split.piece(bank).unwrap().credits, 1);
            let mut paid = restore(&split);
            paid.apply(Action::Funding(1)).unwrap();
            assert!(paid.funding.is_none());
            assert_eq!(paid.runner.credits, before - (cost - 1));
            assert_eq!(paid.piece(bank).unwrap().credits, 0);
            assert_eq!(stack(&paid), stack(&expected));
            assert!(paid.runner_state.stack.for_seat(Runner).top.is_empty());
            assert_eq!(
                paid.rig.iter().find(|p| p.uid == incoming).unwrap().host,
                hosted.then_some(first.uid)
            );
        }
    }
}

#[test]
fn resuming_a_manual_action_reviews_the_first_install_from_the_actual_active_sources() {
    let mut g = table();
    let bank = loaded(&mut g, "paladin_poemu", 1);
    g.runner.hand[0].id = crate::id("mantle").unwrap();
    let uid = g.runner.hand[0].uid;
    let before = g.runner.credits;
    g.manual_funding[Runner as usize] = true;
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid,
        server: None,
        cost: 1,
    })
    .unwrap();
    let p = g.funding.as_ref().unwrap();
    assert_eq!(
        p.sources.iter().map(|a| a.source).collect::<Vec<_>>(),
        [Source::Card(bank), Source::Pool]
    );
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.rig.iter().map(|p| p.uid).collect::<Vec<_>>(), [bank, uid]);
    assert_eq!(g.rig[0].credits, 1);
    assert_eq!(g.runner.credits, before - 1);
}

fn fund_botulus(g: &mut Game) -> (Uid, Uid, Uid) {
    let bank = loaded(g, "paladin_poemu", 1);
    let host = put(g, "palisade");
    put(g, "ice_wall");
    g.runner.hand[0].id = crate::id("botulus").unwrap();
    let uid = g.runner.hand[0].uid;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Install {
        uid,
        server: None,
        cost: 2,
    })
    .unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Host(host)))
        .unwrap();
    (bank, host, uid)
}

fn assert_botulus_slot(g: &Game, handle: u64, installed: bool) {
    for side in [Corp, Runner] {
        let board = view::view(g, side, &g.actions());
        let ice = &board["servers"][0]["ice"];
        assert_eq!(ice[0]["hosted"].as_array().unwrap().len(), 1);
        let child = &ice[0]["hosted"][0];
        assert_eq!(child["id"], "botulus");
        assert_eq!(child["uid"], g.public_handle(handle));
        if installed {
            assert_eq!(child["hostedState"], "installed");
        } else {
            assert!(child["hostedState"].is_null());
        }
        assert!(ice[1]["hosted"].is_null());
        assert!(board["runner"]["other"].as_array().unwrap().is_empty());
        let mut slots = Vec::new();
        crate::visibility::visit_slots(g, side, |token, zone, print, _| {
            if token == handle {
                slots.push((zone, print));
            }
        });
        let zone = if installed { "installed" } else { "other" };
        assert_eq!(slots, [(zone, Some(crate::id("botulus").unwrap()))]);
    }
}

#[test]
fn choosing_a_host_keeps_the_incoming_program_visible_to_the_payer_through_funding() {
    let mut g = table();
    let (bank, host, uid) = fund_botulus(&mut g);
    let mut g = restore(&g);
    let placement = g.funded_placement().unwrap();
    assert_eq!((placement.incoming.uid, placement.host), (uid, Some(host)));
    assert_botulus_slot(&g, placement.incoming.handle, false);
    let observation = g.observe(Runner, &g.actions()).unwrap();
    assert_eq!(
        observation
            .runner
            .other
            .iter()
            .filter(|p| p.uid == g.uid(uid))
            .count(),
        1
    );
    assert!(!g.rig.iter().any(|p| p.uid == uid));
    let pool = g.runner.credits;
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.funded_placement().is_none());
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.runner.credits, pool - 1);
    assert!(g.rig.iter().any(|p| p.uid == uid && p.host == Some(host)));
}

#[test]
fn a_paid_attachment_stays_on_its_host_while_spend_reactions_interrupt_installation() {
    let mut g = table();
    let bonus = put(&mut g, "keiko");
    let twin = put(&mut g, "the_twinning");
    let (bank, host, uid) = fund_botulus(&mut g);
    let handle = g.funded_placement().unwrap().incoming.handle;
    let pool = g.runner.credits;
    g.apply(Action::Funding(1)).unwrap();

    // Both triggers observe the same Companion spend. Neither has paid
    // out yet and the staged program cannot use any installed abilities.
    for (mut game, first) in [(restore(&g), twin), (g, bonus)] {
        assert!(game.funding.is_none());
        assert_eq!(game.piece(bank).unwrap().credits, 0);
        assert_eq!(game.runner.credits, pool - 1);
        assert_eq!(game.piece(twin).unwrap().power, 0);
        assert!(!game.installed().any(|p| p.uid == uid));
        assert_botulus_slot(&game, handle, false);

        game.begin_recording();
        game.apply(Action::Runner(runner::Choice::Order(first)))
            .unwrap();
        assert_eq!(game.piece(bank).unwrap().credits, 0);
        assert_eq!(game.runner.credits, pool);
        assert_eq!(game.piece(twin).unwrap().power, 1);
        assert_eq!(game.rig.iter().filter(|p| p.uid == uid).count(), 1);
        assert_eq!(game.piece(uid).unwrap().host, Some(host));
        assert_eq!(
            game.activity().events.iter().filter(|event| {
                matches!(event.fact, crate::Occurrence::Installed { card, .. } if card.uid == uid)
            }).count(),
            1
        );
        assert_botulus_slot(&game, handle, true);
    }
}

#[test]
fn funding_a_held_install_keeps_the_hosted_copy_and_the_matching_grip_card_distinct() {
    let mut g = table();
    let host = put(&mut g, "bling");
    let bank = loaded(&mut g, "paladin_poemu", 1);
    let mut card = g.runner.deck.pop().unwrap();
    card.id = crate::id("the_twinning").unwrap();
    let held = card.uid;
    g.runner.hand[0].id = card.id;
    let grip = g.runner.hand[0].uid;
    g.host_card(card, host, true).unwrap();
    g.manual_funding[Runner as usize] = true;
    let (pool, clicks) = (g.runner.credits, g.runner.clicks);
    g.apply(Action::Install {
        uid: held,
        server: None,
        cost: 3,
    })
    .unwrap();
    let mut g = restore(&g);
    assert_eq!(g.piece(held).unwrap().host, Some(host));
    // A public hosted copy does not authorize the same print in the grip.
    for seat in [Runner, Corp] {
        let board = crate::visibility::Board { g: &g, seat };
        assert!(board.reserved(Runner).is_none());
        assert_eq!(board.hand(Runner).count(), g.runner.hand.len());
        assert_eq!(
            board.hand(Runner).flatten().any(|p| p.uid == grip),
            seat == Runner
        );
        assert!(!board.installing(Runner).any(|p| p.uid == grip));
    }
    assert_eq!(
        g.funding.as_ref().unwrap().sources[0].source,
        Source::Card(bank)
    );
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.runner.credits, pool - 2);
    assert_eq!(g.runner.clicks, clicks - 1);
    assert!(g.runner.hand.iter().any(|p| p.uid == grip));
    assert!(g.rig.iter().any(|p| p.uid == held && p.host.is_none()));
    assert!(!g.hosted.iter().any(|p| p.uid == held));
}

#[test]
fn a_reserved_program_quotes_its_split_after_the_grip_cost_and_resumes_recycling() {
    use crate::runner::Choice::Pass;

    let mut g = table();
    let bank = loaded(&mut g, "paladin_poemu", 1);
    let source = put(&mut g, "gachapon");
    put(&mut g, "patchwork");
    for _ in 0..2 {
        let filler = g.create_copy(crate::id("sure_gamble").unwrap()).unwrap();
        g.runner.deck.push(filler);
    }
    let sacrifice = g.runner.hand[0].uid;
    g.runner.deck[0].id = crate::id("gordian_blade").unwrap();
    let program = g.runner.deck[0].uid;
    let pool = g.runner.credits;
    g.manual_funding[Runner as usize] = true;
    g.combined = true;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Select(program)).unwrap();
    assert!(g.funding.is_none());
    assert!(g.actions().contains(&Action::Runner(Pick(sacrifice))));
    for spend in [true, false] {
        let mut fork = restore(&g);
        fork.apply(Action::Runner(if spend { Pick(sacrifice) } else { Pass }))
            .unwrap();
        if !spend {
            let mut resumed = restore(&fork);
            let quote = resumed.funding.as_ref().unwrap();
            assert_eq!(quote.cost, 2);
            assert_eq!(quote.target(&resumed).unwrap().uid, program);
            assert_eq!(resumed.piece(program).unwrap().id.name(), "gordian_blade");
            assert!(!resumed.rig.iter().any(|p| p.uid == program));
            assert_eq!(resumed.runner.credits, pool);
            assert_eq!(resumed.piece(bank).unwrap().credits, 1);
            let mut duplicated = resumed.clone();
            let copy = duplicated.piece(program).unwrap().clone();
            duplicated.runner.resolving.push(copy);
            assert_eq!(validate_commitment(&duplicated), Err(INVALID));
            assert_eq!(duplicated.apply(Action::Funding(1)), Err(INVALID));
            assert_eq!(duplicated.runner.credits, pool);
            assert_eq!(duplicated.piece(bank).unwrap().credits, 1);
            resumed.apply(Action::Funding(1)).unwrap();
            fork = resumed;
        }
        assert!(fork.funding.is_none());
        assert_eq!(fork.piece(bank).unwrap().credits, i16::from(spend));
        assert_eq!(fork.runner.credits, pool - i16::from(!spend));
        assert_eq!(
            fork.runner.discard.iter().any(|p| p.uid == sacrifice),
            spend
        );
        assert_eq!(fork.rig.iter().filter(|p| p.uid == program).count(), 1);
        assert!(!fork.runner.resolving.iter().any(|p| p.uid == program));
        let unchosen = fork.runner.resolving[0].uid;
        assert!(fork.actions().contains(&Action::Select(unchosen)));
    }
}

fn taxed_install(print: &str) -> (Game, Uid, Uid) {
    let mut g = table();
    let bank = loaded(&mut g, "paladin_poemu", 1);
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = crate::id("reboot_oddly_specific_horoscope").unwrap();
    let card = &mut g.runner.hand[0];
    card.id = crate::id(print).unwrap();
    let uid = card.uid;
    g.named_cards.push((agenda.uid, card.id));
    g.corp.scored.push(agenda);
    g.manual_funding[Runner as usize] = true;
    (g, uid, bank)
}

fn start_install(g: &mut Game, target: Uid) {
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { uid, .. } if *uid == target))
        .unwrap();
    g.apply(action).unwrap();
}

#[test]
fn taxed_install_can_use_sacrifice_income_but_must_wait_for_it() {
    let (mut g, uid, bank) = taxed_install("reboot_p3tri");
    put(&mut g, "patchwork");
    g.runner.credits = 0;
    let sacrifice = hand_card(&mut g, 1, crate::id("strike_fund").unwrap()).uid;
    // A two-credit reduction covers the hardware. One restricted credit
    // and two credits of optional income can pay the three-credit tax.
    start_install(&mut g, uid);
    assert!(!g.actions().contains(&Action::Runner(runner::Choice::Pass)));
    g.apply(Action::Runner(Pick(sacrifice))).unwrap();
    for accept in [false, true] {
        let mut fork = restore(&g);
        fork.apply(Action::Runner(runner::Choice::Confirm(accept)))
            .unwrap();
        assert_eq!(fork.runner.credits, 0);
        assert_eq!(fork.runner.clicks, 3);
        assert_eq!(fork.piece(bank).unwrap().credits, i16::from(!accept));
        assert_eq!(fork.rig.iter().any(|p| p.uid == uid), accept);
        assert_eq!(fork.runner.hand.iter().any(|p| p.uid == uid), !accept);
        assert_eq!(
            fork.runner
                .discard
                .iter()
                .filter(|p| p.uid == sacrifice)
                .count(),
            1
        );
    }
}

#[test]
fn the_hand_threshold_excludes_credits_on_a_program_that_has_to_leave() {
    let (mut g, uid, _) = taxed_install("gordian_blade");
    loaded(&mut g, "sahasrara", 2);
    g.runner.credits = 4;
    let offered = |g: &Game| {
        g.actions()
            .iter()
            .any(|a| matches!(a, Action::Install { uid: card, cost: 7, .. } if *card == uid))
    };
    let blocker = |g: &Game| g.hand_quote(g.piece(uid).unwrap()).blocker;
    assert!(offered(&g));
    assert!(blocker(&g).is_none());
    runner::memory::reduce(&mut g, 3, 0, 0, 0);
    let mut g = restore(&g);
    assert!(!offered(&g));
    assert_eq!(
        blocker(&g),
        Some(crate::play::HandBlock::Credits {
            required: 7,
            available: 5
        })
    );
    g.runner.credits = 6;
    assert!(offered(&g));
    assert!(blocker(&g).is_none());
}

#[test]
fn taxed_install_counts_only_payers_that_fit_alongside_the_new_program() {
    let (mut g, uid, bank) = taxed_install("hyperdriver");
    g.piece_mut(bank).unwrap().credits = 0;
    put(&mut g, "patchwork");
    loaded(&mut g, "cezve", 1);
    // Patchwork grants one extra MU. Start at four including that bonus.
    runner::memory::reduce(&mut g, 1, 0, 0, 0);
    hand_card(&mut g, 1, crate::id("strike_fund").unwrap());
    let card = g.take(uid).unwrap();
    g.runner.deck.insert(0, card);
    g.apply(Action::Run("rd".into())).unwrap();
    g.runner.credits = 0;
    // Strike Fund pays two of the three mandatory credits. With four
    // memory units Cezve can stay installed to pay the last one.
    assert!(runner::can_install_revealed_top(&g, uid));
    runner::memory::reduce(&mut g, 1, 0, 0, 0);
    assert!(!runner::can_install_revealed_top(&g, uid));
    g.piece_mut(bank).unwrap().credits = 1;
    assert!(runner::can_install_revealed_top(&g, uid));
}

#[test]
fn taxed_install_cannot_stack_virus_and_grip_discounts_against_the_tax() {
    let (mut g, uid, _) = taxed_install("reboot_p3tri");
    put(&mut g, "patchwork");
    let ice = put(&mut g, "wall_of_static");
    g.piece_mut(ice).unwrap().virus = 1;
    g.runner.credits = 1;
    let quote = g.hand_quote(g.piece(uid).unwrap());
    assert_eq!(quote.cost, Some(3));
    assert_eq!(
        quote.blocker,
        Some(crate::play::HandBlock::Credits {
            required: 3,
            available: 2
        })
    );
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Action::Install { uid: target, .. } if *target == uid))
    );
    g.runner.credits = 2;
    assert!(g.hand_quote(g.piece(uid).unwrap()).blocker.is_none());
    start_install(&mut g, uid);
    g.apply(Action::Runner(runner::Choice::Pass)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Runner(Pick(ice))]);
    g.apply(Action::Runner(Pick(ice))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == uid));
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(ice).unwrap().virus, 0);
}

#[test]
fn taxed_install_reserves_the_activation_credit_before_the_discount() {
    let (mut g, uid, bank) = taxed_install("reboot_p3tri");
    let cafe = put(&mut g, "paules_cafe");
    put(&mut g, "kati_jones");
    put(&mut g, "patchwork");
    let sacrifice = g.runner.hand[1].uid;
    let card = g.take(uid).unwrap();
    g.host_card(card, cafe, true).unwrap();
    let offered = |g: &Game| {
        runner::holding::install_offers(g, g.piece(cafe).unwrap(), 1)
            .find_map(|(p, price)| (p.uid == uid).then_some(price))
    };
    // A unique Connection reduces the ordinary price to one. Patchwork
    // can waive that last credit but cannot offset the earlier activation.
    g.runner.credits = 2;
    assert_eq!(offered(&g), None);
    g.runner.credits = 3;
    assert_eq!(offered(&g), Some(4));
    g.phase = crate::Phase::Response;
    g.apply(Action::Ability {
        uid: cafe,
        index: 1,
    })
    .unwrap();
    if g.actions().contains(&Action::Runner(Pick(uid))) {
        g.apply(Action::Runner(Pick(uid))).unwrap();
    }
    assert_eq!(g.runner.credits, 2);
    assert_eq!(g.piece(bank).unwrap().credits, 1);
    assert!(!g.actions().contains(&Action::Runner(runner::Choice::Pass)));
    let mut g = restore(&g);
    g.apply(Action::Runner(Pick(sacrifice))).unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert!(g.rig.iter().any(|p| p.uid == uid && p.host.is_none()));
}

#[test]
fn automatic_and_restored_splits_follow_the_same_sacrifice_without_replaying_it() {
    let mut g = table();
    let bank = loaded(&mut g, "paladin_poemu", 1);
    put(&mut g, "patchwork");
    for card in &mut g.runner.hand[..2] {
        card.id = crate::id("gordian_blade").unwrap();
    }
    let target = g.runner.hand[0].uid;
    let sacrifice = g.runner.hand[1].uid;
    let pool = g.runner.credits;
    start_install(&mut g, target);
    let paid = compare_payment(g, Action::Runner(Pick(sacrifice)), &[1, 1]);
    assert_eq!(paid.runner.credits, pool - 1);
    assert_eq!(paid.piece(bank).unwrap().credits, 0);
    assert_eq!(paid.rig.iter().filter(|p| p.uid == target).count(), 1);
    assert_eq!(
        paid.runner
            .discard
            .iter()
            .filter(|p| p.uid == sacrifice)
            .count(),
        1
    );
}

#[test]
fn a_virus_discount_precedes_the_taxed_split_even_when_declined() {
    let (mut g, uid, bank) = taxed_install("reboot_p3tri");
    let ice = put(&mut g, "wall_of_static");
    g.piece_mut(ice).unwrap().virus = 1;
    let pool = g.runner.credits;
    start_install(&mut g, uid);
    assert!(g.funding.is_none());
    for spend in [true, false] {
        let mut fork = restore(&g);
        fork.apply(Action::Runner(if spend {
            Pick(ice)
        } else {
            runner::Choice::Pass
        }))
        .unwrap();
        let mut resumed = restore(&fork);
        let expected = if spend { 3 } else { 5 };
        assert_eq!(resumed.funding.as_ref().unwrap().cost, expected);
        assert_eq!(resumed.funded_placement().unwrap().incoming.uid, uid);
        resumed.begin_recording();
        resumed.apply(Action::Funding(1)).unwrap();
        let own = resumed
            .activity()
            .modifiers
            .iter()
            .filter(|m| {
                matches!(m,
                    crate::ModifierChange::Price { base:2, paid, source: Some(card), amount:-2, .. }
                        if *paid == expected && card.uid == uid
                )
            })
            .count();
        assert_eq!(own, usize::from(spend));
        assert_eq!(resumed.piece(bank).unwrap().credits, 0);
        assert_eq!(resumed.piece(ice).unwrap().virus, i16::from(!spend));
        assert_eq!(resumed.runner.credits, pool - expected + 1);
        assert_eq!(resumed.rig.iter().filter(|p| p.uid == uid).count(), 1);
    }
}

#[test]
fn x_is_selected_before_funding_the_total_including_a_mandatory_tax() {
    let (mut g, uid, bank) = taxed_install("angel_arena");
    let pool = g.runner.credits;
    start_install(&mut g, uid);
    assert!(g.funding.is_none());
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Amount(2))).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.funding.as_ref().unwrap().cost, 5);
    assert_eq!(g.funded_placement().unwrap().incoming.uid, uid);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.runner.credits, pool - 4);
    assert_eq!(g.piece(bank).unwrap().credits, 0);
    assert_eq!(g.piece(uid).unwrap().power, 2);
}

#[test]
fn a_discount_can_pay_for_x_but_not_for_additional_install_costs() {
    let (mut g, uid, bank) = taxed_install("angel_arena");
    let patchwork = put(&mut g, "patchwork");
    let sacrifice = g.runner.hand[1].uid;
    g.runner.credits = 4;
    start_install(&mut g, uid);
    g.apply(Action::Runner(Pick(sacrifice))).unwrap();
    let g = restore(&g);
    let amount = |n| Action::Runner(runner::Choice::Amount(n));
    assert!(g.actions().contains(&amount(4)));
    assert!(!g.actions().contains(&amount(5)));
    for (x, fee) in [(0, 3), (1, 3), (2, 3), (3, 4)] {
        let mut fork = g.clone();
        fork.apply(amount(x)).unwrap();
        let mut paid = restore(&fork);
        assert_eq!(paid.funding.as_ref().unwrap().cost, fee);
        paid.begin_recording();
        paid.apply(Action::Funding(1)).unwrap();
        let applied = paid
            .activity()
            .modifiers
            .iter()
            .filter_map(|m| match m {
                crate::ModifierChange::Price {
                    base,
                    paid,
                    source: Some(s),
                    amount,
                    ..
                } => {
                    assert_eq!((*base, *paid), (x, fee));
                    Some((s.print, s.uid, *amount))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let agenda = &paid.corp.scored[0];
        let mut expected = vec![(agenda.id, agenda.uid, 3)];
        if x != 0 {
            expected.push((crate::id("patchwork").unwrap(), patchwork, -x.min(2)));
        }
        assert_eq!(applied, expected);
        assert_eq!(paid.runner.credits, 5 - fee);
        assert_eq!(paid.piece(bank).unwrap().credits, 0);
        assert_eq!(
            paid.runner
                .discard
                .iter()
                .filter(|p| p.uid == sacrifice)
                .count(),
            1
        );
        if x == 0 {
            assert!(paid.runner.discard.iter().any(|p| p.uid == uid));
        } else {
            assert_eq!(paid.piece(uid).unwrap().power, x);
        }
    }
}

fn replace_for_install(skorpios: bool, keep_another: bool) -> (Game, Uid, Uid, Uid) {
    let mut g = table();
    if skorpios {
        g.corp.identity.id = crate::id("skorpios_defense_systems_persuasive_power").unwrap();
    }
    if keep_another {
        put(&mut g, "buzzsaw");
    }
    let old = put(&mut g, "gourmand");
    let bank = loaded(&mut g, "paladin_poemu", 1);
    g.manual_funding[Runner as usize] = true;
    g.runner.hand[0].id = crate::id("rising_tide").unwrap();
    let uid = g.runner.hand[0].uid;
    g.apply(Action::Install {
        uid,
        server: None,
        cost: 1,
    })
    .unwrap();
    (g, old, bank, uid)
}

#[test]
fn replacing_programs_commits_the_trash_before_offering_payment_once() {
    for bundle in [false, true] {
        let (mut g, old, bank, uid) = replace_for_install(false, true);
        let pool = g.runner.credits;
        let first = Action::Runner(runner::Choice::Replace(old));
        if bundle {
            g.apply_install_plan(first, vec![old]).unwrap();
        } else {
            g.apply(first).unwrap();
            g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
        }
        assert!(g.runner.discard.iter().any(|p| p.uid == old));
        assert!(g.rig.iter().all(|p| p.uid != old && p.uid != uid));
        assert_eq!(g.piece(bank).unwrap().credits, 1);
        assert_eq!(g.runner.credits, pool);
        assert_eq!(g.funding.as_ref().unwrap().cost, 1);
        for chosen in [0, 1] {
            let mut fork = restore(&g);
            fork.apply(Action::Funding(chosen)).unwrap();
            let settled = restore(&fork);
            assert!(settled.funding.is_none() && settled.runner_pending.is_none());
            assert_eq!(settled.piece(bank).unwrap().credits, 1 - chosen);
            assert_eq!(settled.runner.credits, pool - 1 + chosen);
            assert_eq!(settled.rig.iter().filter(|p| p.uid == uid).count(), 1);
            assert_eq!(
                settled
                    .runner
                    .discard
                    .iter()
                    .filter(|p| p.uid == old)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn a_trash_destination_interrupts_the_install_before_the_runner_assigns_funding() {
    let (mut g, old, bank, uid) = replace_for_install(true, false);
    let pool = g.runner.credits;
    g.apply(Action::Runner(runner::Choice::Replace(old)))
        .unwrap();
    assert_eq!(g.side, Corp);
    assert!(g.funding.is_none());
    for answer in [Action::Select(old), Action::Answer(false)] {
        let mut fork = restore(&g);
        let remove = matches!(answer, Action::Select(_));
        fork.apply(answer).unwrap();
        assert_eq!(fork.side, Runner);
        assert_eq!(fork.runner.removed.iter().any(|p| p.uid == old), remove);
        assert_eq!(fork.piece(bank).unwrap().credits, 1);
        assert_eq!(fork.runner.credits, pool);
        assert_eq!(fork.funding.as_ref().unwrap().cost, 1);
        let mut paid = restore(&fork);
        paid.apply(Action::Funding(1)).unwrap();
        assert_eq!(paid.piece(bank).unwrap().credits, 0);
        assert_eq!(paid.runner.credits, pool);
        assert_eq!(paid.rig.iter().filter(|p| p.uid == uid).count(), 1);
        assert!(paid.funding.is_none());
    }
}

#[test]
fn a_reserved_install_split_survives_the_replacement_prompt_without_retargeting() {
    use crate::effects::Task;
    let (mut g, old, bank, uid) = replace_for_install(true, false);
    let pool = g.runner.credits;
    // Older saves could already be allocating credits at this point.
    // Recreate that open question and preserve the accepted split.
    let action = Action::Runner(runner::Choice::Replace(old));
    let (purpose, cost) = quote(&g, &action).unwrap().full();
    assert!(review(&mut g, purpose, cost, Some(&action)).unwrap());
    // A fully allocated split can wait in the replacement queue as a
    // debit. An open question still needs its original install command.
    let mut wrong = g.clone();
    wrong.funding.as_mut().unwrap().resume = Resume::Debit;
    assert_eq!(validate_commitment(&wrong), Err(INVALID));
    assert_eq!(wrong.apply(Action::Funding(1)), Err(INVALID));
    assert_eq!(wrong.piece(bank).unwrap().credits, 1);
    let mut g = restore(&g);
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(g.side, Corp);
    assert_eq!(g.piece(bank).unwrap().credits, 1);
    assert_eq!(g.runner.credits, pool);
    validate_commitment(&g).unwrap();

    let mut doubled = g.clone();
    doubled.runner.resolving.push(g.piece(uid).unwrap().clone());
    assert_eq!(validate_commitment(&doubled), Err(INVALID));
    assert_eq!(
        doubled.bind("production-rules", ["starter"; 2]),
        Err(INVALID)
    );

    let reject = |edit: fn(&mut Pending)| {
        let mut stale = g.clone();
        let Some(Task::AfterProgramTrash {
            funding: Some(split),
            ..
        }) = stale.queue.last_mut()
        else {
            panic!("Missing reserved install split")
        };
        edit(split);
        assert_eq!(validate_commitment(&stale), Err(INVALID));
        assert_eq!(stale.bind("production-rules", ["starter"; 2]), Err(INVALID));
        assert_eq!(stale.piece(bank).unwrap().credits, 1);
        assert_eq!(stale.runner.credits, pool);
        assert!(stale.runner.removed.is_empty());
    };
    reject(|p| p.sources[0].source = Source::Pool);
    reject(|p| p.purpose = Purpose::Ordinary);
    reject(|p| p.assigned.clear());
    reject(|p| p.assigned.fill(0));
    reject(|p| {
        p.cost = 2;
        p.assigned.fill(1);
    });
    for answer in [Action::Select(old), Action::Answer(false)] {
        let mut fork = restore(&g);
        fork.apply(answer).unwrap();
        let settled = restore(&fork);
        assert_eq!(settled.piece(bank).unwrap().credits, 0);
        assert_eq!(settled.runner.credits, pool);
        assert_eq!(settled.rig.iter().filter(|p| p.uid == uid).count(), 1);
    }
}

#[test]
fn strongbox_and_heinlein_grid_let_the_runner_pay_for_napd_before_losing_the_pool() {
    let mut g = table();
    put(&mut g, "strongbox");
    put(&mut g, "heinlein_grid");
    for p in &mut g.corp.hand {
        p.id = crate::id("napd_contract").unwrap();
    }
    g.runner.credits = 5;
    g.bad_pub = 1;
    g.apply(Action::Run("hq".into())).unwrap();
    let central = Action::Encounter(Choice::Central);
    for _ in 0..32 {
        if g.actions().contains(&central) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(central).unwrap();
    let agenda = g.accessed_card().unwrap();
    let quote = g.steal_quote(g.piece(agenda).unwrap());
    assert_eq!(
        (quote.due.fee(), quote.due.clicks(), quote.available),
        (4, 1, 6)
    );
    let steal = Action::Encounter(Choice::Steal);
    assert!(g.actions().contains(&steal));

    // Compare automatic funding with a saved split using one bad publicity credit.
    let paid = compare_payment(g, steal, &[1, 3]);
    let debits = payments(&paid)
        .into_iter()
        .map(|(_, tx)| (tx.pool, tx.delta))
        .collect::<Vec<_>>();
    assert_eq!(debits, [(crate::Pool::Run, -1), (crate::Pool::Credits, -3)]);
    assert_eq!((paid.runner.clicks, paid.runner.credits), (2, 0));
    assert_eq!(
        paid.activity()
            .events
            .iter()
            .filter(|e| matches!(
                e.fact,
                crate::Occurrence::Clicks {
                    side: Runner,
                    amount: -1,
                    spent: true
                }
            ))
            .count(),
        1
    );
    assert_eq!(paid.runner.points, 2);
    assert_eq!(paid.runner.scored[0].uid, agenda);
}

#[test]
fn the_click_loss_and_its_credit_penalty_wait_for_the_last_steal_debit() {
    let mut g = table();
    let grid = put(&mut g, "heinlein_grid");
    g.corp.identity.id = crate::id("thule_subsea_safety_below").unwrap();
    for p in &mut g.corp.hand {
        p.id = crate::id("greenmail").unwrap();
    }
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.funding.is_some() {
            break;
        }
        let menu = g.actions();
        let step = [
            Action::Encounter(Choice::Root(grid)),
            Action::Encounter(Choice::Steal),
            Action::Answer(true),
            Action::Encounter(Choice::Leave),
            Action::Continue,
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .or_else(|| (menu.len() == 1).then(|| menu[0].clone()))
        .unwrap_or_else(|| panic!("{menu:?}"));
        g.apply(step).unwrap();
    }
    assert_eq!(g.funding.as_ref().unwrap().cost, 2);
    let restored = restore(&g);
    let settle = |mut g: Game| {
        assert_eq!(g.runner.clicks, 3);
        g.begin_recording();
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(
            (g.runner.clicks, g.runner.credits, g.runner.core),
            (2, 0, 0)
        );
        serde_json::to_vec(&g.activity().events).unwrap()
    };
    assert_eq!(settle(g), settle(restored));
}

#[test]
fn a_runner_search_never_pays_gamenet_and_tracks_the_original_copies_on_both_forks() {
    let initial = search(true, true);
    let ids = [initial.rig[0].uid, initial.rig[1].uid];
    let board = |g: &Game| view::view(g, Runner, &g.actions())["funding"].clone();
    let mut reordered = initial.clone();
    reordered.rig.swap(0, 1);
    let mut reordered = restore(&reordered);
    assert_eq!(board(&reordered), board(&initial));
    reordered.apply(Action::Funding(1)).unwrap();
    for first in [0, 1] {
        let mut branch = initial.clone();
        branch.apply(Action::Funding(first)).unwrap();
        assert_eq!(branch.corp.credits, 8);
        if first == 1 {
            assert_eq!(board(&branch), board(&reordered));
        }
        let quote = board(&branch);
        let menu = branch.actions();
        branch.rig.swap(0, 1);
        for second in [0, 1] {
            let mut g = restore(&branch);
            assert_eq!(g.actions(), menu);
            assert_eq!(board(&g), quote);
            assert!(view::view(&g, Corp, &[])["funding"].is_null());
            let pending = g.funding.as_ref().unwrap();
            assert_eq!(pending.assigned, [first]);
            assert_eq!(
                pending.sources.iter().map(|a| a.source).collect::<Vec<_>>(),
                [Source::Card(ids[0]), Source::Card(ids[1]), Source::Pool]
            );
            assert_eq!(g.runner.credits, 3);
            assert_eq!(ids.map(|id| g.piece(id).unwrap().credits), [1, 1]);
            g.apply(Action::Funding(second)).unwrap();
            assert_eq!(
                ids.map(|id| g.piece(id).unwrap().credits),
                [1 - first, 1 - second]
            );
            g.rig.swap(0, 1);
            assert_search(&restore(&g), first, second);
        }
    }
}

#[test]
fn a_bad_credit_quote_cannot_resume_live_or_commit_even_one_debit() {
    let mut g = search(true, false);
    let target = g.rig[2].uid;
    g.apply(Action::Funding(0)).unwrap();
    let original = g.funding.as_ref().unwrap();
    let formats = [g.formats[0].as_str(), g.formats[1].as_str()];
    for fault in [
        "missing",
        "duplicate",
        "ineligible",
        "order",
        "overdraw",
        "negative",
        "settled",
        "excess",
        "bid",
        "cause",
        "balance",
    ] {
        let mut invalid = g.clone();
        let p = invalid.funding.as_mut().unwrap();
        match fault {
            "missing" => {
                p.sources.remove(1);
            }
            "duplicate" => p.sources[1] = original.sources[0],
            "ineligible" => p.sources[1].source = Source::Card(target),
            "order" => p.sources.swap(1, 2),
            "overdraw" => p.assigned[0] = 2,
            "negative" => p.assigned[0] = -1,
            "settled" => p.assigned = vec![1, 1, 0],
            "excess" => p.assigned = vec![0; 4],
            "bid" => p.paid_corp_bid = Some(1),
            "cause" => p.purpose = Purpose::Trash,
            "balance" => invalid.rig[1].credits += 1,
            _ => unreachable!(),
        }
        let before = serde_json::to_vec(&invalid).unwrap();
        assert!(validate_commitment(&invalid).is_err(), "saved {fault}");
        invalid.bind_recording("production-rules", formats).unwrap();
        assert!(
            invalid.bind("production-rules", formats).is_err(),
            "{fault}"
        );
        assert_eq!(serde_json::to_vec(&invalid).unwrap(), before, "{fault}");
    }
    g.rig[1].credits += 1;
    let before = serde_json::to_vec(&g).unwrap();
    assert!(g.apply(Action::Funding(0)).is_err());
    assert_eq!(serde_json::to_vec(&g).unwrap(), before);
}

#[test]
fn a_mid_run_search_can_save_stealth_for_the_incoming_breaker_after_each_resume() {
    let mut g = table();
    g.runner_state.review_programs = true;
    let mantle = loaded(&mut g, "mantle", 1);
    let code = put(&mut g, "self_modifying_code");
    let console = loaded(&mut g, "methuselah", 2);
    let found = g.runner.deck[0].uid;
    g.runner.deck[0].id = crate::id("afterimage").unwrap();
    g.runner.credits = 8;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    let search = g.funding.as_ref().unwrap();
    assert_eq!(search.suggested(&g), [0, 0, 2]);
    g.apply(Action::Funding(0)).unwrap();
    let advised = &g.funding.as_ref().unwrap();
    assert_eq!(advised.assigned, [0]);
    assert_eq!(advised.suggested(&g), [0, 2]);
    let mut alternate = restore(&g);
    assert_eq!(
        view::view(&alternate, Runner, &alternate.actions())["funding"],
        view::view(&g, Runner, &g.actions())["funding"]
    );
    alternate.apply(Action::Funding(1)).unwrap();
    assert_eq!(
        (
            alternate.piece(mantle).unwrap().credits,
            alternate.piece(console).unwrap().credits,
            alternate.runner.credits
        ),
        (1, 1, 7)
    );
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.runner.credits, 6);
    g.apply(Action::Runner(Pick(found))).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(crate::runner::Choice::Keep))
        .unwrap();
    let pending = g.funding.as_ref().unwrap();
    assert_eq!(pending.cost, 4);
    assert_eq!(pending.suggested(&g)[0], 0);
    assert_eq!(
        pending.sources.iter().map(|p| p.source).collect::<Vec<_>>(),
        [Source::Card(console), Source::Pool]
    );
    assert!(view::view(&g, Corp, &[])["funding"].is_null());
    let before = view::view(&g, Runner, &g.actions());
    for spend in [0, 1, 2] {
        let mut next = restore(&g);
        assert_eq!(
            view::view(&next, Runner, &next.actions())["funding"],
            before["funding"]
        );
        next.apply(Action::Funding(spend)).unwrap();
        let paid = restore(&next);
        assert!(paid.rig.iter().any(|p| p.uid == found));
        assert_eq!(paid.runner.credits, 2 + spend);
        assert_eq!(paid.piece(mantle).unwrap().credits, 1);
        assert_eq!(stealth(&paid, found), 3 - spend);
    }
}

#[test]
fn a_resumed_window_can_review_the_next_search_without_reopening_a_paid_one() {
    let mut window = table();
    window.runner.credits = 3;
    let first = loaded(&mut window, "mantle", 1);
    let second = loaded(&mut window, "mantle", 1);
    let code = put(&mut window, "self_modifying_code");
    let bank = loaded(&mut window, "paladin_poemu", 1);
    let found = window.runner.deck[0].uid;
    window.runner.deck[0].id = crate::id("mantle").unwrap();
    window.phase = crate::Phase::Response;
    let activate = Action::Ability {
        uid: code,
        index: 0,
    };
    let mut fresh = restore(&window);
    fresh.manual_funding[Runner as usize] = true;
    fresh.apply(activate.clone()).unwrap();
    assert_eq!(fresh.funding.as_ref().unwrap().cost, 2);
    fresh.apply(Action::Funding(0)).unwrap();
    let mut fresh = restore(&fresh);
    fresh.apply(Action::Funding(0)).unwrap();
    assert_eq!(fresh.runner.credits, 1);
    assert_eq!(
        [first, second].map(|u| fresh.piece(u).unwrap().credits),
        [1, 1]
    );

    window.manual_funding[Runner as usize] = false;
    window.apply(activate).unwrap();
    let mut paid = restore(&window);
    paid.runner_state.review_programs = true;
    assert!(paid.funding.is_none());
    assert_eq!(paid.runner.credits, 3);
    assert_eq!(
        [first, second].map(|u| paid.piece(u).unwrap().credits),
        [0, 0]
    );
    paid.apply(Action::Runner(Pick(found))).unwrap();
    let mut next = restore(&paid);
    next.apply(Action::Runner(crate::runner::Choice::Keep))
        .unwrap();
    assert_eq!(
        [first, second, bank, found].map(|id| next.piece(id).unwrap().credits),
        [0, 0, 0, 1]
    );
    assert_eq!(next.runner.credits, 3);
}

#[test]
fn an_ability_payment_cannot_claim_a_corp_cause_or_turn_into_a_steal() {
    let mut g = search(true, true);
    g.apply(Action::Funding(1)).unwrap();
    let funding = g.funding.as_ref().unwrap();
    let code = g.rig[2].uid;
    assert_eq!(funding.purpose, Purpose::Ability(code));
    assert_eq!(funding.cost, 2);
    assert_eq!(
        funding.committed_action(),
        Some(&Action::Ability {
            uid: code,
            index: 0
        })
    );
    assert_eq!(funding.target(&g).unwrap().uid, code);
    assert!(!funding.is_steal());
    let encoded = serde_json::to_value(funding).unwrap();
    // These former flags have no authority. Unknown extensions are
    // tolerated, but only the bound activation decides who paid for what.
    for (name, value) in [
        ("causedBy", serde_json::json!("corp")),
        ("stealFee", serde_json::json!(true)),
    ] {
        assert!(encoded.get(name).is_none());
        let mut position = g.clone();
        let mut modified = encoded.clone();
        modified[name] = value;
        position.funding = Some(serde_json::from_value(modified).unwrap());
        validate_commitment(&position).unwrap();
        let mut resumed = restore(&position);
        assert!(!resumed.funding.as_ref().unwrap().is_steal());
        resumed.apply(Action::Funding(1)).unwrap();
        assert_eq!(resumed.corp.credits, 8);
        assert_search(&resumed, 1, 1);
    }
    for action in [
        Action::Encounter(crate::run::Choice::Steal),
        Action::Ability {
            uid: g.corp.identity.uid,
            index: 0,
        },
    ] {
        let mut forged = g.clone();
        forged.funding.as_mut().unwrap().resume = Resume::Action(action);
        assert!(validate_commitment(&forged).is_err());
        let formats = [g.formats[0].as_str(), g.formats[1].as_str()];
        assert!(forged.bind("production-rules", formats).is_err());
        assert!(forged.apply(Action::Funding(1)).is_err());
        assert_eq!((forged.corp.credits, forged.runner.credits), (8, 3));
    }
}
