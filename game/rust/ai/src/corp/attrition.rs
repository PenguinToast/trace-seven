//! Skirmish plans that price the whole damage or denial sequence. Only
//! offered actions can be chosen. The next decision reprices from scratch.
mod selection;
use super::*;
use trace7_rules::cards::{
    ability::{Cost, Requirement},
    behavior::Damage,
};

const BIO: &str = "bio_ethics_association";
const CYBER: &str = "cybernetics_division_humanity_upgraded";
const CHIPS: &str = "self_destruct_chips";
const EMP: &str = "neural_emp";
const LEAK: &str = "data_leak_reversal";

fn name(p: &impl Visible) -> &'static str {
    let key = p.print().map(PrintId::name).unwrap_or_default();
    key.strip_prefix("reboot_").unwrap_or(key)
}

#[derive(Clone, Copy)]
struct Attack {
    first: usize,
    clicks: i64,
    price: i64,
    damage: i64,
}

fn finish(
    hits: &[Attack],
    grip: i64,
    clicks: i64,
    cash: i64,
    credit: Option<usize>,
    first: Option<usize>,
) -> Option<usize> {
    if clicks < 0 || cash + if credit.is_some() { clicks } else { 0 } < 0 {
        return None;
    }
    if grip < 0 {
        return if cash < 0 { credit } else { first };
    }
    if clicks == 0 {
        return None;
    }
    hits.iter().enumerate().find_map(|(i, h)| {
        finish(
            &hits[i + 1..],
            grip - h.damage,
            clicks - h.clicks,
            cash - h.price,
            credit,
            first.or(Some(h.first)),
        )
    })
}

impl Seat<'_> {
    pub(super) fn attrition_plan(&self) -> Option<usize> {
        let v = self.view;
        if !self.practice || self.level == APPRENTICE || v.mission.is_some() || v.heist.is_some() {
            return None;
        }
        let identity = v.corp.active_identity?;
        let base = identity
            .name()
            .strip_prefix("reboot_")
            .unwrap_or(identity.name());
        if definition(identity).is_some_and(|d| d.modifiers.contains(&Modifier::ChooseFirstNet))
            && let Some(choice) = self.net_selection_plan()
        {
            return Some(choice);
        }
        let turn = v.phase == "action" && v.active.is_corp() && v.run.is_none();
        if turn && let Some(action) = self.protected_mill() {
            return Some(action);
        }
        if base == CYBER && v.runner.limit <= 0 {
            let chips = |a: &Offer| name(a) == CHIPS;
            if turn {
                if let Some(index) = v.offers.iter().position(|a| {
                    a.kind == "advance"
                        && chips(a)
                        && v.servers
                            .iter()
                            .flat_map(|s| &s.root)
                            .any(|p| Some(&p.uid) == a.card.as_ref() && left(p) > 0)
                }) {
                    return Some(index);
                }
                if self.hand.iter().any(|p| name(p) == CHIPS) {
                    return self.operation("mushin_no_shin");
                }
            } else if v
                .focus
                .as_ref()
                .is_some_and(|p| name(p) == "mushin_no_shin")
            {
                return v.offers.iter().position(chips);
            }
        }
        let attrition = matches!(
            base,
            "jinteki_potential_unleashed"
                | "jinteki_personal_evolution"
                | "industrial_genomics_growing_solutions"
        ) || self.own.is_some_and(|list| {
            let copies = |n| {
                list.iter()
                    .find(|(p, _)| p.name() == n)
                    .map_or(0, |(_, count)| *count)
            };
            copies(BIO) >= 2
                && (copies("hostile_infrastructure") > 0 || copies("genetics_pavilion") > 0)
        });
        if !attrition {
            return None;
        }
        if turn && let Some(action) = self.net_finish() {
            return Some(action);
        }
        if v.focus
            .as_ref()
            .is_some_and(|p| name(p) == "museum_of_history")
        {
            let priority = |a: &Offer| match name(a) {
                _ if agenda(a) => 20,
                BIO => 11,
                "hostile_infrastructure" => 12,
                "genetics_pavilion" | "snare" | EMP => 8,
                "shock" | "breached_dome" if v.corp.deck > 0 => 0,
                _ => 3,
            };
            return v
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.pick_purpose == Some("recycle") && !a.unselect && priority(a) > 0
                })
                .max_by_key(|(_, a)| priority(a))
                .map(|(i, _)| i)
                .or_else(|| v.offers.iter().position(crate::choices::closes_selection));
        }
        if v.phase == "start-window" && v.active.is_corp() {
            return v.offers.iter().position(|a| {
                a.kind == "rez"
                    && name(a) == BIO
                    && v.servers.iter().any(|s| {
                        s.ice.is_empty() && s.root.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                    })
            });
        }
        if turn && self.clicks > 0 {
            let asset = v.offers.iter().position(|a| {
                a.kind == "play"
                    && name(a) == BIO
                    && legal(a)
                    && a.server.as_ref().is_some_and(|id| {
                        let s = self.server(id);
                        s.ice.is_empty() && s.root.is_empty()
                    })
            })?;
            return (!self.fast_score().is_some_and(|s| s.wins)).then_some(asset);
        }
        None
    }

    fn operation(&self, key: &str) -> Option<usize> {
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "play" && name(a) == key && legal(a))
    }

    fn protected_mill(&self) -> Option<usize> {
        let copies = self
            .rig()
            .filter(|p| !p.suppressed && name(*p) == LEAK)
            .count();
        if copies == 0 || self.view.servers.iter().any(|s| s.root.iter().any(agenda)) {
            return None;
        }
        let (index, attack) = self
            .view
            .offers
            .iter()
            .enumerate()
            .find(|(_, a)| a.kind == "trash-resource" && name(*a) == LEAK)?;
        if copies > 1
            && self.view.runner.tags == 0
            && let Some(p) = self.view.offers.iter().position(|a| {
                a.kind == "trash-resource" && name(a) == "paparazzi" && a.trash_from_hq == 0
            })
        {
            return Some(p);
        }
        if self.clicks >= 3
            && self.credits < 2 * cost(attack)
            && (copies > 1 || self.installed("fall_guy"))
            && let Some(operation) = self.operation("hedge_fund")
        {
            return Some(operation);
        }
        Some(index)
    }

    fn net_armor(&self) -> i64 {
        let mut money = self.view.runner.credits;
        let mut shield = 0;
        let mut filter = false;
        for p in self.rig().filter(|p| !p.suppressed) {
            match name(p) {
                "net_shield" if money > 0 && p.used.first() != Some(&true) => {
                    money -= 1;
                    shield += 1;
                }
                "feedback_filter" | "caldera" => filter = true,
                "deus_x" | "on_the_lam" => shield += 3,
                "bio_modeled_network" | "biometric_spoofing" => shield += 2,
                "guru_davinder" => shield += 3 * (1 + money / 4),
                _ => (),
            }
        }
        shield + if filter { money / 3 } else { 0 }
    }

    fn net_finish(&self) -> Option<usize> {
        let view = self.view;
        let mut hits = Vec::new();
        for card in view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| !p.suppressed)
        {
            let Some(d) = rules(card) else { continue };
            for text in d.abilities {
                let (
                    Cost::ClickAndTrash(clicks),
                    Some(Requirement::Advancement(need)),
                    [Effect::Damage(Damage::Net, n)],
                ) = (text.cost, text.requirement, text.effects())
                else {
                    continue;
                };
                let advance = (i64::from(need) - card.counters.advancement).max(0);
                let option = |kind| {
                    view.offers
                        .iter()
                        .position(|a| a.kind == kind && a.card.as_ref() == Some(&card.uid))
                };
                let flip = option("rez");
                if !card.rezzed && flip.is_none() {
                    continue;
                }
                let first = if advance > 0 {
                    option("advance")
                } else {
                    flip.or_else(|| option("ability"))
                };
                if let Some(i) = first {
                    let price =
                        advance * cost(&view.offers[i]) + flip.map_or(0, |r| cost(&view.offers[r]));
                    hits.push(Attack {
                        first: i,
                        price,
                        damage: i64::from(*n),
                        clicks: advance + i64::from(clicks),
                    });
                    break;
                }
            }
        }
        let mut credit = None;
        for (index, a) in view.offers.iter().enumerate() {
            if a.kind == "credit" {
                credit = Some(index);
            }
            if a.kind == "play" && name(a) == EMP && legal(a) {
                hits.push(Attack {
                    first: index,
                    price: cost(a),
                    damage: 1,
                    clicks: a.click_cost.max(1),
                });
            }
        }
        if hits.is_empty() {
            return None;
        }
        finish(
            &hits,
            view.runner.hand_size as i64 + self.net_armor(),
            self.clicks,
            self.credits,
            credit,
            None,
        )
    }
}
