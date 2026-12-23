//! Engine fixtures for the cycle-by-cycle Corp tests. Keep the distinction
//! between direct effect resolution and an action with costs and restrictions.
use super::kitara::fire;
use super::*;

fn table() -> Board {
    let mut b = fixture(Corp);
    b.game.corp.clicks = 8;
    b
}

#[track_caller]
fn score(b: &mut Board, uid: Uid, choices: &[Want<'_>]) {
    b.present();
    exact(b, Action::Score(uid));
    complete(b, choices);
}

#[track_caller]
fn award(b: &mut Board, name: &str, choices: &[Want<'_>]) -> Uid {
    let uid = agenda(b, name, "new");
    score(b, uid, choices);
    uid
}

#[track_caller]
fn use_card(b: &mut Board, uid: Uid, choices: &[Want<'_>]) {
    b.present();
    ability(b, uid);
    complete(b, choices);
}

#[track_caller]
fn play_card(b: &mut Board, uid: Uid, choices: &[Want<'_>]) {
    complete(b, &[]);
    play(b, uid);
    complete(b, choices);
}

#[track_caller]
fn access(b: &mut Board, uid: Uid, choices: &[Want<'_>]) {
    run::access_root(&mut b.game, uid).unwrap();
    settle(b);
    complete(b, choices);
}

#[track_caller]
fn rez(b: &mut Board, uid: Uid, price: i16) {
    b.game.rez(uid, price).unwrap();
    settle(b);
    complete(b, &[]);
}

fn price(b: &Board, uid: Uid) -> i16 {
    piece(b, uid).id.card().cost.unwrap_or(0)
}

mod core;
fn agenda_counters(b: &mut Board, name: &str, count: i16) -> Uid {
    let mut card = copy(b, name);
    card.faceup = true;
    card.agenda = count;
    let uid = card.uid;
    b.game.enter_score_area(card, Corp, false).unwrap();
    uid
}

fn end(b: &mut Board) {
    b.game.corp.clicks = 0;
    b.present();
    exact(b, Action::EndTurn);
}
mod copies;
fn install_hand(b: &mut Board, uid: Uid, server: &str) {
    b.game.install_corp(uid, server.into(), 0).unwrap();
    settle(b);
    complete(b, &[]);
}
fn encounter(b: &mut Board, server: &str) {
    action(b, Runner);
    b.run(server);
    until(b, &[], |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
    });
}
mod creation;
fn view(b: &Board, side: Side) -> serde_json::Value {
    crate::view::view(&b.game, side, &b.game.actions())
}

fn start_run(b: &mut Board, server: &str) {
    complete(b, &[]);
    run::start(&mut b.game, server, None, trace7_cards::Run::ANY).unwrap();
}

fn ability_slot(b: &mut Board, uid: Uid, slot: usize, choices: &[Want<'_>]) {
    b.present();
    complete(b, &[]);
    exact(b, Action::Ability { uid, index: slot });
    complete(b, choices);
}

fn net(b: &mut Board, source: Uid, n: usize, choices: &[Want<'_>]) {
    b.game.damage_from(source, n, Damage::Net).unwrap();
    settle(b);
    complete(b, choices);
}
mod destiny;
mod honor;

fn start_triggers(b: &mut Board, picks: &[Want<'_>]) {
    b.game.corp_start_triggers().unwrap();
    settle(b);
    complete(b, picks);
}
fn attack(b: &mut Board, server: &str, choices: &[Want<'_>]) {
    action(b, Runner);
    b.run(server);
    complete(b, choices);
}

fn draw(b: &mut Board, count: usize, choices: &[Want<'_>]) {
    b.game.draw(Corp, count).unwrap();
    settle(b);
    complete(b, choices);
}
mod lunar;

fn guard(b: &mut Board, amount: i16) {
    let pay = Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(amount));
    until(b, &[Branch(true), Answer(true)], |b| {
        b.game.actions().contains(&pay)
    });
    exact(b, pay);
}
mod archives;
mod flashpoint;
mod genesis;
mod historical;
mod mumbad;
mod reboot;
mod reverie;
mod sansan;
mod spin;
