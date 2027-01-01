//! Rule-level audits use the direct play and run entry points, as in
//! tests/rulings/legacyBoardHelpers.ts. Pay only costs of the effect itself.
//! Every subsequent choice also resolves against the reopened position.
use super::{
    Board,
    identity::{copy, hand, opening, top},
    roots::{choose_action as take, explicit, has, install, installed, live, piece, site},
};
use crate::{
    Action::{self, *},
    Effect, Kind, Phase,
    Side::{self, Corp, Runner},
    Uid,
    run::{self, Choice as Run, fees},
};

mod choices;
mod effects;
mod encounters;
mod locations;
mod outcomes;
mod runs;

fn table(side: Side) -> Board {
    let mut b = opening();
    b.game.active = side;
    b.game.side = side;
    b.game.turn = 1;
    b.game.phase = Phase::Action;
    b.game.runner.clicks = 4;
    b.game.corp.clicks = 4;
    b
}

fn scored(b: &mut Board, print: &str, side: Side) -> Uid {
    let card = copy(b, print);
    let uid = card.uid;
    b.game.add_to_score_area(card, side, false).unwrap();
    uid
}

fn start(b: &mut Board, server: &str) {
    b.game.begin_recording();
    run::start(&mut b.game, server, None, trace7_cards::Run::ANY).unwrap();
    b.game.settle().unwrap();
}

#[track_caller]
fn paid_during_run(b: &mut Board, source: Uid) {
    for _ in 0..12 {
        if let Some(a) = b
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Ability { uid, .. } if *uid == source))
        {
            explicit(b, a);
            return;
        }
        explicit(b, Continue);
    }
    panic!("missing paid ability for {}", piece(b, source).id.name());
}

fn success(b: &Board, site: &str) -> bool {
    b.game
        .this_turn
        .successful
        .servers()
        .iter()
        .any(|s| s == site)
}

fn trace(b: &Board) -> Option<i16> {
    match b.game.prompt?.effect {
        Effect::Trace(bid) => Some(bid.base),
        _ => None,
    }
}

fn pass(menu: &[Action]) -> Option<Action> {
    [
        Continue,
        Bid(0),
        Answer(false),
        Encounter(Run::Leave),
        Encounter(Run::Central),
        Encounter(Run::Steal),
    ]
    .into_iter()
    .find(|a| menu.contains(a))
    .or_else(|| {
        menu.iter()
            .find(|a| matches!(a, Encounter(Run::Root(_) | Run::Archives(_))))
            .cloned()
    })
}

#[track_caller]
fn resolve(b: &mut Board, mut choose: impl FnMut(&Board, &[Action]) -> Option<Action>) {
    for _ in 0..100 {
        if b.game.phase == Phase::Action && b.game.run.is_none() {
            return;
        }
        let menu = b.game.actions();
        let action = choose(b, &menu).or_else(|| pass(&menu)).unwrap_or_else(|| {
            panic!(
                "unexpected {:?} {:?} menu {menu:?}",
                b.game.side, b.game.phase
            )
        });
        take(b, action);
    }
    panic!("unsettled upgrade decision")
}

fn finish(b: &mut Board) {
    resolve(b, |_, _| None);
}
