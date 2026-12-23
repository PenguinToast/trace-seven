//! Native equivalent of the first Headquarters action fixtures. The
//! sampler receives a seat's observation, own list and reports only.
use trace7_ai::{Context, List, Memory, decide};
use trace7_catalog::{PrintId, Side, id};
use trace7_heist::{
    Attempt, Job, Route,
    loadout::{Loadout, Runner},
    opponent::{Division, Faction, Opponent},
    setup::Central,
};
use trace7_rules::{Game, Phase};

pub(crate) fn first_action(
    seat: Side,
    seed: &str,
    faction: Faction,
    division: Option<Division>,
    security: u8,
    signature: &str,
) -> (Game, Memory, [List; 2]) {
    let signature = id(signature).unwrap();
    let mut route = [
        Job::Warehouse,
        Job::Lab,
        Job::Relay,
        Job::Evidence,
        Job::Exchange,
        Job::Vault,
        Job::Switchyard,
        Job::Skyhook,
        Job::Sluice,
    ]
    .into_iter()
    .find_map(|job| Route::deal(5, None, signature, None, job).ok())
    .expect("valid starting site");
    route.first = route.sites[0].job;
    let kit = Loadout {
        runner: Runner::Criminal,
        signature,
        loot: vec![],
        kit_count: None,
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    let rival = Opponent {
        corp: faction,
        division: division.unwrap_or(faction.divisions()[0]),
    };
    let mut h = Attempt::new(route, kit, rival, security).unwrap();
    if division.is_some() {
        let briefing = h.briefing().deal(seed).unwrap();
        h.report(
            briefing.setup.heist_intel.as_ref().unwrap(),
            &[Central::Hq, Central::Rd],
        );
    }
    h.route.stage = 4;
    h.route.job = Job::Hq;
    let deal = h.briefing().deal(seed).unwrap();
    let list = |cards: &std::collections::BTreeMap<PrintId, u8>| -> List {
        cards.iter().map(|(&id, &n)| (id, u16::from(n))).collect()
    };
    let lists = [list(&deal.corp.cards), list(&deal.runner.cards)];
    let mut g = Game::from_heist(&format!("{seed}/hq"), h, deal).unwrap();
    let mut memories: [Memory; 2] = Default::default();
    for _ in 0..120 {
        if g.phase == Phase::Response && g.can_combine() {
            g.combine().unwrap();
        }
        let actor = g.side;
        if actor == seat && g.phase == Phase::Action {
            return (g, std::mem::take(&mut memories[seat as usize]), lists);
        }
        let actions = g.actions();
        let v = g.observe(actor, &actions).unwrap();
        let context = Context {
            level: 2,
            ..Default::default()
        };
        let memory = &mut memories[actor as usize];
        let decision = decide(&v, memory, context).unwrap();
        *memory = decision.memory;
        g.begin_recording();
        g.apply(actions[decision.index].clone()).unwrap();
    }
    panic!("did not reach an action window for {seat:?}");
}
