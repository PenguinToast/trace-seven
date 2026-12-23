//! Shared driver for reference tests that resolve a sequence of choices
//! by preferring nominated targets and otherwise passing priority.
use super::Board;
use crate::{
    Action, Phase, run::Choice as AccessChoice, runner,
    test_support::rig::runner_table::Pick as Want,
};

pub(super) fn chooser(b: &Board) -> Option<usize> {
    let menu = b.game.actions();
    menu.iter()
        .position(|a| {
            matches!(
                a,
                Action::Answer(false)
                    | Action::Prevent(0)
                    | Action::Runner(
                        runner::Choice::Decline
                            | runner::Choice::Amount(-1)
                            | runner::Choice::Pass
                            | runner::Choice::Confirm(false)
                    )
            )
        })
        .or_else(|| {
            b.offers().iter().position(|a| {
                a["answer"] == false || a["mode"] == "decline" || a["defaultDecline"] == true
            })
        })
}

pub(super) fn choose_preferred(b: &Board, prefer: &[Want<'_>]) -> Option<usize> {
    if prefer.is_empty() {
        return None;
    }
    let offers = b.offers();
    prefer.iter().find_map(|pick| {
        offers
            .iter()
            .enumerate()
            .position(|(i, a)| pick.offered(b, a, i))
    })
}

/// Match the reference driver's continue/decline/default policy. A mandatory
/// first choice is permitted when the test deliberately leaves the tie open.
#[track_caller]
pub(super) fn step(b: &mut Board, prefer: &[Want<'_>]) {
    let menu = b.game.actions();
    assert!(!menu.is_empty(), "no choice in {:?}", b.game.phase);
    let index = choose_preferred(b, prefer)
        .or_else(|| {
            menu.iter().position(|a| {
                matches!(
                    a,
                    Action::Continue | Action::Bid(0) | Action::Encounter(AccessChoice::Leave)
                )
            })
        })
        .or_else(|| chooser(b))
        .unwrap_or(0);
    b.choose_index(index, None);
}

pub(super) fn done(b: &Board) -> bool {
    b.game.is_finished()
        || (b.game.phase == Phase::Action && b.game.run.is_none() && b.game.funding.is_none())
}

#[track_caller]
pub(super) fn until(b: &mut Board, prefer: &[Want<'_>], mut stop: impl FnMut(&Board) -> bool) {
    for _ in 0..100 {
        if stop(b) {
            return;
        }
        assert!(
            !done(b),
            "unexpected end in {:?}, {:?}",
            b.game.phase,
            b.game.winner
        );
        step(b, prefer);
    }
    panic!("unresolved action {:?}", b.game.actions());
}

#[track_caller]
pub(super) fn complete(b: &mut Board, prefer: &[Want<'_>]) {
    until(b, prefer, done);
}
