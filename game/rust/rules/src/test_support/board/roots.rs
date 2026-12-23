//! Live Corp roots. Seed the starter deal as in tests/matches/roots.ts, then
//! play each selected public offer on both the live and reopened board.
use super::{
    Board,
    identity::{copy, hand, identity, top},
};
use crate::{
    Action, Phase, Piece,
    Side::{Corp, Runner},
    Uid, id,
};
use serde_json::Value;

mod access;
mod actions;
mod defense;
mod economy;

pub(super) fn table() -> Board {
    Board::start(crate::test_support::rig::starter(), "rules".into())
}

// Optional listeners in the reference fixture are registered from the deal.
pub(super) fn with_corp_card(print: &str) -> Board {
    let mut decks = crate::test_support::rig::starter_decks();
    let card = id(print).unwrap();
    decks[0].copies.retain(|&p| p != card);
    decks[0].copies.push(card);
    Board::start(
        crate::Game::new("listeners", decks).unwrap(),
        "listeners".into(),
    )
}

pub(super) fn archived(b: &mut Board, print: &str) -> Uid {
    let card = copy(b, print);
    let uid = card.uid;
    b.game.corp.discard.insert(0, card);
    uid
}

pub(super) fn install(b: &mut Board, print: &str, site: &str) -> Uid {
    let uid = hand(b, print);
    let g = &mut b.game;
    if id(print).unwrap().card().side == Runner {
        crate::runner::install_free(g, uid).unwrap();
    } else {
        g.install_corp(uid, site.into(), 0).unwrap();
    }
    g.settle().unwrap();
    if g.phase == Phase::Replace {
        g.apply(Action::Answer(false)).unwrap();
    }
    if matches!(
        g.runner_pending,
        Some(crate::runner::Pending::Memory { .. })
    ) {
        g.apply(Action::Runner(crate::runner::Choice::Keep))
            .unwrap();
    }
    assert!(g.installed().any(|p| p.uid == uid), "{print}");
    uid
}

pub(super) fn live(b: &mut Board, print: &str, site: &str) -> Uid {
    let uid = install(b, print, site);
    b.game.rez(uid, 0).unwrap();
    b.game.settle().unwrap();
    assert!(piece(b, uid).rezzed, "{print}");
    uid
}

pub(super) fn piece(b: &Board, uid: Uid) -> &Piece {
    b.game.piece(uid).unwrap()
}

pub(super) fn edit(b: &mut Board, uid: Uid) -> &mut Piece {
    b.game.piece_mut(uid).unwrap()
}

pub(super) fn has(pile: &[Piece], uid: Uid) -> bool {
    pile.iter().any(|p| p.uid == uid)
}

pub(super) fn installed(b: &Board, uid: Uid) -> bool {
    b.game.installed().any(|p| p.uid == uid)
}

pub(super) fn site(b: &Board, uid: Uid) -> String {
    b.game
        .servers
        .iter()
        .find(|s| has(&s.root, uid) || has(&s.ice, uid))
        .unwrap()
        .id
        .clone()
}

pub(super) fn begin(b: &mut Board) {
    b.kind("keep");
    b.kind("keep");
}

#[track_caller]
pub(super) fn start(b: &mut Board) {
    begin(b);
    finish(b);
}

fn begin_runner(b: &mut Board) {
    b.kind("keep");
    // The TS positions start on the Runner's turn, with no prior Corp draw.
    b.game.begin_turn(Runner).unwrap();
    b.game.settle().unwrap();
    b.present();
}

pub(super) fn runner(b: &mut Board) {
    begin_runner(b);
    finish(b);
    assert_eq!(b.game.active, Runner);
}

pub(super) fn attack(b: &mut Board, root: Uid) {
    runner(b);
    b.run(&site(b, root));
}

#[track_caller]
pub(super) fn through(b: &mut Board, stop: impl Fn(&Board) -> bool) {
    for _ in 0..48 {
        if stop(b) {
            return;
        }
        let menu = b.game.actions();
        let offers = b.offers();
        let i = menu
            .iter()
            .enumerate()
            .position(|(i, a)| {
                matches!(a, Action::Continue | Action::Bid(0)) || offers[i]["access"] == "leave"
            })
            .unwrap_or_else(|| {
                panic!("unexpected menu in {:?}: {menu:?} {offers:?}", b.game.phase)
            });
        b.choose_index(i, None);
    }
    panic!("timing loop");
}

#[track_caller]
pub(super) fn finish(b: &mut Board) {
    through(b, |b| b.game.phase == Phase::Action);
    assert!(b.game.run.is_none());
}

#[track_caller]
pub(super) fn during(b: &mut Board, pick: impl Fn(&Value) -> bool) {
    through(b, |b| b.offers().iter().any(&pick));
    b.choose(pick);
}

#[track_caller]
pub(super) fn question(b: &mut Board, root: Uid) {
    through(b, |b| {
        !b.game.actions().contains(&Action::Bid(0))
            && (b.game.prompt.is_some()
                || b.game.run.as_ref().is_some_and(|r| {
                    r.focus.is_some() && !b.game.actions().contains(&Action::Continue)
                }))
    });
    let source = b
        .game
        .prompt
        .as_ref()
        .map(|p| p.source)
        .or_else(|| b.game.run.as_ref()?.focus);
    assert_eq!(
        source,
        Some(root),
        "expected {} on {:?}",
        piece(b, root).id.name(),
        b.game.actions()
    );
}

#[track_caller]
pub(super) fn answer(b: &mut Board, root: Uid, yes: bool) {
    question(b, root);
    if let Some(i) = b
        .game
        .actions()
        .iter()
        .position(|a| *a == Action::Answer(yes))
    {
        b.choose_index(i, None)
    } else {
        b.choose(|a| a["answer"] == yes)
    }
}

#[track_caller]
pub(super) fn select(b: &mut Board, root: Uid, target: Uid) {
    question(b, root);
    let handle = b.game.uid(target);
    b.choose(|a| a["card"] == handle);
}

#[track_caller]
pub(super) fn decline(b: &mut Board, root: Uid) {
    question(b, root);
    b.choose(|a| {
        a["answer"] == false
            || a["mode"] == "decline"
            || a["mode"] == "done"
            || a["defaultDecline"] == true
    });
}

#[track_caller]
pub(super) fn amount(b: &mut Board, root: Uid, n: i16) {
    question(b, root);
    b.choose(|a| {
        a["mode"] == n
            || a["bid"] == n
            || a["amountOffer"]["value"] == n
            || a["mode"].as_str().and_then(|s| s.parse::<i16>().ok()) == Some(n)
    });
}

#[track_caller]
pub(super) fn activate(b: &mut Board, root: Uid) {
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "ability" && a["card"] == handle);
}

#[track_caller]
fn action_index(b: &Board, target: &Action) -> usize {
    let menu = b.game.actions();
    let index = menu
        .iter()
        .position(|a| a == target)
        .unwrap_or_else(|| panic!("missing {target:?} in {menu:?}"));
    assert!(!b.offers()[index].is_null());
    index
}

#[track_caller]
pub(super) fn choose_action(b: &mut Board, target: Action) {
    b.choose_index(action_index(b, &target), None);
}

#[track_caller]
pub(super) fn ability(b: &mut Board, uid: Uid, index: usize) {
    choose_action(b, Action::Ability { uid, index });
}

// Script an explicit pass or move with no Smart auto-passes, retaining the
// same before/after recovery checks as Board::choose_index.
#[track_caller]
pub(super) fn explicit(b: &mut Board, action: Action) {
    action_index(b, &action);
    let mut cold = b.reopen();
    let step = |board: &mut Board| {
        board.game.begin_recording();
        board.game.apply_and_offer(action.clone()).unwrap()
    };
    assert_eq!(step(b), step(&mut cold));
    assert_eq!(b.game.activity(), cold.game.activity());
    b.compare(&cold);
}

#[test]
fn poetri_installs_an_optional_facedown_access_in_the_breached_central() {
    let mut b = table();
    let corp = identity(&mut b, "poetri_luxury_brands_all_the_rage");
    let upgrade = hand(&mut b, "manegarm_skunkworks");
    let agenda = top(&mut b, "offworld_office");
    runner(&mut b);
    b.run("rd");
    during(&mut b, |a| a["access"] == "steal");
    select(&mut b, corp, upgrade);
    assert!(has(&b.game.runner.scored, agenda));
    b.choose(|r| r["server"] == "rd" || r["mode"] == "rd");
    assert_eq!(site(&b, upgrade), "rd");
    assert_eq!(b.game.side, Runner);
    let view = crate::view::view(&b.game, Runner, &b.game.actions());
    assert_eq!(
        view["promptMessage"]["args"]["0"]["key"],
        "the newly installed root card"
    );
    assert!(!view.to_string().to_lowercase().contains("manegarm"));
    for include in [true, false] {
        let mut branch = b.reopen();
        answer(&mut branch, upgrade, include);
        finish(&mut branch);
        assert_eq!(branch.accesses, vec!["rd"; 1 + usize::from(include)]);
    }
}

mod locks;

mod movements;

mod pricing;

mod responses;

mod consequences;

mod events;

mod passive;

mod runs;

mod timing;

mod upgrades;

mod investments;

mod turns;

mod trash;
