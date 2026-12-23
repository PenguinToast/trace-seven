//! Facts that carry between raids. The server owns the deal key. Only
//! successful scouting can transfer information from that deal to a brief.
use crate::{
    Ice, Job, Outcome, Route, System,
    loadout::Loadout,
    opponent::{Opponent, Plan, print},
    setup::{Briefing, Central, Intel},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trace7_catalog::{PrintId, Side};

#[derive(Clone, Debug, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Payload {
    Sell,
    Publish,
}

#[derive(Clone, Debug, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    First,
    Late,
    Triggered,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Dossier {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ice: Option<Ice>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Attempt {
    pub route: Route,
    pub loadout: Loadout,
    pub opponent: Opponent,
    pub security: u8,
    #[serde(default)]
    pub bonus: bool,
    #[serde(default)]
    pub system_scored: bool,
    pub payload: Option<Payload>,
    pub response: Option<Response>,
    #[serde(default)]
    pub scouts: BTreeMap<Central, Option<PrintId>>,
    #[serde(default)]
    pub dossier: Dossier,
    #[serde(default)]
    pub intel: Vec<String>,
    #[serde(default)]
    pub caches: u8,
}

impl Attempt {
    pub fn new(
        route: Route,
        loadout: Loadout,
        opponent: Opponent,
        security: u8,
    ) -> Result<Self, &'static str> {
        if !(1..=4).contains(&security) {
            return Err("Invalid security.");
        }
        Ok(Self {
            route,
            loadout,
            opponent,
            security,
            bonus: false,
            system_scored: false,
            payload: None,
            response: None,
            scouts: BTreeMap::new(),
            dossier: Dossier::default(),
            intel: Vec::new(),
            caches: 0,
        })
    }

    /// A successful finale earns the hardware in play or the one skipped feed to HQ.
    pub fn overdrive_rewards(&self, winner: Side, abandoned: bool) -> Vec<System> {
        if abandoned || winner != Side::Runner || self.security != 4 || self.route.job != Job::Hq {
            return vec![];
        }
        let [_, runner] = self.route.control();
        if !runner.is_empty() {
            return runner;
        }
        let mut skipped = self
            .route
            .headquarters_sites()
            .filter(|site| site.result.is_none());
        match (skipped.next(), skipped.next()) {
            (Some(site), None) => vec![site.system],
            _ => vec![],
        }
    }

    pub fn tracks_central_runs(&self) -> bool {
        self.route.job == Job::Hq && self.loadout.tracks_central_runs()
    }

    pub fn probe_host(&self) -> Option<PrintId> {
        self.loadout.probe(&self.route)
    }

    pub fn briefing(&self) -> Briefing<'_> {
        Briefing {
            route: &self.route,
            loadout: &self.loadout,
            opponent: self.opponent,
            security: self.security,
            known: self.scouts.keys().copied().collect(),
            sold: self.payload == Some(Payload::Sell),
            response: self.response == Some(Response::Triggered),
        }
    }

    pub fn report(&mut self, intel: &Intel, sites: &[Central]) {
        if self.route.job == Job::Hq {
            return;
        }
        for site in sites {
            let guard = match site {
                Central::Hq => {
                    self.dossier.plan = Some(intel.profile.plan);
                    intel.guards.hq
                }
                Central::Rd => {
                    self.dossier.ice = Some(intel.profile.ice);
                    intel.guards.rd
                }
            };
            self.scouts.insert(*site, guard);
        }
        let target = if self.route.attempt.is_multiple_of(2) {
            Central::Rd
        } else {
            Central::Hq
        };
        if self.security < 3 || !sites.contains(&target) {
            return;
        }
        // Two breaches in one raid count only once, including on restore.
        self.response = match (self.response, self.route.stage) {
            (None, 1) => Some(Response::First),
            (None, 2) => Some(Response::Late),
            (Some(Response::First), 2..) | (Some(Response::Late), 3..) => Some(Response::Triggered),
            (previous, _) => previous,
        };
    }

    /// Consuming the previous snapshot keeps a rejected refit transactional.
    pub fn advance(
        mut self,
        won: bool,
        destination: Option<Job>,
        reward: Option<PrintId>,
    ) -> Result<Self, &'static str> {
        let outcome = match (won, self.bonus, self.system_scored) {
            (false, ..) => Outcome::Lost,
            (true, true, _) => Outcome::Stolen,
            (true, false, true) => Outcome::Scored,
            _ => Outcome::Off,
        };
        self.route.advance(destination, reward, outcome)?;
        if let Some(card) = reward {
            self.loadout.loot.push(card);
        }
        self.caches += u8::from(outcome == Outcome::Stolen);
        self.bonus = false;
        self.system_scored = false;
        Ok(self)
    }

    /// The offer belongs to the completed site and survives reconnects.
    pub fn offer_trial(&mut self, match_id: &str) {
        let Some(current) = self.route.current() else {
            return;
        };
        if current.trial.is_some() || current.result.is_some() || self.route.attempt < 3 {
            return;
        }
        let held = std::iter::once(self.loadout.signature).chain(self.loadout.loot.iter().copied());
        let console = held.clone().any(|id| id.card().has_subtype("console"));
        let pool = TRIALS
            .iter()
            .take_while(|(at, _)| self.route.attempt >= *at)
            .map(|(_, id)| print(id))
            .filter(|id| {
                !held.clone().any(|c| c == *id)
                    && !self.route.sites.iter().any(|s| s.trial == Some(*id))
                    && !(console && id.card().has_subtype("console"))
            })
            .collect::<Vec<_>>();
        if pool.is_empty() {
            return;
        }
        let seed = match_id.chars().fold(0x811c9dc5u32, |s, c| {
            (s ^ c as u32).wrapping_mul(0x01000193)
        });
        let index = seed as usize % pool.len();
        if let Some(site) = self
            .route
            .sites
            .iter_mut()
            .find(|s| s.job == self.route.job)
        {
            site.trial = Some(pool[index]);
        }
    }
}

const TRIALS: [(u64, &str); 12] = [
    (3, "malandragem"),
    (3, "endurance"),
    (3, "stargate"),
    (3, "pan_weave"),
    (3, "carnivore"),
    (3, "prognostic_q_loop"),
    (6, "masterwork_v37"),
    (6, "the_twinning"),
    (6, "sipa"),
    (10, "muse"),
    (10, "bling"),
    (10, "world_tree"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::Runner;

    fn entry() -> Attempt {
        let signature = print("docklands_pass");
        let route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
        let kit = Loadout {
            runner: Runner::Criminal,
            signature,
            kit_count: Some(1),
            loot: vec![],
            suppliers: vec![],
            guests: vec![],
            lead: None,
            lender: None,
            gear: None,
            sideboard: None,
        };
        Attempt::new(route, kit, Opponent::choose("secret", None, &[]), 3).unwrap()
    }

    #[test]
    fn repeat_scouting_must_cross_a_raid_boundary_and_cannot_disclose_other_guards() {
        let mut attempt = entry();
        let intel = attempt
            .briefing()
            .deal("secret")
            .unwrap()
            .setup
            .heist_intel
            .unwrap();
        attempt.report(&intel, &[Central::Hq, Central::Hq]);
        let mut saved: Attempt = serde_json::from_value(serde_json::json!(attempt)).unwrap();
        saved.report(&intel, &[Central::Hq]);
        assert_eq!(saved.response, Some(Response::First));
        assert!(saved.dossier.ice.is_none());
        assert!(!saved.scouts.contains_key(&Central::Rd));
        let next = saved.route.next()[0].job;
        let mut later = saved.advance(false, Some(next), None).unwrap();
        later.report(&intel, &[Central::Hq]);
        assert_eq!(later.response, Some(Response::Triggered));
        assert!(later.loadout.loot.is_empty());
    }

    #[test]
    fn only_reachable_sites_and_earned_loot_can_change_the_starting_kit() {
        let mut attempt = entry();
        let prize = attempt.route.current().unwrap().loot;
        let next = attempt.route.next()[0].job;
        assert!(
            attempt
                .clone()
                .advance(true, Some(Job::Hq), Some(prize))
                .is_err()
        );
        assert!(
            attempt
                .clone()
                .advance(false, Some(next), Some(prize))
                .is_err()
        );
        assert!(
            attempt
                .clone()
                .advance(true, Some(next), Some(attempt.loadout.signature))
                .is_err()
        );
        attempt.bonus = true;
        let mut second = attempt.advance(true, Some(next), Some(prize)).unwrap();
        assert_eq!(second.loadout.loot, [prize]);
        assert_eq!(second.caches, 1);
        assert!(!second.bonus);
        // A saved offer is immutable even when another request is processed.
        second.route.attempt = 3;
        second.offer_trial("public-match");
        let first = second.route.current().unwrap().trial.unwrap();
        second.offer_trial("different-match");
        assert_eq!(second.route.current().unwrap().trial, Some(first));
    }
}
