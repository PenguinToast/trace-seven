//! Local referee for trusted drivers. The controller knows the seed and
//! receives both seats' turns. Never expose this protocol to a network.
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use trace7_live::manual::{ManualMatch, Side, registered};

fn decision(line: &str) -> Result<(Side, u64, usize), &'static str> {
    let invalid = "Expected <corp|runner> <revision>.<index>";
    let (name, key) = line.split_once(' ').ok_or(invalid)?;
    let seat = match name {
        "corp" => Side::Corp,
        "runner" => Side::Runner,
        _ => return Err(invalid),
    };
    let (revision, index) = key.split_once('.').ok_or(invalid)?;
    let revision = revision.parse::<u64>().map_err(|_| invalid)?;
    let index = index.parse::<usize>().map_err(|_| invalid)?;
    if key != format!("{revision}.{index}") {
        return Err(invalid);
    }
    Ok((seat, revision, index))
}

fn prompt(game: &ManualMatch) -> Value {
    let g = game.trusted_game();
    if let Some(winner) = g.winner {
        return json!({"revision":game.revision(),"winner":winner.name(),"winCondition":g.reason,"turn":g.turn,"randomIndex":g.deal.chance.counter()});
    }
    let mut frame = game.acting_view(g.side).unwrap();
    frame["revision"] = json!(game.revision());
    frame
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [corp, runner, seed] = args.as_slice() else {
        return Err("usage: trace7-manual CORP_LIST RUNNER_LIST SEED".into());
    };
    let mut game = ManualMatch::new(
        seed,
        registered(corp).ok_or("Unknown corp list")?,
        registered(runner).ok_or("Unknown runner list")?,
    )?;
    let mut lines = io::stdin().lock().lines();
    let mut output = io::BufWriter::new(io::stdout().lock());
    loop {
        serde_json::to_writer(&mut output, &prompt(&game))?;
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
