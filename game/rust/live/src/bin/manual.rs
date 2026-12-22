//! Local referee for trusted drivers. The controller knows the seed and
//! receives both seats' turns. Never expose this protocol to a network.
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use trace7_live::manual::{ManualMatch, Side, registered};

fn side(name: &str) -> Result<Side, &'static str> {
    match name {
        "corp" => Ok(Side::Corp),
        "runner" => Ok(Side::Runner),
        _ => Err("Expected corp or runner"),
    }
}

fn decision(line: &str) -> Result<(Side, u64, usize), &'static str> {
    let invalid = "Expected <corp|runner> <revision>.<index>";
    let (name, key) = line.split_once(' ').ok_or(invalid)?;
    let seat = side(name)?;
    let (revision, index) = key.split_once('.').ok_or(invalid)?;
    let revision = revision.parse::<u64>().map_err(|_| invalid)?;
    let index = index.parse::<usize>().map_err(|_| invalid)?;
    if key != format!("{revision}.{index}") {
        return Err(invalid);
    }
    Ok((seat, revision, index))
}

fn prompt(game: &ManualMatch, viewer: Option<Side>) -> Value {
    let g = game.trusted_game();
    if let Some(winner) = g.winner {
        let mut end = json!({
            "revision": game.revision(), "winner": winner.name(),
            "winCondition": g.reason, "turn": g.turn,
        });
        if viewer.is_none() {
            end["randomIndex"] = json!(g.deal.chance.counter());
        }
        return end;
    }
    let mut frame = game.view(viewer.unwrap_or(g.side)).unwrap();
    frame["revision"] = json!(game.revision());
    frame
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let (viewer, args) = match args.as_slice() {
        [flag, seat, args @ ..] if flag == "--seat" => (Some(side(seat)?), args),
        args => (None, args),
    };
    let mut lines = io::stdin().lock().lines();
    let mut game = match args {
        [corp, runner, seed] => ManualMatch::new(
            seed,
            registered(corp).ok_or("Unknown corp list")?,
            registered(runner).ok_or("Unknown runner list")?,
        )?,
        [flag, seed] if flag == "--decks" => {
            let pair = lines
                .next()
                .ok_or("Expected two decklists on the first line")??;
            ManualMatch::from_decks(seed, pair.as_bytes())?
        }
        _ => {
            return Err(
                "usage: trace7-manual [--seat SIDE] (CORP_LIST RUNNER_LIST | --decks) SEED".into(),
            );
        }
    };
    let mut output = io::BufWriter::new(io::stdout().lock());
    loop {
        serde_json::to_writer(&mut output, &prompt(&game, viewer))?;
        writeln!(output)?;
        output.flush()?;
        if game.trusted_game().winner.is_some() {
            break;
        }
        let Some(input) = lines.next() else { break };
        let (seat, revision, index) = decision(&input?)?;
        game.apply(seat, revision, index)?;
    }
    Ok(())
}
