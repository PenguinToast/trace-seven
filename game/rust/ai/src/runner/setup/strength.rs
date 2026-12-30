//! Compare temporary boosts and permanent breaker upgrades by actual
//! break costs: a small boost may leave the same number of pumps due.
use super::*;
use trace7_rules::cards::{Ability, Event, effects, selection::RunBoost};

pub(in crate::runner) fn run_boost(id: PrintId) -> Option<i64> {
    effects(id, Event::RunStarted).find_map(|fx| match fx {
        Effect::Runner(RunnerEffect::RunBoost(RunBoost::Strength(amount))) => {
            Some(i64::from(amount))
        }
        _ => None,
    })
}

fn rate(a: &Ability) -> Option<i64> {
    match (a.cost, a.effects()) {
        (Cost::TrashAndPay(0), [Effect::Runner(RunnerEffect::RunBoost(RunBoost::Link(n)))])
            if *n > 0 =>
        {
            Some(i64::from(*n))
        }
        _ => None,
    }
}

impl Seat<'_> {
    fn pump_saving(
        &self,
        tool: &Seen,
        ice: &Seen,
        amount: i64,
        cash: i64,
        held: &AbilityFunds,
    ) -> i64 {
        if amount <= 0 || !ice.rezzed || self.breaks_needed(ice) == 0 {
            return 0;
        }
        let mut raised = tool.clone();
        raised.strength = tool
            .strength
            .or_else(|| printed(tool)?.strength.map(i64::from))
            .map(|n| n + amount);
        let Some(cost) = self.breaker_quote_at(
            &raised,
            ice,
            self.encounter_strength(ice),
            self.breaks_needed(ice),
        ) else {
            return 0;
        };
        let charged = LayerCost::ability(ice, tool, cost).ordinary(held);
        if charged > cash || cost.grip > 0 || cost.virus > 0 || cost.power > 0 {
            return 0;
        }
        self.funded_rows(ice, held)
            .map_or(4, |p| (p.ordinary(held) - charged).max(0))
    }

    fn best_pump_saving(&self, ice: &Seen, amount: i64, cash: i64, held: &AbilityFunds) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed && printed(*p).is_some_and(|c| c.has_subtype("icebreaker")))
            .map(|tool| self.pump_saving(tool, ice, amount, cash, held))
            .max()
            .unwrap_or(0)
    }

    fn strength_targets(&self) -> impl Iterator<Item = &Seen> {
        self.view
            .servers
            .iter()
            .filter(|s| matches!(s.id.as_str(), "rd" | "hq") || !s.root.is_empty())
            .flat_map(|s| &s.ice)
            .filter(|ice| ice.rezzed)
    }

    fn host_saving(&self, d: &Definition, tool: &Seen, cash: i64) -> Option<i64> {
        let card = printed(tool)?;
        if !card.has_subtype("icebreaker") || tool.suppressed {
            return None;
        }
        let amount = d.modify_strength?(trace7_rules::cards::ice::StrengthTarget {
            encountered: false,
            card,
            host: true,
            hosted: false,
            protects_host_server: false,
            viruses: 0,
        });
        self.strength_targets()
            .map(|ice| self.pump_saving(tool, ice, i64::from(amount), cash, &Default::default()))
            .max()
    }

    pub(super) fn strength_install(&self, id: PrintId, d: &Definition, price: i64) -> Option<i64> {
        let cash = self.credits - price;
        let (repeat, saving) = if d.modifiers.contains(&Modifier::AttachToBreaker) {
            (
                true,
                self.rig()
                    .filter_map(|tool| self.host_saving(d, tool, cash))
                    .max(),
            )
        } else {
            let recurring = run_boost(id);
            let amount = recurring
                .or_else(|| Some(d.abilities.iter().find_map(rate)? * self.view.runner.link))?;
            (
                recurring.is_some(),
                self.strength_targets()
                    .map(|ice| self.best_pump_saving(ice, amount, cash, &Default::default()))
                    .max(),
            )
        };
        // A consumable must repay its setup click in one attack.
        // Reusable equipment can repay it on subsequent visits too.
        let threshold = if repeat { 0 } else { price + 1 };
        Some(if saving.unwrap_or(0) > threshold {
            self.priced(76, price)
        } else {
            0
        })
    }

    pub(in crate::runner) fn attach_strength(&self) -> Option<usize> {
        let d = rules(self.view.focus.as_ref()?)?;
        if !d.modifiers.contains(&Modifier::AttachToBreaker) || self.view.phase != "choice" {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let tool = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())?;
                let saving = self.host_saving(d, tool, self.credits)?;
                (saving > 0).then_some((i, saving))
            })
            .max_by_key(|(_, saving)| *saving)
            .map(|(i, _)| i)
    }

    pub(in crate::runner) fn spend_link_boost(&self) -> Option<usize> {
        let v = self.view;
        let run = v.run.as_ref()?;
        if v.runner.link == 0 {
            return None;
        }
        let ice = run.ice.as_ref()?;
        let funds = self.current_break_funds()?;
        if v.phase == "encounter-ice" {
            return v.offers.iter().enumerate().find_map(|(i, a)| {
                if a.kind != OfferKind::Ability {
                    return None;
                }
                let amount = rate(a.direct_ability()?)? * v.runner.link;
                (self.best_pump_saving(ice, amount, funds.ordinary, &funds.program) > 0)
                    .then_some(i)
            });
        }
        if v.phase != "choice" {
            return None;
        }
        let amount = rules(v.focus.as_ref()?)?.abilities.iter().find_map(rate)? * v.runner.link;
        // A cloud selection allows further cloud targets at no cost.
        // The legal menu omits each target after it has been boosted.
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Select)
            .filter_map(|(i, a)| {
                let p = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())?;
                let cloud = printed(p)?.has_subtype("cloud");
                let saving = self.pump_saving(p, ice, amount, funds.ordinary, &funds.program);
                (saving > 0 || cloud).then_some((i, (saving, cloud)))
            })
            .max_by_key(|(_, bid)| *bid)
            .map(|(i, _)| i)
    }
}
