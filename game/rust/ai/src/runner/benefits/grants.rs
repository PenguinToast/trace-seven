//! Some optional run rewards expose a physical target without
//! restating the effect. Only interpret a unique printed trigger.
use super::*;
use trace7_rules::cards::{
    Response, RunnerEffect, TurnQuestion, bonuses::Spend, economy::TrashReward, ice::StrengthRule,
};

impl Seat<'_> {
    pub(crate) fn run_reward(&self, a: &Offer) -> Option<i64> {
        if self.corp()
            || self.view.phase != "choice"
            || self.view.ordering
            || a.kind != OfferKind::Select
            || a.interaction.is_some()
            || a.credit_cost != 0
            || a.click_cost != 0
            || a.early_answer
            || a.secondary
        {
            return None;
        }
        let run = self.view.run.as_ref()?;
        if let Some(terms) = a.question {
            // A refill has no exposed source. Only its own typed
            // terms permit taking it. Opposing accounts can be legal
            // targets. The engine offers only active depleted copies,
            // including the Runner's identity and current outside the rig.
            if !matches!(
                terms,
                TurnQuestion::Instruction(Effect::Runner(RunnerEffect::ReplenishRecurring))
            ) {
                return None;
            }
            if printed(a).is_none_or(|p| p.side.is_corp()) {
                return Some(0);
            }
            let accepts = rules(a)?.bonuses.recurring?.accepts;
            let uses = self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(|p| p.id)
                .filter(|&id| accepts(Spend::Ability(id)))
                .count();
            return Some(110 + uses as i64);
        }
        let source = self.view.focus.as_ref()?.id?;
        let d = definition(source)?;
        let [trigger] = d.triggers else { return None };
        if !d.abilities.is_empty() {
            return None;
        }
        let Effect::Runner(effect) = effects(source, trigger.on).next()? else {
            return None;
        };
        let uid = a.card.as_ref()?;
        match (trigger.on, effect, a.pick_purpose) {
            (
                Event::FirstFullBreak,
                RunnerEffect::Response(Response::Exchange),
                Some(PickPurpose::Trash),
            ) => {
                let card = self.hand.iter().find(|p| &p.uid == uid)?;
                let reward = rules(card)?.trash_reward()?;
                let r = &self.view.runner;
                let draws = r.deck.min(r.draw_limit.map_or(i64::MAX, |n| n as i64));
                // The exchange draws one before trashing this exact copy.
                // Compare its additional payout with keeping the card.
                match (reward, rules(card)?.play) {
                    (TrashReward::Draw(n), [Effect::Draw(m)])
                        if draws > 1
                            && 1 + i64::from(n) >= i64::from(*m)
                            && (self.hand.len() as i64) < r.limit =>
                    {
                        Some(110 + i64::from(n).min(draws - 1))
                    }
                    (TrashReward::Gain(n), [Effect::Gain(m)]) if draws > 0 => {
                        let fee = printed(card)?.cost?;
                        // Keeping it also costs a play action.
                        (n > 0 && i64::from(n) + 1 >= i64::from(*m) - i64::from(fee))
                            .then_some(110 + i64::from(n))
                    }
                    _ => None,
                }
            }
            (Event::FirstRdRun, RunnerEffect::Charge { .. }, None) if run.server == "rd" => {
                let tool = self
                    .rig()
                    .find(|p| &p.uid == uid && !p.suppressed && p.counters.power > 0)?;
                self.power_grant(tool, self.credits + run.credits)
            }
            _ => None,
        }
    }

    fn power_grant(&self, tool: &Seen, cash: i64) -> Option<i64> {
        let d = rules(tool)?;
        if let Some((fee, gain)) = dedicated_power(d) {
            let paid = (tool.counters.power + 1) % fee == 0;
            return Some(if paid { 125 + gain } else { 110 });
        }
        if access_limit(tool.id?, true) > 0 {
            return Some(120);
        }
        if let Some(b) = d.breaker {
            // Raising an exact-match tool can strand it. For the
            // others, prioritize a visible layer the charge opens.
            if matches!(b.target_strength, StrengthRule::Exact) {
                return None;
            }
            let site = self.server("rd");
            let charged = self
                .counter_strength(tool, site, |p| p.counters.power += 1)
                .unwrap_or_else(|| {
                    let mut p = tool.clone();
                    p.counters.power += 1;
                    p
                });
            if charged.strength > tool.strength || rig::spends_power(b) {
                let opens = site.ice.iter().filter(|ice| ice.rezzed).any(|ice| {
                    let payable = |p: &Seen| self.breaker_price(p, ice).is_some_and(|n| n <= cash);
                    payable(&charged) && !self.rig().any(|p| payable(p))
                });
                return Some(if opens { 150 } else { 114 });
            }
        }
        d.abilities.iter().any(setup::draw_charge).then_some(110)
    }
}
