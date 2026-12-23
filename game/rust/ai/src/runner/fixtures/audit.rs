//! Shared live fixtures for historical decks and mini-factions. The fixtures
//! control placement but only the chosen pilot observes a private decision.
use super::*;
use crate::{
    corp::tests::office::{Office, pool},
    tests::pilot::Pilot,
};
use trace7_rules::{
    Phase,
    Side::{self, Corp, Runner},
    Uid, id,
};

fn rig(runner: Option<&str>) -> Office {
    let mut t = Office::prepared(Pilot::rig(Runner));
    if let Some(name) = runner {
        t.game.runner.identity.id = id(name).unwrap();
    }
    t
}

fn discard(t: &mut Office, print: &str, faceup: bool) -> Uid {
    let mut p = t.copy(print);
    let uid = p.uid;
    p.faceup = faceup;
    t.game.player_mut(p.id.card().side).discard.push(p);
    uid
}

fn finish(t: &mut Office, seat: Side, cap: usize) {
    for _ in 0..cap {
        if t.game.phase == Phase::Action || t.game.winner.is_some() {
            return;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        if t.game.side == seat {
            t.step();
        } else {
            let actions = t.game.actions();
            if actions.contains(&Action::Continue) {
                t.pass();
            } else {
                t.apply(actions[0].clone());
            }
        }
    }
    panic!("policy loop in {:?}", t.game.phase)
}
fn run(t: &mut Office, site: &str) {
    t.apply(Action::Run(site.into()));
    finish(t, Runner, 60)
}
fn play(t: &mut Office, print: &str) {
    t.choose(|a| a.kind == "play" && a.id == id(print).ok());
    finish(t, Runner, 60)
}

fn route(t: &Office, via: Option<&str>, site: &str) -> i64 {
    let v = t.observe();
    let brain = Seat::new(&v, &t.memory, t.context());
    if let Some(name) = via {
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id(name).ok())
            .unwrap();
        brain.route_cents(
            site,
            a.id,
            cost(a),
            a.click_cost,
            crate::runs::run_plan(a),
            Launch::Now,
        )
    } else {
        brain.route_cents(site, None, 0, 1, None, Launch::Now)
    }
}

mod historical;
mod mini;
