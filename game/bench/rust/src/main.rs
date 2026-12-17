use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use std::io::{BufReader, Read};
use std::time::Instant;
use trace7_sim::{
    batch::{Batch, STRIDE, economy, runs},
    catalog::{Deck, Registration, Side},
    verify::verify,
};
mod policy;
mod vector;

#[derive(Deserialize)]
struct Workload {
    #[serde(default)]
    forced_passes: bool,
    games: usize,
    warmup: usize,
    seed: String,
    parallel: usize,
    mode: String,
    pairs: Vec<[Registration; 2]>,
    #[serde(default)]
    result: Value,
}

fn execute(n: usize, spec: &Workload, pairs: &[[Deck; 2]]) -> Result<Value, String> {
    let width = n.min(spec.parallel);
    let mut env = Batch::new(pairs, width);
    let mut vacant = vec![true; width];
    let mut last = vec![0; width];
    let mut clocks = vec![0usize; width];
    let mut picks = Vec::with_capacity(width);
    let mut done = Vec::with_capacity(width);
    let mut next = 0;
    let mut wins = [0usize; 2];
    let (mut steps, mut decisions, mut actions, mut digest) =
        (0usize, 0usize, 0usize, 2166136261u32);
    let t = Instant::now();
    while wins[0] + wins[1] < n {
        for (i, open) in vacant.iter_mut().enumerate() {
            if *open && next < n {
                env.start(
                    i,
                    next,
                    &format!("{}/{}", spec.seed, next),
                    next % pairs.len(),
                )?;
                next += 1;
                last[i] = 0;
                clocks[i] = 0;
                *open = false;
            }
        }
        let f = env.observe()?;
        picks.clear();
        for r in &f.rows {
            let count = r.menu.len() / STRIDE;
            let step = clocks[r.lane];
            if step >= 6000 {
                return Err(format!("Incomplete benchmark game {}", r.deal));
            }
            clocks[r.lane] += 1;
            let choice = match spec.mode.as_str() {
                "runs" => runs(f, r, &mut last[r.lane]),
                "random" => {
                    let name = format!("{}/{}", spec.seed, r.deal);
                    let mut mac = Hmac::<Sha256>::new_from_slice(name.as_bytes()).unwrap();
                    mac.update(format!("oracle-choice/{step}").as_bytes());
                    let word =
                        u32::from_le_bytes(mac.finalize().into_bytes()[..4].try_into().unwrap());
                    ((u64::from(word) * count as u64) >> 32) as usize
                }
                _ => economy(f, r),
            };
            for word in [
                r.deal as u32,
                f.observations[r.obs.start] as u32,
                count as u32,
                choice as u32,
            ] {
                digest = (digest ^ word).wrapping_mul(16777619)
            }
            picks.push(choice);
            steps += 1;
            decisions += usize::from(count > 1);
            actions += count;
        }
        env.step(&picks, &mut done)?;
        for &(lane, side) in &done {
            vacant[lane] = true;
            wins[side as usize] += 1
        }
    }
    let seconds = t.elapsed().as_secs_f64();
    Ok(
        json!({"games":n,"seconds":seconds,"steps":steps,"decisions":decisions,"actions":actions,"digest":digest,
        "wins":{"corp":wins[0],"runner":wins[1]}}),
    )
}

impl Workload {
    fn pairs(&self) -> Result<Vec<[Deck; 2]>, String> {
        if self.games == 0
            || self.games > u32::MAX as usize
            || self.parallel == 0
            || self.parallel > 65536
            || self.pairs.is_empty()
        {
            return Err("Invalid workload size".into());
        }
        // For System Gateway allow only the registered list pairs tested
        // in full. Arbitrary constructed lists still go through the oracle.
        let source: std::collections::BTreeMap<String, Registration> =
            serde_json::from_str(include_str!("../../../data/decks.json"))
                .map_err(|e| e.to_string())?;
        self.pairs
            .iter()
            .map(|[corp, runner]| {
                let matches_list = |list: &Registration, names: [&str; 2]| {
                    names.into_iter().any(|name| {
                        let known = &source[name];
                        list.format == known.format
                            && list.identity == known.identity
                            && list.cards == known.cards
                            && list.side == known.side
                    })
                };
                if matches_list(corp, ["built", "mirror"])
                    && matches_list(runner, ["docklands", "conduit"])
                {
                    return Ok([corp.expand(Side::Corp)?, runner.expand(Side::Runner)?]);
                }
                if corp.format != runner.format
                    || !matches!(corp.format.as_str(), "starter" | "boosted")
                    || corp.identity != "the_syndicate_profit_over_principle"
                    || runner.identity != "the_catalyst_convention_breaker"
                    || !corp
                        .cards
                        .keys()
                        .all(|id| source["boosted-corp"].cards.contains_key(id))
                    || !runner
                        .cards
                        .keys()
                        .all(|id| source["boosted-runner"].cards.contains_key(id))
                {
                    return Err("Use the TypeScript simulator for this matchup".into());
                }
                Ok([corp.expand(Side::Corp)?, runner.expand(Side::Runner)?])
            })
            .collect()
    }
}
fn bench(spec: Workload) -> Result<Value, String> {
    if !matches!(spec.mode.as_str(), "runs" | "economy" | "random") {
        return Err("Invalid workload".into());
    }
    let pairs = spec.pairs()?;
    execute(spec.warmup, &spec, &pairs)?;
    let result = execute(spec.games, &spec, &pairs)?;
    let fields = ["games", "steps", "decisions", "actions", "digest", "wins"];
    let passed = fields.iter().all(|&key| result[key] == spec.result[key]);
    let rates = |r: &Value| {
        let seconds = r["seconds"]
            .as_f64()
            .filter(|s| *s > 0.0)
            .ok_or("Invalid elapsed time")?;
        Ok::<_, String>(
            json!({"gamesPerSecond":r["games"].as_f64().unwrap_or(0.0)/seconds,
               "stepsPerSecond":r["steps"].as_f64().unwrap_or(0.0)/seconds,
               "decisionsPerSecond":r["decisions"].as_f64().unwrap_or(0.0)/seconds}),
        )
    };
    Ok(
        json!({"passed":passed,"mode":spec.mode,"ts":spec.result,"rust":result,
         "tsRates":rates(&spec.result)?,"rustRates":rates(&result)?}),
    )
}
fn main() -> Result<std::process::ExitCode, String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("Expected verify TRACE.jsonl or bench/vector/policy WORKLOAD.json".into());
    }
    let source: Box<dyn Read> = if args[1] == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(std::fs::File::open(&args[1]).map_err(|e| e.to_string())?)
    };
    let input = BufReader::new(source);
    let report = match args[0].as_str() {
        "verify" => verify(input)?,
        "bench" => bench(serde_json::from_reader(input).map_err(|e| e.to_string())?)?,
        "policy" if args[1] != "-" => {
            let spec: Workload = serde_json::from_reader(input).map_err(|e| e.to_string())?;
            policy::stream(
                &spec,
                &spec.pairs()?,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            )?;
            return Ok(std::process::ExitCode::SUCCESS);
        }
        "vector" if args[1] != "-" => {
            let spec: Workload = serde_json::from_reader(input).map_err(|e| e.to_string())?;
            vector::stream(
                &spec,
                &spec.pairs()?,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            )?;
            return Ok(std::process::ExitCode::SUCCESS);
        }
        _ => return Err("Expected verify, bench, vector or policy with a workload file".into()),
    };
    println!("{report}");
    Ok(if report["passed"] == true {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    })
}
