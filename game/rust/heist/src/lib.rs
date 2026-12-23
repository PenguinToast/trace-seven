//! Heist's public map and raid progression. A map is determined before the
//! private Corp draw. Revealing a route must never expose the match seed.
mod attempt;
pub use attempt::{Attempt, Dossier, Payload, Response};
mod deal;
pub mod loadout;
pub mod opponent;
mod routes;
pub mod setup;
#[cfg(test)]
mod tests;

pub use deal::SIGNATURES;
pub use routes::District;
use serde::{Deserialize, Serialize};
use trace7_catalog::PrintId;

pub const EDITION: u8 = 23;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    Warehouse,
    Lab,
    Relay,
    Evidence,
    Exchange,
    Vault,
    Switchyard,
    Skyhook,
    Sluice,
    Hq,
}
impl Job {
    pub fn name(self) -> &'static str {
        match self {
            Self::Warehouse => "Warehouse",
            Self::Lab => "Test lab",
            Self::Relay => "Relay",
            Self::Evidence => "Evidence room",
            Self::Exchange => "Exchange",
            Self::Vault => "Vault",
            Self::Switchyard => "Switchyard",
            Self::Skyhook => "Skyhook",
            Self::Sluice => "Sluice",
            Self::Hq => "Headquarters",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Contact {
    Courier,
    Technician,
    Dockworker,
    Fence,
    Journalist,
}

impl Contact {
    pub fn job(self) -> Job {
        match self {
            Self::Courier => Job::Warehouse,
            Self::Technician | Self::Fence => Job::Lab,
            Self::Dockworker => Job::Relay,
            Self::Journalist => Job::Evidence,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    Switchboard,
    Index,
    Voltage,
    Salvage,
    Express,
    Perimeter,
    Backup,
    Probe,
    Slipstream,
    Workbench,
    Haven,
    Capacitor,
    Crosslink,
    Afterimage,
}

impl System {
    /// Shared identity across all four printings and the Overdrive reward.
    pub const fn key(self) -> &'static str {
        match self {
            System::Switchboard => "switchboard",
            System::Index => "index",
            System::Voltage => "voltage",
            System::Salvage => "salvage",
            System::Express => "express",
            System::Perimeter => "perimeter",
            System::Backup => "backup",
            System::Probe => "probe",
            System::Slipstream => "slipstream",
            System::Workbench => "workbench",
            System::Haven => "haven",
            System::Capacitor => "capacitor",
            System::Crosslink => "crosslink",
            System::Afterimage => "afterimage",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ice {
    Barrier,
    #[serde(rename = "code gate")]
    CodeGate,
    Sentry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Off,
    Stolen,
    Lost,
    Scored,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub job: Job,
    pub system: System,
    pub loot: PrintId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial: Option<PrintId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<Ice>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub audit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<Contact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Outcome>,
}

/// All mutable route facts live on the attempt. The district and available
/// destinations follow from the layout, also after reconnect or rewind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Route {
    pub attempt: u64,
    pub sites: Vec<Site>,
    pub first: Job,
    pub job: Job,
    pub stage: u8,
}

impl Route {
    /// Headquarters is played at the higher difficulty on every route.
    pub fn opponent_level(&self) -> u8 {
        if self.job == Job::Hq { 2 } else { 1 }
    }

    pub fn current(&self) -> Option<&Site> {
        self.sites.iter().find(|s| s.job == self.job)
    }
    pub fn title(&self) -> &'static str {
        if self.current().is_some_and(|s| s.audit) {
            "Audit trail"
        } else {
            self.job.name()
        }
    }
    pub fn control(&self) -> [Vec<System>; 2] {
        let mut corp = Vec::new();
        let mut runner = Vec::new();
        for site in self.headquarters_sites() {
            match site.result {
                Some(Outcome::Stolen) if !site.audit => runner.push(site.system),
                Some(Outcome::Stolen | Outcome::Off) => {}
                _ if self.job == Job::Hq => corp.push(site.system),
                _ => {}
            }
        }
        [corp, runner]
    }
    /// Validate the destination and draft before mutating the current raid.
    pub fn advance(
        &mut self,
        destination: Option<Job>,
        reward: Option<PrintId>,
        outcome: Outcome,
    ) -> Result<(), &'static str> {
        let next = match (self.stage, destination) {
            (1 | 2, Some(job)) if self.next().iter().any(|s| s.job == job) => job,
            (1 | 2, _) => return Err("Choose a reachable site."),
            (3, None) => Job::Hq,
            _ => return Err("This job has a fixed destination."),
        };
        let site = self
            .sites
            .iter_mut()
            .find(|s| s.job == self.job && s.result.is_none())
            .ok_or("This job cannot advance.")?;
        match (outcome, reward) {
            (Outcome::Lost, None) => {}
            (Outcome::Lost, _) => return Err("No loot recovered on this job."),
            (_, Some(id)) if site.loot == id || site.trial == Some(id) => site.loot = id,
            _ => return Err("Choose a reward from this job."),
        }
        site.result = Some(outcome);
        self.stage += 1;
        self.job = next;
        Ok(())
    }
}
