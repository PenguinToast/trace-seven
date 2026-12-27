use super::*;
use crate::{Location, Occurrence};

#[test]
fn identical_private_draws_keep_their_physical_trigger_without_exposing_hand_slots() {
    let mut g = table();
    install(&mut g, "find_the_truth");
    let copies: Vec<_> = g.runner.deck[..3].iter().map(|p| p.uid).collect();
    g.draw(Runner, 3).unwrap();
    g.settle().unwrap();
    let menu = g.actions();
    assert_eq!(menu.len(), copies.len());
    let mut g = restore(&g);
    for (a, &uid) in menu.iter().zip(&copies) {
        assert_eq!(g.ordered_draw_card(Runner, a).unwrap().uid, uid);
        assert_eq!(g.ordered_draw_subject(a), Some(id("sure_gamble").unwrap()));
        assert!(g.ordered_draw_card(crate::Side::Corp, a).is_none());
        assert!(g.order_subject(a).is_none());
        assert!(crate::view::action(&g, a).get("triggerSubject").is_none());
    }
    g.apply(menu[1].clone()).unwrap();
    let g = restore(&g);
    assert!(g.ordered_draw_card(Runner, &menu[1]).is_none());
    for i in [0, 2] {
        assert_eq!(
            g.ordered_draw_card(Runner, &menu[i]).unwrap().uid,
            copies[i]
        );
    }
}

#[test]
fn a_run_with_an_empty_stack_resumes_without_an_invented_reveal_or_balance() {
    let mut g = table();
    g.runner.deck.clear();
    g.runner.credits = 0;
    g.begin_recording();
    let before = g.runner.hand.len();
    let event = play(&mut g, "concerto");
    assert_eq!(g.runner.hand.len(), before - 1);
    assert_eq!(g.piece(event).unwrap().credits, 0);
    assert!(!g.activity().events.iter().any(|e| matches!(
        e.fact,
        Occurrence::Reveal { .. } | Occurrence::ToHand { .. } | Occurrence::Counter { .. }
    )));
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Run("hq".into()))).unwrap();
    let run = g.run.as_ref().unwrap();
    assert_eq!(run.source, Some(event));
    assert_eq!(run.credits, 0);
}

#[test]
fn a_restored_install_uses_only_the_revealed_copy_and_preserves_the_decline_consequence() {
    for print in ["eureka", "reboot_eureka"] {
        let mut g = table();
        let program = id("cleaver").unwrap();
        g.runner.deck[0].id = program;
        g.runner.deck[1].id = program;
        g.runner.hand[1].id = program;
        let top = g.runner.deck[0].uid;
        let next = g.runner.deck[1].uid;
        let held = g.runner.hand[1].uid;
        g.begin_recording();
        play(&mut g, print);
        let balance = g.runner.credits;
        assert!(g.activity().events.iter().any(|e|
            matches!(&e.fact, Occurrence::Reveal {ids, by_source: true, ..} if ids == &[program])
        ));
        let select = Action::Runner(Choice::Pick(top));
        let pass = Action::Runner(Choice::Pass);
        let offered = g.actions();
        assert_eq!(offered.len(), 2);
        assert!(offered.contains(&select) && offered.contains(&pass));
        for action in [select, pass] {
            let mut saved = restore(&g);
            let install = matches!(action, Action::Runner(Choice::Pick(_)));
            saved.begin_recording();
            saved.apply(action).unwrap();
            assert_eq!(saved.runner.credits, balance);
            assert_eq!(saved.runner_state.install_discount(), 0);
            assert_eq!(saved.runner.deck[0].uid, next);
            assert!(saved.runner.hand.iter().any(|p| p.uid == held));
            assert_eq!(saved.rig.iter().any(|p| p.uid == top), install);
            assert_eq!(saved.runner.discard.iter().any(|p| p.uid == top), !install);
            assert!(
                !saved
                    .activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, Occurrence::Reveal { .. }))
            );
            assert!(saved.activity().events.iter().any(|e| match e.fact {
                Occurrence::Installed {
                    card,
                    from: Location::Deck,
                    ..
                } => install && card.uid == top,
                Occurrence::Trash {
                    card,
                    from: Location::Deck,
                    by: Some(Runner),
                    ..
                } => !install && card.uid == top,
                _ => false,
            }));
        }
    }
}

#[test]
fn the_uninstalled_copy_is_trashed_even_if_the_stack_has_no_legal_install() {
    let mut g = table();
    let top = g.runner.deck[0].uid;
    let next = g.runner.deck[1].uid;
    g.runner.deck[0].id = id("sure_gamble").unwrap();
    let held = g.runner.hand[1].uid;
    g.runner.hand[1].id = id("cleaver").unwrap();
    play(&mut g, "eureka");
    assert!(g.runner_pending.is_none());
    assert_eq!(g.runner.deck[0].uid, next);
    assert!(g.runner.discard.iter().any(|p| p.uid == top));
    assert!(g.runner.hand.iter().any(|p| p.uid == held));
    assert_eq!(g.runner_state.install_discount(), 0);
}

#[test]
fn only_directives_actually_lost_can_double_the_draw_after_an_interrupt() {
    let mut g = table();
    let protector = install(&mut g, "fall_guy");
    let directive = install(&mut g, "find_the_truth");
    let other = install(&mut g, "daily_casts");
    play(&mut g, "independent_thinking");
    let held = g.runner.hand.len();
    g.apply(Action::Select(directive)).unwrap();
    g.apply(Action::Select(other)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.hand.len(), held);
    for (saved, draw) in [(directive, 1), (other, 2)] {
        let mut g = restore(&g);
        g.apply(Action::Runner(Choice::Pick(saved))).unwrap();
        assert!(g.rig.iter().any(|p| p.uid == saved));
        assert!(g.runner.discard.iter().any(|p| p.uid == protector));
        assert_eq!(g.runner.hand.len(), held + draw);
    }
}
