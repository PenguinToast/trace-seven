//! Treat a paid prevention and a recovered operation as separate choices.
//! Refresh all three balances after each response. The prior turn's public
//! run result is independent of how many log entries the viewer retained.
use super::*;
use trace7_rules::cards::{CorpEffect, orders::Search, preventable_damage};

fn recovers(a: &trace7_rules::cards::Ability) -> bool {
    a.effects()
        .iter()
        .any(|e| matches!(e, Effect::Corp(CorpEffect::ToHq(Search::FromArchives))))
}
pub(crate) fn recovery(d: &Definition) -> bool {
    d.abilities.iter().any(recovers)
}

impl Seat<'_> {
    /// One spare action on an active source. The Corp must find that
    /// exact ability on its legal menu. The Runner can quote only the
    /// unconditional payment on the visible balance.
    pub(crate) fn response_income(&self, offer: Option<&Offer>) -> i64 {
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .filter(|p| {
                p.rezzed && !p.suppressed && offer.is_none_or(|a| a.card.as_ref() == Some(&p.uid))
            })
            .filter_map(|p| {
                rules(p)?
                    .income_abilities()
                    .filter(|(a, _)| {
                        matches!(a.cost, Cost::Click(1))
                            && a.requirement.is_none()
                            && offer.is_none_or(|o| o.id == p.id && o.ability_id == Some(a.id))
                    })
                    .map(|(_, payout)| payout.amount(p.counters.credit))
                    .max()
            })
            .max()
            .unwrap_or_default()
    }

    /// Damage for an unpaid shot and the visible armor against it.
    pub(crate) fn damage_offer_hit(
        &self,
        terms: trace7_rules::cards::combat::DamageOffer,
    ) -> (i64, i64) {
        let amount = i64::from(terms.amount);
        match terms.kind {
            Damage::Meat => (amount + self.meat_bonus(), self.meat_shield()),
            Damage::Net => (amount, self.net_guard(amount)),
            Damage::Core => (amount, 0),
        }
    }

    /// Number of identical paid responses the Runner can survive. Each
    /// whole-hit defense that must be kept or trashed blocks one hit for
    /// free. Further hits cost either retention or the operation's buyout.
    pub(crate) fn response_coverage(
        &self,
        terms: trace7_rules::cards::combat::DamageOffer,
        cash: i64,
        grip: i64,
    ) -> i64 {
        let (hit, mut armor) = self.damage_offer_hit(terms);
        let mut fee = i64::from(terms.credits);
        if terms.kind == Damage::Meat && armor >= hit {
            // The single-hit armor quote permits any size of attack.
            // Bound each expendable source to one actual response.
            for offer in self.prevention_offers(Damage::Meat, u32::MAX as usize, false, false) {
                let limit = offer.limit.min(u32::MAX as usize) as i64;
                if let prevention::Cost::PayToKeep(price) = offer.cost
                    && price > 0
                    && limit >= hit
                {
                    armor -= limit - hit;
                    fee = fee.min(i64::from(price));
                }
            }
        }
        (grip.max(0) + armor) / hit + cash.max(0) / fee
    }

    /// Do not add optional damage to mixed attacks if the Runner could
    /// buy it off. Repeated attempts have their own payment budget.
    pub(super) fn unpaid_response(
        &self,
        d: &Definition,
    ) -> Option<trace7_rules::cards::combat::DamageOffer> {
        let terms = d.timing.preventable_damage?;
        let v = self.view;
        (self.practice
            && self.level == ARCHITECT
            && v.runner.credits < i64::from(terms.credits)
            && v.corp.last_successful_run
            && trace7_rules::play::PlayForecast::success_response(
                d,
                v.corp.points.max(v.runner.points),
            ))
        .then_some(terms)
    }

    pub(crate) fn lethal_response(&self) -> Option<usize> {
        let v = self.view;
        if self.opponent.is_none()
            || !v.active.is_corp()
            || self.clicks <= 0
            || !v.corp.last_successful_run
            || self.flatline_blocked()
        {
            return None;
        }
        let recovering =
            v.phase == "choice" && v.focus.as_ref().and_then(rules).is_some_and(recovery);
        if v.phase != "action" && !recovering {
            return None;
        }
        let threat = v.corp.points.max(v.runner.points);
        let ability = v.offers.iter().position(|a| {
            a.kind == OfferKind::Ability
                && !a.secondary
                && !a.early_answer
                && a.direct_ability().is_some_and(recovers)
        });
        preventable_damage().iter().find_map(|&id| {
            let d = definition(id)?;
            let terms = d.timing.preventable_damage?;
            if terms.amount == 0
                || terms.credits <= 0
                || !trace7_rules::play::PlayForecast::success_response(d, threat)
            {
                return None;
            }
            let held = self.hand.iter().filter(|p| p.id == Some(id)).count() as i64;
            if held == 0 && !recovering && ability.is_none() {
                return None;
            }
            let need =
                1 + self.response_coverage(terms, v.runner.credits, v.runner.hand_size as i64);
            let play = v.offers.iter().position(|a| {
                a.kind == OfferKind::Play
                    && a.id == Some(id)
                    && !a.play_warning
                    && !a.secondary
                    && !a.early_answer
            });
            let live = play.map(|i| &v.offers[i]);
            let price = live.map_or(i64::from(id.card().cost?), cost);
            let clicks = live.map_or_else(|| play_clicks(id), |a| a.click_cost.max(1));
            let retrieve = ability.filter(|_| need > held).map(|i| &v.offers[i]);
            let spare = self.clicks - need * clicks - retrieve.map_or(0, |a| a.click_cost);
            if spare < 0
                || need > 1 && id.card().has_subtype("terminal")
                || held + i64::from(recovering || ability.is_some()) < need
                || held == 0 && !v.corp.discard.iter().any(|p| p.id == Some(id))
            {
                return None;
            }
            let short = price * need + retrieve.map_or(0, cost) - self.credits - spare;
            if short > 0 {
                if spare == 0 {
                    return None;
                }
                return v.offers.iter().position(|a| {
                    a.kind == OfferKind::Ability
                        && a.click_cost <= 1
                        && !a.secondary
                        && !a.early_answer
                        && self.response_income(Some(a)) - cost(a) > short
                });
            }
            if recovering {
                return v.offers.iter().position(|a| {
                    // The typed recovery ability may grant a plain
                    // select. Match its physical target in Archives.
                    a.id == Some(id)
                        && a.kind == OfferKind::Select
                        && !a.unselect
                        && (a.pick_purpose == Some(PickPurpose::Recover)
                            || a.pick_purpose.is_none()
                                && v.corp
                                    .discard
                                    .iter()
                                    .any(|p| a.card.as_ref() == Some(&p.uid)))
                });
            }
            if let Some(i) = play {
                return Some(i);
            }
            if self.credits < price {
                return v.offers.iter().position(|a| a.kind == OfferKind::Credit);
            }
            (held == 0).then_some(ability).flatten()
        })
    }
}
