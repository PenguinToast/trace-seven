//! Differential driver. The TypeScript harness sends only deal inputs and
//! player choices. Neither route layout nor availability is supplied.
use serde::Deserialize;
use serde_json::{Value, json};
use trace7_catalog::PrintId;
use trace7_heist::loadout::Loadout;
use trace7_heist::opponent::{Division, Faction, Opponent};
use trace7_heist::{Contact, Job, Outcome, Response, Route};

#[derive(Deserialize)]
struct Deal {
    private: String,
    last: Option<Faction>,
    seen: Vec<Division>,
    attempt: u64,
    seed: Option<u32>,
    signature: PrintId,
    contact: Option<Contact>,
    entry: Job,
    steps: Vec<(Option<Job>, Outcome)>,
    kits: Vec<Loadout>,
}

fn status(route: &Route, opponent: Opponent, seed: &str, loadout: &Loadout) -> Value {
    let choices = loadout.choices(route).unwrap();
    let security = 1 + (route.attempt % 4) as u8;
    let state = trace7_heist::setup::Briefing {
        route,
        loadout,
        opponent,
        security,
        known: vec![],
        response: route.attempt.is_multiple_of(3),
        sold: route.attempt.is_multiple_of(5),
    };
    let mut attempt =
        trace7_heist::Attempt::new(route.clone(), loadout.clone(), opponent, security).unwrap();
    if state.response {
        attempt.response = Some(trace7_heist::Response::Triggered);
    }
    let deal = state.deal(seed).unwrap();
    let probe = attempt.probe_host();
    attempt.offer_trial(seed);
    let trial = attempt.route.current().and_then(|s| s.trial);
    let scouted = deal.setup.heist_intel.as_ref().map(|intel| {
        use trace7_heist::setup::Central;
        attempt.report(intel, &[Central::Hq, Central::Rd]);
        let once = json!(attempt);
        attempt.report(intel, &[Central::Hq, Central::Rd]);
        assert_eq!(once, json!(attempt), "repeated breaches changed the report");
        let mut report = json!({"dossier":attempt.dossier,"scouts":attempt.scouts});
        if let Some(response) = attempt.response {
            report["response"] = match response {
                Response::First => 1.into(),
                Response::Late => "late".into(),
                Response::Triggered => 2.into(),
            };
        }
        report
    });
    let forecast = json!({"probe":probe,"trial":trial,"scouted":scouted});
    let [corp, runner] = route.control();
    json!({
        "opponent":opponent,"profile":opponent.profile(seed),"placement":opponent.deal(route,seed),
        "deal":deal,"forecast":forecast,"pool":choices.cards,"equipment":loadout.equipment(route),
        "route":route, "district":route.district(),
        "choices":route.choices(), "next":route.next(), "localLift":route.local_lift(),
        "shift":route.grid_shift().map(|(cut,boosted)|json!({"cut":cut,"boosted":boosted})),
        "control":{"corp":corp,"runner":runner},
    })
}

fn play(d: Deal) -> Vec<Value> {
    let mut route = Route::deal(d.attempt, d.seed, d.signature, d.contact, d.entry).unwrap();
    let opponent = Opponent::choose(&d.private, d.last, &d.seen);
    let mut steps = vec![status(
        &route,
        opponent,
        &d.private,
        &d.kits[route.stage as usize - 1],
    )];
    for (job, outcome) in d.steps {
        let reward = (outcome != Outcome::Lost).then(|| route.current().unwrap().loot);
        route.advance(job, reward, outcome).unwrap();
        steps.push(status(
            &route,
            opponent,
            &d.private,
            &d.kits[route.stage as usize - 1],
        ));
    }
    steps
}

fn main() {
    let input: Vec<Deal> = serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let steps: Vec<_> = input.into_iter().map(play).collect();
    serde_json::to_writer(std::io::stdout().lock(), &steps).unwrap();
}
