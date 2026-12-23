//! Compare decisions before applying a preference, then play both policies
//! through the same substantive decisions, including a real shuffled HQ access.
use super::{Decision, Mode, policy};
use crate::{
    Action, Game, Phase,
    Side::{Corp, Runner},
    id, run, runner,
    test_support::{install, restore, table},
};
use serde_json::to_value;

mod paid;
mod turns;

fn preferences(g: &mut Game, windows: [bool; 2], funding: [bool; 2]) {
    run::configure(g, windows);
    g.manual_funding = funding;
    let smart = windows.map(|w| !w);
    run::set_smart(g, smart[Runner as usize], smart);
    g.set_start_smart(smart);
    g.set_encounter_smart(smart);
}

fn same_decision(a: &Game, b: &Game) {
    assert_eq!(
        (a.window(), a.side, a.passed),
        (b.window(), b.side, b.passed)
    );
    assert_eq!(a.activity(), b.activity());
    assert_eq!(a.random_index, b.random_index);
    let legal = a.legal_actions();
    assert_eq!(legal, b.legal_actions());
    assert_eq!(
        to_value(a.decision_scope()).unwrap(),
        to_value(b.decision_scope()).unwrap()
    );
    for action in &legal {
        assert_eq!(
            to_value(a.offer_terms(action)).unwrap(),
            to_value(b.offer_terms(action)).unwrap(),
            "{action:?} for {:?} at {}",
            a.side,
            a.phase_name()
        );
    }
    assert!(
        a.observe(a.side, &legal).unwrap() == b.observe(b.side, &legal).unwrap(),
        "acting seat {:?} at {}",
        a.side,
        a.phase_name()
    );
}

fn check_decision(g: &Game) {
    let rejected = Action::Install {
        uid: u32::MAX,
        server: None,
        cost: 0,
    };
    let reason = g.clone().apply(rejected.clone()).unwrap_err();
    for bits in 0..16 {
        let mut other = g.clone();
        preferences(
            &mut other,
            [bits & 1 != 0, bits & 2 != 0],
            [bits & 4 != 0, bits & 8 != 0],
        );
        same_decision(g, &other);
        assert!(
            other
                .prohibited_runs(trace7_cards::Target::Any)
                .eq(g.prohibited_runs(trace7_cards::Target::Any))
        );
        assert_eq!(other.apply(rejected.clone()).unwrap_err(), reason);
    }
}

#[test]
fn toggling_either_seat_preserves_the_complete_offer_and_reason_for_rejection() {
    let mut g = table();
    install(&mut g, "unity");
    g.runner.hand[0].id = id("cleaver").unwrap();
    check_decision(&g);
    let incoming = g.runner.hand[0].uid;
    let install_action = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==incoming))
        .unwrap();
    let mut smart = g.clone();
    preferences(&mut smart, [false; 2], [false; 2]);
    g.begin_recording();
    smart.begin_recording();
    g.apply(install_action.clone()).unwrap();
    let review = g.legal_actions();
    assert!(
        review
            .iter()
            .any(|a| matches!(a, Action::Runner(runner::Choice::Replace(_))))
    );
    check_decision(&g);
    let journal = g.activity().clone();
    g = restore(&g);
    g.activity = Some(journal);
    g.apply(Action::Runner(runner::Choice::Keep)).unwrap();
    smart.apply(install_action).unwrap();
    equivalent(&g, &smart, 0);

    let mut g = table();
    install(&mut g, "the_holo_man");
    g.begin_turn(Corp).unwrap();
    assert!(g.legal_start_question().is_some());
    check_decision(&g);
    g.apply(Action::Continue).unwrap();
    check_decision(&restore(&g));
}

fn equivalent(manual: &Game, smart: &Game, committed: u64) {
    assert_eq!(manual.activity(), smart.activity());
    assert_eq!(manual.random_index, smart.random_index);
    assert_eq!(manual.legal_actions(), smart.legal_actions());
    // Normalize only the configuration and transport counter. Knowledge,
    // handles, queues, disclosure, random cursor and outcome are all compared.
    let state = |game: &Game| {
        let mut g = game.clone();
        run::configure(&mut g, [true; 2]);
        g.manual_funding = [true; 2];
        g.generation = 0;
        to_value(g).unwrap()
    };
    // In Smart the Corp can learn a previously queued private movement
    // intent on its own pass. In Manual the Runner answers separately.
    // Each such pass costs exactly one free-undo barrier (movementChoice).
    assert_eq!(manual.disclosure() + committed, smart.disclosure());
    let mut aligned = manual.clone();
    aligned.disclosure += committed;
    assert_eq!(state(&aligned), state(smart));
}

fn settle_to_click(g: &mut Game, smart: bool, committed: &mut u64) -> usize {
    let mut auto_passes = 0;
    for _ in 0..80 {
        if matches!(g.phase, Phase::Action | Phase::Finished) {
            return auto_passes;
        }
        let menu = g.actions();
        let automatic = smart.then(|| policy(g, &menu, Mode::Smart, false));
        let action = if let Some(Decision::Pass(i)) = automatic {
            auto_passes += 1;
            menu[i].clone()
        } else if menu.contains(&Action::Continue) {
            Action::Continue
        } else {
            assert!(matches!(g.phase, Phase::Discard | Phase::Run), "{menu:?}");
            menu[0].clone()
        };
        if matches!(automatic, Some(Decision::Pass(_))) {
            g.apply_automatic(action).unwrap();
        } else {
            if g.side == Corp && g.passed && g.movement_queued(Runner) && action == Action::Continue
            {
                assert!(smart);
                *committed += 1;
            }
            g.apply(action).unwrap();
        }
    }
    panic!("window did not close");
}

#[test]
fn paired_games_match_after_passes_random_access_reconnect_and_deck_out() {
    let mut manual = table();
    let mut smart = manual.clone();
    preferences(&mut manual, [true; 2], [true; 2]);
    preferences(&mut smart, [false; 2], [false; 2]);
    let opening = manual.random_index;
    let mut passes = 0;
    let mut committed = 0;
    for i in 0..96 {
        let action = if manual.player(manual.active).clicks == 0 {
            Action::EndTurn
        } else if manual.active == Runner && manual.runner.clicks == 4 {
            Action::Run("hq".into())
        } else {
            Action::Credit
        };
        for g in [&mut manual, &mut smart] {
            g.begin_recording();
            g.apply(action.clone()).unwrap();
            if i == 0 {
                check_decision(g);
                let journal = g.activity().clone();
                *g = restore(g);
                g.activity = Some(journal);
            }
        }
        settle_to_click(&mut manual, false, &mut committed);
        passes += settle_to_click(&mut smart, true, &mut committed);
        equivalent(&manual, &smart, committed);
        if manual.winner.is_some() {
            assert_eq!(manual.winner, Some(Runner));
            assert!(manual.random_index > opening);
            assert!(passes > 10);
            return;
        }
    }
    panic!("expected an empty R&D");
}
