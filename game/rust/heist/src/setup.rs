//! Resolve the private opening only once, before the engine shuffles. The
//! public briefing can expose scouted lanes without leaking the other guards.
use crate::{
    Contact, Ice, Job, Outcome, Route, System,
    loadout::{Deck, Loadout, Runner},
    opponent::{CorpDeck, Faction, Opponent, Plan, Profile, print},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use trace7_catalog::PrintId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Central {
    Hq,
    Rd,
}
impl Central {
    pub fn name(self) -> &'static str {
        match self {
            Self::Hq => "hq",
            Self::Rd => "rd",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guards {
    pub hq: Option<PrintId>,
    pub rd: Option<PrintId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archives: Option<PrintId>,
}

#[derive(Clone, Serialize)]
pub struct Server {
    pub id: &'static str,
    pub ice: Vec<PrintId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<Vec<PrintId>>,
}
impl Server {
    fn protected(id: &'static str, ice: PrintId) -> Self {
        Self {
            id,
            ice: vec![ice],
            root: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Intel {
    pub profile: Profile,
    pub guards: Guards,
    pub known: Vec<Central>,
}

#[derive(Serialize)]
pub struct SystemCard {
    pub id: PrintId,
    pub lane: &'static str,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Corp {
    pub credits: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready_ice: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready_ice_index: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grip {
    pub hand: [PrintId; 2],
    pub credits: i16,
    pub keep_preset: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub runner: Grip,
    pub corp: Corp,
    pub rig: Vec<PrintId>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rig_power: BTreeMap<PrintId, u8>,
    pub servers: Vec<Server>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heist_intel: Option<Intel>,
    pub system_cards: Vec<SystemCard>,
}

#[derive(Serialize)]
pub struct Deal {
    pub corp: CorpDeck,
    pub runner: Deck,
    pub setup: Setup,
}

pub struct Briefing<'a> {
    pub route: &'a Route,
    pub loadout: &'a Loadout,
    pub opponent: Opponent,
    pub security: u8,
    pub known: Vec<Central>,
    pub sold: bool,
    pub response: bool,
}

impl crate::Site {
    pub fn prize(&self) -> Option<SystemCard> {
        if self.audit {
            return None;
        }
        let lane = target(self.contract);
        let form = if lane == "remote1" {
            "agenda"
        } else {
            "contract"
        };
        Some(SystemCard::new(self.system, form, lane))
    }
}

impl Plan {
    fn agenda(self) -> PrintId {
        use Plan::*;
        print(match self {
            Recall => "regenesis",
            Broadcast => "stoke_the_embers",
            Seizure | Damage | Blackout => "offworld_office",
            Assembly => "lightning_laboratory",
            Assets => "let_them_dream",
            Rush => "longevity_serum",
            Paywall => "artificial_cryptocrash",
            Demolition => "azef_protocol",
            Fortress => "kimberlite_field",
            Skunkworks => "architect_deployment_test",
            Overwrite => "ontological_dependence",
        })
    }
}

impl SystemCard {
    fn new(system: System, form: &str, lane: &'static str) -> Self {
        let name = match system {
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
        };
        Self {
            id: print(&format!("heist_{form}_{name}")),
            lane,
        }
    }
}

fn target(contact: Option<Contact>) -> &'static str {
    match contact {
        Some(Contact::Courier) => "rd",
        Some(Contact::Technician) => "hq",
        Some(Contact::Dockworker | Contact::Fence) => "archives",
        Some(Contact::Journalist) | None => "remote1",
    }
}

impl Briefing<'_> {
    fn guards(&self, hash: &[u8], profile: Profile) -> Guards {
        use Ice::*;
        let mut placement = Guards {
            hq: None,
            rd: None,
            archives: None,
        };
        if self.security == 1 {
            return placement;
        }
        let team = self.opponent.corp.team();
        let common = team.common.map(print);
        if self.security >= 3 && matches!(profile.plan, Plan::Fortress | Plan::Overwrite) {
            let wall = Some(common[usize::from(profile.ice == Barrier)]);
            return Guards {
                hq: wall,
                rd: wall,
                archives: None,
            };
        }
        let mut pool = common.to_vec();
        pool.extend(team.specialist[profile.ice as usize].map(print));
        let first = Some(pool.remove(hash[3] as usize % pool.len()));
        let second = (self.security >= 3).then(|| pool[hash[4] as usize % pool.len()]);
        (placement.hq, placement.rd) = if hash[5] % 2 == 1 {
            (first, second)
        } else {
            (second, first)
        };
        if self.security >= 3 && matches!(profile.plan, Plan::Rush | Plan::Damage) {
            placement.hq = None;
            placement.archives = Some(print(if profile.ice == Barrier {
                "n_pot"
            } else {
                "palisade"
            }));
        }
        placement
    }

    fn raids(
        &self,
        setup: &mut Setup,
        mut remote: Server,
        hash: &[u8],
        profile: Profile,
        guards: &BTreeMap<Ice, PrintId>,
    ) {
        use Ice::*;
        let route = self.route;
        let stage = route.stage as usize;
        let corp = self.opponent.corp;
        let contact = route.current().and_then(|s| s.contract);
        let mut lanes = [Barrier, CodeGate, Sentry];
        if route.job == Job::Relay {
            lanes.rotate_left(profile.ice as usize);
        }
        if route.job == Job::Warehouse && matches!(corp, Faction::Nbn | Faction::Hb) {
            lanes.swap(0, 1);
        }
        if contact == Some(Contact::Dockworker) {
            lanes[2] = lanes[0];
        }
        for (lane, class) in ["hq", "rd", "archives"].into_iter().zip(lanes) {
            setup.servers.push(Server::protected(lane, guards[&class]));
        }
        if route.job != Job::Evidence && target(contact) == "remote1" {
            let outer = print(corp.team().common[hash[12 + stage] as usize % 3]);
            if !matches!(
                route.job,
                Job::Vault | Job::Switchyard | Job::Skyhook | Job::Sluice
            ) {
                remote.ice.clear();
            }
            remote.ice.push(outer);
        } else if route.job == Job::Relay && corp == Faction::Nbn {
            remote.ice.insert(0, print("n_pot"));
        }
        let root = remote.root.clone();
        let pos = setup.servers.len();
        match route.job {
            Job::Evidence => {
                let guard = if corp == Faction::Hb { Barrier } else { Sentry };
                setup.servers.push(Server {
                    id: "remote2",
                    ice: vec![guards[&guard]],
                    root,
                });
                remote.root = Some(vec![profile.plan.agenda()]);
            }
            Job::Vault | Job::Sluice => {
                let mut pool: Vec<_> = guards
                    .values()
                    .copied()
                    .filter(|id| !remote.ice.contains(id))
                    .collect();
                if route.job == Job::Vault {
                    let mut roots = [root, Some(vec![profile.plan.agenda()])];
                    if hash[16 + stage] % 2 == 1 {
                        roots.swap(0, 1);
                    }
                    for (i, root) in roots.into_iter().enumerate() {
                        let index = hash[20 + 2 * stage + i] as usize % pool.len();
                        setup.servers.push(Server {
                            id: ["remote2", "remote3"][i],
                            ice: vec![pool.remove(index)],
                            root,
                        });
                    }
                } else {
                    setup.servers.push(Server {
                        id: "remote2",
                        ice: vec![pool[0]],
                        root,
                    });
                }
            }
            _ => {}
        }
        if route
            .current()
            .is_some_and(|s| !s.audit && target(s.contract) == "remote1")
        {
            remote.root = Some(vec![]);
        }
        setup.servers.insert(pos, remote);
    }

    fn finale(&self, setup: &mut Setup, corp: &mut CorpDeck, mut remote: Server, guards: Guards) {
        for (id, p) in [
            ("hq", guards.hq),
            ("rd", guards.rd),
            ("archives", guards.archives),
        ] {
            if let Some(id_card) = p {
                setup.servers.push(Server::protected(id, id_card));
            }
        }
        setup.corp.credits = match self.security {
            1 => 3,
            2 => 5,
            _ => 8,
        };
        if self.security == 4 {
            let (identity, ready) = match self.opponent.corp {
                Faction::Jinteki => ("melies_u_only_the_brightest", "remote1"),
                Faction::Nbn => ("nebula_talent_management_making_stars", "remote1"),
                Faction::Weyland => ("earth_station_sea_headquarters", "rd"),
                Faction::Hb => ("mirrormorph_endless_iteration", "remote1"),
            };
            corp.identity = print(identity);
            setup.corp.ready_ice = Some(ready);
        }
        let index = setup.servers.len();
        if self.security >= 3 && self.response {
            let id = if self.route.attempt % 2 == 1 {
                "hq"
            } else {
                "rd"
            };
            let i = setup
                .servers
                .iter()
                .position(|s| s.id == id)
                .unwrap_or_else(|| {
                    setup.servers.push(Server {
                        id,
                        ice: Vec::new(),
                        root: None,
                    });
                    index
                });
            let central = &mut setup.servers[i];
            match setup.corp.ready_ice {
                Some("remote1") => {
                    setup.corp.ready_ice = Some(id);
                    setup.corp.ready_ice_index = Some(central.ice.len());
                }
                Some(lane) if lane == id => setup.corp.ready_ice_index = Some(0),
                _ => {}
            }
            central.ice.push(remote.ice.pop().expect("specialist ice"));
        }
        setup.servers.insert(index, remote);
    }

    pub fn deal(self, seed: &str) -> Result<Deal, &'static str> {
        let route = self.route;
        if !(1..=4).contains(&self.security) || !(1..=4).contains(&route.stage) {
            return Err("Invalid raid.");
        }
        let hash = Sha256::digest(seed);
        let profile = self.opponent.profile(seed);
        let guards = self.guards(&hash, profile);
        let mut placement = self.opponent.deal(route, seed);
        let (runner, rig, hand) = self.loadout.prepare(route)?;
        let remote = Server {
            id: "remote1",
            ice: placement.remote.ice,
            root: Some(placement.remote.root.to_vec()),
        };
        let credits = match route.job {
            Job::Warehouse => 5,
            Job::Relay => 9,
            Job::Hq => {
                let safe = route
                    .sites
                    .iter()
                    .filter(|s| matches!(s.result, Some(Outcome::Off | Outcome::Scored)))
                    .count();
                7 + 3 * safe as i16 + 9 * i16::from(self.sold) + 3 * i16::from(route.local_lift())
            }
            _ => 7,
        };
        let mut setup = Setup {
            runner: Grip {
                hand,
                credits,
                keep_preset: true,
            },
            corp: Corp {
                credits: 9,
                ..Corp::default()
            },
            rig,
            rig_power: BTreeMap::new(),
            servers: Vec::new(),
            system_cards: Vec::new(),
            heist_intel: None,
        };
        let [corp, active] = route.control();
        for system in active {
            setup
                .system_cards
                .push(SystemCard::new(system, "hardware", "rig"));
        }
        for (system, lane) in corp.into_iter().zip(["hq", "rd", "archives", "remote1"]) {
            setup
                .system_cards
                .push(SystemCard::new(system, "upgrade", lane));
        }
        if route.job == Job::Hq {
            if self.loadout.runner == Runner::Shaper {
                setup.rig_power.insert(print("coalescence"), 2);
            }
            self.finale(&mut setup, &mut placement.corp, remote, guards);
        } else {
            self.raids(&mut setup, remote, &hash, profile, &placement.guards);
            setup.heist_intel = Some(Intel {
                profile,
                guards,
                known: self.known,
            });
            setup
                .system_cards
                .extend(route.current().and_then(crate::Site::prize));
        }
        Ok(Deal {
            corp: placement.corp,
            runner,
            setup,
        })
    }
}
