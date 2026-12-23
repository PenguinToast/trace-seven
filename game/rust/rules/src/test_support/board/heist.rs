//! Test actual Heist deals through the regular decision and recovery APIs.
//! Traversal takes legal edges and carries the previous attempt's loadout.
use super::Board;
use crate::{
    Game, Kind,
    Side::{self, Corp, Runner},
    id, view,
};
use serde_json::{Value, json};
use trace7_heist::{
    Attempt, Contact, Job, Outcome, Route,
    loadout::{Loadout, Runner as Pilot},
    opponent::{Division, Faction, Opponent},
    setup::Deal,
};

mod guards;
mod presets;
mod systems;

const STARTER: &str = "docklands_pass";
const PREP: [Job; 6] = [
    Job::Warehouse,
    Job::Lab,
    Job::Relay,
    Job::Evidence,
    Job::Exchange,
    Job::Vault,
];

fn rivals() -> impl Iterator<Item = Opponent> {
    use Division::*;
    [
        (Faction::Jinteki, [Jinteki, Au, Untaian]),
        (Faction::Nbn, [Nbn, Epiphany, Synapse]),
        (Faction::Weyland, [Weyland, Bangun, Zwicky]),
        (Faction::Hb, [Hb, Leo, Thule]),
    ]
    .into_iter()
    .flat_map(|(corp, lineup)| lineup.map(|division| Opponent { corp, division }))
}

fn opening(route: Route, signature: &str, security: u8) -> Attempt {
    let loadout = Loadout {
        runner: Pilot::Criminal,
        signature: id(signature).unwrap(),
        loot: vec![],
        kit_count: None,
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    Attempt::new(route, loadout, rivals().next().unwrap(), security).unwrap()
}

fn first(attempt: u64, signature: &str, security: u8) -> Attempt {
    let route = PREP
        .into_iter()
        .find_map(|j| Route::deal(attempt, None, id(signature).unwrap(), None, j).ok())
        .unwrap();
    let entry = route.choices()[0].job;
    opening(
        Route::deal(attempt, None, id(signature).unwrap(), None, entry).unwrap(),
        signature,
        security,
    )
}

fn next(mut h: Attempt, outcome: Outcome, dest: Option<Job>) -> Attempt {
    h.bonus = outcome == Outcome::Stolen;
    h.system_scored = outcome == Outcome::Scored;
    let reward = (outcome != Outcome::Lost).then(|| h.route.current().unwrap().loot);
    let dest = dest.or_else(|| h.route.next().first().map(|s| s.job));
    h.advance(reward.is_some(), dest, reward).unwrap()
}

fn hq(mut h: Attempt) -> Attempt {
    while h.route.job != Job::Hq {
        h = next(h, Outcome::Lost, None)
    }
    h
}

fn at(attempt: u64, signature: &str, security: u8, job: Job, contact: Option<Contact>) -> Attempt {
    fn seek(h: Attempt, job: Job) -> Option<Attempt> {
        if h.route.job == job {
            return Some(h);
        }
        h.route
            .next()
            .into_iter()
            .find_map(|s| seek(next(h.clone(), Outcome::Lost, Some(s.job)), job))
    }
    std::iter::once(job)
        .chain(PREP)
        .filter_map(|j| Route::deal(attempt, None, id(signature).unwrap(), contact, j).ok())
        .find_map(|route| seek(opening(route, signature, security), job))
        .unwrap_or_else(|| panic!("attempt {attempt} never reaches {job:?}"))
}

fn deal(h: &Attempt, seed: &str) -> Deal {
    h.briefing().deal(seed).unwrap()
}

fn board(seed: &str, h: Attempt, d: Deal) -> Board {
    Board::start(Game::from_heist(seed, h, d).unwrap(), seed.into())
}

fn play(h: Attempt, seed: &str) -> Board {
    let d = deal(&h, seed);
    board(seed, h, d)
}

fn frame(b: &Board, side: Side) -> Value {
    view::view(&b.game, side, &b.game.actions())
}
fn server<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == name)
        .unwrap()
}
mod raid;
mod response;
