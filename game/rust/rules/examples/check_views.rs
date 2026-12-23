//! Differential driver for ../check.mjs. Only accepts seeded test decks and
//! ordinal move choices. No private position is serialized on the wire.
use serde::Deserialize;
use std::io::{self, BufRead, Write};
use trace7_rules::{
    Deck, Game, PrintId, Side,
    priority::{self, Decision, Mode},
    view::view,
};

#[derive(Deserialize)]
struct Seat {
    identity: PrintId,
    copies: Vec<PrintId>,
}

#[derive(Deserialize)]
struct Case {
    seed: String,
    #[serde(default)]
    manual: bool,
    format: String,
    decks: Option<[Seat; 2]>,
    puzzle: Option<trace7_rules::puzzle::Position>,
    choices: Vec<usize>,
    raid: Option<(trace7_heist::Attempt, String)>,
}

fn compare(case: Case, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let mut game = if let Some(puzzle) = case.puzzle {
        puzzle.open()?
    } else if let Some((attempt, private)) = case.raid {
        let deal = attempt.briefing().deal(&private)?;
        Game::from_heist(&case.seed, attempt, deal)?
    } else {
        let decks = case.decks.ok_or("Missing decks")?.map(|d| Deck {
            format: case.format.clone(),
            identity: d.identity,
            copies: d.copies,
        });
        Game::new(&case.seed, decks)?
    };
    game.manual_windows = [case.manual; 2];
    let mode = if case.manual {
        Mode::Always
    } else {
        Mode::Smart
    };
    let mut choices = case.choices.into_iter();
    // A single manual action may cross several automatically passed windows.
    for _ in 0..512 {
        let actions = game.actions();
        match priority::policy(&game, &actions, mode, !case.manual) {
            Decision::Pass(i) => game.apply(actions[i].clone())?,
            Decision::Combine => game.combine()?,
            Decision::Stop => {
                let views = [Side::Corp, Side::Runner].map(|side| view(&game, side, &actions));
                serde_json::to_writer(&mut *out, &views)?;
                writeln!(out)?;
                let Some(i) = choices.next() else {
                    return Ok(());
                };
                let action = actions.get(i).ok_or_else(|| {
                    format!(
                        "{} step {} has no option {i} in {actions:?}",
                        case.seed, game.generation
                    )
                })?;
                game.apply(action.clone())?;
            }
        }
    }
    Err("Unterminated automatic decision sequence".into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    if std::env::args().nth(1).as_deref() == Some("--prints") {
        let prints: Vec<_> = trace7_catalog::prints()
            .filter(|id| trace7_cards::definition(*id).is_some())
            .collect();
        serde_json::to_writer(&mut out, &prints)?;
        return Ok(());
    }
    let sweep = std::env::args().nth(1).as_deref() == Some("--sweep");
    let mut buffer = Vec::new();
    for line in io::stdin().lock().lines() {
        let case: Case = serde_json::from_str(&line?)?;
        if !sweep {
            compare(case, &mut out)?;
            continue;
        }
        // Keep successfully projected steps even if the first different
        // menu invalidates a later ordinal. Other fixtures remain independent.
        let steps = case.choices.len() + 1;
        buffer.clear();
        let result = compare(case, &mut buffer);
        out.write_all(&buffer)?;
        if let Err(error) = result {
            let emitted = buffer.iter().filter(|&&ch| ch == b'\n').count();
            if emitted >= steps {
                return Err(error);
            }
            serde_json::to_writer(&mut out, &serde_json::json!({"error":error.to_string()}))?;
            writeln!(out)?;
            for _ in emitted + 1..steps {
                writeln!(out, "null")?;
            }
        }
    }
    Ok(())
}
