//! Price actual losses against the remaining cards in each pile. A pending
//! group is atomic, so earlier selections are still in the observed hand.
mod exposure;
use super::*;
use crate::prizes::{combinations, prize};
use trace7_rules::{
    observation::{Interaction, Sabotage},
    resource::Losses,
};

// Existing discard priorities use higher numbers for cheaper losses.
const DISCARD: i64 = 210;
const MISSED_DRAW: i64 = 1000;

impl Seat<'_> {
    /// Price a forced discard and a voluntary substitute on the same scale.
    /// Only the *additional* copies still available to use are expendable.
    fn hand_loss(&self, offer: &Offer, copies: usize) -> i64 {
        let Some(id) = offer.id else { return DISCARD };
        if let Some(priority) = self.protected_discard(offer) {
            return DISCARD - priority;
        }
        if self.level == ARCHITECT && self.saved_hit(id, copies) {
            return 140;
        }
        let retain = self.hq_preservation(id);
        if copies > 1 && !agenda(offer) && !self.needed_for_next_score(offer) {
            retain / 3
        } else {
            retain
        }
    }

    /// The top-card question reveals just this print. Compare it with
    /// the first own R&D trash reward using the same priorities as HQ.
    pub(crate) fn sell_rd_top(&self, top: PrintId) -> bool {
        let corp = &self.view.corp;
        if !self.view.active.is_corp()
            || corp.identity_used.first() == Some(&true)
            || top.card().kind == Kind::Agenda
            || corp.deck <= self.scoring_draws().max(1)
            || self.exposes_top(1)
        {
            return false;
        }
        let gain: i64 = corp
            .active_identity
            .into_iter()
            .flat_map(|id| trace7_rules::cards::effects(id, trace7_rules::Event::FirstOwnRdTrash))
            .filter_map(|e| e.credit_gain().map(i64::from))
            .sum();
        let copies = 1 + self.hand.iter().filter(|p| p.id == Some(top)).count();
        let card = Offer {
            id: Some(top),
            ..Default::default()
        };
        gain > 0 && self.hand_loss(&card, copies) <= 20 * gain
    }

    pub(crate) fn discard_from_hq(&self, a: &Offer) -> i64 {
        // A selected copy may still be in hand until the group commits.
        let copies = self
            .view
            .offers
            .iter()
            .filter(|o| o.id == a.id && o.pick_purpose == a.pick_purpose && !o.unselect)
            .count();
        DISCARD - self.hand_loss(a, copies)
    }

    /// During cleanup an extra operation may buy the last counter or
    /// click. Remove the duplicate discount only if losing that copy
    /// closes a funded score next turn. Assume the known position
    /// survives, without assigning a useful card to the mandatory draw.
    fn needed_for_next_score(&self, a: &Offer) -> bool {
        if !self.shared_hard_policy()
            || a.pick_purpose != Some(PickPurpose::Discard)
            || self.clicks != 0
            || !self.view.active.is_corp()
            || self.view.corp.deck <= 0
            || !printed(a).is_some_and(|p| p.kind == Kind::Operation)
            || !(score::placement(a)
                || rules(a)
                    .and_then(|d| self.operation_clicks(d))
                    .is_some_and(|n| n > 1))
        {
            return false;
        }
        let held: Vec<_> = self
            .hand
            .iter()
            .filter(|p| {
                self.view.offers.iter().any(|o| {
                    o.card.as_ref() == Some(&p.uid)
                        && o.pick_purpose == a.pick_purpose
                        && !o.unselect
                })
            })
            .cloned()
            .collect();
        // Either discard removes a card before the mandatory draw.
        // Keep the same hand size so costs that trash HQ alone cannot
        // make a redundant operation look necessary.
        let mut reduced = held.clone();
        let Some(copy) = reduced.iter_mut().find(|p| Some(&p.uid) == a.card.as_ref()) else {
            return false;
        };
        *copy = Seen::default();
        let next = Seat {
            hand: &held,
            clicks: 3,
            credits: self.corp_window_at(self.credits, 3, 1).bank(0),
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let fewer = Seat {
            hand: &reduced,
            estimates: Default::default(),
            new_server: Server::default(),
            ..next
        };
        fewer.acceleration_value(&next, None) > 0
    }

    pub(crate) fn sabotage_rank(&self, a: &Offer, loss: &Sabotage) -> i64 {
        match loss {
            Sabotage::PickHq(_) => self.discard_from_hq(a),
            Sabotage::FinishFromRd { terms, picked } => {
                let available = self.view.offers.iter().filter(|o| {
                    matches!(
                        o.interaction,
                        Some(Interaction::Sabotage(Sabotage::PickHq(_)))
                    )
                });
                self.finish_loss(available.collect(), *terms, picked)
            }
        }
    }

    /// Compare committing the whole remaining R&D prefix now with taking
    /// one or more losses in HQ. Price the cheapest next discard again
    /// after each pick, so losing one duplicate protects its surviving copy.
    fn finish_loss(&self, mut available: Vec<&Offer>, terms: Losses, picked: &[String]) -> i64 {
        let mut removed: Vec<_> = picked.iter().map(String::as_str).collect();
        let mut price = 0;
        let mut all_rd = 0;
        let mut first = 0;
        let mut alternative = i64::MAX;
        let reserve = self.scoring_draws();
        let open = self.view.run.as_ref().is_some_and(|r| r.server == "hq")
            || !self.guard(self.server("hq"), self.credits).stop;
        let archives = !self.guard(self.server("archives"), self.credits).stop;
        let width = self.installed_accesses("hq") as usize;
        for taken in 0..=terms.remaining.min(available.len()) {
            let rd = terms.remaining - taken;
            let left = self.view.corp.deck - rd as i64;
            let mut total = price + 6 * rd as i64;
            // An empty R&D loses at the next mandatory draw. Short of
            // that, reserve the draws still needed for a scoring line.
            if left == 0 {
                total += MISSED_DRAW;
            }
            if left < reserve {
                total += 90 * (reserve - left);
            }
            if open {
                let exposed = self.hq_risk_without(&removed, width);
                total += risk(exposed.points, exposed.win);
            }
            if archives {
                total += self.archive_loss(&removed, rd);
            }
            if self.exposes_top(rd) {
                total += 250;
            }
            if taken == 0 {
                all_rd = total;
            } else {
                alternative = alternative.min(total);
            }
            if rd == 0 || available.is_empty() {
                break;
            }
            let (index, value) = available
                .iter()
                .enumerate()
                .map(|(i, card)| {
                    let copies = available.iter().filter(|p| p.id == card.id).count();
                    (i, self.hand_loss(card, copies))
                })
                .min_by_key(|&(_, cost)| cost)
                .unwrap();
            if taken == 0 {
                first = value;
            }
            // A discard above hand size can replace a cleanup discard.
            // Emptying a short hand instead gives up the next turn's options.
            price += if available.len() as i64 > self.view.corp.limit {
                value.min(10)
            } else {
                value + 10 * (3 - available.len() as i64).max(0)
            };
            if let Some(card) = available.remove(index).card.as_deref() {
                removed.push(card);
            }
        }
        // Express the advantage relative to the best first HQ selection.
        // The other offers remain ranked identically to a forced discard.
        DISCARD - first
            + alternative
                .saturating_sub(all_rd)
                .clamp(-MISSED_DRAW, MISSED_DRAW)
    }

    fn archive_loss(&self, removed: &[&str], rd: usize) -> i64 {
        let runner = &self.view.runner;
        let mut known = self
            .view
            .corp
            .discard
            .iter()
            .chain(
                self.hand
                    .iter()
                    .filter(|p| removed.contains(&p.uid.as_str())),
            )
            .filter_map(|p| prize(p.id?, true))
            .collect::<Vec<_>>();
        let need = (runner.goal - runner.points).max(1) as usize;
        let slots = self.recovery_slots(rd);
        let mut draws = rd;
        for &id in self.memory.knowledge.depths().iter().take(rd).flatten() {
            draws -= 1;
            known.extend(prize(id, true));
        }
        let (points, win) = if draws == 0 {
            exposure::remaining(&known, &[], 0, 0, slots, need)
        } else if let Some((size, prizes)) = self.unseen_prizes(|id| prize(id, true)) {
            exposure::remaining(&known, &prizes, size, draws, slots, need)
        } else {
            // Missing registration. Apply the same recovery plan in every
            // outcome of the independent two-point-agenda prior.
            let mut expected = (0., 0.);
            for k in 0..=draws {
                let mass = combinations(draws, k)
                    * 0.2_f64.powi(k as i32)
                    * 0.8_f64.powi((draws - k) as i32);
                let (value, chance) = exposure::remaining(&known, &[], 0, 0, slots, need);
                expected.0 += mass * value;
                expected.1 += mass * chance;
                known.push(2);
            }
            expected
        };
        risk(points, win)
    }

    /// Immediate responses only. Each installed copy can be activated
    /// once. Rez costs and mandatory draws compete for the same budget.
    pub(super) fn recovery_slots(&self, mill: usize) -> usize {
        let deck = (self.view.corp.deck.max(0) as usize).saturating_sub(mill);
        let mut plans = std::collections::BTreeMap::new();
        for source in self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter_map(|p| p.archive_recovery.as_ref())
        {
            let cost = i64::from(source.rez);
            let added = usize::from(source.slots);
            // Extend only plans made from the previous physical copies.
            if cost > self.credits || source.draws > deck {
                continue;
            }
            let mut next = plans.clone();
            for ((paid, drawn), count) in plans.into_iter().chain([((0, 0), 0)]) {
                let budget = (paid + cost, drawn + source.draws);
                if budget.0 <= self.credits && budget.1 <= deck {
                    let value = next.entry(budget).or_insert(0);
                    *value = (*value).max(count + added);
                }
            }
            plans = next;
        }
        plans.into_values().max().unwrap_or(0)
    }
}

fn risk(points: f64, win: f64) -> i64 {
    (50. * points + 250. * win).round() as i64
}

#[cfg(test)]
mod tests;
