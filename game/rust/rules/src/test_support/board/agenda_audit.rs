//! Agenda audit positions. Keep the reference's physical copies and budgets,
//! but submit each choice through the ordinary live and restored menus.
use super::{
    Board,
    agenda::{bids, hold_agendas},
    identity::{agenda, boolean, choose, decline, exact, hand, install, opening, top},
    roots::{has, installed, live, piece},
};
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid,
};

mod choices;
mod claims;
mod core;
mod costs;
mod delayed;
mod outcomes;
mod targets;

fn ids(pile: &[crate::Piece]) -> Vec<Uid> {
    pile.iter().map(|p| p.uid).collect()
}

fn board() -> Board {
    let mut b = opening();
    b.game.corp.clicks = 4;
    b.game.runner.clicks = 4;
    b.game.turn = 4;
    act(&mut b, Corp);
    b
}

fn act(b: &mut Board, side: crate::Side) {
    b.game.phase = Phase::Action;
    b.game.side = side;
    b.game.active = side;
    b.game.combined = true;
}

#[track_caller]
fn score(b: &mut Board, print: &str, extra: i16) -> Uid {
    let uid = agenda(b, print, "new");
    b.game.piece_mut(uid).unwrap().advancement += extra;
    exact(b, Action::Score(uid));
    uid
}

fn passes(b: &mut Board) {
    for _ in 0..48 {
        if !b.game.actions().contains(&Action::Continue) {
            return;
        }
        b.kind("continue");
    }
    panic!("automatic decision cycle")
}

fn steal(b: &mut Board, print: &str) -> Uid {
    let uid = top(b, print);
    act(b, Runner);
    b.run("rd");
    passes(b);
    b.choose(|a| a["access"] == "steal");
    uid
}

fn offered(b: &Board, uid: Uid) -> bool {
    let handle = b.game.uid(uid);
    b.offers().iter().any(|a| a["card"] == handle)
}

fn end(b: &mut Board) {
    passes(b);
    b.game.player_mut(b.game.active).clicks = 1;
    b.kind("credit");
    passes(b);
    b.kind("end-turn");
    passes(b);
}

#[test]
fn private_target_identity_cannot_affect_the_smart_priority_stop() {
    for (print, hidden, valid) in [
        ("sensor_net_activation", "heimdall_1_0", true),
        ("sensor_net_activation", "ice_wall", false),
        ("timely_public_release", "ice_wall", true),
        ("timely_public_release", "pad_campaign", false),
        ("timely_public_release", "hedge_fund", false),
    ] {
        let mut b = board();
        hold_agendas(&mut b, print, 1, 1);
        let source = b.game.corp.scored[0].uid;
        let target = if print == "timely_public_release" {
            hand(&mut b, hidden)
        } else {
            install(&mut b, hidden, "rd")
        };
        act(&mut b, Corp);
        let actions = b.game.legal_actions();
        let ability = actions
            .iter()
            .find(|a| matches!(a,Action::Ability{uid,..} if *uid==source))
            .unwrap()
            .clone();
        // Only the Corp knows whether the private target is useful. Both
        // positions must keep the same response window for the opponent.
        let Action::Ability { uid, index } = ability else {
            unreachable!()
        };
        assert!(crate::priority::smart_ability(
            &b.game,
            uid,
            index,
            crate::priority::PaidWindow::Response
        ));
        assert_eq!(
            b.game.automation().useful_offer(&ability),
            valid,
            "{hidden}"
        );
        b.game.manual_windows[Corp as usize] = true;
        assert_eq!(b.game.legal_actions(), actions);
        exact(&mut b, ability);
        assert_eq!(piece(&b, source).agenda, 0);
        assert_eq!(b.game.actions().contains(&Action::Select(target)), valid);
    }
}
