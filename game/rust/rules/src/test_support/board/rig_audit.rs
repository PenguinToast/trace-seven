//! Runner decision audits from tests/engine/auditRig*.test.ts. Preserve
//! the legacyBoardHelpers deal and drive the offered actions before and
//! after restore. Setup grants no free actions during the decision itself.
use super::{
    Board,
    identity::{copy, discard, exact, hand, opening, top},
    roots::{has, install, installed, live, piece},
};
use crate::{
    Action, Event, Phase, Side,
    Side::{Corp, Runner},
    Uid, run, runner,
};
use runner::Choice as Pick;
use trace7_cards::behavior::Damage;

mod cards;
mod ordering;
mod outcomes;
mod prevention;
mod runs;
mod search;
mod servers;
mod targets;
mod triggers;

fn table() -> Board {
    let mut b = opening();
    let g = &mut b.game;
    g.active = Runner;
    g.side = Runner;
    g.runner.clicks = 4;
    g.corp.clicks = 4;
    g.phase = Phase::Response;
    g.passed = true;
    g.combine().unwrap();
    b
}

fn edit(b: &mut Board, uid: Uid) -> &mut crate::Piece {
    b.game.piece_mut(uid).unwrap()
}

fn counters(b: &Board, uid: Uid) -> [i16; 5] {
    let p = piece(b, uid);
    [p.credits, p.virus, p.power, p.agenda, p.advancement]
}

fn settle(b: &mut Board) {
    b.game.settle().unwrap();
    b.present();
}

#[track_caller]
fn rig(b: &mut Board, print: &str) -> Uid {
    let uid = hand(b, print);
    runner::install_free(&mut b.game, uid).unwrap_or_else(|e| panic!("install {print}: {e}"));
    settle(b);
    finish(b);
    assert!(installed(b, uid), "{print}");
    uid
}

fn chooser(b: &Board) -> Option<usize> {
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

#[track_caller]
fn decline(b: &mut Board) {
    let i = chooser(b).unwrap_or_else(|| panic!("missing decline: {:?}", b.game.actions()));
    b.choose_index(i, None);
}

#[track_caller]
fn through(b: &mut Board, stop: impl Fn(&Board) -> bool) {
    for _ in 0..80 {
        if stop(b) {
            return;
        }
        let actions = b.game.actions();
        let i = chooser(b)
            .or_else(|| {
                actions.iter().position(|a| {
                    matches!(
                        a,
                        Action::Continue
                            | Action::Bid(0)
                            | Action::Runner(
                                runner::Choice::Keep
                                    | runner::Choice::Order(_)
                                    | runner::Choice::OrderPart(..)
                            )
                            | Action::Encounter(
                                run::Choice::Leave
                                    | run::Choice::Archives(_)
                                    | run::Choice::Central
                                    | run::Choice::Order(_)
                                    | run::Choice::OrderPart(..)
                            )
                    )
                })
            })
            .or_else(|| (actions.len() == 1 && b.game.phase != Phase::Action).then_some(0))
            .unwrap_or_else(|| panic!("unexpected {:?}: {actions:?}", b.game.phase));
        b.choose_index(i, None);
    }
    panic!("unresolved response: {:?}", b.game.actions())
}

#[track_caller]
fn finish(b: &mut Board) {
    through(b, |b| {
        b.game.phase == Phase::Action
            && b.game.run.is_none()
            && b.game.prevention.is_none()
            && b.game.funding.is_none()
    });
}

fn order_listeners(b: &mut Board) {
    while let Some(i) = b
        .game
        .actions()
        .iter()
        .position(|a| matches!(a, Action::Runner(Pick::Order(_) | Pick::OrderPart(..))))
    {
        b.choose_index(i, None);
    }
}

fn scored(b: &mut Board, print: &str, owner: Side) -> Uid {
    let p = copy(b, print);
    let uid = p.uid;
    b.game.add_to_score_area(p, owner, false).unwrap();
    settle(b);
    uid
}

fn fresh_install(b: &mut Board) {
    let s = &mut b.game.runner_state;
    s.installed_hardware = None;
    s.installed_program = None;
    s.installed_resource = None;
}

fn begin_install(b: &mut Board, uid: Uid) {
    runner::install_free(&mut b.game, uid).unwrap();
    settle(b);
}

#[track_caller]
fn ability(b: &mut Board, uid: Uid) {
    let menu = b.game.actions();
    let i = menu
        .iter()
        .position(|a| matches!(a, Action::Ability {uid:u, ..} if *u == uid))
        .unwrap_or_else(|| panic!("no ability for {}: {menu:?}", piece(b, uid).id.name()));
    b.choose_index(i, None);
}

#[track_caller]
fn play(b: &mut Board, uid: Uid) {
    let menu = b.game.actions();
    let i = menu
        .iter()
        .position(
            |a| matches!(a, Action::Play {uid:u,..} | Action::Install {uid:u,..} if *u == uid),
        )
        .unwrap_or_else(|| panic!("no play for {}: {menu:?}", piece(b, uid).id.name()));
    b.choose_index(i, None);
}

fn offered(b: &Board, uid: Uid) -> Option<usize> {
    b.game
        .actions()
        .iter()
        .position(|action| match action {
            Action::Select(u)
            | Action::Runner(Pick::Pick(u) | Pick::Host(u) | Pick::Trash(u) | Pick::Replace(u)) => {
                *u == uid
            }
            _ => false,
        })
        .or_else(|| {
            let handle = b.game.uid(uid);
            b.offers().iter().position(|a| a["card"] == handle)
        })
}

#[track_caller]
fn take(b: &mut Board, uid: Uid) {
    let i = offered(b, uid).unwrap_or_else(|| panic!("missing {uid} in {:?}", b.game.actions()));
    b.choose_index(i, None);
}

#[track_caller]
fn amount(b: &mut Board, n: i16) {
    let menu = b.game.actions();
    if let Some(i) = menu
        .iter()
        .position(|a| matches!(a,Action::Runner(Pick::Amount(m)) if *m==n))
    {
        b.choose_index(i, None)
    } else {
        super::identity::amount(b, n)
    }
}

#[track_caller]
fn start(b: &mut Board) {
    runner::start(&mut b.game).unwrap();
    settle(b);
}

#[track_caller]
fn assign(b: &mut Board, site: Option<&str>) {
    exact(b, Action::Runner(Pick::Assign(site.map(str::to_owned))));
}

#[track_caller]
fn route(b: &mut Board, site: &str) {
    let pick = Action::Runner(Pick::Run(site.into()));
    if b.game.actions().contains(&pick) {
        exact(b, pick);
    } else {
        b.choose(|a| a["server"] == site);
    }
}

#[track_caller]
fn yes(b: &mut Board) {
    super::identity::boolean(b, true);
}

fn strength(b: &Board, uid: Uid) -> i16 {
    run::strength(&b.game, uid).unwrap()
}
