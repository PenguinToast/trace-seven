//! Red Sand Corp regressions from tests/engine/redCorp.test.ts. Resolve
//! each offered selection against the live position and a reopened one.
use super::{
    Board,
    driver::{choose_preferred, complete, until},
    identity::{hand, identity, top},
    operation_costs::scored,
    operation_modes::{fixture, play, play_copy, playable, runner as as_runner},
    roots::*,
};
use crate::{
    Action,
    Side::{Corp, Runner},
    Uid, id, run, runner as runner_rules,
    test_support::rig::runner_table::Pick::{Access, Answer, Branch, Card, Number, Site},
};
use trace7_cards::Event;

mod access;
mod advances;
mod operations;
mod runs;

fn corp() -> Board {
    let mut b = fixture();
    // Some reference cases invoke several independent card effects directly.
    b.game.corp.clicks = 8;
    b
}

fn face_cost(name: &str) -> i16 {
    id(name).unwrap().card().cost.unwrap_or_default()
}

fn settle(b: &mut Board) {
    b.game.settle().unwrap();
    b.present()
}

#[track_caller]
fn resolve(b: &mut Board, cards: &[Uid], server: &str) {
    let mut select: Vec<_> = cards.iter().copied().map(Card).collect();
    select.push(Site(server));
    complete(b, &select);
}
