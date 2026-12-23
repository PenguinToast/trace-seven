//! tests/server/frozenPositions.test.ts:91. Exercise each original decision
//! from a freshly opened native checkpoint. The immutable archive is the
//! oracle for both private piles and both public boards at *every* boundary.
//! No signed TS menu, displayed label or positional index is a Rust action.
#[path = "forks.rs"]
mod forks;
#[path = "isolated.rs"]
mod isolated;
#[path = "prior.rs"]
mod prior;

use super::{Checkpoint, FIXTURES, Value, history, metadata};
use serde_json::json;
use std::sync::LazyLock;
use trace7_archive::Position;
use trace7_live::{
    Viewer,
    manual::{
        Binding, Frame, Game, ManualMatch, Side, id,
        priority::{self, Decision, Mode},
        view,
    },
};
use trace7_rules::{Deck, Player};

static CHOICES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("choices.json")).unwrap());
static CASES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../tests/recovery/cases.json")).unwrap()
});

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

fn opening_game(sample: &Value, board: &Value) -> Game {
    let (seed, lists) = metadata(sample);
    let decks = [("corp", &lists[0]), ("runner", &lists[1])].map(|(side, counts)| Deck {
        identity: id(board[side]["identity"]["id"].as_str().unwrap()).unwrap(),
        format: board[side]["format"].as_str().unwrap_or("starter").into(),
        copies: counts
            .iter()
            .flat_map(|(name, &n)| std::iter::repeat_n(id(name).unwrap(), n as usize))
            .collect(),
    });
    match sample["match"]["job"].as_str() {
        Some("warehouse") => warehouse_game(seed),
        None => Game::recorded_deal(seed, decks, None).unwrap(),
        Some(job) => panic!("Unknown legacy setup {job}"),
    }
}

fn opening(sample: &Value, first: &Position) -> ManualMatch {
    let checkpoint = Checkpoint::load(first).unwrap();
    let mut g = opening_game(sample, &first.trusted_omni().unwrap());
    g.bad_pub = checkpoint.corp.bad_publicity.try_into().unwrap();
    let payments = checkpoint.root.get("manualFunding").unwrap();
    let mut game = smart_opening(g);
    game.set_manual_funding(
        ["corp", "runner"].map(|seat| payments.get(seat).unwrap().as_bool().unwrap()),
    );
    game
}

fn smart_opening(g: Game) -> ManualMatch {
    let mut game = ManualMatch::opened(g);
    game.set_priority([false; 2], false, false);
    game.set_start_smart([true; 2]);
    game.set_smart(true, [true; 2]);
    game
}

fn settle(game: &mut ManualMatch) {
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

fn reload(
    game: &ManualMatch,
    seed: &str,
    line: &str,
    step: u32,
    parent: Option<&Frame>,
) -> (ManualMatch, Frame) {
    let at = Binding {
        key: &[97; 32],
        id: line,
        seed,
        formats: game.trusted_game().formats.each_ref().map(String::as_str),
        step,
    };
    let (bytes, _) = at.save_step(game, &(), parent).unwrap();
    assert_eq!(Frame::is_delta(&bytes), parent.is_some());
    if parent.is_some() {
        assert!(at.open_step(&bytes, None).is_err());
    }
    let frame = at.open_step(&bytes, parent).unwrap();
    let (copy, ()): (_, ()) = at.resume_step(&frame).unwrap();
    assert_eq!(copy.revision(), game.revision());
    for seat in [Side::Corp, Side::Runner] {
        assert_eq!(
            copy.view(seat),
            game.view(seat),
            "{line}/{step} changed on restore"
        );
    }
    (copy, frame)
}

fn choose(game: &mut ManualMatch, pick: &Value, context: &str) {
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

fn disclosed(zone: &Value) -> Vec<(&Value, &Value)> {
    zone.as_array()
        .into_iter()
        .flatten()
        .map(|card| (&card["id"], &card["host"]))
        .collect()
}

fn compare(game: &ManualMatch, pos: &Position, context: &str, access: &Value) {
    let g = game.trusted_game();
    let archive = pos.trusted_omni().unwrap();
    for (seat, p) in [("corp", &g.corp), ("runner", &g.runner)] {
        let a = &archive[seat];
        assert_eq!(a["credits"], p.credits, "{context}: {seat} credits");
        assert_eq!(a["points"], p.points, "{context}: {seat} points");
        assert_eq!(a["clicks"], p.clicks, "{context}: {seat} clicks");
        assert_eq!(
            a["deckOrder"],
            json!(p.deck.iter().map(|p| p.id.name()).collect::<Vec<_>>()),
            "{context}: {seat} deck"
        );
    }
    assert_eq!(
        archive["corp"]["badPub"], g.bad_pub,
        "{context}: bad publicity"
    );
    assert_eq!(archive["runner"]["tags"], g.runner.tags, "{context}: tags");
    for (seat, reader) in [(Side::Corp, Viewer::Corp), (Side::Runner, Viewer::Runner)] {
        let expected = pos.project(reader).unwrap();
        let actual = game.view(seat).unwrap();
        for key in ["decision", "active", "turn"] {
            assert_eq!(actual[key], expected[key], "{context}: {seat:?} {key}");
        }
        // The current UI may preview a printed question during priority.
        // Its pass is still a real, executable choice in the old line.
        if actual["earlyChoice"]["state"] == "open" && expected["phase"] == "start-window" {
            assert_eq!(seat, g.side, "{context}: private preview");
            assert_eq!(actual["phase"], "choice");
            assert_eq!(g.phase_name(), "start-window");
            assert!(g.start_question().is_some());
            assert!(game.menu(seat).contains(&trace7_rules::Action::Continue));
        } else {
            assert_eq!(
                actual["phase"], expected["phase"],
                "{context}: {seat:?} phase"
            );
        }
        if g.funding.is_some() {
            assert!(
                actual["traceBid"].is_null() && actual["psiBid"].is_null(),
                "{context}: funded bid menu"
            );
        }
        for (slot, fields) in [
            ("heist", &["progress"][..]),
            ("run", &["phase", "server", "position", "credits"][..]),
            ("psiBid", &["corp"][..]),
            ("traceBid", &["corp"][..]),
        ] {
            for &field in fields {
                assert_eq!(
                    actual[slot][field], expected[slot][field],
                    "{context}: {seat:?} {slot}.{field}"
                );
            }
        }
        for side in ["corp", "runner"] {
            for key in ["hand", "scored", "discard", "other"] {
                if seat == Side::Runner && side == "corp" && key == "hand" {
                    // Archive playback anonymizes and sorts visible HQ cards. Compare
                    // against the original live seat for the real disclosed slots.
                    let slots = actual[side][key].as_array().unwrap();
                    let seen = slots
                        .iter()
                        .enumerate()
                        .filter_map(|(i, card)| card["id"].as_str().map(|id| (i, id)))
                        .collect::<Vec<_>>();
                    assert_eq!(slots.len(), expected[side][key].as_array().unwrap().len());
                    assert_eq!(&json!(seen), access, "{context}: Runner sees HQ");
                    continue;
                }
                assert_eq!(
                    disclosed(&actual[side][key]),
                    disclosed(&expected[side][key]),
                    "{context}: {seat:?} sees {side} {key}"
                );
            }
        }
        assert_eq!(
            disclosed(&actual["rig"]),
            disclosed(&expected["rig"]),
            "{context}: {seat:?} rig"
        );
        assert_eq!(
            actual["servers"].as_array().unwrap().len(),
            expected["servers"].as_array().unwrap().len(),
            "{context}: servers"
        );
        for (i, site) in expected["servers"].as_array().unwrap().iter().enumerate() {
            let now = &actual["servers"][i];
            assert_eq!(now["id"], site["id"], "{context}: server {i}");
            for key in ["ice", "root"] {
                assert_eq!(
                    disclosed(&now[key]),
                    disclosed(&site[key]),
                    "{context}: {seat:?} {i} {key}"
                );
            }
        }
    }
}

fn totals(g: &Game) -> Value {
    let ledger = |p: &Player| {
        json!([
            p.credits,
            p.clicks,
            p.points,
            p.hand.len(),
            p.deck.len(),
            p.discard.len()
        ])
    };
    let rig = g.rig.iter().map(|p| p.id.name()).collect::<Vec<_>>();
    let installed = g
        .servers
        .iter()
        .flat_map(|s| {
            s.ice
                .iter()
                .chain(&s.root)
                .map(move |p| (&s.id, p.id.name()))
        })
        .collect::<Vec<_>>();
    json!({"corp":ledger(&g.corp),"runner":ledger(&g.runner),"rig":rig,"installed":installed})
}

fn verify(index: usize, name: &str) {
    let sample = &FIXTURES[index];
    let expected = &CASES[index]["expected"];
    let line = &CHOICES[name];
    assert_eq!(expected["line"], name);
    assert_eq!(expected["before"], line["before"]);
    let steps = line["lines"].as_array().unwrap();
    let h = history(sample["frames"].as_array().unwrap());
    assert_eq!(h.positions().len(), steps.len());
    let seed = sample["match"]["seed"].as_str().unwrap();
    let mut game = opening(sample, h.positions().next().unwrap());
    let mut parent = None;
    let mut branches = 0;
    for (step, (pos, action)) in h.positions().zip(steps).enumerate() {
        let context = format!("{name}/{step}");
        assert_eq!(
            sample["inputs"][step], action[0],
            "{context}: changed decision"
        );
        assert_eq!(
            expected["answers"][step], action[1],
            "{context}: changed result"
        );
        let (mut cold, frame) = reload(&game, seed, name, step as u32, parent.as_ref());
        compare(
            &cold,
            pos,
            &context,
            line["hq"].get(step.to_string()).unwrap_or(&json!([])),
        );
        branches += forks::check(&cold, seed, name, &frame, &action[2]);
        choose(&mut cold, &action[2], &context);
        game = cold;
        parent = Some(frame);
    }
    assert_eq!(
        branches,
        match name {
            "smc" => 4,
            "installs" | "warehouse" => 0,
            _ => 2,
        },
        "{name} alternate answers"
    );

    let (final_game, _) = reload(&game, seed, name, steps.len() as u32, parent.as_ref());
    assert_eq!(
        totals(final_game.trusted_game()),
        line["final"],
        "{name} final balances"
    );
    let end = final_game.trusted_game();
    if name == "installs" {
        assert_eq!(end.installed().count(), 2);
        assert_eq!(
            end.corp
                .discard
                .iter()
                .filter(|p| p.id.name() == "hedge_fund")
                .count(),
            1
        );
    }
    if name == "warehouse" {
        assert_eq!(end.winner, Some(Side::Runner));
        assert_eq!(end.reason.as_deref(), Some("bonusSecured"));
    } else {
        assert_eq!(end.phase_name(), "action");
    }
}

#[test]
fn smc() {
    verify(0, "smc")
}
#[test]
fn psi() {
    verify(1, "psi")
}
#[test]
fn tributary() {
    verify(2, "tributary")
}
#[test]
fn tyr() {
    verify(3, "tyr")
}
#[test]
fn trace() {
    verify(4, "trace")
}
#[test]
fn installs() {
    verify(5, "installs")
}
#[test]
fn warehouse() {
    verify(6, "warehouse")
}
