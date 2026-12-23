//! Play the operation audit cases from ordinary starter positions. Choosing
//! each offered action on a reopened copy also exercises pending selections.
use super::{
    Board,
    identity::{agenda, boolean, choose, decline, discard, exact, hand, top},
    roots::{finish, has, install, installed, live, piece, table},
};
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid, id,
};

mod action_cards;
mod amounts;
mod choices;
mod corp;
mod modes;
mod names;
mod outcomes;
mod prevention;
mod skipping;
mod targets;

pub(super) fn fixture() -> Board {
    let mut b = table();
    b.game.serial = 3;
    b.game.active = Corp;
    b.game.side = Corp;
    b.game.phase = Phase::Action;
    b.game.corp.clicks = 3;
    b
}

pub(super) fn runner(b: &mut Board) {
    finish(b);
    b.game.active = Runner;
    b.game.side = Runner;
    b.game.runner.clicks = 4;
}

pub(super) fn playable(b: &Board, card: Uid) -> bool {
    b.game
        .actions()
        .iter()
        .any(|a| matches!(a, Action::Play { uid, .. } if *uid == card))
}

#[track_caller]
pub(super) fn play_copy(b: &mut Board, card: Uid) {
    finish(b);
    let menu = b.game.actions();
    let index = menu
        .iter()
        .position(|a| matches!(a, Action::Play { uid, .. } if *uid == card))
        .unwrap_or_else(|| panic!("missing {} among {menu:?}", piece(b, card).id.name()));
    b.choose_index(index, None);
}

#[track_caller]
pub(super) fn play(b: &mut Board, name: &str) -> Uid {
    let op = hand(b, name);
    play_copy(b, op);
    op
}

#[track_caller]
pub(super) fn select(b: &mut Board, target: Uid) {
    if b.game.actions().contains(&Action::Select(target)) {
        exact(b, Action::Select(target));
    } else {
        choose(b, target);
    }
}

pub(super) fn central(b: &mut Board, site: &str) {
    exact(
        b,
        Action::Runner(crate::runner::Choice::Assign(Some(site.into()))),
    );
}

pub(super) fn score(b: &mut Board, uid: Uid) {
    finish(b);
    b.game.after_action().unwrap();
    exact(b, Action::Score(uid));
    if b.game.actions().contains(&Action::Select(uid)) {
        select(b, uid)
    }
}

fn prepared() -> Board {
    let mut b = fixture();
    b.game.corp.credits = 20;
    b.game.runner.tags = 2;
    b.game.successful_last_turn = true;
    b.game.stolen_last_turn = true;
    b.game.interference_last_turn = true;
    super::operation_costs::scored(&mut b, Runner, "priority_requisition");
    assert_eq!(b.game.runner.points, 3);
    b
}

fn price(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap_or_default()
}

// The reference operations can decline an optional choice, pass a window
// or resolve the first mandatory option. Require actual eligible targets on
// the question we count as declined, independent of translated captions.
fn pass(b: &Board) -> (usize, bool) {
    use crate::corp_extra::orders::Choice as C;
    use crate::runner::Choice as R;
    let menu = b.game.actions();
    let offers = b.offers();
    if let Some(i) = offers
        .iter()
        .position(|a| a["mode"] == "decline")
        .or_else(|| {
            menu.iter().position(|a| {
                matches!(
                    a,
                    Action::Answer(false)
                        | Action::Runner(R::Pass | R::Decline | R::Confirm(false))
                        | Action::CorpChoice(C::Decline)
                )
            })
        })
    {
        let eligible = offers.iter().any(|a| a["card"].is_string())
            || menu.iter().any(|a| {
                matches!(
                    a,
                    Action::Select(_) | Action::Install { .. } | Action::Runner(R::Pick(_))
                )
            });
        return (i, eligible);
    }
    (
        menu.iter()
            .position(|a| matches!(a, Action::Continue | Action::Bid(0)))
            .unwrap_or(0),
        false,
    )
}

fn pending(b: &Board) -> bool {
    matches!(b.game.phase, Phase::Choice | Phase::Runner | Phase::Replace)
}

#[track_caller]
fn resolve(b: &mut Board, mut answer: impl FnMut(&Board) -> usize) {
    for _ in 0..100 {
        if !pending(b) {
            // Active Currents and Lockdowns share the public resolving pile.
            assert!(b.game.corp.resolving.iter().all(|p| {
                b.game.current(Corp).is_some_and(|c| c.uid == p.uid)
                    || b.game.lockdown().is_some_and(|c| c.uid == p.uid)
            }));
            return;
        }
        b.choose_index(answer(b), None);
    }
    panic!("operation did not resolve")
}

#[track_caller]
fn skip(b: &mut Board) -> bool {
    let mut skipped = false;
    resolve(b, |b| {
        let (i, targets) = pass(b);
        skipped |= targets;
        i
    });
    skipped
}

fn named_kind(b: &mut Board, kind: crate::Kind) {
    use crate::corp_extra::orders::Choice;
    let action = if let Some(trace7_cards::Effect::Inspect(step)) = b.game.prompt.map(|p| p.effect)
    {
        let i = crate::effects::inspect::types(step)
            .iter()
            .position(|&k| k == kind)
            .unwrap();
        Choice::Amount(i as i16)
    } else {
        Choice::Type(kind)
    };
    exact(b, Action::CorpChoice(action));
}

fn offered(b: &Board, uid: Uid) -> Option<usize> {
    let handle = b.game.uid(uid);
    b.offers().iter().position(|a| a["card"] == handle)
}
