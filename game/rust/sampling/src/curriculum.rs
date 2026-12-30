//! Reproducible, late-game self-play starts. Only the placement is sampled.
//! The next decision, including whether to use a paid window, belongs to
//! the player. Every transition and victory condition is a live rule.
mod setup;
#[cfg(test)]
mod tests;

use crate::decks::{List, Pair, Pool, matchups};
use sha2::{Digest, Sha256};
use trace7_catalog::{Kind, PrintId, Side, id};
use trace7_formats::fixed_list;
use trace7_rules::{
    Action, Game, Phase,
    cards::{self, Modifier},
    definition,
    priority::{self, Mode},
    puzzle::analysis::{Installed, Piles, Position, Server},
    run::{self, Choice},
};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Score,
    Advance,
    Economy,
    Build,
    Install,
    Steal,
    Defend,
    Race,
    Breaker,
}

pub const STAGES: [Stage; 8] = [
    Stage::Score,
    Stage::Advance,
    Stage::Economy,
    Stage::Build,
    Stage::Install,
    Stage::Steal,
    Stage::Defend,
    Stage::Race,
];

pub struct Sample {
    pub game: Game,
    pub pair: Pair,
    pub stage: Stage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gear {
    pub guard: PrintId,
    pub breaker: PrintId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Grip,
    Installed,
    Open,
    Committed,
}

pub struct Lesson {
    pub start: Sample,
    pub gear: Gear,
    pub required: Option<i16>,
}

/// Adjust a fresh deal once, before either seat keeps or redraws. Keeping
/// the normal inventory preserves the opening draws and subsequent RNG.
pub fn opening_handicap(game: &mut Game, points: i16) -> Result<()> {
    if !(1..=6).contains(&points)
        || game.phase != Phase::Mulligan
        || game.is_finished()
        || game.corp.points != 0
        || points >= game.goal_for(Side::Corp)
    {
        return Err("Expected a non-winning handicap on a fresh training deal");
    }
    game.corp.points = points;
    Ok(())
}

// Independent from the engine and policy streams. Preserve seeded schedules
// and draws across ports, including the ordering of equal-cost candidates.
struct Sampler(u32);
impl Sampler {
    fn new(seed: &str) -> Self {
        let digest = Sha256::new()
            .chain_update(b"position/")
            .chain_update(seed)
            .finalize();
        Self(u32::from_le_bytes(digest[..4].try_into().unwrap()).max(1))
    }
    fn draw(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % n
    }
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for n in (2..=items.len()).rev() {
            items.swap(n - 1, self.draw(n));
        }
    }
    fn pairs(
        &mut self,
        pool: Pool,
        index: usize,
        breaker: bool,
    ) -> Result<impl Iterator<Item = Pair> + use<>> {
        if !matches!(pool, Pool::Standard | Pool::Varied) {
            return Err("Expected a training pool");
        }
        let mut pairs = matchups(pool, index);
        self.shuffle(&mut pairs);
        Ok(pairs.into_iter().filter(move |[corp, _]| {
            !fixed_list(&corp.format)
                && corp.identity.name() != "melies_u_only_the_brightest"
                && (!breaker || corp.identity.name() != "thule_subsea_safety_below")
        }))
    }
}

/// Use the actual decision at each step. On a combined movement offer,
/// Continue commits to moving onward, so Jack Out must be offered beside it.
/// Only answers authorized by the selected policy may advance automatically.
pub fn settle(game: &mut Game, timing: Mode) -> Result<Vec<Action>> {
    let menu = game.actions();
    let mut position = (game, menu);
    priority::settle(
        &mut position,
        128,
        |(game, menu)| priority::policy_with_responder(game, menu, timing, timing),
        |(game, menu), i| -> Result<()> {
            *menu = game.follow_up_automatic(menu.swap_remove(i))?;
            Ok(())
        },
        |(game, menu), responder| {
            game.combine_with(responder)?;
            *menu = game.actions();
            Ok(())
        },
    )?;
    Ok(position.1)
}

/// Choose the same timing for both seats before the first action. Entering
/// a movement window pins whether the pass and the destination are combined.
fn open(seed: &str, pair: Pair, position: Position, timing: Mode) -> Result<Game> {
    let mut game = position.open(seed, pair.map(List::deck))?;
    let manual = timing == Mode::Always;
    let smart = timing == Mode::Smart;
    run::configure(&mut game, [manual; 2]);
    game.manual_funding = [manual; 2];
    game.set_start_smart([smart; 2]);
    game.set_encounter_smart([smart; 2]);
    run::set_smart(&mut game, smart, [smart; 2]);
    Ok(game)
}

pub fn curriculum(seed: &str, index: usize, pool: Pool, timing: Mode) -> Result<Sample> {
    let stage = STAGES[index % STAGES.len()];
    let mut random = Sampler::new(seed);
    for pair in random.pairs(pool, index / STAGES.len(), false)? {
        if let Some(position) = random.position(pair, stage, None, false) {
            let mut game = open(seed, pair, position, timing)?;
            settle(&mut game, timing)?;
            return Ok(Sample { game, pair, stage });
        }
    }
    Err("No compatible training position")
}

fn remote(a: &Action) -> bool {
    matches!(a,Action::Run(server) if server=="remote1")
}

/// Quote by walking a separate game up to the first real break offer. No
/// changes to the sample's knowledge, history or RNG survive this probe.
fn price(mut probe: Game, breaker: PrintId, timing: Mode) -> Result<i16> {
    let bank = probe.runner.credits;
    for _ in 0..32 {
        let menu = settle(&mut probe, timing)?;
        if let Some(terms)=menu.iter().find_map(|a|{
            if !matches!(a, Action::Encounter(Choice::FullBreak{uid,..}) if probe.piece(*uid)?.id==breaker){return None;}
            probe.action_terms(a).full_break
        }){
            let cost=terms.cost;
            if probe.side!=Side::Runner || probe.runner.credits!=bank || probe.bad_pub!=0
                || !probe.run.as_ref().is_some_and(|r|r.server=="remote1"&&r.credits==0)
                || cost.credits<1||cost.clicks!=0||cost.counter_boost.is_some()||cost.break_counter.is_some() {
                return Err("Expected one ordinary credit-only break");
            }
            return Ok(cost.credits);
        }
        let Some(next) = menu.into_iter().find(|a| {
            if probe.phase == Phase::Action {
                remote(a)
            } else {
                *a == Action::Continue
            }
        }) else {
            break;
        };
        if probe.action_terms(&next).credits.unwrap_or_default() != 0 {
            break;
        }
        probe.apply(next)?;
    }
    Err("Unable to quote installed breaker")
}

fn first_run(game: &mut Game, timing: Mode) -> Result<Action> {
    // Do not let optional pre-action responses change the budget of one
    // arm of the experiment. All post-launch responses remain available.
    for _ in 0..=6 {
        let menu = settle(game, timing)?;
        if game.phase == Phase::Action && game.side == Side::Runner {
            return menu
                .into_iter()
                .find(remote)
                .ok_or("Expected a basic run on the protected remote");
        }
        if !menu.contains(&Action::Continue) {
            break;
        }
        game.apply(Action::Continue)?;
    }
    Err("Unable to reach first Runner action")
}

pub fn breaker_lesson(
    seed: &str,
    index: usize,
    pool: Pool,
    variant: Variant,
    timing: Mode,
    dry: bool,
    offset: Option<i16>,
) -> Result<Lesson> {
    if offset.is_some_and(|n| variant != Variant::Installed || dry || !(-1..=1).contains(&n)) {
        return Err("Expected an installed breaker diagnostic with at most one credit of offset");
    }
    let mut random = Sampler::new(seed);
    for pair in random.pairs(pool, index, true)? {
        let Some(gear) = random.gear(pair) else {
            continue;
        };
        let Some(mut position) = random.position(pair, Stage::Defend, Some(gear), dry) else {
            continue;
        };
        position.clicks = 3;
        position.runner.credits = 9 + random.draw(3) as i16;
        if variant == Variant::Open {
            position.servers[0].ice.clear();
            position.corp.hand.push(gear.guard);
        } else {
            position.servers[0].ice[0].rezzed = true;
        }
        if matches!(variant, Variant::Installed | Variant::Committed) {
            let i = position
                .runner
                .hand
                .iter()
                .position(|&p| p == gear.breaker)
                .ok_or("Missing registered breaker")?;
            position.rig.push(position.runner.hand.remove(i));
            position.runner.credits -= gear.breaker.card().cost.ok_or("Expected breaker cost")?;
            position.clicks -= 1;
        }
        let mut game = open(seed, pair, position, timing)?;
        let required = if let Some(offset) = offset {
            let quoted = price(game.clone(), gear.breaker, timing)?;
            game.runner.credits = quoted + offset;
            Some(quoted)
        } else {
            None
        };
        // Resolve pre-action responses only after applying the budget.
        settle(&mut game, timing)?;
        if variant == Variant::Committed || offset.is_some() {
            let run = first_run(&mut game, timing)?;
            if variant == Variant::Committed {
                game.apply(run)?;
                settle(&mut game, timing)?;
            }
        }
        return Ok(Lesson {
            start: Sample {
                game,
                pair,
                stage: Stage::Breaker,
            },
            gear,
            required,
        });
    }
    Err("No compatible breaker position")
}
