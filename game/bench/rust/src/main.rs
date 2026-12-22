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

const FROZEN_REPLAY: &str = "frozen-replay";

// The benchmark's seed list must be supplied as the separate third argument.
// In particular, a TS retry file with ordinals cannot be replayed as a new
// sequence of locally numbered games.
fn reject_inline_seeds<'de, D: serde::Deserializer<'de>>(
    _: D,
) -> Result<Option<Vec<String>>, D::Error> {
    Err(serde::de::Error::custom(
        "Use replay-policy WORKLOAD SEEDS instead of inline seed overrides",
    ))
}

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
    access_links: bool,
    #[serde(default)]
    current_links: bool,
    #[serde(default)]
    structured_runs: bool,
    #[serde(default)]
    linked_choices: bool,
    #[serde(default)]
    forced_passes: bool,
    games: usize,
    warmup: usize,
    seed: String,
    #[serde(
        default,
        alias = "seeds",
        alias = "ordinals",
        alias = "replaySeeds",
        deserialize_with = "reject_inline_seeds"
    )]
    replay_seeds: Option<Vec<String>>,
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
    fn attach_replay(&mut self, seeds: Vec<String>) -> Result<(), String> {
        if self.mode != "policy"
            || self.seed != FROZEN_REPLAY
            || self.games != self.pairs.len()
            || self.games != seeds.len()
        {
            return Err(
                "Expected a frozen-replay policy workload with one pair and seed per game".into(),
            );
        }
        // A shard can begin in the middle of an archived batch. Within each
        // prefix, consecutive ordinals and no restarts also exclude duplicates.
        let mut prefixes = std::collections::HashSet::new();
        let mut previous: Option<(&str, u32)> = None;
        for (deal, seed) in seeds.iter().enumerate() {
            let invalid = || format!("Invalid replay seed at deal {deal}");
            let (prefix, suffix) = seed.rsplit_once('/').ok_or_else(invalid)?;
            let ordinal = suffix.parse::<u32>().map_err(|_| invalid())?;
            if prefix.trim().is_empty()
                || prefix.chars().any(char::is_control)
                || suffix != ordinal.to_string()
            {
                return Err(invalid());
            }
            if let Some((last, n)) = previous
                && last == prefix
            {
                if n.checked_add(1) != Some(ordinal) {
                    return Err(format!(
                        "Duplicate or out-of-order replay seed at deal {deal}"
                    ));
                }
            } else if !prefixes.insert(prefix) {
                return Err(format!("Restarted replay prefix at deal {deal}"));
            }
            previous = Some((prefix, ordinal));
        }
        self.replay_seeds = Some(seeds);
        Ok(())
    }

    fn validate_size(&self) -> Result<(), String> {
        if self.seed == FROZEN_REPLAY && self.replay_seeds.is_none() {
            return Err("Frozen replay requires replay-policy WORKLOAD SEEDS".into());
        }
        if self.corp_text && !self.run_history {
            return Err("Corp text requires run history".into());
        }
        if self.access_links && (!self.run_history || self.corp_text) {
            return Err("Access links require run history and exclude Corp text".into());
        }
        if self.current_links && !self.access_links {
            return Err("Current links require compact 8 access links".into());
        }
        if self.structured_runs && (!self.current_links || !self.forced_passes) {
            return Err("Structured runs require compact 9 current links and forced passes".into());
        }
        if self.linked_choices
            && (!self.current_links || !self.forced_passes || self.structured_runs)
        {
            return Err("Linked choices require compact 9 with forced passes only".into());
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
        if self.replay_seeds.is_some() {
            return Err("Replay games must use the provisional policy stream".into());
        }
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
    #[cfg(feature = "fork-policy")]
    if args.first().is_some_and(|arg| arg == "fork-policy") {
        if args.len() != 3 || args[1] == "-" {
            return Err("Expected fork-policy WORKLOAD.json PREFIXES.json".into());
        }
        let workload = std::fs::File::open(&args[1]).map_err(|e| e.to_string())?;
        let prefixes = std::fs::File::open(&args[2]).map_err(|e| e.to_string())?;
        let spec: Workload =
            serde_json::from_reader(BufReader::new(workload)).map_err(|e| e.to_string())?;
        if spec.mode != "policy" {
            return Err("Expected policy workload for forks".into());
        }
        let pairs = spec.provisional_pairs()?;
        policy::fork::stream(
            &spec,
            &pairs,
            BufReader::new(prefixes),
            std::io::stdin().lock(),
            std::io::stdout().lock(),
        )?;
        return Ok(std::process::ExitCode::SUCCESS);
    }
    #[cfg(feature = "catalog-probe")]
    let args = if args.first().is_some_and(|arg| arg == "catalog-replay") {
        if !matches!(args.len(), 4..=11) {
            return Err(
                "Expected catalog-replay WORKLOAD SEEDS BREAKERS [VANILLA [REBOOT [INCOME [CONDITIONAL [DRAW [CAPACITY [PACKETS]]]]]]]"
                    .into(),
            );
        }
        let mut args = args;
        let tables = args[3..]
            .iter()
            .map(std::fs::read)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        trace7_sim::catalog_probe::install(&tables)?;
        args.truncate(3);
        args[0] = "replay-policy".into();
        args
    } else {
        args
    };
    let probe = args.first().is_some_and(|arg| arg == "menu-probe");
    let replay = probe || args.first().is_some_and(|arg| arg == "replay-policy");
    if args.len() != 2 + usize::from(replay) {
        return Err("Expected verify/focus TRACE.jsonl, bench/vector/policy/shadow-policy WORKLOAD.json or replay-policy/menu-probe WORKLOAD.json SEEDS.json".into());
    }
    let source: Box<dyn Read> = if args[1] == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(std::fs::File::open(&args[1]).map_err(|e| e.to_string())?)
    };
    let input = BufReader::new(source);
    let report = match args[0].as_str() {
        "verify" => verify(input)?,
        "focus" => trace7_sim::verify::verify_focus(input)?,
        "bench" => bench(serde_json::from_reader(input).map_err(|e| e.to_string())?)?,
        "policy" | "shadow-policy" | "replay-policy" | "menu-probe" if args[1] != "-" => {
            let mut spec: Workload = serde_json::from_reader(input).map_err(|e| e.to_string())?;
            if replay {
                let file = std::fs::File::open(&args[2]).map_err(|e| e.to_string())?;
                let seeds =
                    serde_json::from_reader(BufReader::new(file)).map_err(|e| e.to_string())?;
                spec.attach_replay(seeds)?;
            }
            let provisional = args[0] != "policy";
            let pairs = if provisional {
                spec.provisional_pairs()?
            } else {
                spec.pairs()?
            };
            if probe {
                let mut session = policy::Session::new(&spec, &pairs, true);
                session.menu_pools = Some(trace7_sim::menu_pool::Pool::for_pairs(&spec.pairs)?);
                session.run(1, std::io::stdin().lock(), std::io::stdout().lock())?;
                return Ok(std::process::ExitCode::SUCCESS);
            }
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
        _ => {
            return Err(
                "Expected verify/focus with a trace or a benchmark or policy workload".into(),
            );
        }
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
    fn replay_preserves_each_archived_game_across_a_partial_batch_and_refills() {
        // Compare all observation bytes, outcome, steps and bypass counts by
        // local deal ID. The concatenated stream has a different refill order.
        let histories = |spec: &Workload| {
            let pairs = spec.provisional_pairs().unwrap();
            let mut output = Vec::new();
            policy::Session::new(spec, &pairs, true)
                .run(1, std::io::repeat(0), &mut output)
                .unwrap();
            let mut traces = vec![Vec::<u8>::new(); spec.games];
            let mut bytes = output.as_slice();
            while !bytes.is_empty() {
                assert_eq!(read(&mut bytes), 0x37545006);
                let len = read(&mut bytes) as usize;
                let rows = read(&mut bytes);
                let done = read(&mut bytes);
                let (mut frame, rest) = bytes.split_at(len);
                bytes = rest;
                for _ in 0..done {
                    let deal = read(&mut frame) as usize;
                    traces[deal].extend_from_slice(&frame[..12]);
                    frame = &frame[12..];
                }
                for _ in 0..rows {
                    let deal = read(&mut frame) as usize;
                    let size = 2 * read(&mut frame) as usize;
                    traces[deal].extend_from_slice(&frame[..size]);
                    frame = &frame[size..];
                }
                assert!(frame.is_empty());
            }
            traces
        };
        let mut spec = schedule();
        spec.mode = "policy".into();
        spec.games = 4;
        spec.parallel = 4;
        spec.forced_passes = true;
        spec.seed = "archive/0".into();
        let first = histories(&spec);
        spec.seed = "archive/1".into();
        let second = histories(&spec);
        spec.games = 6;
        spec.parallel = 3;
        spec.seed = FROZEN_REPLAY.into();
        spec.pairs.extend(schedule().pairs);
        spec.pairs.extend(schedule().pairs);
        let seeds = (2..4)
            .map(|i| format!("archive/0/{i}"))
            .chain((0..4).map(|i| format!("archive/1/{i}")))
            .collect();
        spec.attach_replay(seeds).unwrap();
        assert!(spec.pairs().is_err());
        let replay = histories(&spec);
        assert!(replay[..2] == first[2..]);
        assert!(replay[2..] == second);
    }

    #[test]
    fn replay_rejects_unaligned_batches_and_inline_overrides() {
        let mut spec = schedule();
        spec.mode = "policy".into();
        spec.seed = FROZEN_REPLAY.into();
        spec.games = 2;
        assert!(spec.provisional_pairs().is_err());
        for bad in [
            "a", "/2", "a/", "a/-1", "a/+2", "a/02", "a/2.0", "a/1", "a/3", "a/0",
        ] {
            assert!(spec.attach_replay(vec!["a/1".into(), bad.into()]).is_err());
        }
        assert!(spec.attach_replay(vec!["a/0".into()]).is_err());
        let seeds = || ["a/0", "b/1", "a/1"].map(String::from).to_vec();
        spec.games = 3;
        assert!(spec.attach_replay(seeds()).is_err()); // missing pair
        spec.pairs.push(teaching("starter").pairs.remove(0));
        assert!(spec.attach_replay(seeds()).is_err()); // prefix restarted
        let valid = || ["a/1", "a/2", "b/1"].map(String::from).to_vec();
        spec.mode = "random".into();
        assert!(spec.attach_replay(valid()).is_err());
        spec.mode = "policy".into();
        spec.seed = "ordinary".into();
        assert!(spec.attach_replay(valid()).is_err());

        let mut ordinary = json!({
            "games":1, "warmup":0, "seed":"ordinary", "parallel":1, "mode":"policy", "pairs":[]
        });
        for field in ["seeds", "ordinals", "replay_seeds", "replaySeeds"] {
            ordinary[field] = json!(["a/0"]);
            assert!(serde_json::from_value::<Workload>(ordinary.clone()).is_err());
            ordinary.as_object_mut().unwrap().remove(field);
        }
    }

    #[test]
    fn access_links_require_compact_six_and_exclude_corp_text() {
        let mut spec = schedule();
        assert!(!spec.access_links);
        spec.live_ice = true;
        spec.subroutines = true;
        spec.captions = true;
        spec.access_links = true;
        assert!(spec.provisional_pairs().is_err());
        spec.run_history = true;
        assert!(spec.provisional_pairs().is_ok());
        assert!(!spec.current_links);
        spec.current_links = true;
        spec.access_links = false;
        assert!(spec.provisional_pairs().is_err());
        spec.access_links = true;
        assert!(spec.provisional_pairs().is_ok());
        assert!(!spec.structured_runs);
        spec.structured_runs = true;
        assert!(spec.provisional_pairs().is_err());
        spec.forced_passes = true;
        assert!(spec.provisional_pairs().is_ok());
        spec.current_links = false;
        assert!(spec.provisional_pairs().is_err());
        spec.current_links = true;
        spec.corp_text = true;
        assert!(spec.provisional_pairs().is_err());
    }

    #[test]
    fn linked_choices_branch_only_from_compact_nine_pass() {
        let mut spec = schedule();
        assert!(!spec.linked_choices);
        spec.live_ice = true;
        spec.subroutines = true;
        spec.captions = true;
        spec.run_history = true;
        spec.access_links = true;
        spec.linked_choices = true;
        spec.forced_passes = true;
        assert!(spec.provisional_pairs().is_err());
        spec.current_links = true;
        assert!(spec.provisional_pairs().is_ok());
        spec.structured_runs = true;
        assert!(spec.provisional_pairs().is_err());
        spec.structured_runs = false;
        spec.forced_passes = false;
        assert!(spec.provisional_pairs().is_err());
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
            (8, false),
            (8, true),
            (9, false),
            (9, true),
            (10, true),
            (11, true),
        ] {
            let (live, subs) = (version >= 3, version >= 4);
            spec.run_history = version >= 6;
            spec.corp_text = version == 7;
            spec.access_links = version >= 8;
            spec.current_links = version >= 9;
            spec.structured_runs = version == 10;
            spec.linked_choices = version == 11;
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
