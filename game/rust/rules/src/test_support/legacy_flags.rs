//! Saved effects attach to the observer, the player or this run according
//! to their duration. Test replacement and expiration after restoration.
use super::{install, restore, table};
use crate::{
    Action, Game,
    Side::{Corp, Runner},
    id,
};

fn to_action(g: &mut Game) {
    for _ in 0..30 {
        if g.phase == crate::Phase::Action {
            return;
        }
        let menu = g.actions();
        let next = menu
            .iter()
            .find(|a| matches!(a, Action::Continue))
            .or(menu.first())
            .unwrap_or_else(|| panic!("missing window {:?}", g.phase));
        g.apply(next.clone()).unwrap();
    }
    panic!("stalled {:?}", g.actions());
}

#[test]
fn an_already_refunded_observer_does_not_give_a_second_click() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 5;
    // The fixture added this observer after registration. Enable the same
    // action history that its presence in a submitted deck activates.
    g.this_turn.repeats = Some(Vec::new());
    install(&mut g, "jeeves_model_bioroids");
    for _ in 0..3 {
        g.apply(Action::Credit).unwrap();
        to_action(&mut g);
    }
    assert_eq!(g.corp.clicks, 3);
    let mut g = restore(&g);
    for i in 0..3 {
        g.apply(Action::Credit).unwrap();
        if i < 2 {
            to_action(&mut g);
        }
    }
    assert_eq!(g.corp.clicks, 0);
}

#[test]
fn saved_hand_penalty_outlasts_identity_change_but_expires_on_the_next_runner_turn() {
    let mut g = table();
    g.runner.identity.id = id("andromeda_dispossessed_ristie").unwrap();
    g.runner.hand[0].id = id("rebirth").unwrap();
    g.runner_state.next_turn_hand_penalty = 1;
    let mut g = restore(&g);
    let play = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid,..} if *uid==g.runner.hand[0].uid))
        .unwrap();
    g.apply(play).unwrap();
    let next = id("iain_stirling_retired_spook").unwrap();
    g.apply(Action::Name(next)).unwrap();
    assert_eq!(g.runner.identity.id, next);
    assert_eq!(crate::runner::hand_size(&g), 4);
    for (side, expected) in [(Corp, 4), (Runner, 5)] {
        g.begin_turn(side).unwrap();
        to_action(&mut g);
        assert_eq!(crate::runner::hand_size(&g), expected);
    }
}
