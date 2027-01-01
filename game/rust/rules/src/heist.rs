//! Edition 23 raids use real installed systems. Each target follows a
//! physical copy, including when an access removes the last card in a server.
//! Only settled objectives end the raid. A run-end flatline wins first.
mod objectives;
pub mod systems;
#[cfg(test)]
mod tests;
mod view;

pub use systems::{ProbeView, SystemsView};
pub use view::{HeistView, SystemTarget};

use crate::{Game, Kind, Phase, PrintId, Result, Side, Uid, run};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use trace7_heist::{
    Attempt, Job, Payload,
    setup::{Central, Intel},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Raid {
    // A move clones the live position before committing. Route data and
    // the private briefing change only on a new report or reward.
    attempt: Arc<Attempt>,
    setup: Option<Arc<Intel>>,
    pub(crate) systems: systems::Systems,
    progress: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    first: Option<String>,
    lab_turn: u32,
    scouted: Vec<Central>,
    archives_hit: bool,
    seen: Vec<PrintId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<Target>,
    #[serde(skip_serializing_if = "Option::is_none")]
    breaching: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payout: Option<Payload>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Target {
    uid: Uid,
    status: Status,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Installed,
    Remote1,
    Archives,
    Unknown,
    Removed,
    Stolen,
    Scored,
}

impl Raid {
    pub fn new(attempt: Attempt, intel: Option<Intel>) -> Self {
        let systems = systems::Systems::new(&attempt.route);
        Self {
            attempt: Arc::new(attempt),
            setup: intel.map(Arc::new),
            systems,
            progress: 0,
            first: None,
            lab_turn: 0,
            scouted: Vec::new(),
            archives_hit: false,
            seen: Vec::new(),
            target: None,
            breaching: None,
            payout: None,
        }
    }

    pub fn offer_trial(&mut self, match_id: &str) {
        Arc::make_mut(&mut self.attempt).offer_trial(match_id);
    }
    pub fn attempt(&self) -> &Attempt {
        &self.attempt
    }
    fn job(&self) -> Job {
        self.attempt.route.job
    }
    fn audit(&self) -> bool {
        self.attempt.route.current().is_some_and(|site| site.audit)
    }

    /// A stolen card earns a bonus only on winning the job. Never follow
    /// a replacement with the same title or publish a hidden card's handle.
    pub(crate) fn agenda(&mut self, uid: Uid, side: Side) {
        let audit = self.audit();
        if let Some(t) = &mut self.target
            && t.uid == uid
            && !matches!(t.status, Status::Scored | Status::Stolen)
        {
            t.status = if side == Side::Corp {
                Status::Scored
            } else {
                Status::Stolen
            };
            if !audit {
                let attempt = Arc::make_mut(&mut self.attempt);
                attempt.bonus = side == Side::Runner;
                attempt.system_scored = side == Side::Corp;
            }
        }
        if side == Side::Runner {
            self.collected(None);
        }
    }

    pub(crate) fn collected(&mut self, uid: Option<Uid>) {
        if let Some(t) = &mut self.target
            && Some(t.uid) == uid
            && self
                .attempt
                .route
                .current()
                .and_then(|s| s.prize())
                .is_some_and(|p| p.id.card().kind == Kind::Upgrade)
        {
            t.status = Status::Stolen;
            Arc::make_mut(&mut self.attempt).bonus = true;
        }
        if self.job() == Job::Evidence && !self.audit() && self.progress < 2 {
            self.progress += 1;
        }
    }

    /// Mark the move itself, even if the card returns to play within one
    /// decision. A player cannot follow a project through a hidden hand.
    pub(crate) fn tracked(&self, uid: Uid) -> bool {
        self.target.as_ref().is_some_and(|t| {
            t.uid == uid && matches!(t.status, Status::Installed | Status::Remote1)
        })
    }

    pub(crate) fn moved(&mut self, uid: Uid, known_discard: Option<Kind>) {
        if let Some(t) = &mut self.target
            && t.uid == uid
            && !matches!(t.status, Status::Stolen | Status::Scored)
        {
            t.status = match known_discard {
                Some(Kind::Agenda) => Status::Archives,
                Some(_) => Status::Removed,
                None => Status::Unknown,
            };
        }
    }

    fn observe(&mut self, id: PrintId) {
        if id.card().kind != Kind::Ice || self.seen.contains(&id) {
            return;
        }
        self.seen.push(id);
        if !self.attempt.intel.iter().any(|s| s == id.name()) {
            Arc::make_mut(&mut self.attempt)
                .intel
                .push(id.name().to_owned());
        }
    }
}

impl Game {
    pub fn goal_for(&self, seat: Side) -> i16 {
        self.goal_and_modifier(seat).0
    }

    /// Keep the actual continuous contribution with the victory threshold.
    pub fn goal_and_modifier(&self, seat: Side) -> (i16, Option<(&crate::Piece, i16)>) {
        if seat == Side::Corp
            && self
                .heist
                .as_ref()
                .is_some_and(|r| !matches!(r.job(), Job::Hq | Job::Relay))
        {
            (4, None)
        } else {
            let mut goal = self.goal;
            for m in self
                .ability_text(&self.corp.identity)
                .into_iter()
                .flat_map(|d| d.modifiers)
            {
                match *m {
                    trace7_cards::Modifier::SharedGoal(amount) => goal += amount,
                    trace7_cards::Modifier::GoalPerPower(amount) if seat == Side::Corp => {
                        goal += self.corp.identity.power * amount;
                    }
                    _ => {}
                }
            }
            // Only a contributing identity needs a suppression lookup.
            // Its counters survive losing the corresponding ability.
            if goal == self.goal || self.suppressed(self.corp.identity.uid) {
                (self.goal, None)
            } else {
                (goal, Some((&self.corp.identity, goal - self.goal)))
            }
        }
    }

    /// Run once after the dealt inventory has been validated and placed.
    pub fn begin_raid(&mut self) -> Result<()> {
        let raid = self.heist.as_mut().ok_or("Missing Heist attempt")?;
        if raid.job() == Job::Hq {
            if raid.attempt.payload == Some(Payload::Publish) {
                self.bad_pub = 1;
            }
        } else {
            let site = raid.attempt.route.current().ok_or("Missing raid site")?;
            let (lane, prize, status) = if site.audit {
                ("remote1", None, Status::Remote1)
            } else {
                let prize = site.prize().ok_or("Missing raid system")?;
                (prize.lane, Some(prize.id), Status::Installed)
            };
            let p = self
                .servers
                .iter_mut()
                .find(|s| s.id == lane)
                .and_then(|s| {
                    s.peers_mut(None)
                        .find(|p| prize.map_or(p.id.card().kind == Kind::Agenda, |id| p.id == id))
                })
                .ok_or("Missing raid target")?;
            if site.audit && raid.attempt.route.attempt % 4 >= 2 {
                p.advancement = 2;
            }
            raid.target = Some(Target { uid: p.uid, status });
        }
        systems::bind(self)?;
        self.observe_raid();
        Ok(())
    }

    /// Remember visible ice once per print, in encounter order.
    pub(crate) fn observe_raid(&mut self) {
        let Some(raid) = &mut self.heist else { return };
        for p in self
            .servers
            .iter()
            .flat_map(|s| s.installed_ice())
            .filter(|p| p.rezzed)
            .chain(self.corp.discard.iter().filter(|p| p.faceup))
        {
            raid.observe(p.id);
        }
    }
}
