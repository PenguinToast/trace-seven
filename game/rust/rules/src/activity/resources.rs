use super::*;
use crate::{
    Action, Event,
    Side::{Corp, Runner},
    id,
    test_support::{install, restore, table},
};

#[test]
fn a_reveal_pays_the_acting_corp_once_even_when_the_stack_belongs_to_the_runner() {
    for recording in [false, true] {
        let mut g = table();
        g.corp.identity.id = id("hyoubu_institute_absolute_clarity").unwrap();
        let source = install(&mut g, "loot_box");
        let before = g.corp.credits;
        if recording {
            g.begin_recording();
        }
        g.start_card(source);
        g.reveal_group(Corp, Vec::new(), None, false);
        g.reveal_top(Runner, Corp, 1);
        assert_eq!(g.corp.credits, before);
        g.reveal_top(Corp, Runner, 3);
        let next = g.corp_reveal(g.corp.deck[0].id, Some(Location::Deck));
        assert_eq!(g.corp.credits, before + 1);
        if recording {
            let events = &g.activity().events;
            let reveal = events
                .iter()
                .find(|e| {
                    matches!(
                        &e.fact,
                        Occurrence::Reveal { side: Corp, ids, .. } if ids.len() == 3
                    )
                })
                .unwrap();
            let reward = events
                .iter()
                .find(|e| matches!(e.fact, Occurrence::Credits(_)))
                .unwrap();
            assert_eq!(reward.parent, Some(reveal.id));
            assert_eq!(
                reward.origin.cause.source().unwrap().uid,
                g.corp.identity.uid
            );
            assert_eq!(next.unwrap().origin, reveal.origin);
        }
    }
}

#[test]
fn leaving_play_retires_the_old_bank_without_exposing_its_private_slot() {
    for public in [true, false] {
        let mut g = table();
        let uid = install(&mut g, "sealed_vault");
        let card = g.piece_mut(uid).unwrap();
        card.credits = 4;
        card.rezzed = public;
        let old = Source::from(&*card);
        let before = g.corp.credits;
        let mut g = restore(&g);
        g.begin_recording();
        g.return_to_hand(uid).unwrap();
        let returned = g.corp.hand.iter().find(|p| p.uid == uid).unwrap();
        assert_eq!(returned.credits, 0);
        assert_eq!(g.corp.credits, before);
        let purpose = if public {
            CounterPurpose::RetiredBalance
        } else {
            CounterPurpose::PrivateBalance
        };
        let mut changes = g
            .activity()
            .events
            .iter()
            .filter_map(|entry| match entry.fact {
                Occurrence::Counter {
                    card,
                    kind: CounterKind::Credits,
                    delta,
                    remaining,
                    purpose,
                } => Some((card, delta, remaining, purpose)),
                _ => None,
            });
        assert_eq!(changes.next(), Some((old, -4, 0, Some(purpose))));
        assert!(changes.next().is_none());
    }
}

#[test]
fn a_deposit_and_its_payout_identify_the_exact_bank_and_debit() {
    let mut g = table();
    let bank = install(&mut g, "sealed_vault");
    let card = Source::from(g.piece(bank).unwrap());
    g.begin_recording();
    g.start_card(bank);
    g.deposit_from_pool(Corp, bank, 3).unwrap();
    let payout = g.collect_credits(Corp, bank, 2).unwrap().unwrap();
    let events = &g.activity().events;
    let debit = events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Credits(t) if t.is_payment()))
        .unwrap();
    let stored = events.iter().find_map(|e| match e.fact {
        Occurrence::Counter {
            card,
            kind: CounterKind::Credits,
            delta,
            remaining,
            ..
        } => Some((e.parent, card, delta, remaining)),
        _ => None,
    });
    assert_eq!(stored, Some((Some(debit.id), card, 3, 3)));
    let payment = events.iter().find(|e| e.id == payout.id).unwrap();
    assert!(matches!(
        payment.fact,
        Occurrence::Credits(Transaction {
            pool: Pool::Payout { card: bank, remaining: 1 },
            delta: 2,
            ..
        }) if bank == card
    ));
    assert_eq!(g.piece(bank).unwrap().credits, 1);
}

#[test]
fn a_transfer_preserves_the_actual_loss_across_tag_prevention_and_restore() {
    for balance in [0, 2] {
        let mut g = table();
        install(&mut g, "decoy");
        g.runner.hand[0].id = id("transfer_of_wealth").unwrap();
        let source = g.runner.hand[0].uid;
        g.corp.credits = balance;
        let before = g.runner.credits;
        g.begin_recording();
        g.start_card(source);
        g.trigger(source, Event::OwnTargetSuccessful).unwrap();
        g.settle().unwrap();
        assert_eq!((g.corp.credits, g.runner.credits), (0, before));
        assert!(g.actions().contains(&Action::Answer(true)));
        let loss = g.activity().events.iter().find_map(|event| {
            matches!(
                event.fact,
                Occurrence::Credits(Transaction { side: Corp, loss: true, delta, .. })
                    if delta == -balance
            )
            .then_some(event.id)
        });
        assert_eq!(loss.is_some(), balance > 0);
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.runner.tags, 0);
        assert_eq!(g.runner.credits, before + 2 * balance);
        let payouts: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event.fact,
                    Occurrence::Credits(Transaction { side: Runner, .. })
                )
            })
            .collect();
        assert_eq!(payouts.len(), usize::from(balance > 0));
        if let [payout] = payouts.as_slice() {
            assert_eq!(payout.parent, loss);
            assert_eq!(payout.origin.cause.source().unwrap().uid, source);
        }
    }
}

#[test]
fn pool_empty_and_demand_income_are_siblings_of_one_loss() {
    let mut g = table();
    g.corp.identity.id = id("gamenet_where_dreams_are_real").unwrap();
    let sol = install(&mut g, "order_of_sol");
    g.apply(Action::Run("rd".into())).unwrap();
    g.runner.credits = 1;
    g.begin_recording();
    assert_eq!(g.lose_to_corp(4), 1);
    let credits: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, Occurrence::Credits(_)))
        .collect();
    assert_eq!(credits.len(), 3);
    assert!(matches!(
        credits[0].fact,
        Occurrence::Credits(Transaction {
            delta: -1,
            loss: true,
            ..
        })
    ));
    for uid in [sol, g.corp.identity.uid] {
        assert!(
            credits
                .iter()
                .any(|entry| entry.parent == Some(credits[0].id)
                    && entry.origin.cause.source().is_some_and(|s| s.uid == uid))
        );
    }
}

#[test]
fn a_power_threshold_owns_both_the_self_trash_and_the_later_gain() {
    let mut g = table();
    let uid = install(&mut g, "environmental_testing");
    g.piece_mut(uid).unwrap().power = 3;
    let source = Source::from(g.piece(uid).unwrap());
    g.begin_recording();
    g.start_card(uid);
    g.add_power(uid, 1).unwrap();
    g.settle().unwrap();
    let events = &g.activity().events;
    let charge = events
        .iter()
        .find(|e| {
            matches!(
                e.fact,
                Occurrence::Counter {
                    card, kind: CounterKind::Power, remaining: 4, ..
                } if card == source
            )
        })
        .unwrap();
    let trash = events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Trash { card, .. } if card == source))
        .unwrap();
    let gain = events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Credits(Transaction { delta: 9, .. })))
        .unwrap();
    assert_eq!(trash.parent, Some(charge.id));
    assert_eq!(gain.parent, Some(charge.id));
    assert_eq!(gain.origin.cause.source(), Some(source));
    assert_eq!(gain.origin.invocation, trash.origin.invocation);
}

#[test]
fn a_click_refund_cites_the_installed_copy_and_actual_loss() {
    let mut g = table();
    let refund = install(&mut g, "adjusted_chronotype");
    let cause = install(&mut g, "eli_1_0");
    g.begin_recording();
    g.start_card(cause);
    g.lose_clicks(Runner, 2).unwrap();
    let clicks: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, Occurrence::Clicks { .. }))
        .collect();
    assert_eq!(clicks.len(), 2);
    assert_eq!(clicks[1].parent, Some(clicks[0].id));
    assert_eq!(clicks[0].origin.cause.source().unwrap().uid, cause);
    assert_eq!(clicks[1].origin.cause.source().unwrap().uid, refund);
    assert_eq!(g.runner.clicks, 3);
}
