//! Headquarters counterfactuals use only systems visible to this seat.
//! They never import an actual route, hidden gear, or a private deal seed.
use super::{Corp, Game, Job, Route, Runner, design};
use crate::observation::Observation;
use trace7_catalog::id;
use trace7_heist::{
    Attempt, Dossier, Outcome, Site,
    loadout::{Loadout, Runner as Kit},
    opponent::Opponent,
};

pub(crate) fn open_headquarters(g: &mut Game, v: &Observation) -> Option<()> {
    let h = v.heist.as_ref()?;
    if h.job != Job::Hq || h.edition != trace7_heist::EDITION {
        return None;
    }
    let opponent = Opponent::from_identity(v.corp.identity?, h.plan)?;
    let security = if opponent.corp.commander().0 == v.corp.identity? {
        4
    } else {
        1
    };
    let signature = id(if h.systems.tracks_centrals {
        "jeitinho"
    } else {
        "docklands_pass"
    })
    .ok()?;
    let loadout = Loadout {
        runner: Kit::from_identity(v.runner.identity?)?,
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
    // Only ownership affects HQ. The two synthetic sites encode the same
    // transfer of control as a route without inventing undisclosed rewards.
    let mut sites = Vec::new();
    let mut used = vec![];
    for (side, job, result) in [
        (Runner, Job::Warehouse, Outcome::Stolen),
        (Corp, Job::Relay, Outcome::Lost),
    ] {
        for &system in &h.systems.owned[side as usize] {
            if sites.iter().any(|s: &Site| s.system == system) {
                return None;
            }
            sites.push(Site {
                job,
                system,
                result: Some(result),
                loot: signature,
                trial: None,
                grid: None,
                audit: false,
                contract: None,
            });
            if h.systems.spent.contains(&system) {
                used.push(design(system).print(side));
            }
        }
    }
    if used.len() != h.systems.spent.len() {
        return None;
    }
    let route = Route {
        attempt: 2,
        sites,
        first: Job::Warehouse,
        job: Job::Hq,
        stage: 4,
    };
    let mut attempt = Attempt::new(route, loadout, opponent, security).ok()?;
    attempt.dossier = Dossier {
        plan: h.plan,
        ice: h.ice,
    };
    let mut raid = crate::heist::Raid::new(attempt, None);
    raid.systems.serial = g.serial;
    raid.systems.used = used;
    raid.systems.host = h.systems.probe;
    g.heist = Some(raid);
    for server in h
        .express_server
        .as_deref()
        .into_iter()
        .chain(h.repeat_targets.iter().copied())
    {
        if !g.this_turn.breached.iter().any(|s| s == server) {
            g.this_turn.breached.push(server.to_owned());
        }
    }
    Some(())
}
