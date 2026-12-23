//! Counterfactual search given a single seat, its own registration and
//! only the public information available at this point in the match.
use crate::{
    priors,
    worlds::{self, Evidence, World},
};
pub mod models;
mod search;
pub use search::{Config, Estimate, Pilot, Report};
use std::collections::BTreeMap;
use trace7_ai::{List, Memory};
use trace7_catalog::{PrintId, Side};
use trace7_rules::observation::Observation;

#[derive(Default, Clone)]
pub struct Briefing {
    pub security: Option<u8>,
    pub ice: Option<trace7_heist::Ice>,
    /// Known opening equipment persists after a trash or a bounce.
    pub gear: Vec<PrintId>,
    /// Scouted guards keyed by the seat's handle for this installation.
    pub guards: BTreeMap<String, PrintId>,
}

fn systems(v: &Observation, side: Side, list: &mut List) {
    if v.heist.is_none() {
        return;
    }
    // Systems are additional physical pieces, outside the draw pile.
    let installed = v.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice));
    for id in installed
        .chain(&v.rig)
        .chain(&v.corp.discard)
        .chain(&v.runner.discard)
        .chain(&v.corp.other)
        .chain(&v.runner.other)
        .chain(&v.corp.scored)
        .chain(&v.runner.scored)
        .filter_map(|p| p.id)
        .filter(|id| id.card().set == "heist" && id.card().side == side)
    {
        list.entry(id).or_insert(1);
    }
}

pub fn proposals(
    v: &Observation,
    memory: &Memory,
    own: &List,
    briefing: &Briefing,
    count: u32,
) -> Vec<World> {
    propose(v, memory, own, briefing, count, None)
        .into_iter()
        .map(|(_, w)| w)
        .collect()
}

fn propose(
    v: &Observation,
    memory: &Memory,
    own: &List,
    briefing: &Briefing,
    count: u32,
    history: Option<&models::History>,
) -> Vec<(u32, World)> {
    let mut own = own.clone();
    systems(v, v.side, &mut own);
    let gear = if briefing.gear.is_empty() && v.side.is_corp() {
        priors::visible_gear(v)
    } else {
        briefing.gear.clone()
    };
    let mut candidates = priors::hypotheses_with_ice(v, briefing.security, &gear, briefing.ice);
    if candidates.is_empty() {
        return vec![];
    }
    for other in &mut candidates {
        systems(v, v.side.other(), other);
    }
    let mut by_candidate = vec![vec![]; candidates.len()];
    for i in 0..count {
        by_candidate[worlds::registration_index(i, v.turn, candidates.len())].push(i);
    }
    let mut results = Vec::new();
    for (other, samples) in candidates.iter().zip(by_candidate) {
        if samples.is_empty() {
            continue;
        }
        let lists = if v.side == Side::Corp {
            [&own, other]
        } else {
            [other, &own]
        };
        let mut e = Evidence::observe(v, memory, lists[0]);
        if v.side == Side::Runner {
            e.hq_probability = models::hq_probability(v, history);
            for server in &v.servers {
                if let Some(p) = models::remote_probability(v, server, history) {
                    e.agenda_probability.insert(server.id.clone(), p);
                }
            }
        }
        for f in v.servers.iter().flat_map(|s| &s.ice) {
            if let Some(&id) = briefing.guards.get(&f.uid)
                && (f.id.or(f.seen_id).is_some_and(|known| known != id)
                    || e.roots
                        .insert(f.uid.clone(), id)
                        .is_some_and(|known| known != id))
            {
                return vec![];
            }
        }
        results.extend(worlds::sample_indices(
            v,
            lists,
            &e,
            worlds::Registration::Inferred,
            samples,
        ));
    }
    results.sort_unstable_by_key(|(index, _)| *index);
    results
}
