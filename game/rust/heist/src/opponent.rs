//! A run of raids keeps the private deal. Visiting another site can change
//! the installed cards, never the underlying deck or a previously scouted plan.
use super::{Ice, Job, Route};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::LazyLock};
use trace7_catalog::PrintId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Faction {
    Jinteki,
    Nbn,
    Weyland,
    Hb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Division {
    Jinteki,
    Au,
    Untaian,
    Nbn,
    Epiphany,
    Synapse,
    Weyland,
    Bangun,
    Zwicky,
    Hb,
    Leo,
    Thule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan {
    Assets,
    Damage,
    Rush,
    Recall,
    Blackout,
    Paywall,
    Broadcast,
    Demolition,
    Fortress,
    Seizure,
    Skunkworks,
    Overwrite,
    Assembly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Opponent {
    pub corp: Faction,
    pub division: Division,
}

pub(crate) struct Team {
    name: &'static str,
    lineup: [Division; 3],
    pub(crate) common: [&'static str; 3],
    pub(crate) specialist: [[&'static str; 3]; 3],
}
impl Faction {
    pub fn commander(self) -> (PrintId, &'static str) {
        let (identity, ready) = match self {
            Faction::Jinteki => ("melies_u_only_the_brightest", "remote1"),
            Faction::Nbn => ("nebula_talent_management_making_stars", "remote1"),
            Faction::Weyland => ("earth_station_sea_headquarters", "rd"),
            Faction::Hb => ("mirrormorph_endless_iteration", "remote1"),
        };
        (print(identity), ready)
    }

    pub(crate) fn team(self) -> Team {
        use Division::*;
        match self {
            Self::Jinteki => Team {
                name: "Jinteki",
                lineup: [Jinteki, Au, Untaian],
                common: ["palisade", "n_pot", "karuna"],
                specialist: [
                    ["boto", "semak_samun", "ivik"],
                    ["mestnichestvo", "afshar", "whitespace"],
                    ["ballista", "anemone", "saisentan"],
                ],
            },
            Self::Nbn => Team {
                name: "NBN",
                lineup: [Nbn, Epiphany, Synapse],
                common: ["gold_farmer", "n_pot", "vasilisa"],
                specialist: [
                    ["ping", "capacitor", "paywall"],
                    ["funhouse", "virtual_service_agent", "mestnichestvo"],
                    ["doomscroll", "f2p", "starlit_knight"],
                ],
            },
            Self::Weyland => Team {
                name: "Weyland",
                lineup: [Weyland, Bangun, Zwicky],
                common: ["maskirovka", "descent", "flywheel"],
                specialist: [
                    ["akhet", "tree_line", "logjam"],
                    ["syailendra", "afshar", "tocsin"],
                    ["colossus", "stavka", "hammer"],
                ],
            },
            Self::Hb => Team {
                name: "Haas-Bioroid",
                lineup: [Hb, Leo, Thule],
                common: ["ablative_barrier", "scatter_field", "drafter"],
                specialist: [
                    ["hakarl_1_0", "reverb", "bran_1_0"],
                    ["m_i_c", "pulse", "sleipnir"],
                    ["ansel_1_0", "bumi_1_0", "jaguarundi"],
                ],
            },
        }
    }
}

struct Strategy {
    identity: &'static str,
    plans: &'static [Plan],
    swap: Option<(&'static str, &'static str)>,
}

impl Division {
    fn strategy(self) -> Strategy {
        use Plan::*;
        let (identity, plans, swap): (_, &'static [Plan], _) = match self {
            Self::Jinteki => ("jinteki_restoring_humanity", &[Assets, Damage, Rush], None),
            Self::Au => (
                "au_co_the_gold_standard_in_clones",
                &[Damage, Recall],
                Some(("petty_cash", "cohort_guidance_program")),
            ),
            Self::Untaian => (
                "pt_untaian_lifes_building_blocks",
                &[Rush, Recall],
                Some(("hedge_fund", "greasing_the_palm")),
            ),
            Self::Nbn => ("nbn_reality_plus", &[Blackout, Paywall], None),
            Self::Epiphany => (
                "epiphany_analytica_nations_undivided",
                &[Paywall, Broadcast],
                Some(("nonequivalent_exchange", "federal_fundraising")),
            ),
            Self::Synapse => (
                "synapse_global_faster_than_thought",
                &[Blackout, Broadcast],
                Some(("nonequivalent_exchange", "daily_quest")),
            ),
            Self::Weyland => (
                "weyland_consortium_built_to_last",
                &[Demolition, Fortress],
                None,
            ),
            Self::Bangun => (
                "bangun_when_disaster_strikes",
                &[Fortress, Seizure],
                Some(("government_subsidy", "hostile_architecture")),
            ),
            Self::Zwicky => (
                "the_zwicky_group_invisible_hands",
                &[Demolition, Seizure],
                Some(("government_subsidy", "red_level_clearance")),
            ),
            Self::Hb => (
                "haas_bioroid_precision_design",
                &[Skunkworks, Overwrite],
                None,
            ),
            Self::Leo => (
                "leo_construction_labor_solutions",
                &[Skunkworks, Assembly],
                Some(("sprint", "calvin_b4l3y")),
            ),
            Self::Thule => (
                "thule_subsea_safety_below",
                &[Overwrite, Assembly],
                Some(("sprint", "refuge_campaign")),
            ),
        };
        Strategy {
            identity,
            plans,
            swap,
        }
    }
}

fn draw(domain: &str, seed: &str) -> usize {
    let bytes = Sha256::new()
        .chain_update(domain)
        .chain_update(seed)
        .finalize();
    u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize
}

struct List {
    prep: PrintId,
    finale: PrintId,
    cards: BTreeMap<PrintId, u8>,
}

impl List {
    fn new(prep: &str, finale: &str, cards: &[(&str, u8)]) -> Self {
        Self {
            prep: print(prep),
            finale: print(finale),
            cards: cards.iter().map(|&(name, n)| (print(name), n)).collect(),
        }
    }
}
include!(concat!(env!("OUT_DIR"), "/corpLists.rs"));

#[derive(Serialize)]
pub struct CorpDeck {
    name: &'static str,
    side: &'static str,
    format: &'static str,
    pub identity: PrintId,
    pub cards: BTreeMap<PrintId, u8>,
}

#[derive(Serialize)]
pub struct Remote {
    pub id: &'static str,
    pub ice: Vec<PrintId>,
    pub root: [PrintId; 1],
}

#[derive(Serialize)]
pub struct Placement {
    pub corp: CorpDeck,
    pub remote: Remote,
    pub guards: BTreeMap<Ice, PrintId>,
}

#[derive(Clone, Copy, Serialize, Debug, Deserialize)]
pub struct Profile {
    pub plan: Plan,
    pub ice: Ice,
}

const CLASSES: [Ice; 3] = [Ice::Barrier, Ice::CodeGate, Ice::Sentry];

pub(super) fn print(name: &str) -> PrintId {
    trace7_catalog::id(name).expect("unknown Heist print")
}

impl Opponent {
    pub fn choose(seed: &str, last: Option<Faction>, seen: &[Division]) -> Self {
        use Faction::*;
        let pool: Vec<_> = [Jinteki, Nbn, Weyland, Hb]
            .into_iter()
            .filter(|&x| Some(x) != last)
            .collect();
        let corp = pool[draw("heist-corp/", seed) % pool.len()];
        let lineup = corp.team().lineup;
        let fresh: Vec<_> = lineup.into_iter().filter(|x| !seen.contains(x)).collect();
        let pool = if fresh.is_empty() {
            lineup.as_slice()
        } else {
            &fresh
        };
        let division = if fresh.contains(&lineup[0]) {
            lineup[0]
        } else {
            pool[draw("heist-division/", seed) % pool.len()]
        };
        Self { corp, division }
    }

    pub fn profile(&self, seed: &str) -> Profile {
        let hash = Sha256::digest(seed);
        let plans = self.division.strategy().plans;
        Profile {
            plan: plans[hash[6] as usize % plans.len()],
            ice: CLASSES[hash[0] as usize % 3],
        }
    }

    pub fn deal(&self, route: &Route, seed: &str) -> Placement {
        self.placement(route.job, route.attempt, self.profile(seed))
    }
    fn placement(&self, job: Job, attempt: u64, profile: Profile) -> Placement {
        let team = self.corp.team();
        let strategy = self.division.strategy();
        let Profile { plan, ice } = profile;
        let list = plan.list();
        let mut cards = list.cards.clone();
        if plan == Plan::Overwrite {
            cards.remove(&print("nico_campaign"));
            cards.insert(print("nightmare_archive"), 3);
        }
        if let Some((out, new)) = strategy.swap {
            let n = cards.remove(&print(out)).expect("reserved plan slot");
            cards.insert(print(new), n);
        }
        let common = team.common.map(print);
        let specialist = team.specialist[ice as usize].map(print);
        for p in common {
            cards.insert(p, 2);
        }
        for p in specialist {
            cards.insert(p, 3);
        }
        let mut guards: BTreeMap<_, _> = CLASSES.into_iter().zip(common).collect();
        let mut wall = vec![specialist[0]];
        if attempt > 1 {
            guards.insert(ice, specialist[1]);
            if job == Job::Warehouse && matches!(self.corp, Faction::Nbn | Faction::Weyland) {
                wall.insert(0, common[Ice::CodeGate as usize]);
            }
        }
        Placement {
            corp: CorpDeck {
                name: team.name,
                side: "corp",
                format: "open",
                identity: print(strategy.identity),
                cards,
            },
            remote: Remote {
                id: "remote1",
                ice: wall,
                root: [if job == Job::Hq {
                    list.finale
                } else {
                    list.prep
                }],
            },
            guards,
        }
    }
}

impl Faction {
    pub fn divisions(self) -> [Division; 3] {
        self.team().lineup
    }
}

impl Division {
    pub fn identity(self) -> PrintId {
        print(self.strategy().identity)
    }
}

impl Opponent {
    /// A representative for the visible commander. Never assume this is
    /// the actual division when several could explain the observation.
    pub fn from_identity(identity: PrintId, plan: Option<Plan>) -> Option<Self> {
        Self::compatible(identity, plan).next()
    }

    fn compatible(identity: PrintId, plan: Option<Plan>) -> impl Iterator<Item = Self> {
        [
            Faction::Jinteki,
            Faction::Weyland,
            Faction::Nbn,
            Faction::Hb,
        ]
        .into_iter()
        .flat_map(|corp| {
            corp.divisions()
                .into_iter()
                .map(move |division| Self { corp, division })
        })
        .filter(move |op| {
            (op.corp.commander().0 == identity || op.division.identity() == identity)
                && plan.is_none_or(|p| op.division.strategy().plans.contains(&p))
        })
    }
}

/// All Headquarters deals compatible with a public identity and the
/// observer's reports. A commander can conceal the underlying division.
/// This intentionally has no access to the route's seed or opponent.
pub fn headquarters_candidates(
    identity: PrintId,
    plan: Option<Plan>,
    ice: Option<Ice>,
) -> Vec<Placement> {
    let mut result = Vec::new();
    for opponent in Opponent::compatible(identity, plan) {
        for &p in opponent.division.strategy().plans {
            if plan.is_some_and(|known| known != p) {
                continue;
            }
            for cls in CLASSES {
                if ice.is_some_and(|known| known != cls) {
                    continue;
                }
                let mut candidate = opponent.placement(Job::Hq, 2, Profile { plan: p, ice: cls });
                candidate.corp.identity = identity;
                result.push(candidate);
            }
        }
    }
    result
}
