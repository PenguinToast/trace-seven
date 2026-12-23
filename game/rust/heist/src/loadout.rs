//! Runner choices for the current Heist edition. The six-card sideboard
//! and two HQ slots are validated against the attempt's frozen supplies.
use super::{Contact, Job, Route, opponent::print};

mod priors;
pub use priors::PublicGear;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};
use trace7_catalog::PrintId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runner {
    Criminal,
    Sable,
    Muslihat,
    Mercury,
    Loup,
    Hoshiko,
    Anarch,
    Topan,
    Shaper,
    Lat,
    Tao,
    Arissana,
}
impl Runner {
    pub const ALL: [Self; 12] = [
        Self::Criminal,
        Self::Sable,
        Self::Muslihat,
        Self::Mercury,
        Self::Loup,
        Self::Hoshiko,
        Self::Anarch,
        Self::Topan,
        Self::Shaper,
        Self::Lat,
        Self::Tao,
        Self::Arissana,
    ];
    pub fn faction(self) -> usize {
        self as usize / 4
    }
    fn tactics(self) -> &'static [&'static str] {
        match self {
            Self::Criminal => &["transfer_of_wealth", "pinhole_threading"],
            Self::Anarch => &["marrow", "basilar_synthgland_2kvj", "finality"],
            Self::Shaper => &["illumination", "dr_nuka_vrolyck", "daeg_first_net_cat"],
            _ => &[],
        }
    }
}
struct Kit {
    name: &'static str,
    identity: PrintId,
    engine: PrintId,
    breakers: [PrintId; 3],
    personal: Vec<PrintId>,
}

include!(concat!(env!("OUT_DIR"), "/runners.rs"));

#[derive(Deserialize, Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loadout {
    pub runner: Runner,
    pub signature: PrintId,
    pub loot: Vec<PrintId>,
    /// Standalone deals omit the collection and have full stock. A career
    /// always supplies a count, including on the guided first attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kit_count: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guests: Vec<Runner>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suppliers: Vec<Contact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lender: Option<Contact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead: Option<PrintId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sideboard: Option<[PrintId; 6]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gear: Option<[PrintId; 2]>,
}
#[derive(Serialize)]
pub struct Deck {
    pub name: &'static str,
    pub identity: PrintId,
    pub cards: BTreeMap<PrintId, u8>,
    side: &'static str,
    format: &'static str,
}

impl Contact {
    fn support(self) -> [PrintId; 2] {
        match self {
            Self::Courier => ["virtuoso", "always_have_a_backup_plan"],
            Self::Technician => ["window_of_opportunity", "rejig"],
            Self::Dockworker => ["pennyshaver", "maintenance_access"],
            Self::Fence => ["eye_for_an_eye", "spec_work"],
            Self::Journalist => ["solidarity_badge", "take_a_dive"],
        }
        .map(print)
    }
}

fn alternate(base: PrintId) -> Option<PrintId> {
    Some(print(match base.name() {
        "marjanah" | "makler" => "curupira",
        "shibboleth" | "sang_kancil" => "cats_cradle",
        "odore" | "boi_tata" => "num",
        "gauss" => "pressure_spike",
        "echelon" => "orca",
        "orca" => "echelon",
        _ => return None,
    }))
}

fn mastery(id: PrintId) -> Option<[PrintId; 2]> {
    Some(
        match id.name() {
            "pan_weave" => ["transfer_of_wealth", "no_free_lunch"],
            "masterwork_v37" => ["lucky_charm", "maglectric_rapid_748_mod"],
            "malandragem" => ["capybara", "lucky_charm"],
            "prognostic_q_loop" => ["blueberry_diesel", "cezve"],
            "stargate" => ["chastushka", "nurse_hanh"],
            "carnivore" => ["moshing", "steelskin_scarring"],
            "the_twinning" => ["mystic_maemi", "trickster_taka"],
            "bling" => ["gachapon", "the_wizards_chest"],
            "endurance" => ["stoneship_chart_room", "rigging_up"],
            "sipa" => ["pelangi", "into_the_depths"],
            "muse" => ["simulchip", "spree"],
            "world_tree" => ["stowaway", "stoneship_chart_room"],
            _ => return None,
        }
        .map(print),
    )
}

impl Loadout {
    fn has_stock(&self, required: u8) -> bool {
        self.kit_count.is_none_or(|count| count >= required)
    }

    fn support(&self, id: PrintId) -> Result<[PrintId; 2], &'static str> {
        let (common, by_faction) = match id.name() {
            "docklands_pass" => (
                "tailgate",
                ["tread_lightly", "fermenter", "stoneship_chart_room"],
            ),
            "wake_implant_v2a_jrj" => ("alarm_clock", ["cezve", "wildcat_strike", "joy_ride"]),
            "swift" => ("bravado", ["concerto", "katorga_breakout", "trick_shot"]),
            "pichacao" => ("into_the_depths", ["tranquilizer", "monkeywrench", "spree"]),
            "chisel" => ("devil_charm", ["poison_vial", "scrounge", "pelangi"]),
            "tsakhia_bankhar_gantulga" => (
                "airbladex_jsrf_ed",
                [
                    "no_free_lunch",
                    "raindrops_cut_stone",
                    "hippocampic_mechanocytes",
                ],
            ),
            "conduit" => ("jailbreak", ["blueberry_diesel", "leech", "rigging_up"]),
            "jeitinho" => ("deep_dive", ["s_dobrado", "the_wizards_chest", "stowaway"]),
            _ => return mastery(id).ok_or("Unknown heist kit."),
        };
        Ok([common, by_faction[self.runner.faction()]].map(print))
    }

    pub fn preset(&self, job: Job) -> Result<[PrintId; 6], &'static str> {
        let mut support = self.support(self.signature)?;
        if job != Job::Hq && support[0] == print("deep_dive") {
            support.reverse();
        }
        let [a, b] = support;
        Ok([a, a, b, b, print("vrcation"), print("vrcation")])
    }

    pub(crate) fn tracks_central_runs(&self) -> bool {
        std::iter::once(&self.signature)
            .chain(&self.loot)
            .any(|id| id.name() == "jeitinho")
    }

    pub(crate) fn probe(&self, route: &Route) -> Option<PrintId> {
        if !route.control()[1].contains(&crate::System::Probe) {
            return None;
        }
        let [wall, gate, killer] = self.runner.kit().breakers;
        let mut breakers = self.slots(route).into_iter().map(|(card, _)| card);
        if route.job == Job::Hq {
            let gear = self.gear.unwrap_or([wall, gate]);
            return breakers.find(|id| gear.contains(id));
        }
        let pin = self.sideboard.unwrap_or(self.preset(route.job).ok()?)[0];
        if breakers.any(|id| id == pin) {
            return Some(pin);
        }
        Some(match route.job {
            Job::Warehouse => killer,
            Job::Lab => gate,
            _ => wall,
        })
    }

    fn slots(&self, route: &Route) -> Vec<(PrintId, usize)> {
        let mut slots = Vec::with_capacity(6);
        for (i, base) in self.runner.kit().breakers.into_iter().enumerate() {
            slots.push((base, i));
            if self.has_stock(8)
                && route.stage >= 2
                && let Some(alt) = alternate(base)
            {
                slots.push((alt, i));
            }
        }
        slots
    }

    pub fn equipment(&self, route: &Route) -> Vec<PrintId> {
        let mut pool: Vec<_> = self.slots(route).into_iter().map(|(id, _)| id).collect();
        pool.push(print("dreamnet"));
        if self.has_stock(4) {
            pool.push(print("cacophony"));
        }
        if self.has_stock(6) {
            pool.push(print("k2cp_turbine"));
        }
        pool
    }

    pub fn gear_for(
        &self,
        route: &Route,
        choice: [PrintId; 2],
    ) -> Result<[PrintId; 2], &'static str> {
        let slots = self.slots(route);
        let slot = |id| slots.iter().find(|(card, _)| *card == id).map(|(_, i)| *i);
        if route.job == Job::Hq && slot(choice[0]) != slot(choice[1]) {
            let chosen: Vec<_> = self
                .equipment(route)
                .into_iter()
                .filter(|p| choice.contains(p))
                .collect();
            if let Ok(pair) = chosen.try_into() {
                return Ok(pair);
            }
        }
        Err("Choose two different slots. Pick a breaker and either a tool or another ice class.")
    }

    pub fn choices(&self, route: &Route) -> Result<Choices, &'static str> {
        let kit = self.runner.kit();
        let mut local = Vec::new();
        for &id in std::iter::once(&self.signature).chain(&self.loot) {
            local.extend(self.support(id)?);
        }
        if let Some(c) = self.lender {
            local.push(c.support()[0]);
        }
        let stock: Vec<_> = self.suppliers.iter().map(|c| c.support()[1]).collect();
        local.extend(&stock);
        let pin_only = route.attempt == 1 && self.kit_count.is_some();
        if !pin_only {
            local.push(kit.engine);
            if !self.has_stock(10) {
                local.push(kit.personal[0]);
            }
        }
        if self.has_stock(10) {
            local.extend(self.runner.tactics().iter().map(|&x| print(x)));
            local.extend(&kit.personal);
        }
        local.push(print("vrcation"));
        for (threshold, cards) in [
            (2, &["overclock", "creative_commission"][..]),
            (4, &["gourmand", "azimat"]),
            (
                6,
                &["airbladex_jsrf_ed", "steelskin_scarring", "ashen_epilogue"],
            ),
            (8, &["lie_low"]),
        ] {
            if self.has_stock(threshold) {
                local.extend(cards.iter().map(|&x| print(x)));
            }
        }
        let mut breakers = Vec::new();
        if !pin_only || route.stage > 1 {
            breakers = self.slots(route).into_iter().map(|(id, _)| id).collect();
            local.extend(&breakers);
        }
        let mut seen = std::collections::BTreeSet::new();
        local.retain(|&p| seen.insert(p));
        let mut guests = Vec::new();
        if self.has_stock(12) {
            for &guest in &self.guests {
                if guest != self.runner
                    && (self.has_stock(14) || guest.faction() == self.runner.faction())
                    && seen.insert(guest.kit().engine)
                {
                    guests.push(guest.kit().engine);
                }
            }
            local.extend(&guests);
        }
        Ok(Choices {
            cards: local,
            guests,
            stock,
            breakers,
            engine: kit.engine,
            guest_limit: if self.has_stock(16) { 2 } else { 1 },
            only_pin: pin_only.then_some(self.preset(route.job)?),
        })
    }

    pub fn prepare(
        &self,
        route: &Route,
    ) -> Result<(Deck, Vec<PrintId>, [PrintId; 2]), &'static str> {
        let kit = self.runner.kit();
        let six = self.sideboard.unwrap_or(self.preset(route.job)?);
        let lead = self.lead.unwrap_or(self.signature);
        if lead != self.signature && !self.loot.contains(&lead) {
            return Err("Invalid heist lead.");
        }
        if self.loot.len() > 3 || !self.choices(route)?.legal(&six) {
            return Err("Choose six cards available on this heist within their copy limits.");
        }
        let mut cards = BTreeMap::from([
            (print("sure_gamble"), 3u8),
            (print("clean_getaway"), 2),
            (print("mutual_favor"), 2),
            (print("daily_casts"), 2),
            (print("dzmz_optimizer"), 1),
            (kit.engine, 2),
            (self.signature, 2),
            (
                self.loot
                    .first()
                    .copied()
                    .unwrap_or_else(|| print("side_hustle")),
                2,
            ),
            (
                self.loot
                    .get(1)
                    .copied()
                    .unwrap_or_else(|| print("verbal_plasticity")),
                2,
            ),
        ]);
        for id in kit.breakers {
            cards.insert(id, 2);
        }
        if let Some(&third) = self.loot.get(2) {
            cards.entry(print("sure_gamble")).and_modify(|n| *n -= 1);
            cards.entry(print("clean_getaway")).and_modify(|n| *n -= 1);
            cards.insert(third, 2);
        }
        for (&id, retained) in
            self.loot
                .iter()
                .zip(["side_hustle", "verbal_plasticity", "sure_gamble"])
        {
            if mastery(id).is_some() {
                cards.insert(id, 1);
                *cards.entry(print(retained)).or_default() += 1;
            }
        }
        if let Some(n) = cards.get_mut(&print("jeitinho")) {
            *n += 1;
            cards.entry(print("daily_casts")).and_modify(|n| *n -= 1);
        }
        let mut rig = Vec::new();
        if route.job == Job::Hq {
            let gear = self.gear_for(
                route,
                self.gear.unwrap_or([kit.breakers[0], kit.breakers[1]]),
            )?;
            rig.extend(gear);
            for id in kit.breakers {
                cards.remove(&id);
            }
            cards.remove(&print("mutual_favor"));
            let extra = if self.runner == Runner::Shaper {
                rig.push(print("coalescence"));
                "coalescence"
            } else {
                "vrcation"
            };
            *cards.entry(print(extra)).or_default() += 1;
            for id in gear {
                *cards.entry(id).or_default() += 1;
            }
            cards.insert(print("boomerang"), 3);
            cards.insert(print("mayfly"), 2);
        }
        for id in six {
            *cards.entry(id).or_default() += 1;
        }
        Ok((
            Deck {
                name: kit.name,
                identity: kit.identity,
                cards,
                side: "runner",
                format: "open",
            },
            rig,
            [lead, six[0]],
        ))
    }
}

pub struct Choices {
    pub cards: Vec<PrintId>,
    guests: Vec<PrintId>,
    stock: Vec<PrintId>,
    breakers: Vec<PrintId>,
    engine: PrintId,
    guest_limit: usize,
    only_pin: Option<[PrintId; 6]>,
}
impl Choices {
    pub fn legal(&self, six: &[PrintId; 6]) -> bool {
        if !six.iter().all(|p| self.cards.contains(p)) {
            return false;
        }
        if let Some(mut preset) = self.only_pin {
            if let Some(i) = preset.iter().position(|&p| p == six[0]) {
                preset[..=i].rotate_right(1);
            } else {
                preset[0] = six[0];
            }
            return *six == preset;
        }
        let count = |cards: &[PrintId]| six.iter().filter(|id| cards.contains(id)).count();
        if count(&self.breakers) > 1 || count(&self.guests) > self.guest_limit {
            return false;
        }
        six.iter().all(|p| {
            let max = if self.breakers.contains(p)
                || self.stock.contains(p)
                || *p == self.engine
                || self.guests.contains(p)
            {
                1
            } else if matches!(p.name(), "dreamnet" | "coalescence" | "vrcation") {
                2
            } else {
                3
            };
            count(std::slice::from_ref(p)) <= max
        })
    }
}

#[cfg(test)]
mod drafts;
