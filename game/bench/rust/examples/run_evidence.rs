//! Compare public run events against complete, independent TS game replays.
//! cargo run --features listener-audit --example run_evidence -- 144 < games.jsonl
#[cfg(not(feature = "listener-audit"))]
fn main() -> Result<(), &'static str> {
    Err("run_evidence requires --features listener-audit")
}

#[cfg(feature = "listener-audit")]
fn main() -> Result<(), String> {
    evidence::run()
}

#[cfg(feature = "listener-audit")]
mod evidence {
    use serde::{Deserialize, Serialize};
    use std::collections::{BTreeMap, HashSet};
    use std::io::{self, BufRead};
    use trace7_sim::catalog::{Registration, Side};
    use trace7_sim::game::Game;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Replay {
        seed: String,
        corp: Registration,
        runner: Registration,
        steps: usize,
        winner: Side,
        choices: Vec<usize>,
        events: Vec<(usize, String, String)>,
    }

    #[derive(Default, Serialize)]
    struct Counts {
        starts: usize,
        successes: usize,
    }

    #[derive(Default, Serialize)]
    struct Summary {
        games: usize,
        steps: usize,
        choices: usize,
        #[serde(flatten)]
        totals: Counts,
        servers: BTreeMap<&'static str, Counts>,
    }

    fn check(r: &Replay, summary: &mut Summary) -> Result<(), String> {
        if !(1..=24_000).contains(&r.steps) {
            return Err("invalid step count".into());
        }
        let mut game = Game::new(
            &r.seed,
            &r.corp.expand(Side::Corp)?,
            &r.runner.expand(Side::Runner)?,
        )?;
        game.run_events = Some(Vec::new());
        let mut choices = r.choices.iter();
        let mut events = r.events.iter();
        let mut menu = Vec::new();
        for step in 1..=r.steps {
            if game.winner.is_some() {
                return Err(format!("game ended before step {step}"));
            }
            game.actions(&mut menu);
            // Match the streamed manual policy. Even a single non-Continue
            // choice consumes an index, and every applied action advances time.
            let i = if menu.len() == 1 && menu[0].kind == "continue" {
                0
            } else {
                *choices
                    .next()
                    .ok_or_else(|| format!("missing choice at {step}"))?
            };
            let action = menu
                .get(i)
                .ok_or_else(|| format!("choice {i} outside menu at {step}"))?;
            game.apply(*action)
                .map_err(|e| format!("step {step}: {e}"))?;
            for (kind, server) in game.run_events.as_mut().unwrap().drain(..) {
                let expected = events.next().map(|(n, k, s)| (*n, k.as_str(), s.as_str()));
                let actual = (step, kind, server);
                if expected != Some(actual) {
                    return Err(format!("TS {expected:?}, Rust {actual:?}"));
                }
                let counts = summary.servers.entry(server).or_default();
                match kind {
                    "start" => {
                        counts.starts += 1;
                        summary.totals.starts += 1;
                    }
                    "success" => {
                        counts.successes += 1;
                        summary.totals.successes += 1;
                    }
                    _ => return Err(format!("unknown event {kind}")),
                }
            }
        }
        if game.winner != Some(r.winner) {
            return Err(format!("TS winner {:?}, Rust {:?}", r.winner, game.winner));
        }
        if !choices.as_slice().is_empty() || !events.as_slice().is_empty() {
            return Err("unconsumed choices or events".into());
        }
        summary.games += 1;
        summary.steps += r.steps;
        summary.choices += r.choices.len();
        Ok(())
    }

    pub(super) fn run() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let count: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        if count == 0 || args.next().is_some() {
            return Err("usage: run_evidence EXPECTED_GAMES < games.jsonl".into());
        }
        let mut summary = Summary::default();
        let mut seeds = HashSet::new();
        for line in io::stdin().lock().lines() {
            let game: Replay = serde_json::from_str(&line.map_err(|e| e.to_string())?)
                .map_err(|e| format!("line {}: {e}", summary.games + 1))?;
            if summary.games == count || game.seed.is_empty() || !seeds.insert(game.seed.clone()) {
                return Err(format!(
                    "extra game or invalid/duplicate seed {:?}",
                    game.seed
                ));
            }
            check(&game, &mut summary).map_err(|e| format!("{}: {e}", game.seed))?;
        }
        if summary.games != count {
            return Err(format!("expected {count} games, got {}", summary.games));
        }
        println!("{}", serde_json::to_string(&summary).unwrap());
        Ok(())
    }
}
