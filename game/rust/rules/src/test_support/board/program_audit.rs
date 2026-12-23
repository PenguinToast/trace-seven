//! Native counterpart of tests/rulings/rigCases.ts. Use an installed copy,
//! its real decision menu and the regular payment and resolution paths.
use super::{
    Board,
    identity::{hand, top},
    roots::{self, edit, piece, table},
};
use crate::{
    Action::{self, Answer, Continue, Encounter},
    Game, Phase,
    Side::{Corp, Runner},
    Uid, id,
    run::{self, Choice, Window},
    runner, view,
};
use serde_json::Value;

mod breakers;
mod choices;
mod effects;
mod outcomes;
mod printed;

pub(super) fn fixture() -> Board {
    let mut b = table();
    let g = &mut b.game;
    g.side = Runner;
    g.active = Runner;
    g.turn = 1;
    g.serial = 2;
    g.phase = Phase::Action;
    g.manual_windows = [true; 2];
    for side in [Corp, Runner] {
        let p = g.player_mut(side);
        p.credits = 30;
        p.clicks = 4;
        p.hand.clear();
        p.deck.clear();
    }
    for _ in 0..8 {
        top(&mut b, "hedge_fund");
        top(&mut b, "sure_gamble");
    }
    b
}

pub(super) fn next(g: &Game) -> Action {
    let menu = g.actions();
    for action in [Continue, Action::Runner(runner::Choice::Keep)] {
        if menu.contains(&action) {
            return action;
        }
    }
    menu.into_iter().next().expect("empty decision")
}

#[track_caller]
fn play(g: &mut Game, a: Action) {
    g.apply(a.clone())
        .unwrap_or_else(|err| panic!("{a:?}: {err} among {:?}", g.actions()));
}

pub(super) fn put(b: &mut Board, print: &str) -> Uid {
    put_with(b, print, |_| None)
}

pub(super) fn put_with(
    b: &mut Board,
    print: &str,
    mut choose: impl FnMut(&Game) -> Option<Action>,
) -> Uid {
    let uid = hand(b, print);
    let g = &mut b.game;
    let phase = g.phase;
    runner::install_free(g, uid).unwrap_or_else(|err| panic!("{print}: {err}"));
    g.settle().unwrap();
    for _ in 0..100 {
        if g.phase == phase && g.runner_pending.is_none() && g.funding.is_none() {
            assert!(g.rig.iter().any(|p| p.uid == uid), "{print} not installed");
            return uid;
        }
        let a = choose(g).unwrap_or_else(|| next(g));
        play(g, a);
    }
    panic!("stalled installing {print}")
}

fn reach(g: &mut Game, target: Window) {
    for _ in 0..100 {
        if g.phase == Phase::Run
            && g.run.as_ref().is_some_and(|r| r.phase == target)
            && g.side == Runner
        {
            return;
        }
        let a = if g.actions().contains(&Answer(false)) {
            Answer(false)
        } else {
            next(g)
        };
        play(g, a);
    }
    panic!("stalled waiting for {target:?}")
}

pub(super) fn strength(g: &Game, uid: Uid) -> i16 {
    run::strength(g, uid).unwrap()
}

// Resolve an entire run, including any payments and choices after success.
pub(super) fn run_to_end(
    g: &mut Game,
    site: &str,
    mut select: impl FnMut(&Game) -> Option<Action>,
) {
    play(g, Action::Run(site.into()));
    for _ in 0..100 {
        if g.phase == Phase::Action && g.run.is_none() {
            return;
        }
        let a = select(g).unwrap_or_else(|| next(g));
        play(g, a);
    }
    panic!("incomplete run on {site}")
}

fn ability(g: &Game, source: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Ability { uid, .. } if uid == source))
}

pub(super) fn pick(uid: Uid) -> Action {
    Action::Runner(runner::Choice::Pick(uid))
}

pub(super) fn drain(g: &mut Game, mut choose: impl FnMut(&Game) -> Option<Action>) {
    for _ in 0..100 {
        if g.phase == Phase::Action
            && g.funding.is_none()
            && g.runner_pending.is_none()
            && g.run.is_none()
        {
            return;
        }
        let a = choose(g).unwrap_or_else(|| next(g));
        play(g, a);
    }
    panic!("stalled at {:?}", g.actions());
}

fn choose(g: &Game, check: impl Fn(&Value) -> bool) -> Option<Action> {
    g.actions().into_iter().find(|a| check(&view::action(g, a)))
}

fn answer(g: &Game, yes: bool) -> Option<Action> {
    let a = Answer(yes);
    g.actions()
        .contains(&a)
        .then_some(a)
        .or_else(|| choose(g, |o| o["answer"] == yes))
}

pub(super) fn take_yes(g: &Game) -> Option<Action> {
    answer(g, true)
}

fn use_program(g: &mut Game, uid: Uid) {
    let a =
        ability(g, uid).unwrap_or_else(|| panic!("no ability for {uid:?} among {:?}", g.actions()));
    play(g, a);
}

pub(super) fn action_install(g: &Game, uid: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { uid: p, .. } if *p == uid))
}

fn put_on_server(b: &mut Board, print: &str, server: &str) -> Uid {
    let assignment = Action::Runner(runner::Choice::Assign(Some(server.into())));
    let uid = put_with(b, print, |g| {
        g.actions()
            .contains(&assignment)
            .then(|| assignment.clone())
    });
    assert!(
        b.game
            .runner_state
            .designated
            .contains(&(uid, server.into()))
    );
    uid
}

fn full(g: &Game, source: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { uid, .. }) if *uid == source))
}

fn pump_offer(g: &Game, source: Uid) -> Option<Action> {
    g.actions().into_iter().find(|a| {
        matches!(a, Encounter(Choice::Pump { uid, .. }) | Action::Ability { uid, .. } if *uid == source)
            && view::action(g, a)["breakCount"].is_null()
    })
}

fn manual(g: &Game, source: Uid) -> Option<Action> {
    choose(g, |o| {
        o["card"] == g.uid(source) && o["breakCount"].is_number()
    })
}

// The fixture places corp cards without consuming any of the Runner's
// clicks. Finish the install response window before returning the table.
pub(super) fn install(b: &mut Board, print: &str, site: &str) -> Uid {
    let phase = b.game.phase;
    let uid = roots::install(b, print, site);
    if phase == Phase::Action && b.game.phase == Phase::Response {
        drain(&mut b.game, |_| None);
    }
    uid
}

pub(super) fn live(b: &mut Board, print: &str, site: &str) -> Uid {
    let uid = install(b, print, site);
    b.game.rez(uid, 0).unwrap();
    b.game.settle().unwrap();
    assert!(piece(b, uid).rezzed);
    uid
}

fn pressure(ice: &str, rig: &[&str], credits: i16) -> Board {
    let mut p = super::cost_cases::position(ice.into(), serde_json::json!({"rig":rig}), Runner);
    p["clicks"] = 3.into();
    p["runner"]["credits"] = credits.into();
    Board::open(p)
}

// Move through the normal cleanup boundary, without firing the fixture's
// synthetic subroutines. The engine owns the duration of each paid pump.
fn leave(g: &mut Game) {
    g.run.as_mut().unwrap().phase = Window::LeaveEncounter;
    run::resume(g).unwrap();
}
