//! Asset rulings. Test actions through both the live menu and a reopened one.
//! The root fixtures use the same starter deal as corpRulingsHelpers.ts.
use super::{
    Board,
    agenda::{bids, hold_agendas},
    identity::{self, hand, top},
    roots::*,
};
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid,
};

mod actions;
mod advance;
mod corp;
mod modes;
mod optional;
mod outcomes;
mod triggers;

fn abilities(b: &Board, root: Uid) -> Vec<usize> {
    b.game
        .actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Ability { uid, index } if uid == root => Some(index),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn rez(b: &mut Board, root: Uid) {
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
}

fn act(b: &mut Board, side: crate::Side) {
    b.game.active = side;
    b.game.side = side;
    b.game.phase = Phase::Action;
    b.game.combined = true;
    b.game.player_mut(side).clicks = if side == Corp { 3 } else { 4 };
}

fn score(b: &mut Board, uid: Uid) {
    act(b, Corp);
    choose_action(b, Action::Score(uid));
    if b.game.actions().contains(&Action::Select(uid)) {
        choose_action(b, Action::Select(uid));
    }
}

fn offered(b: &Board, uid: Uid) -> bool {
    let handle = b.game.uid(uid);
    b.offers().iter().any(|a| a["card"] == handle)
}

fn private_top(b: &Board, deck: crate::Side, first: Uid) {
    let print = piece(b, first).id;
    for viewer in [Corp, Runner] {
        let shown = b.game.activity().events.iter().any(|e| {
            matches!(
                &e.fact,
                crate::Occurrence::Look { side, deck: seen, ids, .. }
                    if *side == viewer && *seen == deck && ids.as_slice() == [print]
            )
        });
        assert_eq!(shown, viewer == Corp);
    }
    assert!(!b.game.revealed.contains(&print));
}

// Match the audit's isolated turn-start event. A mandatory draw would
// consume the very card whose visibility and location are under test.
fn turn_start(b: &mut Board, seat: crate::Side) {
    act(b, seat);
    b.game.begin_recording();
    if seat == Corp {
        b.game.corp_start_triggers().unwrap();
    } else {
        b.game.queue_corp_observers();
    }
    b.game.settle().unwrap();
    b.present();
}

fn pass_without_ability(b: &mut Board, root: Uid) {
    for _ in 0..32 {
        assert!(abilities(b, root).is_empty());
        if b.game.run.is_none() {
            return;
        }
        let pass = if b.game.actions().contains(&Action::Continue) {
            Action::Continue
        } else {
            Action::Encounter(crate::run::Choice::Leave)
        };
        explicit(b, pass);
    }
    panic!("run did not end");
}

fn expose(b: &mut Board, trap: Uid) {
    let event = hand(b, "infiltration");
    runner(b);
    identity::choose(b, event);
    choose_action(b, Action::Answer(false));
    if b.game.actions().contains(&Action::Select(trap)) {
        identity::choose(b, trap);
    }
}
