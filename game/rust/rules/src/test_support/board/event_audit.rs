//! tests/engine/auditEventFixture.ts shares the identity fixture's opening.
//! Each submitted choice is also exercised from the restored position.
use super::{
    Board,
    identity::{agenda, choose, discard, exact, hand, identity, opening, start, top},
    roots::{has, install, installed, live, piece},
};
use crate::test_support::rig::{
    resource_table::{end_runner, ready, until},
    runner_table::Pick::{self, *},
};
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid, id,
};

mod breaches;
mod choices;
mod costs;
mod effects;
mod limits;
mod prevention;
mod searches;
mod targets;

fn runner() -> Board {
    let mut b = opening();
    start(&mut b, Runner);
    b
}

fn offered(b: &Board, event: Uid) -> bool {
    b.game
        .actions()
        .iter()
        .any(|a| matches!(a,Action::Play{uid,..} if *uid==event))
}

#[track_caller]
fn play(b: &mut Board, event: Uid) {
    let key = b.game.uid(event);
    b.choose(|a| a["kind"] == "play" && a["card"] == key);
}

fn cost(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap_or_default()
}

#[track_caller]
fn run(b: &mut Board, site: &str) {
    b.run(site);
    ready(b, Runner);
}

#[track_caller]
fn answer(b: &mut Board, pick: Pick<'_>) {
    let rows = b.offers();
    let index = rows
        .iter()
        .enumerate()
        .position(|(i, row)| pick.offered(b, row, i))
        .unwrap_or_else(|| panic!("missing answer in {rows:?}"));
    b.choose_index(index, None);
}

#[track_caller]
fn event(b: &mut Board, source: Uid, answers: &[Pick<'_>]) {
    let print = piece(b, source).id.name();
    play(b, source);
    b.finish_script(print, answers, &[]);
}

fn hand_ids(cards: &[crate::Piece]) -> Vec<Uid> {
    cards.iter().map(|p| p.uid).collect()
}

#[track_caller]
fn launch(b: &mut Board, print: &str) -> Uid {
    let source = hand(b, print);
    play(b, source);
    source
}

#[track_caller]
fn resolve(b: &mut Board, print: &str, answers: &[Pick<'_>]) -> Uid {
    let source = launch(b, print);
    b.finish_script(print, answers, &[]);
    source
}

fn reveals(b: &Board) -> Vec<crate::PrintId> {
    b.game
        .activity()
        .events
        .iter()
        .flat_map(|e| match &e.fact {
            crate::Occurrence::Reveal { ids, .. } => ids.as_slice(),
            _ => &[],
        })
        .copied()
        .collect()
}

fn removed(b: &Board, uid: Uid) -> bool {
    has(&b.game.runner.removed, uid)
}
