//! Native actionCases.ts and legacyEvents fixtures. Effects run on the real
//! board. A preference only matches an offered action, and the board driver
//! also verifies save/restore before every submitted choice.
use super::super::{
    driver::{choose_preferred, complete, done, step, until},
    identity::{agenda, identity},
    operation_modes::playable,
    roots::{archived, site},
};
use super::*;
use crate::{
    Occurrence, pay, run::Choice as AccessChoice, test_support::rig::runner_table::Pick as Want,
};
use Want::{Access, Answer, Branch, Card, Kind, Mode, Number, Print, Site, Use};
use trace7_cards::Central;

mod runs;

fn ability(b: &mut Board, source: Uid) {
    complete(b, &[]);
    super::ability(b, source);
}
mod vantage;

fn action(b: &mut Board, who: Side) {
    let g = &mut b.game;
    g.phase = Phase::Action;
    g.active = who;
    g.side = who;
    g.combined = true;
}

fn fixture(who: Side) -> Board {
    let mut b = super::super::roots::table();
    b.game.turn = 1;
    b.game.serial = 2;
    b.game.goal = 20;
    for side in [Runner, Corp] {
        let player = b.game.player_mut(side);
        player.deck.clear();
        player.hand.clear();
        player.credits = 20;
        player.clicks = 3;
    }
    action(&mut b, who);
    b
}

#[track_caller]
fn put(b: &mut Board, name: &str) -> Uid {
    let uid = hand(b, name);
    begin_install(b, uid);
    complete(b, &[]);
    uid
}

fn deck(b: &mut Board, name: &str, n: usize) {
    for _ in 0..n {
        top(b, name);
    }
}

fn grip(b: &mut Board, name: &str, n: usize) {
    for _ in 0..n {
        hand(b, name);
    }
}

fn successful(b: &Board, server: &str) -> bool {
    b.game
        .this_turn
        .successful
        .servers()
        .iter()
        .any(|id| id == server)
}

fn launch(b: &mut Board, name: &str) -> Uid {
    complete(b, &[]);
    let id = hand(b, name);
    play(b, id);
    id
}

#[track_caller]
fn cast(b: &mut Board, name: &str, prefer: &[Want<'_>]) -> Uid {
    let source = launch(b, name);
    complete(b, prefer);
    source
}

fn breach(b: &mut Board, target: Central, prefer: &[Want<'_>]) {
    b.game.begin_recording();
    run::breach_server(&mut b.game, target, false).unwrap();
    settle(b);
    for e in &b.game.activity().events {
        if let Occurrence::Accessed { from, .. } = &e.fact {
            b.accesses.push(from.clone());
        }
    }
    complete(b, prefer);
}

fn redirect(b: &mut Board) -> Uid {
    let id = scored(b, "proprionegation", Corp);
    edit(b, id).agenda = 1;
    id
}

fn end_effects(b: &mut Board, prefer: &[Want<'_>]) {
    runner::turn_end(&mut b.game).unwrap();
    settle(b);
    complete(b, prefer);
}
mod borealis;
mod borealis_actions;
mod borealis_copies;
mod borealis_encounters;
mod corp_sets;
mod early;
mod early_advances;
mod early_servers;
mod elevation;
mod elevation_turns;
mod expanded;
mod kitara;
mod legacy;
mod liberation;
mod liberation_access;
mod traps;
