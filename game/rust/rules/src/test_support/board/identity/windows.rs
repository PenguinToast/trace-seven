//! Decisions in tests/matches/identity{Actions,Runs,Turns}.test.ts.
//! Use the same starter deal, physical copies and automatic passes as the
//! access cases. Check reveals and private looks as facts before localization.
use super::*;
use crate::{Kind, Occurrence, corp_extra::orders::Choice};

mod actions;
mod runs;
mod turns;

fn live(b: &mut Board, print: &str, server: &str) -> Uid {
    let uid = install(b, print, server);
    b.game.rez(uid, 0).unwrap();
    b.game.settle().unwrap();
    assert!(b.game.piece(uid).unwrap().rezzed);
    uid
}

#[track_caller]
fn destination(b: &mut Board, server: &str) {
    b.choose(|row| row["server"] == server || row["mode"] == server)
}

#[track_caller]
fn offered(b: &Board, uid: Uid) -> bool {
    b.offers().iter().any(|row| row["card"] == b.game.uid(uid))
}

#[track_caller]
fn optional(b: &mut Board, uid: Uid, accept: bool) {
    if accept { choose(b, uid) } else { decline(b) }
}

fn cost(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap()
}

fn revealed(b: &Board) -> Vec<crate::PrintId> {
    b.game
        .activity()
        .events
        .iter()
        .flat_map(|e| match &e.fact {
            Occurrence::Reveal { ids, .. } => &ids[..],
            _ => &[],
        })
        .copied()
        .collect()
}

fn success(b: &mut Board, server: &str) {
    through(b, |b| {
        b.game.successful.servers().iter().any(|s| s == server)
    });
}

// Register identities with setup choices or click-action history before the
// deal so the engine initializes the same observers as an ordinary match.
fn deal(seed: &str, print: &str, format: &str) -> Board {
    let mut decks = crate::test_support::rig::starter_decks();
    let identity = id(print).unwrap();
    let seat = if identity.card().side == Corp { 0 } else { 1 };
    decks[seat].identity = identity;
    decks[seat].format = format.into();
    Board::start(crate::Game::new(seed, decks).unwrap(), seed.into())
}
