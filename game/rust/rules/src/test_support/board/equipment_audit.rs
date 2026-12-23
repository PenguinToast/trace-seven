//! Native counterparts of auditHardware, auditResources and auditIdentityOptional.
//! Use the same starter deal and synthetic positions as legacyBoardHelpers.ts.
//! Every selected offer also resolves on the reopened private position.
use super::{
    Board, ice_rows,
    identity::{self, agenda, boolean, choose, hand, identity as set_identity, top},
    roots::*,
};
use crate::{
    Action, Phase,
    Side::{self, Corp, Runner},
    Uid, id, pay, run, runner,
};
use trace7_cards::behavior::Damage;

mod abilities;
mod amount_runner;
mod corp;
mod damage;
mod hardware;
mod identity_choices;
mod resources;
mod runner_ids;
mod runner_outcomes;

fn active(b: &mut Board, side: Side) {
    b.game.active = side;
    b.game.side = side;
    b.game.phase = Phase::Action;
    b.game.combined = true;
}

fn board() -> Board {
    let mut b = identity::opening();
    active(&mut b, Runner);
    b.game.runner.clicks = 4;
    b.game.corp.clicks = 4;
    b
}

fn rig(b: &mut Board, print: &str) -> Uid {
    let uid = install(b, print, "");
    b.present();
    uid
}

fn trash(b: &mut Board, uid: Uid) {
    b.game.trash_by(b.game.active, uid).unwrap();
    settle(b);
}

fn settle(b: &mut Board) {
    b.game.settle().unwrap();
    b.present();
}

fn use_mode(b: &mut Board, uid: Uid, mode: &str) {
    let handle = b.game.uid(uid);
    b.choose(|a| a["card"] == handle && a["abilityMode"] == mode);
}

fn fixture(side: Side) -> Board {
    let mut b = table();
    active(&mut b, side);
    b.game.corp.clicks = 3;
    b.game.runner.clicks = 4;
    b
}

fn score(b: &mut Board, uid: Uid) {
    choose_action(b, Action::Score(uid));
    if offered(b, uid) {
        choose(b, uid);
    }
}

fn offered(b: &Board, uid: Uid) -> bool {
    let handle = b.game.uid(uid);
    b.offers().iter().any(|a| a["card"] == handle)
}

fn trigger(b: &mut Board, uid: Uid, event: crate::Event) {
    b.game.trigger(uid, event).unwrap();
    settle(b);
}

fn destination(b: &mut Board, site: &str) {
    b.choose(|o| o["server"] == site || o["mode"] == site);
}

fn name_type(b: &mut Board, kind: crate::Kind) {
    let uid = b.game.corp.identity.uid;
    trigger(b, uid, crate::Event::DiscardEnded);
    choose_action(
        b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Type(kind)),
    );
}

// Reactions installed at deal time must go through Game::new, including
// the action history used for distinct clicks.
fn deal(print: &str) -> Board {
    let mut decks = crate::test_support::rig::starter_decks();
    let identity = id(print).unwrap();
    decks[usize::from(identity.card().side == Runner)].identity = identity;
    Board::start(crate::Game::new("rules", decks).unwrap(), "rules".into())
}

#[track_caller]
fn steal(b: &mut Board) {
    during(b, |o| o["access"] == "steal");
}
