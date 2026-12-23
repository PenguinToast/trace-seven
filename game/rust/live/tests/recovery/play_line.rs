//! Shared test-only runner for frozen native decisions and historical
//! transcript comparisons. Resolve the recorded move by physical copy and
//! terms, independently of menu position or translated labels.
use serde_json::Value;
use trace7_live::manual::{
    Game, ManualMatch, id,
    priority::{self, Decision, Mode},
    view,
};
use trace7_rules::Deck;

// tests/recovery/chains.mjs::warehouse opens with the first Warehouse
// route, a Criminal lead and Jinteki, independent of the drawn cards.
fn warehouse_game(seed: &str) -> Game {
    use trace7_heist::{
        Attempt, Job, Route,
        loadout::{Loadout, Runner},
        opponent::{Division, Faction, Opponent},
    };
    let signature = id("docklands_pass").unwrap();
    let route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
    let loadout = Loadout {
        runner: Runner::Criminal,
        signature,
        kit_count: Some(1),
        loot: vec![],
        suppliers: vec![],
        guests: vec![],
        lead: None,
        lender: None,
        gear: None,
        sideboard: None,
    };
    let opponent = Opponent {
        corp: Faction::Jinteki,
        division: Division::Jinteki,
    };
    let attempt = Attempt::new(route, loadout, opponent, 1).unwrap();
    let deal = attempt.briefing().deal(seed).unwrap();
    Game::from_heist(seed, attempt, deal).unwrap()
}

pub(super) fn opening_game(sample: &Value, board: &Value) -> Game {
    let saved = &sample["match"];
    let seed = saved["seed"].as_str().unwrap();
    let decks = ["corp", "runner"].map(|side| {
        let counts: std::collections::BTreeMap<String, u32> =
            serde_json::from_value(saved["lists"][side].clone()).unwrap();
        Deck {
            identity: id(board[side]["identity"]["id"].as_str().unwrap()).unwrap(),
            format: board[side]["format"].as_str().unwrap_or("starter").into(),
            copies: counts
                .iter()
                .flat_map(|(name, &n)| std::iter::repeat_n(id(name).unwrap(), n as usize))
                .collect(),
        }
    });
    match sample["match"]["job"].as_str() {
        Some("warehouse") => warehouse_game(seed),
        None => Game::recorded_deal(seed, decks, None).unwrap(),
        Some(job) => panic!("Unknown legacy setup {job}"),
    }
}

pub(super) fn smart_opening(g: Game) -> ManualMatch {
    let mut game = ManualMatch::opened(g);
    game.set_priority([false; 2], false, false);
    game.set_start_smart([true; 2]);
    game.set_smart(true, [true; 2]);
    game
}

pub(super) fn settle(game: &mut ManualMatch) {
    for _ in 0..64 {
        let g = game.trusted_game();
        let side = g.side;
        match priority::policy(g, game.menu(side), Mode::Smart, true) {
            Decision::Stop => return,
            Decision::Combine => game.combine().unwrap(),
            Decision::Pass(i) => game.apply_automatic(side, game.revision(), i).unwrap(),
        }
    }
    panic!("automatic paid windows did not settle")
}

pub(super) fn choose(game: &mut ManualMatch, pick: &Value, context: &str) {
    let g = game.trusted_game();
    let side = g.side;
    let rows = game
        .menu(side)
        .iter()
        .map(|a| view::action(g, a))
        .collect::<Vec<_>>();
    let choices = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| {
            pick.as_object()
                .unwrap()
                .iter()
                .all(|(name, value)| &row[name] == value)
                .then_some(i)
        })
        .collect::<Vec<_>>();
    let [index] = choices.as_slice() else {
        panic!(
            "{context} expected {pick} at {:?}, got {rows:?}",
            g.phase_name()
        );
    };
    game.begin_recording();
    game.apply(side, game.revision(), *index).unwrap();
    settle(game);
}
