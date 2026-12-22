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

fn play(mut game: ManualMatch, level: u8, seed: &str) -> (bool, u64) {
    let mut runs = 0;
    for _ in 0..4200 {
        let actor = game.trusted_game().side;
        let Some(board) = game.acting_view(actor) else {
            break;
        };
        let choice =
            choose(&board, level).unwrap_or_else(|e| panic!("{seed} rev {}: {e}", game.revision()));
        runs += usize::from(board["actions"][choice]["kind"] == "run");
        game.apply(actor, game.revision(), choice)
            .unwrap_or_else(|e| {
                panic!(
                    "{seed} rev {} {}: {e}",
                    game.revision(),
                    board["actions"][choice]
                )
            });
    }
    assert!(runs > 0, "{seed} ended without a run");
    let winner = game.trusted_game().winner.unwrap_or_else(|| {
        panic!(
            "{seed} stalled at turn {}, phase {}",
            game.trusted_game().turn,
            game.trusted_game().phase_name()
        )
    });
    (winner.is_corp(), game.revision())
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
    let compare = |corp: &str, runner: &str, n: u8| {
        let pair = serde_json::to_vec(&[
            opponent(&Value::from(corp), Side::Corp).unwrap(),
            opponent(&Value::from(runner), Side::Runner).unwrap(),
        ])
        .unwrap();
        let mut corp_wins = 0;
        let mut decisions = 0;
        for i in 0..n {
            let seed = format!("t7-native-{corp}-{runner}-{i}");
            let game = ManualMatch::from_decks(&seed, &pair).unwrap();
            let (corp_won, steps) = play(game, i % 3, &seed);
            corp_wins += u8::from(corp_won);
            decisions += steps;
        }
        println!(
            "{corp} vs {runner} | {corp_wins}–{} | {decisions}",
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
}
