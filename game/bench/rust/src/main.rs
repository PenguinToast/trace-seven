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
    live_ice: bool,
    #[serde(default)]
    subroutines: bool,
    #[serde(default)]
    captions: bool,
    #[serde(default)]
    run_history: bool,
    #[serde(default)]
    corp_text: bool,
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
    fn validate_size(&self) -> Result<(), String> {
        if self.corp_text && !self.run_history {
            return Err("Corp text requires run history".into());
        }
        if self.run_history && !self.captions {
            return Err("Run history requires caption observations".into());
        }
        if self.captions && !self.subroutines {
            return Err("Caption observations require subroutine rows".into());
        }
        if self.subroutines && !self.live_ice {
            return Err("Subroutine observations require live ice".into());
        }
        if self.games == 0
            || self.games > u32::MAX as usize
            || self.parallel == 0
            || self.parallel > 65536
            || self.pairs.is_empty()
        {
            return Err("Invalid workload size".into());
        }
        Ok(())
    }

    // Speculative games must be replayed by the TS referee before learning.
    fn provisional_pairs(&self) -> Result<Vec<[Deck; 2]>, String> {
        self.validate_size()?;
        self.pairs
            .iter()
            .map(|[corp, runner]| Ok([corp.expand(Side::Corp)?, runner.expand(Side::Runner)?]))
            .collect()
    }

    fn pairs(&self) -> Result<Vec<[Deck; 2]>, String> {
        self.validate_size()?;
        // Allow only the registered list pairs tested in full, including
        // the two teaching formats. Arbitrary lists go through the oracle.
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
                let gateway = matches_list(corp, ["built", "mirror"])
                    && matches_list(runner, ["docklands", "conduit"]);
                let teaching = corp.format == runner.format
                    && matches_list(corp, ["starter-corp", "boosted-corp"])
                    && matches_list(runner, ["starter-runner", "boosted-runner"]);
                if !gateway && !teaching {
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
        "policy" | "shadow-policy" if args[1] != "-" => {
            let spec: Workload = serde_json::from_reader(input).map_err(|e| e.to_string())?;
            let provisional = args[0] == "shadow-policy";
            let pairs = if provisional {
                spec.provisional_pairs()?
            } else {
                spec.pairs()?
            };
            policy::stream(
                &spec,
                &pairs,
                provisional,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn teaching(tier: &str) -> Workload {
        let decks: Value = serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
        serde_json::from_value(json!({
            "games": 1, "warmup": 0, "seed": "gate", "parallel": 1, "mode": "random",
            "pairs": [[decks[format!("{tier}-corp")], decks[format!("{tier}-runner")]]]
        }))
        .unwrap()
    }

    fn schedule() -> Workload {
        let mut spec = teaching("starter");
        spec.pairs.extend(teaching("boosted").pairs);
        spec.parallel = 5;
        spec.games = 8;
        // Short R&D piles finish on different mandatory draws so replacements
        // interleave ongoing deals. These synthetic pairs are shadow-only.
        for (turns, [corp, _]) in spec.pairs.iter_mut().enumerate() {
            corp.cards = [
                ("hedge_fund".to_string(), 3),
                ("palisade".to_string(), 3 - turns),
            ]
            .into();
        }
        spec
    }

    fn read(bytes: &mut &[u8]) -> u32 {
        let (word, rest) = bytes.split_at(4);
        *bytes = rest;
        u32::from_le_bytes(word.try_into().unwrap())
    }

    #[test]
    fn policy_uneven_shards_preserve_refill_order_and_every_wire_byte() {
        let mut spec = schedule();
        assert!(spec.pairs().is_err());
        let pairs = spec.provisional_pairs().unwrap();
        spec.subroutines = true;
        assert!(spec.provisional_pairs().is_err());
        spec.live_ice = true;
        spec.run_history = true;
        assert!(spec.provisional_pairs().is_err());
        for (version, bypass) in [
            (2, false),
            (3, true),
            (4, false),
            (4, true),
            (5, false),
            (5, true),
            (6, false),
            (6, true),
            (7, false),
            (7, true),
        ] {
            let (live, subs) = (version >= 3, version >= 4);
            spec.run_history = version >= 6;
            spec.corp_text = version >= 7;
            spec.captions = version >= 5;
            spec.subroutines = subs;
            spec.live_ice = live;
            spec.forced_passes = bypass;
            let session = policy::Session::new(&spec, &pairs, true);
            let run = |threads| {
                let mut output = vec![];
                let first = [1, 0, 1, 0, 0].map(u32::to_le_bytes);
                session
                    .run(
                        threads,
                        first.as_flattened().chain(std::io::repeat(0)),
                        &mut output,
                    )
                    .unwrap();
                output
            };
            let serial = run(1);
            assert!(serial == run(3), "worker count changed bytes");
            let mut remaining = serial.as_slice();
            let mut finished = vec![];
            let mut saw_refill = false;
            while !remaining.is_empty() {
                assert_eq!(
                    read(&mut remaining),
                    0x37545005 + 4 * (version - 2) + u32::from(bypass)
                );
                let size = read(&mut remaining) as usize;
                let n = read(&mut remaining);
                let done = read(&mut remaining);
                let (mut frame, rest) = remaining.split_at(size);
                remaining = rest;
                for _ in 0..done {
                    finished.push(read(&mut frame));
                    assert_eq!(read(&mut frame), 1); // exhausted Corp deck
                    let steps = read(&mut frame);
                    if bypass {
                        assert!(read(&mut frame) < steps);
                    }
                }
                let mut deals = vec![];
                for _ in 0..n {
                    deals.push(read(&mut frame));
                    let words = read(&mut frame) as usize;
                    frame = &frame[2 * words..];
                }
                assert!(frame.is_empty());
                assert_eq!(n == 0, remaining.is_empty());
                saw_refill |= deals == [0, 5, 2, 6, 4];
            }
            assert!(saw_refill);
            assert_eq!(finished[..2], [1, 3]);
            finished.sort_unstable();
            assert_eq!(finished, (0..8).collect::<Vec<_>>());
        }
    }

    #[test]
    fn policy_reject_bad_last_lane_or_short_reply_before_producing_another_frame() {
        let spec = schedule();
        let pairs = spec.provisional_pairs().unwrap();
        let session = policy::Session::new(&spec, &pairs, true);
        let words = [0, 0, 1, 0, 2].map(u32::to_le_bytes);
        let answer = words.as_flattened();
        for n in [answer.len(), answer.len() - 1] {
            let mut output = vec![];
            let error = session.run(3, &answer[..n], &mut output).unwrap_err();
            if n == answer.len() {
                assert_eq!(error, "Invalid policy index");
            }
            assert_eq!(output.len(), 16 + read(&mut &output[4..]) as usize);
        }
    }

    #[test]
    fn teaching_requires_exact_copy_counts_on_both_sides() {
        for tier in ["starter", "boosted"] {
            for side in [Side::Corp, Side::Runner] {
                let mut spec = teaching(tier);
                assert!(spec.pairs().is_ok());
                let deck = &mut spec.pairs[0][side as usize];
                *deck.cards.values_mut().find(|n| **n > 1).unwrap() -= 1;
                assert!(deck.expand(side).is_ok());
                assert!(spec.pairs().is_err());
            }
        }
    }

    #[test]
    fn provisional_batch_cannot_be_read_as_a_validated_training_frame() {
        use std::io::Cursor;
        let mut spec = teaching("starter");
        spec.pairs[0][0].format = "open".into();
        spec.pairs[0][1].format = "open".into();
        assert!(spec.pairs().is_err());
        let pairs = spec.provisional_pairs().unwrap();
        for bypass in [false, true] {
            spec.forced_passes = bypass;
            let mut output = vec![];
            let result = policy::stream(&spec, &pairs, true, Cursor::new([]), &mut output);
            assert!(result.is_err()); // no menu answer provided
            assert_eq!(
                u32::from_le_bytes(output[..4].try_into().unwrap()),
                0x37545005 + u32::from(bypass)
            );
        }
        spec.games = 0;
        assert!(spec.provisional_pairs().is_err());
    }

    #[test]
    fn teaching_rejects_relabelled_or_mixed_tiers() {
        let mut spec = teaching("boosted");
        let [_, starter_runner] = teaching("starter").pairs.remove(0);
        spec.pairs[0][1] = starter_runner;
        assert!(spec.pairs().is_err());
        spec.pairs[0][0].format = "starter".into();
        assert!(spec.pairs().is_err());
    }
}
