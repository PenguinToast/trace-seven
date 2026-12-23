//! Deals exercised through the same entry and destination checks as a live Heist.
use super::*;
use loadout::{Loadout, Runner};
use opponent::{Division, Faction, Opponent, print};

mod opponents;
mod routes;

const PREP: [Job; 6] = [
    Job::Warehouse,
    Job::Lab,
    Job::Relay,
    Job::Evidence,
    Job::Exchange,
    Job::Vault,
];
const STARTER: &str = "docklands_pass";

// The public map is fixed before the player selects an entrance. Read the
// first row through the actual dealer, which rejects deeper destinations.
fn layout(attempt: u64, seed: Option<u32>, signature: &str, contact: Option<Contact>) -> Route {
    let mut route = PREP
        .into_iter()
        .find_map(|job| Route::deal(attempt, seed, print(signature), contact, job).ok())
        .unwrap();
    let first = route.choices()[0].job;
    route.first = first;
    route.job = first;
    route
}

// Independent expected paths from the four printed districts.
fn bank(route: &Route, job: Job) -> char {
    let slots = match (route.attempt, route.district()) {
        (1, _) => "CLRLR",
        (_, District::River) => "LRLRLR",
        (_, District::Underway) => "LCRLRLR",
        (_, District::Beanstalk) => "LRLCRLR",
        (_, District::Floodplain) => "LRLRLCR",
    };
    let index = route.sites.iter().position(|s| s.job == job).unwrap();
    slots.as_bytes()[index] as char
}

fn plan(
    attempt: u64,
    seed: Option<u32>,
    signature: &str,
    contact: Option<Contact>,
    lead: Job,
) -> Route {
    let route = layout(attempt, seed, signature, contact);
    let target = bank(&route, lead);
    let entry = route
        .choices()
        .into_iter()
        .find(|s| bank(&route, s.job) == target)
        .map_or(route.job, |s| s.job);
    Route::deal(attempt, seed, print(signature), contact, entry).unwrap()
}

fn start(route: Route, signature: &str, security: u8) -> Attempt {
    let kit = Loadout {
        runner: Runner::Criminal,
        signature: print(signature),
        loot: vec![],
        kit_count: None,
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    Attempt::new(
        route,
        kit,
        Opponent {
            corp: Faction::Jinteki,
            division: Division::Jinteki,
        },
        security,
    )
    .unwrap()
}
fn first(attempt: u64, signature: &str, security: u8) -> Attempt {
    start(layout(attempt, None, signature, None), signature, security)
}
fn next(a: Attempt, outcome: Outcome, job: Option<Job>) -> Attempt {
    let mut a = a;
    let reward = (outcome != Outcome::Lost).then(|| a.route.current().unwrap().loot);
    a.bonus = outcome == Outcome::Stolen;
    a.system_scored = outcome == Outcome::Scored;
    let destination = job.or_else(|| a.route.next().first().map(|s| s.job));
    a.advance(reward.is_some(), destination, reward).unwrap()
}
fn hq(mut a: Attempt) -> Attempt {
    while a.route.job != Job::Hq {
        a = next(a, Outcome::Lost, None)
    }
    a
}
fn at(attempt: u64, signature: &str, security: u8, job: Job, contact: Option<Contact>) -> Attempt {
    let mut a = start(
        plan(attempt, None, signature, contact, job),
        signature,
        security,
    );
    while a.route.job != job && a.route.job != Job::Hq {
        let direct = a.route.next().iter().any(|s| s.job == job).then_some(job);
        a = next(a, Outcome::Lost, direct);
    }
    assert_eq!(a.route.job, job);
    a
}
mod overdrive;
