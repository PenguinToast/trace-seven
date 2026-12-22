//! In-process replay driver for rust/live/engineBench.mjs. Neither the
//! controller protocol nor correctness comparisons run inside either timer.
use serde_json::{Value, json};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};
use trace7_live::manual::{ManualMatch, Side, registered};
use trace7_sim::catalog::Registration;

#[path = "engine-bench/record.rs"]
mod record;
use record::Recorder;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

enum Pair {
    Named(&'static Registration, &'static Registration),
    Constructed(Vec<u8>),
}

struct Case {
    seed: String,
    decks: Pair,
    moves: Vec<(Side, usize)>,
    terminal: Value,
}

impl Case {
    fn read(row: &Value) -> Result<Self> {
        let decks = if let Some(names) = row["names"].as_array() {
            let lookup = |i: usize| names.get(i)?.as_str().and_then(registered);
            Pair::Named(
                lookup(0).ok_or("Unknown Corp list")?,
                lookup(1).ok_or("Unknown Runner list")?,
            )
        } else {
            Pair::Constructed(serde_json::to_vec(&row["decks"])?)
        };
        let moves: Vec<(Side, usize)> = serde_json::from_value(row["moves"].clone())?;
        if moves.is_empty() || row["terminal"]["winner"].is_null() {
            return Err("Expected a complete game".into());
        }
        Ok(Self {
            seed: row["seed"].as_str().ok_or("Missing seed")?.to_owned(),
            decks,
            moves,
            terminal: row["terminal"].clone(),
        })
    }

    fn open(&self) -> Result<ManualMatch> {
        Ok(match &self.decks {
            Pair::Named(corp, runner) => ManualMatch::new(&self.seed, corp, runner)?,
            Pair::Constructed(bytes) => ManualMatch::from_decks(&self.seed, bytes)?,
        })
    }

    fn verify_terminal(&self, game: &ManualMatch) -> Result<()> {
        let g = game.trusted_game();
        let actual = json!({
            "revision": game.revision(), "turn": g.turn, "winner": g.winner.map(Side::name),
            "winCondition": g.reason, "randomIndex": g.deal.chance.counter(),
        });
        if actual != self.terminal {
            return Err(format!("Terminal mismatch for {}", self.seed).into());
        }
        Ok(())
    }

    // These are the exact two projections used in timed replay. The driver
    // compares every menu and both boards to the TypeScript oracle.
    fn check(&self, out: &mut impl Write) -> Result<()> {
        let mut game = self.open()?;
        #[cfg(feature = "checkpoint")]
        let formats = match &self.decks {
            Pair::Named(c, r) => [c.format.clone(), r.format.clone()],
            Pair::Constructed(bytes) => serde_json::from_slice::<[Value; 2]>(bytes)?
                .map(|deck| deck["format"].as_str().unwrap().to_owned()),
        };
        #[cfg(feature = "checkpoint")]
        let mut binding = trace7_live::manual::Binding {
            formats: formats.each_ref().map(String::as_str),
            id: "controller",
            key: &[1; 32],
            seed: &self.seed,
            step: 0,
        };
        #[cfg(feature = "checkpoint")]
        let anchor = binding.anchor(&binding.save(&game, &())?)?;
        for (revision, &(side, choice)) in self.moves.iter().enumerate() {
            let views = [game.view(Side::Corp), game.view(Side::Runner)];
            serde_json::to_writer(&mut *out, &views)?;
            writeln!(out)?;
            game.apply(side, revision as u64, choice)?;
            #[cfg(feature = "checkpoint")]
            {
                binding.step = revision as u32 + 1;
                let bytes = binding.save_with(&game, &(), &anchor)?;
                (game, ()) = binding
                    .restore_with(&bytes, &anchor)
                    .map_err(|err| format!("resume at decision {revision}: {err}"))?;
            }
        }
        self.verify_terminal(&game)
    }

    fn measure(&self, boards: bool, sample: &mut Sample) -> Result<()> {
        let view = |game: &ManualMatch| {
            black_box((game.view(Side::Corp), game.view(Side::Runner)));
        };
        let start = Instant::now();
        let mut game = self.open()?;
        if boards {
            view(&game);
        }
        let ready = Instant::now();
        for (revision, &(side, choice)) in self.moves.iter().enumerate() {
            game.apply(side, revision as u64, choice)?;
            // ManualMatch exposes no menu or seat projection at terminal.
            if boards && revision + 1 < self.moves.len() {
                view(&game);
            }
        }
        sample.updates += ready.elapsed();
        sample.opening += ready - start;
        self.verify_terminal(&game)
    }

    fn record(
        &self,
        writer: &mut Recorder,
        sample: &mut Sample,
        mut check: Option<&mut dyn Write>,
    ) -> Result<()> {
        let mut branch = check.as_ref().map(|_| trace7_archive::Branch::recovery());
        let mut save = |game: &ManualMatch, played| {
            let verify = branch
                .as_mut()
                .zip(check.as_mut().map(|out| &mut **out as &mut dyn Write));
            writer.save(game, played, verify)
        };
        let start = Instant::now();
        let mut game = self.open()?;
        sample.bytes += save(&game, None)?;
        let ready = Instant::now();
        for (revision, &(side, choice)) in self.moves.iter().enumerate() {
            let kind = game.menu(side).get(choice).ok_or("Missing choice")?.kind;
            game.apply(side, revision as u64, choice)?;
            sample.bytes += save(&game, Some((side, kind)))?;
        }
        sample.updates += ready.elapsed();
        sample.opening += ready - start;
        self.verify_terminal(&game)
    }
}

#[derive(Default)]
struct Sample {
    opening: Duration,
    updates: Duration,
    bytes: usize,
}

fn main() -> Result<()> {
    if cfg!(debug_assertions) {
        return Err("Build trace7-engine-bench with --release".into());
    }
    let mut lines = io::stdin().lock().lines();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let input: Vec<Value> = serde_json::from_str(&lines.next().ok_or("Missing games")??)?;
    let cases = input.iter().map(Case::read).collect::<Result<Vec<_>>>()?;
    if cases.is_empty() {
        return Err("Expected at least one game".into());
    }
    drop(input);
    // One long-lived worker. Wait for the Bun sample to finish between
    // trials, keeping process startup, pipes and scheduling out of the data.
    for line in lines {
        let command = line?;
        if command == "check-record" {
            let mut writer = Recorder::new();
            for case in &cases {
                case.record(&mut writer, &mut Sample::default(), Some(&mut out))?;
            }
            writeln!(out, "ok")?;
        } else if command == "check" {
            for case in &cases {
                case.check(&mut out)?;
            }
            writeln!(out, "ok")?;
        } else {
            let (lane, loops) = command.split_once(' ').ok_or("Expected <lane> <loops>")?;
            let mut writer = (lane == "record").then(Recorder::new);
            let mut sample = Sample::default();
            for _ in 0..loops.parse::<usize>()? {
                for case in &cases {
                    if let Some(writer) = &mut writer {
                        case.record(writer, &mut sample, None)?;
                    } else if matches!(lane, "engine" | "boards") {
                        case.measure(lane == "boards", &mut sample)?;
                    } else {
                        return Err("Unknown lane".into());
                    }
                }
            }
            writeln!(
                out,
                "[{},{},{}]",
                sample.opening.as_nanos(),
                sample.updates.as_nanos(),
                sample.bytes
            )?;
        }
        out.flush()?;
    }
    Ok(())
}
