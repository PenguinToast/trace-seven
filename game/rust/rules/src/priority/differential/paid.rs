//! Compare the actual priority boundaries, including stops the other player
//! would ordinarily never see. Each shortcut is expanded on the manual side.
use super::*;
use crate::{
    Server, Side, Uid,
    priority::{WINDOWS, policy_with_responder},
    run::Choice,
};

fn position() -> (Game, Uid) {
    let mut g = table();
    // Each seat has a live paid ability even outside the encounter.
    install(&mut g, "unity");
    install(&mut g, "spin_doctor");
    let mut remote = Server::new("remote1".into());
    remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
    g.servers.push(remote);
    g.corp.discard.extend(g.corp.hand.drain(..2));
    install(&mut g, "whitespace");
    let outer = install(&mut g, "whitespace");
    g.piece_mut(outer).unwrap().rezzed = false;
    g.runner.credits = 20;
    g.begin_recording();
    g.begin_turn(Runner).unwrap();
    (g, outer)
}

// Fork each paid decision to check real payment and target resolution, then
// leave both branches untouched for the subsequent priority passes.
fn exercise(a: &Game, b: &Game) {
    let paid = a
        .legal_actions()
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::Ability { .. } | Action::Encounter(Choice::Pump { .. })
            )
        })
        .unwrap_or_else(|| panic!("no paid offer for {:?} in {:?}", a.side, a.window()));
    let mut stale = paid.clone();
    match &mut stale {
        Action::Ability { index, .. } => *index = usize::MAX,
        Action::Encounter(Choice::Pump { cost, .. }) => *cost += 1,
        _ => unreachable!(),
    }
    let mut left = a.clone();
    let mut right = b.clone();
    assert_eq!(
        left.apply(stale.clone()).unwrap_err(),
        right.apply(stale).unwrap_err()
    );
    left.apply(paid.clone()).unwrap();
    right.apply(paid).unwrap();
    same_decision(&left, &right);
    if a.side == Runner {
        assert!(left.runner.credits < a.runner.credits);
    } else {
        assert!(
            left.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Select(_)))
        );
    }
}

fn compare_turn(windows: [bool; 2]) {
    let (mut manual, outer) = position();
    let mut other = manual.clone();
    preferences(&mut manual, [true; 2], [true; 2]);
    preferences(&mut other, windows, windows);
    let mode = |seat: Side| {
        if windows[seat as usize] {
            Mode::Always
        } else {
            Mode::Smart
        }
    };
    let mut seen = [[false; 2]; WINDOWS.len()];
    let opening_cursor = manual.random_index;
    let mut committed = 0;
    let mut passes = [0; 2];
    for _ in 0..64 {
        same_decision(&manual, &other);
        if manual.active == Corp {
            assert_eq!(manual.phase, Phase::Start);
            assert!(manual.random_index > opening_cursor);
            assert_eq!(manual.runner.credits, 20 - 6 + 3);
            assert!(manual.piece(outer).unwrap().rezzed);
            equivalent(&manual, &other, committed);
            for (window, seats) in WINDOWS.iter().zip(seen) {
                assert_eq!(seats, [true; 2], "missing priority at {window:?}");
            }
            for seat in [Corp, Runner] {
                assert_eq!(
                    passes[seat as usize] > 0,
                    !windows[seat as usize],
                    "{seat:?}"
                );
            }
            return;
        }
        if let Some(window) = manual.paid_window() {
            let i = WINDOWS.iter().position(|&w| w == window).unwrap();
            let first = &mut seen[i][manual.side as usize];
            if !*first {
                check_decision(&manual);
                exercise(&manual, &other);
                *first = true;
            }
        }
        let action = if let Some(rez) = manual
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == outer))
        {
            rez
        } else if manual.phase == Phase::Action {
            match manual.runner.clicks {
                4 => Action::Run("hq".into()),
                0 => Action::EndTurn,
                _ => Action::Credit,
            }
        } else if manual.access_decision() {
            Action::Encounter(Choice::Leave)
        } else {
            Action::Continue
        };
        let menu = other.actions();
        let decision =
            policy_with_responder(&other, &menu, mode(other.side), mode(other.side.other()));
        let queued = other.movement_queued(Runner);
        manual.apply(action.clone()).unwrap();
        if let Decision::Pass(i) = decision {
            assert_eq!(menu[i], action);
            passes[other.side as usize] += 1;
            other.apply_automatic(action).unwrap();
        } else {
            // Keep the two passes separate at a combined click preview so
            // the opponent's offer is also exercised.
            if queued {
                committed += 1;
            }
            other.apply(action).unwrap();
        }
        if queued {
            assert_eq!(manual.run.as_ref().unwrap().phase, run::Window::JackOut);
            manual.apply(Action::Continue).unwrap();
        }
    }
    panic!("the paired turn never ended");
}

#[test]
fn both_seats_keep_the_same_paid_actions_and_effects_in_every_window() {
    assert_eq!(WINDOWS.len(), 9, "review coverage when paid windows change");
    for windows in [[false, true], [true, false], [false; 2]] {
        compare_turn(windows);
    }
}

#[test]
fn changing_policy_during_an_interruption_cannot_replay_a_queued_exit() {
    let mut manual = table();
    let doctor = install(&mut manual, "spin_doctor");
    let card = manual.corp.hand.pop().unwrap();
    let target = card.uid;
    manual.corp.discard.push(card);
    manual.begin_recording();
    let mut smart = manual.clone();
    preferences(&mut manual, [true; 2], [true; 2]);
    preferences(&mut smart, [true, false], [true; 2]);
    for g in [&mut manual, &mut smart] {
        g.apply(Action::Run("rd".into())).unwrap();
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.window(), Some("movement"));
    }
    let exit = Action::Encounter(Choice::JackOut);
    assert!(!manual.legal_actions().contains(&exit));
    manual.apply(Action::Continue).unwrap();
    smart.apply(exit).unwrap();
    assert!(smart.movement_queued(Runner));
    assert!(smart.movement_choice(Corp).is_none());
    same_decision(&manual, &smart);

    let interrupt = Action::Ability {
        uid: doctor,
        index: 0,
    };
    manual.apply(interrupt.clone()).unwrap();
    smart.apply(interrupt).unwrap();
    let journal = smart.activity().clone();
    smart = restore(&smart);
    smart.activity = Some(journal);
    preferences(&mut smart, [false, true], [false; 2]);
    assert!(matches!(
        smart.movement_choice(Runner),
        Some(run::MovementChoice::Interrupted {
            choice: run::Movement::JackOut,
            id: Some(_),
        })
    ));
    assert!(smart.movement_choice(Corp).is_none());
    same_decision(&manual, &smart);
    for g in [&mut manual, &mut smart] {
        g.apply(Action::Select(target)).unwrap();
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.run.as_ref().unwrap().phase, run::Window::JackOut);
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.window(), Some("approach-server"));
    }
    same_decision(&manual, &smart);
    equivalent(&manual, &smart, 0);
}
