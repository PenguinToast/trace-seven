//! Real clicks, breaches and automatic passes. A raid can end inside
//! access, before the run returns priority to the Runner.
use super::super::{
    identity::{discard, hand, top},
    roots::{choose_action, edit, piece},
};
use super::*;
use crate::{Action, Phase, Uid, run};
use trace7_heist::{Job, Outcome::*, Payload};

mod audit;
mod jobs;

fn open(h: Attempt, seed: &str) -> Board {
    let d = deal(&h, seed);
    let mut b = board(
        &format!("{seed}/{}", json!(h.route.job).as_str().unwrap()),
        h,
        d,
    );
    if b.game.phase == Phase::Mulligan && b.game.side == Runner {
        b.kind("keep");
    }
    b
}

fn raid(b: &Board) -> Value {
    json!(b.game.heist_view(true).unwrap())
}

#[track_caller]
fn breach(b: &mut Board, lane: &str) {
    choose_action(b, Action::Run(lane.into()));
    finish(b);
}

#[track_caller]
fn finish(b: &mut Board) {
    for _ in 0..75 {
        if b.game.winner.is_some()
            || b.game.phase == Phase::RaidPayout
            || (b.game.phase == Phase::Action
                && b.game.run.is_none()
                && b.game.side == b.game.active)
        {
            return;
        }
        let offers = b.offers();
        assert!(
            offers
                .iter()
                .all(|a| a["mode"] != "push" && a["mode"] != "extract")
        );
        let index = offers
            .iter()
            .position(|a| a["access"] == "steal")
            .or_else(|| offers.iter().position(|a| a["kind"] == "continue"))
            .or_else(|| offers.iter().position(|a| a["kind"] != "rez"))
            .unwrap_or_else(|| panic!("stalled at {offers:?}"));
        b.choose_index(index, None);
    }
    panic!("unsettled breach: {:?}", b.offers());
}

fn hide(b: &mut Board, uid: Uid) {
    let old = piece(b, uid).handle;
    b.game.trash_installed(None, uid).unwrap();
    b.game.settle().unwrap();
    assert_ne!(piece(b, uid).handle, old);
    assert!(!piece(b, uid).faceup);
    b.present();
}

fn hardware(b: &Board) -> Uid {
    b.game.server("remote1").unwrap().root[0].uid
}
mod physical;

mod timing;

mod evidence;

mod current;
