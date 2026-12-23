//! Counterparts to the direct fireSub and encounterIce audits. Most cases
//! isolate one printed instruction so neighboring rows cannot hide a failure.
use super::ice_rows::{add, encounter, fire, play, put, rez, table};
use crate::{
    Action, Game, Piece,
    Side::{Corp, Runner},
    Uid,
    corp_extra::orders::Choice as Order,
    run::{self, Choice, Window},
};

mod breaker_amounts;
mod card_outcomes;
mod choices;
mod optional;
mod outcomes;
mod triggers;

fn setup(print: &str, grip: usize) -> (Game, Uid) {
    let mut g = table();
    for _ in 0..grip {
        add(&mut g, "sure_gamble");
    }
    let ice = rez(&mut g, print, "hq");
    encounter(&mut g, ice);
    (g, ice)
}

fn has(pile: &[Piece], uid: Uid) -> bool {
    pile.iter().any(|p| p.uid == uid)
}

fn ids(pile: &[Piece]) -> Vec<Uid> {
    pile.iter().map(|p| p.uid).collect()
}

fn ended(g: &Game) -> bool {
    g.run.as_ref().is_none_or(|r| r.phase == Window::RunEnd)
}

fn zone(g: &mut Game, print: &str, where_: &str) -> Uid {
    let uid = add(g, print);
    let player = if has(&g.corp.hand, uid) {
        &mut g.corp
    } else {
        &mut g.runner
    };
    let index = player.hand.iter().position(|p| p.uid == uid).unwrap();
    let mut p = player.hand.remove(index);
    match where_ {
        "hand" => player.hand.push(p),
        "discard" => {
            p.faceup = p.id.card().side == Runner;
            player.discard.push(p);
        }
        "deck" => player.deck.insert(0, p),
        _ => panic!("unknown zone {where_}"),
    }
    uid
}

fn candidate(a: &Action) -> Option<Uid> {
    match a {
        Action::Select(uid)
        | Action::Discard(uid)
        | Action::Trash { uid, .. }
        | Action::CorpChoice(Order::Revealed(uid))
        | Action::Install {
            uid, server: None, ..
        }
        | Action::Runner(crate::runner::Choice::Pick(uid) | crate::runner::Choice::Trash(uid))
        | Action::Encounter(Choice::InstallIce(uid)) => Some(*uid),
        _ => None,
    }
}

fn targets(actions: &[Action]) -> Vec<Uid> {
    actions.iter().filter_map(candidate).collect()
}

fn pick(actions: &[Action], uid: Uid) -> Option<Action> {
    actions.iter().find(|a| candidate(a) == Some(uid)).cloned()
}

fn decline(actions: &[Action]) -> Option<Action> {
    actions
        .iter()
        .find(|a| {
            matches!(
                a,
                Action::Answer(false)
                    | Action::CorpChoice(Order::Decline)
                    | Action::Encounter(Choice::Decline)
            )
        })
        .cloned()
}

fn server(actions: &[Action], site: &str) -> Option<Action> {
    use trace7_cards::Central::{Archives, Hq, Rd};
    actions
        .iter()
        .find(|a| match a {
            Action::CorpChoice(Order::MoveTo(s) | Order::IceSlot { server: s, .. })
            | Action::Install {
                server: Some(s), ..
            } => s == site,
            Action::CorpChoice(Order::Server(s)) => s.id() == site,
            Action::Encounter(Choice::Redirect(dest)) => [Hq, Rd, Archives]
                .iter()
                .any(|s| s.id() == site && s.target() == *dest),
            _ => false,
        })
        .cloned()
}

#[track_caller]
fn row(
    g: &mut Game,
    ice: Uid,
    index: usize,
    select: impl FnMut(&Game, &[Action]) -> Option<Action>,
) {
    fire(g, ice, index);
    play(g, select);
}

#[track_caller]
fn first(g: &mut Game, ice: Uid, index: usize) {
    row(g, ice, index, |_, _| None);
}

fn bids(g: &Game, actions: &[Action], corp: i16, runner: i16) -> Option<Action> {
    let target = Action::Bid(if g.side == Corp { corp } else { runner });
    actions.contains(&target).then_some(target)
}

fn pick_sub(a: &[Action], index: usize) -> Option<Action> {
    a.iter()
        .find(|c| {
            matches!(c,Action::Encounter(Choice::Sub(i)) if *i==index)
                || matches!(c, Action::CorpChoice(Order::Subroutine(i)) if usize::from(*i)==index)
        })
        .cloned()
}

mod historical;
