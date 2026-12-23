use super::{Contact, District, Ice, Job, Route, Site, System};
use trace7_catalog::{PrintId, id};

pub const SIGNATURES: [&str; 8] = [
    "docklands_pass",
    "wake_implant_v2a_jrj",
    "swift",
    "pichacao",
    "chisel",
    "tsakhia_bankhar_gantulga",
    "conduit",
    "jeitinho",
];

/// Match the unsigned low 32 bits of the client shuffler, including zero
/// seeds. The order and number of draws are part of the public contract.
pub(super) struct Shuffle(u32);
impl Shuffle {
    pub(super) fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    pub(super) fn apply<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            items.swap(i, self.0 as usize % (i + 1));
        }
    }
}

fn pool(attempt: u64) -> Vec<System> {
    use System::*;
    [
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
    ]
    .into_iter()
    .filter(|system| {
        attempt
            >= match system {
                Haven => 3,
                Probe | Capacitor => 5,
                Crosslink => 8,
                Afterimage => 12,
                _ => 1,
            }
    })
    .collect()
}

fn rewards(
    attempt: u64,
    seed: u32,
    signature: PrintId,
    count: usize,
    shuffle: &mut Shuffle,
) -> Vec<PrintId> {
    let first = attempt == 1;
    let mut bag = if first {
        vec![
            "swift",
            "conduit",
            "pichacao",
            "chisel",
            "wake_implant_v2a_jrj",
            "docklands_pass",
        ]
    } else {
        let group = (attempt - 2) / 3;
        let mut bag = SIGNATURES.to_vec();
        Shuffle::new(
            (group as u32)
                .wrapping_add(3)
                .wrapping_mul(0x63d83595)
                .wrapping_add(seed),
        )
        .apply(&mut bag);
        if group == 0 {
            let index = bag.iter().position(|&x| x == "jeitinho").unwrap();
            bag[index..].rotate_left(1);
        }
        bag.rotate_left((3 * ((attempt - 2) % 3)) as usize);
        bag
    };
    if let Some(i) = bag[..count].iter().position(|&p| p == signature.name()) {
        bag[i] = bag[count];
    }
    bag.truncate(count);
    if !first {
        shuffle.apply(&mut bag);
    }
    bag.into_iter()
        .map(|p| id(p).expect("catalog signature"))
        .collect()
}

impl Route {
    pub fn deal(
        attempt: u64,
        city_seed: Option<u32>,
        signature: PrintId,
        contact: Option<Contact>,
        entry: Job,
    ) -> Result<Self, &'static str> {
        use Job::*;
        use System::*;
        if !(1..=9_007_199_254_740_991).contains(&attempt) {
            return Err("Invalid heist attempt.");
        }
        let seed = city_seed.unwrap_or_default();
        let mut shuffle =
            Shuffle::new((attempt as u32).wrapping_mul(0x9e3779b9).wrapping_add(seed));
        let district = District::for_attempt(attempt, city_seed);
        let mut grid = [Ice::Barrier, Ice::CodeGate, Ice::Sentry];
        let (jobs, systems) = if attempt == 1 {
            (
                vec![Warehouse, Lab, Evidence, Relay, Exchange],
                vec![Switchboard, Index, Salvage, Perimeter, Express],
            )
        } else {
            let mut jobs = vec![Warehouse, Lab, Relay, Evidence, Exchange, Vault];
            shuffle.apply(&mut jobs);
            if let Some((index, job)) = district.landmark() {
                jobs.insert(index, job);
            }
            let mut systems = pool(attempt);
            shuffle.apply(&mut systems);
            if attempt == 6 {
                let a = jobs.iter().position(|&j| j == Warehouse).unwrap();
                let b = systems.iter().position(|&s| s == Probe).unwrap();
                systems.swap(a, b);
            }
            shuffle.apply(&mut grid);
            (jobs, systems)
        };
        let count = jobs.len();
        let loot = rewards(attempt, seed, signature, count, &mut shuffle);
        let start = count
            - if district == District::Floodplain {
                3
            } else {
                2
            };
        let mut sites: Vec<_> = jobs
            .into_iter()
            .enumerate()
            .map(|(i, job)| Site {
                job,
                system: systems[i],
                loot: loot[i],
                trial: None,
                grid: (attempt != 1 && i >= start).then(|| grid[i - start]),
                audit: job == Evidence && attempt >= 5 && attempt % 2 == 1,
                contract: None,
                result: None,
            })
            .collect();
        if attempt > 1
            && let Some(id) = contact
        {
            let site = sites
                .iter_mut()
                .find(|s| s.job == id.job())
                .expect("each contract has a site");
            site.contract = Some(id);
            site.audit = id == Contact::Journalist;
        }
        let route = Self {
            attempt,
            sites,
            first: entry,
            job: entry,
            stage: 1,
        };
        if !route.choices().iter().any(|s| s.job == entry) {
            return Err("Choose a site on the current route.");
        }
        Ok(route)
    }
}
