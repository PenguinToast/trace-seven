//! Resolve real player commands through automatic windows. A cold read of
//! the authenticated positions must produce the identical take-back policy.
use super::super::{Command, board};
use super::{ManualMatch, SIDES, Timing};
use crate::native::matches::plan::Choice;
use serde_json::{Value, json};
use trace7_live::manual::{
    Action, Binding,
    Side::{self, Corp, Runner},
};

fn open(side: Side, identity: &str, servers: Value) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"undo", "target":{"kind":"points"}, "side":side.name(),"clicks":4,
        "corp":{"identity":identity,"credits":8,"hand":["hedge_fund"],"deck":["hedge_fund","palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
            "hand":["sure_gamble","mutual_favor"],"deck":["cleaver","sure_gamble","sure_gamble"]},
        "servers":servers
    })).unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    timing.settle(&mut game).unwrap();
    game
}

fn step(game: &mut ManualMatch, side: Side, action: Action, reversible: bool) {
    let mut timing = Timing::smart();
    let menu = game.menu(side);
    let index = menu
        .iter()
        .position(|a| *a == action)
        .unwrap_or_else(|| panic!("{action:?} missing from {menu:?}"));
    let prior = SIDES.map(|s| board::view(game, s));
    let before = game.clone();
    let token = before.trusted_game().disclosure();
    let mut decision = Command::select(&Choice::from(index), menu)
        .unwrap()
        .describe(side, game, Some(&prior));
    game.begin_recording();
    timing.configure(game);
    game.apply(side, game.revision(), index).unwrap();
    timing.settle_move(game, Some(side)).unwrap();
    decision.finish(game, token);
    assert_eq!(decision.reversible, reversible, "{action:?}");
    let binding = Binding {
        key: &[7; 32],
        id: "undo",
        seed: "puzzle/undo",
        formats: ["puzzle"; 2],
        step: game.revision() as u32,
    };
    let (_, frame) = binding.save_step(game, &decision.command, None).unwrap();
    let (restored, command) = binding.resume_step::<Command>(&frame).unwrap();
    let mut replayed = command.describe(side, &before, Some(&prior));
    replayed.finish(&restored, token);
    assert_eq!(replayed.reversible, reversible, "restored {action:?}");
    *game = restored;
}

fn play(game: &mut ManualMatch, side: Side, id: &str, reversible: bool) {
    let action = game
        .menu(side)
        .iter()
        .find(|a| {
            matches!(a, Action::Play { uid, .. }
        if game.trusted_game().piece(*uid).unwrap().id.name() == id)
        })
        .unwrap()
        .clone();
    step(game, side, action, reversible);
}

const CORP: &str = "the_syndicate_profit_over_principle";

#[test]
fn playing_from_grip_and_an_unseen_tutor_shuffle_are_safe_until_a_draw() {
    let mut game = open(Runner, CORP, json!([]));
    play(&mut game, Runner, "sure_gamble", true);
    play(&mut game, Runner, "mutual_favor", true);
    let menu = game.menu(Runner);
    assert_eq!(menu.len(), 2);
    let decline = menu.last().unwrap().clone();
    let cursor = game.trusted_game().random_index;
    step(&mut game, Runner, decline, true);
    assert!(game.trusted_game().random_index > cursor);
    step(&mut game, Runner, Action::Draw, false);
    step(&mut game, Runner, Action::Credit, true);
}

#[test]
fn the_private_question_identifies_the_card_before_it_moves() {
    let mut game = open(Corp, "nuvem_sa_law_of_the_land", json!([]));
    let top = game.trusted_game().corp.deck[0].uid;
    play(&mut game, Corp, "hedge_fund", false);
    assert_eq!(game.trusted_game().corp.deck[0].uid, top);
    step(&mut game, Corp, Action::Answer(true), true);
    assert!(
        game.trusted_game()
            .corp
            .discard
            .iter()
            .any(|p| p.uid == top)
    );
}

#[test]
fn a_public_approach_is_safe_until_the_ice_is_rezzed() {
    let mut game = open(
        Runner,
        CORP,
        json!([{"id":"rd","ice":[{"id":"palisade","rezzed":false}]}]),
    );
    step(&mut game, Runner, Action::Run("rd".into()), true);
    let rez = game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a, Action::Rez { .. }))
        .unwrap()
        .clone();
    step(&mut game, Corp, rez, false);
}

#[test]
fn both_the_offer_and_the_skip_of_an_off_window_rez_are_protected() {
    for root in ["mitra_aman", "manegarm_skunkworks"] {
        let mut game = open(
            Runner,
            CORP,
            json!([{"id":"remote1","ice":[{"id":"palisade","rezzed":false}],"root":[root]}]),
        );
        step(&mut game, Runner, Action::Run("remote1".into()), false);
        assert_eq!(game.trusted_game().side, Corp);
    }
}
