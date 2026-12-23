//! Candidate Runner lists for a Corp simulation. Use the same deck builder
//! as the live raid. The only inputs are the visible rig and identity.
use super::*;
use crate::SIGNATURES;
impl Loadout {
    /// The five standard six-card packages available at a job. Custom
    /// selections remain possible, including cards borrowed from lenders.
    pub fn presets(&self, job: Job) -> Result<[[PrintId; 6]; 5], &'static str> {
        let prints = |names: [&str; 6]| names.map(print);
        let faction = match self.runner {
            Runner::Criminal => prints([
                "transfer_of_wealth",
                "transfer_of_wealth",
                "pinhole_threading",
                "gourmand",
                "gourmand",
                "overclock",
            ]),
            Runner::Anarch => prints([
                "marrow",
                "marrow",
                "basilar_synthgland_2kvj",
                "gourmand",
                "finality",
                "steelskin_scarring",
            ]),
            Runner::Shaper => prints([
                "illumination",
                "illumination",
                "gourmand",
                "dr_nuka_vrolyck",
                "daeg_first_net_cat",
                "overclock",
            ]),
            r => {
                let p = &r.kit().personal;
                [p[0], p[0], p[1], p[1], p[2], p[2]]
            }
        };
        Ok([
            self.preset(job)?,
            faction,
            prints([
                "airbladex_jsrf_ed",
                "airbladex_jsrf_ed",
                "airbladex_jsrf_ed",
                "steelskin_scarring",
                "steelskin_scarring",
                "ashen_epilogue",
            ]),
            prints([
                "gourmand",
                "gourmand",
                "gourmand",
                "overclock",
                "overclock",
                "overclock",
            ]),
            prints([
                "overclock",
                "overclock",
                "creative_commission",
                "creative_commission",
                "vrcation",
                "vrcation",
            ]),
        ])
    }
}

/// Headquarters offers the whole gear pool. No route history, private
/// dossier, collection, chosen pin or opponent deck enters this template.
const FINALE: Route = Route {
    attempt: 2,
    sites: Vec::new(),
    first: Job::Warehouse,
    job: Job::Hq,
    stage: 4,
};
fn template(runner: Runner, signature: PrintId) -> Loadout {
    Loadout {
        runner,
        signature,
        loot: Vec::new(),
        kit_count: None,
        guests: Vec::new(),
        suppliers: Vec::new(),
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    }
}

/// A public gear observation is usable only if both slots are unambiguous.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicGear {
    runner: Runner,
    cards: [PrintId; 2],
}

impl Runner {
    pub fn from_identity(identity: PrintId) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.kit().identity == identity)
    }
}
impl PublicGear {
    pub fn observe(identity: PrintId, rig: impl IntoIterator<Item = PrintId>) -> Option<Self> {
        let runner = Runner::from_identity(identity)?;
        let kit = template(runner, print(SIGNATURES[0]));
        let allowed = kit.equipment(&FINALE);
        let mut rig = rig.into_iter().filter(|id| allowed.contains(id));
        let cards = kit.gear_for(&FINALE, [rig.next()?, rig.next()?]).ok()?;
        rig.next().is_none().then_some(Self { runner, cards })
    }

    pub fn cards(self) -> [PrintId; 2] {
        self.cards
    }

    /// Enumerate loot sets once, independent of pickup order. Lazy
    /// enumeration lets callers stop at the first compatible list.
    pub fn candidate_lists(self) -> impl Iterator<Item = BTreeMap<PrintId, u8>> {
        let mastery = [
            [
                "pan_weave",
                "masterwork_v37",
                "prognostic_q_loop",
                "malandragem",
            ],
            ["carnivore", "the_twinning", "stargate", "bling"],
            ["endurance", "world_tree", "sipa", "muse"],
        ];
        SIGNATURES
            .into_iter()
            .chain(mastery[self.runner.faction()])
            .map(print)
            .flat_map(move |signature| {
                (0u16..(1 << SIGNATURES.len()))
                    .filter(|bits| bits.count_ones() <= 3)
                    .filter_map(move |bits| {
                        let mut kit = template(self.runner, signature);
                        kit.gear = Some(self.cards);
                        for (i, name) in SIGNATURES.into_iter().enumerate() {
                            if bits & (1 << i) != 0 {
                                let id = print(name);
                                if id == signature {
                                    return None;
                                }
                                kit.loot.push(id);
                            }
                        }
                        Some(kit)
                    })
                    .flat_map(|mut kit| {
                        let presets = kit.presets(Job::Hq).expect("known signature");
                        presets.into_iter().filter_map(move |six| {
                            kit.sideboard = Some(six);
                            kit.prepare(&FINALE).ok().map(|(deck, _, _)| deck.cards)
                        })
                    })
            })
    }
}
