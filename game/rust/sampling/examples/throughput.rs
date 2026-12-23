//! Native, in-memory self-play. No network, database, projections or training.
//!
//! From game/rust, build once and compare the same deals at different widths:
//!   cargo build --locked --offline -p trace7-sampling --example throughput
//!   target/debug/examples/throughput --games 8 --threads 1
//!   target/debug/examples/throughput --games 8 --threads 4
//!
//! The wall timer includes worker startup, all deals, moves and checksums.
//! The stage timers are sums across workers, so can exceed wall time. Apply
//! returns the next menu and includes Smart priority and automatic passes.
//! Observation materializes the acting seat's offers from that cached menu.
//! Timed play does no I/O. Matchups and warmup are outside the wall timer.
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};
use trace7_ai::{Context, List, Memory, decide_owned};
use trace7_catalog::Side::{self, Corp, Runner};
use trace7_rules::{DecisionPoint, Game, observation::Observation, run};
use trace7_sampling::decks::{Pair, Pool, matchups};

const USAGE: &str = "\
throughput [--games 8] [--threads 1] [--offset 0] [--seed t7-throughput]
           [--pool starter] [--level 2] [--timing smart] [--warmup 1]
           [--max-decisions 4200] [--audit]
Pools: starter, standard, open, all, varied, swiss, dev, confirm.
Levels: 0, 1, 2. Timing: smart, manual. Warmup counts complete unmeasured games.
Deal i uses seed <seed>/<i>. Offset selects the first deal in the schedule.";

struct Config {
    games: usize,
    threads: usize,
    offset: usize,
    warmup: usize,
    limit: u32,
    seed: String,
    pool: Pool,
    level: u8,
    smart: bool,
    audit: bool,
}

impl Config {
    fn parse() -> Result<Self, String> {
        let mut c = Self {
            games: 8,
            threads: 1,
            offset: 0,
            warmup: 1,
            limit: 4200,
            seed: "t7-throughput".into(),
            pool: Pool::Starter,
            level: 2,
            smart: true,
            audit: false,
        };
        let mut args = env::args().skip(1);
        while let Some(key) = args.next() {
            if key == "--audit" {
                c.audit = true;
                continue;
            }
            if matches!(key.as_str(), "-h" | "--help") {
                println!("{USAGE}");
                std::process::exit(0);
            }
            let value = args
                .next()
                .ok_or_else(|| format!("missing value for {key}"))?;
            let invalid = || format!("invalid {key} {value}");
            let number = || value.parse::<usize>().map_err(|_| invalid());
            match key.as_str() {
                "--games" => c.games = number()?,
                "--threads" => c.threads = number()?,
                "--offset" => c.offset = number()?,
                "--warmup" => c.warmup = number()?,
                "--max-decisions" => c.limit = number()?.try_into().map_err(|_| invalid())?,
                "--seed" if !value.is_empty() => c.seed = value,
                "--level" => {
                    c.level = match value.as_str() {
                        "0" => 0,
                        "1" => 1,
                        "2" => 2,
                        _ => return Err(invalid()),
                    }
                }
                "--timing" => {
                    c.smart = match value.as_str() {
                        "smart" => true,
                        "manual" => false,
                        _ => return Err(invalid()),
                    }
                }
                "--pool" => {
                    c.pool = match value.as_str() {
                        "starter" => Pool::Starter,
                        "standard" => Pool::Standard,
                        "open" => Pool::Open,
                        "all" => Pool::All,
                        "varied" => Pool::Varied,
                        "swiss" => Pool::Swiss,
                        "dev" => Pool::Dev,
                        "confirm" => Pool::Confirm,
                        _ => return Err(invalid()),
                    }
                }
                _ => return Err(invalid()),
            }
        }
        if c.limit == 0
            || c.threads == 0
            || c.threads > c.games
            || c.offset.checked_add(c.games).is_none()
        {
            return Err(
                "require positive limits, 1 <= threads <= games and a valid deal range".into(),
            );
        }
        Ok(c)
    }

    fn schedule(&self) -> Vec<Pair> {
        let mut round = matchups(self.pool, 0);
        let width = round.len();
        let mut number = 0;
        (self.offset..self.offset + self.games)
            .map(|i| {
                if number != i / width {
                    number = i / width;
                    round = matchups(self.pool, number);
                    assert_eq!(round.len(), width, "deck rotation changed width");
                }
                round[i % width]
            })
            .collect()
    }
}

#[derive(Default)]
struct Seat {
    decisions: u64,
    offers: u64,
    passes: u64,
    apply_offer: Duration,
    observe: Duration,
    ai: Duration,
}

struct Played {
    index: usize,
    seats: [Seat; 2],
    winner: Option<Side>,
    choices: [u8; 32],
    trace: Option<[u8; 32]>,
    outcome: [u8; 32],
    checksum_time: Duration,
    elapsed: Duration,
}

fn settle(game: DecisionPoint, seats: &mut [Seat; 2]) -> Result<DecisionPoint, &'static str> {
    let (next, passes) = game.settle_smart()?;
    for (seat, count) in seats.iter_mut().zip(passes) {
        seat.passes += count;
    }
    Ok(next)
}

// A separate reproducible policy stream. Only the scalar sample reaches the
// AI, never the engine seed or RNG. This is independent of the server's HMAC.
fn roll(seed: &Sha256, view: &Observation, ordinal: u32) -> Option<f64> {
    if view.psi.is_none()
        && (view.phase != "action" || view.run.is_some() || view.active != view.side)
    {
        return None;
    }
    let bytes = seed
        .clone()
        .chain_update(view.turn.to_le_bytes())
        .chain_update([view.active as u8, view.side as u8])
        .chain_update(view.psi.as_ref().map_or("action", |p| p.id.name()))
        .chain_update(ordinal.to_le_bytes())
        .finalize();
    Some(f64::from(u32::from_le_bytes(bytes[..4].try_into().unwrap())) / 4_294_967_296.0)
}

fn play(c: &Config, pair: Pair, index: usize, seed: &str) -> Result<Played, String> {
    let start = Instant::now();
    let lists: [List; 2] = pair.map(|l| l.entries().map(|(id, n)| (id, u16::from(n))).collect());
    let mut g = Game::recorded_deal(seed, pair.map(|l| l.deck()), None)?;
    run::configure(&mut g, [!c.smart; 2]);
    g.manual_funding = [!c.smart; 2];
    run::set_smart(&mut g, c.smart, [c.smart; 2]);
    let mut game = DecisionPoint::new(g);
    let mut memories: [Memory; 2] = Default::default();
    let mut seats: [Seat; 2] = Default::default();
    if c.smart {
        game = settle(game, &mut seats)?;
    }
    let rolls = Sha256::new()
        .chain_update(b"policy/")
        .chain_update(seed.as_bytes());
    let mut choices = Sha256::new();
    let mut trace = c.audit.then(Sha256::new);
    let mut scratch = vec![0u8; 256];
    let mut checksum_time = Duration::ZERO;
    for step in 1..=c.limit {
        let g = game.game();
        if g.is_finished() {
            break;
        }
        let actor = g.side;
        let side = actor as usize;
        let before = Instant::now();
        let view = game.observation()?;
        let observed = Instant::now();
        let ctx = Context {
            level: c.level,
            practice: true,
            own: Some(&lists[side]),
            opponent: (c.level == 2).then_some(&lists[1 - side]),
            roll: roll(&rolls, &view, g.decision_number()),
        };
        let choice = decide_owned(&view, std::mem::take(&mut memories[side]), ctx)?;
        let decided = Instant::now();
        let selected = game
            .menu()
            .get(choice.index)
            .ok_or("AI selected an unoffered action")?;
        // Use the same typed identity as a signed offer, including costs and
        // targets. A menu index or a rendered label cannot identify a choice.
        let bytes = loop {
            match postcard::to_slice(&g.offer_terms(selected), &mut scratch) {
                Ok(encoded) => break encoded,
                Err(postcard::Error::SerializeBufferFull) => scratch.resize(scratch.len() * 2, 0),
                Err(e) => return Err(format!("encoding selected offer: {e}")),
            }
        };
        choices.update([side as u8]);
        choices.update((bytes.len() as u64).to_le_bytes());
        choices.update(bytes);
        let checked = Instant::now();
        game.begin_revision(step);
        game = game.play(choice.index)?;
        if c.smart {
            game = settle(game, &mut seats)?;
        }
        let applied = Instant::now();
        if let Some(hash) = &mut trace {
            // Compare private state transitions in a separate verification run.
            // Only the aggregate digest leaves the trusted executor.
            let record = (actor, &choice.memory, game.game().activity());
            serde_json::to_writer(&mut *hash, &record).map_err(|e| e.to_string())?;
            hash.update(b"\n");
            checksum_time += applied.elapsed();
        }
        memories[side] = choice.memory;
        let stats = &mut seats[side];
        stats.decisions += 1;
        stats.offers += view.offers.len() as u64;
        stats.observe += observed - before;
        stats.ai += decided - observed;
        checksum_time += checked - decided;
        stats.apply_offer += applied - checked;
    }
    let g = game.game();
    let result = g.result().ok_or_else(|| {
        format!(
            "unfinished after {} decisions on turn {} ({})",
            c.limit,
            g.turn,
            g.phase_name()
        )
    })?;
    let outcome = Sha256::new()
        .chain_update(result.name())
        .chain_update(g.turn.to_le_bytes())
        .chain_update(g.corp.points.to_le_bytes())
        .chain_update(g.runner.points.to_le_bytes())
        .chain_update(g.reason.as_deref().unwrap_or_default().as_bytes())
        .finalize()
        .into();
    Ok(Played {
        index,
        seats,
        winner: result.winning_side(),
        choices: choices.finalize().into(),
        trace: trace.map(|h| h.finalize().into()),
        outcome,
        checksum_time,
        elapsed: start.elapsed(),
    })
}

fn measure(c: &Config, schedule: &[Pair]) -> Result<Vec<Played>, String> {
    let next = AtomicUsize::new(0);
    let lane = || {
        let mut results = Vec::new();
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let Some(&pair) = schedule.get(n) else { break };
            let index = c.offset + n;
            let seed = format!("{}/{index}", c.seed);
            results
                .push(play(c, pair, index, &seed).map_err(|why| {
                    format!("{seed} {} vs {}: {why}", pair[0].name, pair[1].name)
                })?);
        }
        Ok::<_, String>(results)
    };
    if c.threads == 1 {
        return lane();
    }
    thread::scope(|s| {
        let workers = (0..c.threads).map(|_| s.spawn(lane)).collect::<Vec<_>>();
        let mut all = Vec::with_capacity(c.games);
        for worker in workers {
            all.extend(worker.join().map_err(|_| "worker panic")??);
        }
        Ok(all)
    })
}

fn ms(elapsed: Duration) -> f64 {
    elapsed.as_secs_f64() * 1_000.
}

fn report(c: &Config, schedule: &[Pair], mut games: Vec<Played>, wall: Duration) {
    games.sort_unstable_by_key(|g| g.index);
    let mut choices = Sha256::new();
    let mut outcomes = Sha256::new();
    let mut trace = c.audit.then(Sha256::new);
    let mut deals = Sha256::new();
    let mut seats: [Seat; 2] = Default::default();
    for (game, pair) in games.iter().zip(schedule) {
        choices.update(game.choices);
        if let Some(h) = &mut trace {
            h.update(game.trace.expect("audit enabled for all workers"));
        }
        outcomes.update(game.outcome);
        deals.update(format!("{}/{}\0", c.seed, game.index));
        for list in pair {
            let d = list.deck();
            deals.update(d.format.as_bytes());
            for id in std::iter::once(d.identity).chain(d.copies) {
                deals.update([0]);
                deals.update(id.name().as_bytes());
            }
            deals.update([255]);
        }
        for (sum, part) in seats.iter_mut().zip(&game.seats) {
            sum.decisions += part.decisions;
            sum.offers += part.offers;
            sum.passes += part.passes;
            sum.apply_offer += part.apply_offer;
            sum.observe += part.observe;
            sum.ai += part.ai;
        }
    }
    let decisions = seats.iter().map(|s| s.decisions).sum::<u64>();
    let seat = |side: Side| {
        let s = &seats[side as usize];
        json!({
            "decisions": s.decisions,
            "offers": s.offers,
            "automatic_passes": s.passes,
            "wins": games.iter().filter(|g| g.winner == Some(side)).count(),
            "apply_offer_ms": ms(s.apply_offer),
            "observe_ms": ms(s.observe),
            "ai_ms": ms(s.ai),
        })
    };
    let mut report = json!({
        "games": games.len(),
        "threads": c.threads,
        "seed": c.seed,
        "offset": c.offset,
        "pool": format!("{:?}", c.pool).to_lowercase(),
        "level": c.level,
        "timing": if c.smart {"smart"} else {"manual"},
        "warmup": c.warmup,
        "max_decisions": c.limit,
        "schedule_sha256": format!("{:x}", deals.finalize()),
        "choices_sha256": format!("{:x}", choices.finalize()),
        "outcomes_sha256": format!("{:x}", outcomes.finalize()),
        "decisions": decisions,
        "automatic_passes": seats.iter().map(|s| s.passes).sum::<u64>(),
        "wall_ms": ms(wall),
        "match_ms": ms(games.iter().map(|g| g.elapsed).sum()),
        "apply_offer_ms": ms(seats.iter().map(|s| s.apply_offer).sum()),
        "observe_ms": ms(seats.iter().map(|s| s.observe).sum()),
        "ai_ms": ms(seats.iter().map(|s| s.ai).sum()),
        "checksum_ms": ms(games.iter().map(|g| g.checksum_time).sum()),
        "decisions_per_second": decisions as f64 / wall.as_secs_f64(),
        "matches_per_second": games.len() as f64 / wall.as_secs_f64(),
        "draws": games.iter().filter(|g| g.winner.is_none()).count(),
        "corp": seat(Corp),
        "runner": seat(Runner),
    });
    if let Some(hash) = trace {
        report["trace_sha256"] = json!(format!("{:x}", hash.finalize()));
    }
    println!("{report}");
}

fn main() -> Result<(), String> {
    let config = Config::parse().inspect_err(|_| eprintln!("{USAGE}"))?;
    let schedule = config.schedule();
    for i in 0..config.warmup {
        play(
            &config,
            schedule[i % schedule.len()],
            i,
            &format!("{}/warmup/{i}", config.seed),
        )
        .map_err(|e| format!("warmup {i}: {e}"))?;
    }
    let start = Instant::now();
    let results = measure(&config, &schedule)?;
    let wall = start.elapsed();
    report(&config, &schedule, results, wall);
    Ok(())
}
