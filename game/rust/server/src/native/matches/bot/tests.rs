use super::super::fixed_game;
use super::*;
use crate::native::rooms::deck::opponent;
use trace7_command::Side;
use trace7_live::manual::ManualMatch;

#[test]
fn a_payout_uses_the_visible_counters_of_the_selected_copy() {
    let mut board = serde_json::json!({
        "side":"runner", "phase":"action", "runner":{"credits":2,"clicks":3},
        "rig":[{"id":"telework_contract","uid":"a","counters":{"credit":3}},
               {"id":"pennyshaver","uid":"b","counters":{"credit":2}}],
        "actions":[
            {"kind":"credit"},
            {"kind":"ability","id":"pennyshaver","card":"b"}
        ]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board["rig"][1]["counters"]["credit"] = 0.into();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn only_the_declared_income_mode_is_used_to_raise_credits() {
    let board = serde_json::json!({
        "side":"corp", "phase":"action", "corp":{"credits":1,"clicks":2},
        "actions":[
            {"kind":"ability","id":"working_prototype","card":"p","abilityMode":"return-resource"},
            {"kind":"credit"},
            {"kind":"ability","id":"working_prototype","card":"p","abilityMode":"gain"}
        ]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
}

#[test]
fn refill_survives_an_optional_run_and_trash_only_credits_do_not_count_as_income() {
    let mut board = serde_json::json!({
        "side":"runner", "phase":"action", "runner":{"credits":4,"clicks":3},
        "actions":[
            {"kind":"play","id":"azimat","creditCost":1},
            {"kind":"credit"},
            {"kind":"play","id":"carpe_diem","creditCost":1}
        ]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board["actions"].as_array_mut().unwrap().pop();
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn never_repeat_a_free_ability_when_the_window_can_close() {
    use serde_json::json;
    let mut board = json!({
        "side":"runner", "phase":"movement",
        "actions":[{"kind":"ability"},{"kind":"continue"}]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board["actions"] = json!([
        {"kind":"choice","pickPurpose":"optional","answer":true},
        {"kind":"choice","pickPurpose":"optional","answer":false}
    ]);
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

fn play(mut game: ManualMatch, level: u8, seed: &str) -> (bool, u64, usize, usize) {
    let (mut runs, mut basic) = (0, 0);
    for _ in 0..4200 {
        let actor = game.trusted_game().side;
        let Some(board) = game.acting_view(actor) else {
            break;
        };
        let choice =
            choose(&board, level).unwrap_or_else(|e| panic!("{seed} rev {}: {e}", game.revision()));
        basic += usize::from(board["actions"][choice]["kind"] == "run");
        game.begin_recording();
        game.apply(actor, game.revision(), choice)
            .unwrap_or_else(|e| {
                panic!(
                    "{seed} rev {} {}: {e}",
                    game.revision(),
                    board["actions"][choice]
                )
            });
        runs += game
            .trusted_game()
            .activity()
            .events
            .iter()
            .filter(|entry| matches!(entry.fact, trace7_live::manual::Occurrence::RunStarted(_)))
            .count();
    }
    assert!(runs >= basic, "{seed} missed a basic run in the journal");
    assert!(runs > 0, "{seed} ended without a run");
    let winner = game.trusted_game().winner.unwrap_or_else(|| {
        panic!(
            "{seed} stalled at turn {}, phase {}",
            game.trusted_game().turn,
            game.trusted_game().phase_name()
        )
    });
    (winner.is_corp(), game.revision(), runs, basic)
}

#[test]
fn both_seats_finish_registered_games_from_their_own_views() {
    for (format, level) in [("starter", 0), ("boosted", 1), ("boosted", 2)] {
        play(fixed_game("native-solo", format), level, format);
    }
}

#[test]
#[ignore = "play the full library comparison described in rust/AI.md"]
fn compare_library_decks() {
    // Use the room resolver so all presets go through ordinary registration.
    let mut basic_total = 0;
    let mut compare = |corp: &str, runner: &str, n: u8| {
        let pair = serde_json::to_vec(&[
            opponent(&Value::from(corp), Side::Corp).unwrap(),
            opponent(&Value::from(runner), Side::Runner).unwrap(),
        ])
        .unwrap();
        let mut corp_wins = 0;
        let (mut decisions, mut runs, mut basics) = (0, 0, 0);
        for i in 0..n {
            let seed = format!("t7-native-{corp}-{runner}-{i}");
            let game = ManualMatch::from_decks(&seed, &pair).unwrap();
            let (corp_won, steps, initiated, basic) = play(game, i % 3, &seed);
            corp_wins += u8::from(corp_won);
            decisions += steps;
            runs += initiated;
            basics += basic;
            basic_total += basic;
        }
        println!(
            "{corp} vs {runner} | {corp_wins}–{} | {decisions} | {runs} runs ({basics} basic)",
            n - corp_wins
        );
    };
    compare("starter-corp", "starter-runner", 12);
    compare("boosted-corp", "boosted-runner", 12);
    for corp in [
        "spar-hb",
        "spar-jinteki",
        "spar-nbn",
        "spar-weyland",
        "switchyard",
    ] {
        for runner in [
            "nightshift",
            "spar-anarch",
            "spar-criminal",
            "spar-shaper",
            "adv-anarch",
        ] {
            compare(corp, runner, 3);
        }
    }
    assert!(basic_total > 0, "no basic runs across the deck comparison");
}

#[test]
fn route_uses_the_visible_ice_and_the_actual_breaker_budget() {
    let mut board = serde_json::json!({
        "side":"runner","phase":"action","runner":{"credits":5,"clicks":2},
        "corp":{"deck":8}, "rig":[{"id":"cleaver","strength":3}],
        "servers":[{"id":"rd","ice":[]},
            {"id":"remote1","root":[{"seenId":"above_the_law"}],
             "ice":[{"id":"palisade","rezzed":true,"strength":3,
                      "subs":[{"subEffect":{"end":"run"}}]}]}],
        "actions":[{"kind":"run","server":"rd"},{"kind":"run","server":"remote1"}]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board["runner"]["credits"] = 0.into();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board["runner"]["credits"] = 8.into();
    board["rig"] = serde_json::json!([{"id":"unity","strength":7}]);
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn traces_defend_a_tie_and_conserve_an_unwinnable_bid() {
    let mut board = serde_json::json!({
        "side":"runner","phase":"choice","runner":{"credits":2},"corp":{"credits":3},
        "traceBid":{"base":2,"corp":1,"link":1},
        "actions":[{"kind":"choice","mode":1},{"kind":"choice","mode":2},{"kind":"choice","mode":0}]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board["traceBid"]["corp"] = 2.into();
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board["side"] = "corp".into();
    board["traceBid"] = serde_json::json!({"base":1,"link":1,"runner":1,"runnerFirst":true});
    // The Corp needs to exceed link, even when the Runner bids first.
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn prefers_the_cheapest_complete_quote_and_breaks_lethal_rows_first() {
    let mut board = serde_json::json!({
        "side":"runner","phase":"encounter-ice","runner":{"credits":4,"hand":[{}]},
        "run":{"server":"hq","ice":"layer"},
        "servers":[{"id":"hq","ice":[{"uid":"layer","subs":[
            {"subEffect":{"credit":true}},{"subEffect":{"damage":2}}
        ]}]}],
        "actions":[{"kind":"dynamic-ability","dynamic":"auto-pump-and-break","creditCost":4},
            {"kind":"continue"},
            {"kind":"dynamic-ability","dynamic":"auto-pump-and-break","creditCost":2}]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board["actions"] = serde_json::json!([
        {"kind":"choice","subIndex":0,"subEffect":{"credit":true}},
        {"kind":"choice","subIndex":1,"subEffect":{"damage":2}}
    ]);
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn can_win_this_turn_before_starting_a_second_score_window() {
    let board = serde_json::json!({
        "side":"corp","phase":"action","corp":{"credits":2,"clicks":2,"points":5},
        "servers":[{"id":"remote1","root":[{"uid":"a","id":"above_the_law","advancement":4}]},
          {"id":"remote2","root":[{"uid":"b","id":"above_the_law","advancement":4,"counters":{"advancement":2}}]}],
        "actions":[{"kind":"advance","id":"above_the_law","card":"a"},
                  {"kind":"advance","id":"above_the_law","card":"b"},{"kind":"credit"}]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn forecast_reserves_the_second_operation_cost_and_requires_a_flatline() {
    let mut board = serde_json::json!({
        "side":"corp","phase":"action","corp":{"credits":6,"clicks":3,
            "hand":[{"id":"distributed_tracing","uid":"tag"},{"id":"end_of_the_line","uid":"hit"},{"id":"hedge_fund","uid":"money"}]},
        "runner":{"credits":5,"hand":[{},{},{}],"tags":0},
        "actions":[{"kind":"play","id":"hedge_fund","card":"money","creditCost":5},
                   {"kind":"play","id":"distributed_tracing","card":"tag","creditCost":3,"clickCost":2}]
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board["corp"]["clicks"] = 2.into();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board["corp"]["clicks"] = 3.into();
    board["corp"]["credits"] = 5.into();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board["corp"]["credits"] = 6.into();
    board["runner"]["hand"] = serde_json::json!([{}, {}, {}, {}]);
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn a_jack_out_between_hits_only_counts_rows_still_to_fire() {
    let mut board = serde_json::json!({
        "side":"runner","runner":{"credits":5,"hand":[{}]},
        "run":{"server":"rd","ice":"outer"},
        "servers":[{"id":"rd","ice":[{"uid":"outer","rezzed":true,"subs":[
            {"fired":true,"subEffect":{"damage":2}},
            {"subEffect":{"damage":2}}
        ]}]}],
        "actions":[{"kind":"choice","pickPurpose":"jackOut","answer":false},
                   {"kind":"choice","pickPurpose":"jackOut","answer":true}]
    });
    for level in 0..=ARCHITECT {
        assert_eq!(choose(&board, level), Ok(1));
    }
    board["servers"][0]["ice"][0]["subs"][1]["broken"] = true.into();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn priced_runs_reserve_the_played_card_and_tally_damage_across_layers() {
    let mut board = serde_json::json!({
        "side":"runner","corp":{"deck":8},"runner":{"credits":5,"hand":[{},{},{},{}]},
        "servers":[{"id":"rd","ice":[
            {"rezzed":true,"subs":[{"subEffect":{"damage":2}}]},
            {"rezzed":true,"subs":[{"subEffect":{"damage":2}}]}
        ]}],
        "actions":[{"kind":"play","id":"jailbreak","creditCost":1,"runTargets":["rd"]},{"kind":"credit"}]
    });
    for level in 0..=ARCHITECT {
        assert_eq!(choose(&board, level), Ok(1));
    }
    board["servers"][0]["ice"] = serde_json::json!([]);
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}
