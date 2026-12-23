//! Historical Runner rulings exercise real card definitions and legal
//! decisions from the same deterministic table used for isolated ICE rows.
use super::ice_rows::{add, approach, drive, encounter, fire, piece, play, put, rez, table};
use crate::{
    Action::{self, Answer, Continue, Encounter},
    Event, Game, Phase, Piece,
    Side::{Corp, Runner},
    Uid, id,
    run::{self, Choice, Window},
    runner, view,
};

mod early;
mod programs;

fn rig(g: &mut Game, print: &str) -> Uid {
    put(g, print, "")
}
fn has(pile: &[Piece], uid: Uid) -> bool {
    pile.iter().any(|p| p.uid == uid)
}
fn grip(g: &mut Game, n: usize) {
    for _ in 0..n {
        add(g, "sure_gamble");
    }
}
fn discard(g: &mut Game, print: &str) -> Uid {
    let card = g.create_copy(id(print).unwrap()).unwrap();
    let uid = card.uid;
    let side = card.id.card().side;
    g.player_mut(side).discard.push(Piece {
        faceup: side == Runner,
        ..card
    });
    uid
}
fn at(g: &Game, window: Window) -> bool {
    g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == window)
}
fn ended(g: &Game) -> bool {
    g.run.as_ref().is_none_or(|r| r.phase == Window::RunEnd)
}
fn done(g: &Game) -> bool {
    g.winner.is_some()
        || g.phase == Phase::Action
            && g.run.is_none()
            && g.runner_pending.is_none()
            && g.funding.is_none()
}
fn prefer(menu: &[Action], a: Action) -> Option<Action> {
    menu.contains(&a).then_some(a)
}
fn target(g: &Game, menu: &[Action], uid: Uid) -> Option<Action> {
    let handle = g.uid(uid);
    menu.iter()
        .find(|a| view::action(g, a)["card"] == handle)
        .cloned()
}
fn ability(g: &Game, source: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Ability{uid,..} if *uid==source))
}
#[track_caller]
fn activate(g: &mut Game, source: Uid) {
    if g.phase == Phase::Action {
        g.combined = true;
    }
    while g.phase == Phase::Response && ability(g, source).is_none() {
        g.apply(Continue).unwrap();
    }
    let a = ability(g, source).unwrap_or_else(|| {
        panic!(
            "missing ability for {} among {:?}",
            piece(g, source).id.name(),
            g.actions()
        )
    });
    g.apply(a).unwrap();
}
fn breaking(menu: &[Action], source: Uid) -> Option<Action> {
    menu.iter()
        .find(|a| matches!(a,Encounter(Choice::Break{uid,..}) if *uid==source))
        .cloned()
}
#[track_caller]
fn cast(g: &mut Game, print: &str) -> Uid {
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    let card = add(g, print);
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid,..} if *uid==card))
        .unwrap_or_else(|| panic!("cannot play {print} among {:?}", g.actions()));
    g.apply(a).unwrap();
    card
}
fn settle(g: &mut Game) {
    play(g, |_, _| None);
}
fn pass(g: &mut Game) {
    drive(g, done, |_, _| None);
}
fn install_on(g: &mut Game, uid: Uid, host: Uid) {
    runner::install_free(g, uid).unwrap();
    play(g, |g, menu| target(g, menu, host));
    assert!(has(&g.rig, uid));
}
fn arrow(g: &mut Game, ice: Uid, row: usize) {
    fire(g, ice, row);
    settle(g);
}
mod copied;
mod hosts;

fn scored(g: &mut Game, print: &str) -> Uid {
    let p = g.create_copy(id(print).unwrap()).unwrap();
    let uid = p.uid;
    g.add_to_score_area(p, Corp, false).unwrap();
    uid
}
mod encounters;
mod gateway;

mod ashes;

fn access_count(g: &Game) -> usize {
    g.activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, crate::Occurrence::Accessed { .. }))
        .count()
}
mod borealis;
mod cycles;
mod elevation;
mod hardware;
mod historical;
mod interactions;
mod liberation;
mod rare;
mod red;
mod resources;
mod vantage;
