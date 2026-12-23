//! Ruling scenarios reuse both the starter hands and the late-game tables
//! from the reference suites. Every public answer is tested after a reload.
use super::{
    Board,
    identity::{agenda, amount, boolean, choose, discard, exact, hand, identity, opening, top},
    operation_costs::scored,
    operation_modes::{play, play_copy, playable, select},
    roots::{
        self, ability, edit, explicit, finish, has, install, installed, live, piece, site, table,
    },
};
use crate::{
    Action, DamageType, Phase, Piece,
    Side::{self, Corp, Runner},
    Uid, id, run, runner, view,
};
use serde_json::Value;

mod corp_agendas;
mod corp_assets;
mod corp_identities;
mod historical_corporation;
mod historical_identities;
mod legacy_agendas;

fn act(b: &mut Board, side: Side) {
    b.game.active = side;
    b.game.side = side;
    b.game.phase = Phase::Action;
    b.game.combined = true;
}

fn board(side: Side) -> Board {
    let mut b = opening();
    b.game.corp.clicks = 4;
    b.game.runner.clicks = 4;
    b.game.turn = 4;
    act(&mut b, side);
    b
}

fn ids(pile: &[Piece]) -> Vec<Uid> {
    pile.iter().map(|p| p.uid).collect()
}

fn grip(b: &mut Board, count: usize) {
    for _ in 0..count {
        hand(b, "sure_gamble");
    }
}

#[track_caller]
fn score(b: &mut Board, print: &str) -> Uid {
    let uid = agenda(b, print, "new");
    exact(b, Action::Score(uid));
    uid
}

fn frame(b: &Board, side: Side) -> Value {
    view::view(&b.game, side, &b.game.actions())
}

fn pass(offers: &[Value]) -> Option<usize> {
    let find = |p: fn(&Value) -> bool| offers.iter().position(p);
    find(|a| a["mode"] == "decline" || a["answer"] == false)
        .or_else(|| find(|a| a["kind"] == "continue" || a["access"] == "leave" || a["bid"] == 0))
        .or_else(|| find(|a| a["mode"] == "done" || a["defaultDecline"] == true))
}

/// A response may span multiple consecutive questions. Pass ordinary windows
/// but fail on an unhandled choice with multiple possible outcomes.
#[track_caller]
fn resolve(b: &mut Board, mut answer: impl FnMut(&Board, &[Value]) -> Option<usize>) {
    for _ in 0..100 {
        if b.game.winner.is_some()
            || (b.game.phase == Phase::Action
                && b.game.funding.is_none()
                && b.game.prevention.is_none())
        {
            return;
        }
        let offers = b.offers();
        let i = answer(b, &offers)
            .or_else(|| pass(&offers))
            .or_else(|| {
                b.game.actions().iter().position(|a| {
                    matches!(
                        a,
                        Action::Bid(0)
                            | Action::Answer(false)
                            | Action::Encounter(run::Choice::Central | run::Choice::Archives(_))
                    )
                })
            })
            .or_else(|| (offers.len() == 1).then_some(0))
            .unwrap_or_else(|| {
                panic!(
                    "unanswered {:?} {:?} {:?}",
                    b.game.side,
                    b.game.actions(),
                    offers
                )
            });
        b.choose_index(i, None);
    }
    panic!("did not settle");
}

fn card(b: &Board, rows: &[Value], uid: Uid) -> Option<usize> {
    let handle = b.game.uid(uid);
    rows.iter()
        .position(|a| a["card"] == handle && a["kind"] != "rez" && a["kind"] != "ability")
}

fn settle(b: &mut Board) {
    b.game.settle().unwrap();
    b.present();
}
mod legacy_board;
mod legacy_upgrades;

fn attack(b: &mut Board, server: &str) {
    finish(b);
    b.run(server);
}

fn start_run(b: &mut Board, server: &str) {
    b.game.begin_recording();
    run::start(&mut b.game, server, None, crate::cards::Run::ANY).unwrap();
    b.game.settle().unwrap();
}
mod engine_agendas;
mod ordered;
mod rewards;
mod stops;
mod ui_surface;
