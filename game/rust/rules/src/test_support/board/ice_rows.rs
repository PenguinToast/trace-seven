//! Reproduce tests/rulings/rigCases.ts. Isolated arrows use the same external
//! firing path as another card resolving a selected live subroutine. This
//! preserves the encounter without firing its neighbors or on-encounter text.
use crate::{
    Action, Game, Phase, Piece,
    Side::{Corp, Runner},
    Uid, id,
    run::{self, Window},
};

const SEED: &str = "rig-rulings";

pub(super) fn table() -> Game {
    let mut g = Game::new(SEED, crate::test_support::rig::starter_decks()).unwrap();
    g.side = Runner;
    g.active = Runner;
    g.phase = Phase::Action;
    g.turn = 1;
    g.serial = 2;
    g.manual_windows = [true; 2];
    for (side, print) in [(Corp, "hedge_fund"), (Runner, "sure_gamble")] {
        let player = g.player_mut(side);
        player.hand.clear();
        player.deck.truncate(8);
        assert_eq!(player.deck.len(), 8);
        for card in &mut player.deck {
            card.id = id(print).unwrap();
        }
        player.credits = 30;
        player.clicks = 4;
    }
    g
}

pub(super) fn restore(g: &Game) -> Game {
    let mut after: Game = serde_json::from_slice(&serde_json::to_vec(g).unwrap()).unwrap();
    after
        .bind(SEED, g.formats.each_ref().map(String::as_str))
        .unwrap();
    assert_eq!(after.actions(), g.actions());
    after
}

pub(super) fn add(g: &mut Game, print: &str) -> Uid {
    let p = g.create_copy(id(print).unwrap()).unwrap();
    let uid = p.uid;
    g.player_mut(p.id.card().side).hand.insert(0, p);
    uid
}

#[track_caller]
pub(super) fn play(g: &mut Game, mut select: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    g.settle().unwrap();
    for _ in 0..64 {
        if g.winner.is_some()
            || matches!(g.phase, Phase::Action | Phase::Response)
            || (g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase.paid().is_some()))
        {
            return;
        }
        let menu = g.actions();
        let answer = select(g, &menu)
            .or_else(|| match g.phase {
                Phase::Replace => Some(Action::Answer(false)),
                Phase::Runner if menu.contains(&Action::Runner(crate::runner::Choice::Keep)) => {
                    Some(Action::Runner(crate::runner::Choice::Keep))
                }
                _ => menu.first().cloned(),
            })
            .unwrap_or_else(|| panic!("empty menu in {:?}", g.phase));
        assert!(menu.contains(&answer), "{answer:?} missing in {menu:?}");
        g.apply(answer).unwrap();
    }
    panic!("unsettled {:?}", g.actions());
}

pub(super) fn put(g: &mut Game, print: &str, server: &str) -> Uid {
    let uid = add(g, print);
    if id(print).unwrap().card().side == Runner {
        crate::runner::install_free(g, uid).unwrap();
    } else {
        g.install_corp(uid, server.into(), 0).unwrap();
    }
    play(g, |_, _| None);
    assert!(g.installed().any(|p| p.uid == uid), "{print}");
    uid
}

fn pay_rez(g: &mut Game, uid: Uid, cost: i16) {
    g.rez(uid, cost).unwrap();
    play(g, |_, _| None);
    assert!(piece(g, uid).rezzed);
}

pub(super) fn rez(g: &mut Game, print: &str, server: &str) -> Uid {
    let uid = put(g, print, server);
    pay_rez(g, uid, 0);
    uid
}

pub(super) fn piece(g: &Game, uid: Uid) -> &Piece {
    g.piece(uid).unwrap()
}

pub(super) fn encounter(g: &mut Game, ice: Uid) {
    let (site, position) = g
        .servers
        .iter()
        .find_map(|s| {
            s.ice
                .iter()
                .position(|p| p.uid == ice)
                .map(|i| (s.id.clone(), i + 1))
        })
        .unwrap();
    run::begin(g, &site, position, None, trace7_cards::Run::ANY).unwrap();
    let r = g.run.as_mut().unwrap();
    r.credits = 0;
    r.ice = Some(ice);
    r.phase = Window::EncounterIce;
    // Populate the isolated encounter before checking for full-break triggers.
    run::resume(g).unwrap();
    g.settle().unwrap();
}

#[track_caller]
pub(super) fn fire(g: &mut Game, ice: Uid, index: usize) {
    run::fire_external(g, ice, index.try_into().unwrap()).unwrap();
    g.settle().unwrap();
}

mod identity;
mod outcomes;
mod printed;
mod shared;
mod values;

/// Pass priority through an actual approach or encounter. Invitations such as
/// traces and trash targets are still answered through the ordinary decision.
#[track_caller]
pub(super) fn drive(
    g: &mut Game,
    mut until: impl FnMut(&Game) -> bool,
    mut select: impl FnMut(&Game, &[Action]) -> Option<Action>,
) {
    for _ in 0..80 {
        if until(g) {
            return;
        }
        let menu = g.actions();
        let pick = select(g, &menu)
            .or_else(|| menu.contains(&Action::Continue).then_some(Action::Continue))
            .or_else(|| menu.first().cloned())
            .unwrap_or_else(|| panic!("no choices at {:?}", g.phase));
        assert!(menu.contains(&pick), "{pick:?} not in {menu:?}");
        g.apply(pick).unwrap();
    }
    panic!("failed to reach decision from {:?}", g.actions())
}

fn at(g: &Game, window: Window) -> bool {
    g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == window)
}

fn ended(g: &Game) -> bool {
    g.run.as_ref().is_none_or(|r| r.phase == Window::RunEnd)
}
mod windows;

/// Begin a real approach from a fixture built with direct installs and rezzes.
/// The fixture does not spend a click or inherit post-install priority.
pub(super) fn approach(g: &mut Game, server: &str) {
    let depth = g.server(server).unwrap().ice.len();
    run::begin(g, server, depth, None, trace7_cards::Run::ANY).unwrap();
    g.settle().unwrap();
}
