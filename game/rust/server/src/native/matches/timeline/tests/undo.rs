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
    position(side, identity, servers, |_| {})
}

fn position(
    side: Side,
    identity: &str,
    servers: Value,
    setup: impl FnOnce(&mut Value),
) -> ManualMatch {
    let mut opening = json!({
        "id":"undo", "target":{"kind":"points"}, "side":side.name(),"clicks":4,
        "corp":{"identity":identity,"credits":8,"hand":["hedge_fund"],"deck":["hedge_fund","palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
            "hand":["sure_gamble","mutual_favor"],"deck":["cleaver","sure_gamble","sure_gamble"]},
        "servers":servers
    });
    setup(&mut opening);
    let mut game = ManualMatch::from_puzzle(&opening).unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    timing.settle(&mut game).unwrap();
    game
}

fn step(game: &mut ManualMatch, side: Side, action: Action, reversible: bool) {
    timed(game, &mut Timing::smart(), side, action, reversible);
}

fn timed(
    game: &mut ManualMatch,
    timing: &mut Timing,
    side: Side,
    action: Action,
    reversible: bool,
) {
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
    timing.before_choice(game, index).unwrap();
    timing.plan_approach(game, index, false).unwrap();
    game.apply(side, game.revision(), index).unwrap();
    timing.settle_move(game, Some(side)).unwrap();
    decision.finish(game, token);
    assert_eq!(decision.reversible, reversible, "{action:?}");
    let heist = game.trusted_game().heist.is_some();
    let binding = Binding {
        key: &[7; 32],
        id: "undo",
        seed: if heist {
            "after-hours/exchange"
        } else {
            "puzzle/undo"
        },
        formats: [if heist { "open" } else { "puzzle" }; 2],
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
    step(&mut game, Runner, Action::Credit, true);
    play(&mut game, Runner, "sure_gamble", true);
    assert!(
        game.trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.id.name() == "sure_gamble")
    );
    play(&mut game, Runner, "mutual_favor", true);
    let menu = game.menu(Runner);
    assert_eq!(menu.len(), 2);
    assert!(
        game.view(Runner).unwrap()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|offer| offer["kind"] == "select")
    );
    let decline = Action::Runner(trace7_rules::runner::Choice::Decline);
    let cursor = game.trusted_game().random_index;
    let handles: Vec<_> = game
        .trusted_game()
        .runner
        .deck
        .iter()
        .map(|p| p.handle)
        .collect();
    step(&mut game, Runner, decline, true);
    assert!(game.trusted_game().random_index > cursor);
    assert!(
        game.trusted_game()
            .runner
            .deck
            .iter()
            .all(|p| !handles.contains(&p.handle))
    );
    step(&mut game, Runner, Action::Draw, false);
}

#[test]
fn the_private_question_identifies_the_card_before_it_moves() {
    let mut game = position(Corp, "nuvem_sa_law_of_the_land", json!([]), |p| {
        p["corp"]["deck"] = json!(["palisade", "hedge_fund"]);
    });
    let top = game.trusted_game().corp.deck[0].uid;
    play(&mut game, Corp, "hedge_fund", false);
    assert_eq!(game.trusted_game().corp.deck[0].uid, top);
    assert_eq!(
        game.view(Corp).unwrap()["focus"]["id"],
        game.trusted_game().corp.deck[0].id.name()
    );
    assert!(game.view(Runner).unwrap().get("focus").is_none());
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
    assert_eq!(game.trusted_game().side, Corp);
    let rez = game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a, Action::Rez { .. }))
        .unwrap()
        .clone();
    step(&mut game, Corp, rez, false);
    step(&mut game, Runner, Action::Continue, true);
    assert!(game.trusted_game().run.is_none());

    let mut other = open(
        Runner,
        CORP,
        json!([{"id":"remote1","root":["magistrate_revontulet"]}]),
    );
    step(&mut other, Runner, Action::Run("hq".into()), true);
    step(&mut other, Runner, Action::Continue, false);
    assert_eq!(other.view(Corp).unwrap()["pause"]["reason"], "ability");
}

#[test]
fn both_the_offer_and_the_skip_of_an_off_window_rez_are_protected() {
    for root in ["mitra_aman", "manegarm_skunkworks"] {
        let mut game = open(
            Runner,
            CORP,
            json!([{"id":"remote1","ice":[{"id":"palisade","rezzed":false}],"root":[root]}]),
        );
        step(&mut game, Runner, Action::Credit, true);
        step(&mut game, Runner, Action::Run("remote1".into()), false);
        assert_eq!(game.trusted_game().side, Corp);
        assert_eq!(
            game.trusted_game().window(),
            Some(if root == "mitra_aman" {
                "initiation"
            } else {
                "approach-ice"
            })
        );
    }
}

/// Match the public Runner seat as well as the undo bit. A prepared,
/// held or permanent pause cannot reveal which private card warranted it.
fn approach(print: &str, site: &str, policy: &str, reversible: bool) -> Value {
    let mut game = open(Runner, CORP, json!([{"id":site,"root":[print]}]));
    let root = game.trusted_game().server(site).unwrap().root[0].uid;
    let mut timing = Timing::smart();
    timing.update(Runner, "stop/movement/pass").unwrap();
    timed(
        &mut game,
        &mut timing,
        Runner,
        Action::Run("hq".into()),
        true,
    );
    assert_eq!(game.view(Runner).unwrap()["phase"], "movement");
    match policy {
        "smart" => {}
        "ask" => {
            crate::native::KEY.get_or_init(|| [42; 32]);
            let m: super::Match = serde_json::from_value(json!({
                "id":"undo","title":"Undo","seed":"puzzle/undo","at":1,"room":"abc",
                "revision":1,"branch":1,"head":1,"score":{},"seats":crate::native::matches::test_seats()
            })).unwrap();
            let mut view = json!({});
            timing.expose_preparation(&m, &game, Corp, &mut view);
            let ask = view["prepare"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == "ask")
                .unwrap();
            timing
                .prepare(&m, &game, Corp, ask["key"].as_str().unwrap())
                .unwrap();
        }
        key => {
            timing.update(Corp, key).unwrap();
        }
    }
    timed(&mut game, &mut timing, Runner, Action::Continue, reversible);
    assert_eq!(game.trusted_game().window(), Some("approach-server"));
    assert_eq!(game.trusted_game().side, Corp);
    assert_eq!(
        game.menu(Corp)
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==root)),
        print != "offworld_office"
    );
    game.view(Runner).unwrap()
}

#[test]
fn held_always_and_prepared_stops_bluff_an_offsite_rez_without_an_undo_signal() {
    let natural = approach("magistrate_revontulet", "remote1", "smart", false);
    for mode in ["hold", "stop/approach-server/always", "ask"] {
        for print in ["offworld_office", "magistrate_revontulet"] {
            let bluff = approach(print, "remote1", mode, false);
            assert_eq!(bluff, natural, "{mode} {print}");
        }
        approach("manegarm_skunkworks", "hq", mode, true);
    }
}

#[test]
fn public_swap_bluffs_are_safe_but_conditional_approaches_protect_both_hq_answers() {
    for able in [false, true] {
        for target in ["palisade", "hedge_fund"] {
            let mut game = position(Runner, CORP, json!([{"id":"hq","ice":["tithe"]}]), |p| {
                p["corp"]["hand"] = json!([target]);
                p["corp"]["scored"] = json!([{"id":"project_yagi_uda","counters":{"agenda":1}}]);
            });
            let mut timing = Timing::smart();
            if able {
                timing.update(Corp, "stop/approach-ice/able").unwrap();
            }
            timed(
                &mut game,
                &mut timing,
                Runner,
                Action::Run("hq".into()),
                !able,
            );
            assert_eq!(
                game.trusted_game().side == Corp,
                !able || target == "palisade",
                "{able} {target}"
            );
            assert!(game.view(Runner).unwrap()["pause"].get("key").is_none());
        }
    }
}

#[test]
fn archive_reveal_is_a_barrier_only_for_previously_hidden_cards() {
    for faceup in [true, false] {
        let mut game = position(Runner, CORP, json!([]), |p| {
            p["corp"]["discard"] = json!([{"id":"offworld_office","faceup":faceup}]);
        });
        let agenda = game.trusted_game().corp.discard[0].uid;
        step(&mut game, Runner, Action::Run("archives".into()), true);
        // A paused Corp can use a free undo to learn whether the Runner
        // continued or jacked out. An implicit pass is part of the Runner's
        // own move and the Runner already knows their answer.
        let mut queued = game.trusted_game().clone();
        queued.apply(Action::Continue).unwrap();
        assert_eq!(queued.side, Corp);
        assert!(queued.movement_queued(Runner));
        let barrier = queued.disclosure();
        let mut manual = queued.clone();
        manual.apply(Action::Continue).unwrap();
        assert!(!manual.reversible_since(barrier));
        queued.apply_automatic(Action::Continue).unwrap();
        assert!(queued.reversible_since(barrier));
        step(&mut game, Runner, Action::Continue, faceup);
        assert_eq!(
            game.view(Runner).unwrap()["accessing"]["id"],
            "offworld_office"
        );
        step(
            &mut game,
            Runner,
            Action::Encounter(trace7_rules::run::Choice::Steal),
            true,
        );
        assert!(
            game.trusted_game()
                .runner
                .scored
                .iter()
                .any(|p| p.uid == agenda)
        );
    }
}

#[test]
fn an_empty_hq_scout_is_private_information_but_the_next_credit_is_safe() {
    use trace7_heist::{
        Job,
        opponent::{Division, Faction, Opponent},
    };
    let seed = "after-hours";
    let request = json!({"edition":trace7_heist::EDITION,"job":"lab","attempt":2,
        "security":1,"signature":"docklands_pass"});
    let mut attempt = crate::native::account::heist::entry(&request, None, seed).unwrap();
    attempt.opponent = Opponent {
        corp: Faction::Jinteki,
        division: Division::Jinteki,
    };
    for destination in [Job::Relay, Job::Exchange] {
        attempt = attempt.advance(false, Some(destination), None).unwrap();
    }
    assert_eq!(attempt.route.job, Job::Exchange);
    let deal = attempt.briefing().deal(seed).unwrap();
    let mut opening = ManualMatch::from_heist("after-hours/exchange", attempt, deal).unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut opening);
    let keep = opening
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Keep)
        .unwrap();
    opening.apply(Runner, 0, keep).unwrap();
    timing.settle(&mut opening).unwrap();
    // Start a test position after moving the hand back to R&D. Preserve
    // the dealt opponent's real scouting profile with an empty HQ.
    let mut empty = opening.trusted_game().clone();
    empty.corp.deck.append(&mut empty.corp.hand);
    empty.generation = 0;
    let mut game = ManualMatch::opened(empty);
    step(&mut game, Runner, Action::Run("hq".into()), true);
    while game.trusted_game().side == Corp {
        step(&mut game, Corp, Action::Continue, true);
    }
    step(&mut game, Runner, Action::Continue, false);
    let view = game.view(Runner).unwrap();
    assert_eq!(view["heist"]["scouted"], json!(["hq"]));
    assert_eq!(view["heist"]["progress"], 0);
    step(&mut game, Runner, Action::Credit, true);
}
