//! Regression scenarios using complete runs and the public choices they expose.
use super::ice_rows::{add, approach, drive, piece, put, restore, rez, table};
use crate::{
    Action, Game, Phase,
    Side::{self, Corp, Runner},
    Uid, id,
    run::{self, Choice, Window},
    view,
};
use serde_json::Value;
mod approach;
mod limits;
mod locations;
mod paid;
mod traversal;

/// Direct installs during setup can move the fixture to a response
/// window. Start the actual scenario with the active seat's click.
fn click_window(g: &mut Game) {
    g.phase = Phase::Action;
    g.side = g.active;
}

fn board(g: &Game, side: Side) -> Value {
    view::view(g, side, &g.actions())
}

fn at(g: &Game, window: Window) -> bool {
    g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == window)
}

fn until(g: &mut Game, window: Window) {
    drive(g, |g| at(g, window), |_, _| None)
}

fn select(g: &mut Game, pred: impl Fn(&Action) -> bool) {
    let menu = g.actions();
    let choice = menu
        .iter()
        .find(|a| pred(a))
        .unwrap_or_else(|| panic!("missing action in {menu:?}"));
    g.apply(choice.clone()).unwrap();
}

fn finish(g: &mut Game, select: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    drive(g, |g| g.run.is_none() || g.winner.is_some(), select)
}
mod launch;
mod links;
mod targets;
