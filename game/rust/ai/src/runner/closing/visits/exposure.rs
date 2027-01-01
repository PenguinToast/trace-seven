//! A blind attack can survive the access yet lose to the reply. Compare
//! the surviving budget with the option to decline a voluntary payment.
//! Price just the first card so a wide breach never sums independent
//! worst cases. The live choice still uses the actual menu and balances.
use super::*;
use crate::runner::access::{Breach, Funding, Outcome};
use crate::runner::alternatives::Arrival;

impl Seat<'_> {
    pub(in crate::runner) fn blind_exposure(&self, visit: &Arrival) -> Option<f64> {
        let name = visit.site.as_str();
        let quota = visit.access?;
        if !matches!(name, "rd" | "hq") {
            return None;
        }
        let r = &self.view.runner;
        let site = self.server(name);
        let place = AccessSite::pile(name);
        if !site.root_slots().is_empty()
            || name == "rd" && self.memory.knowledge.top().is_some()
            || self.flatline_blocked()
            || !self.opponent?.keys().any(|&id| {
                definition(id).is_some_and(|d| {
                    d.ambush(place).is_some()
                        || id.card().kind == Kind::Agenda && crate::prizes::steal_cards(d) > 0
                })
            })
            || self.access_width(name == "rd", quota, visit.source) < 1
        {
            return None;
        }
        let w = visit.wallet;
        let funds = Funding {
            cash: w.cash,
            temporary: visit.temporary,
            cards: w.grip,
            ..Default::default()
        };
        let before = Breach::start(self, funds, w.clicks);
        let mut estimates = Vec::new();
        let mut risk = |grip: i64, clicks: i64, bank: i64, cash: i64| {
            let key = (grip, clicks, bank, cash);
            if let Some((_, value)) = estimates.iter().find(|(held, _)| *held == key) {
                return *value;
            }
            let p =
                self.recovery_risk(grip, cash, clicks + visit.refund, visit.drawn, |s, hand| {
                    s.reply_chance(hand, bank)
                });
            estimates.push((key, p));
            p
        };
        // The route already paid for exposure before this access.
        let base = risk(w.grip, w.clicks, w.corp, w.cash);
        if base >= 1. {
            return None;
        }
        let mut repair = Vec::new();
        let mut lost = 0.;
        for sample in self.access_samples(name, 1)? {
            let id = sample.cards.first()?.print;
            let d = definition(id)?;
            let (hits, price) = d
                .ambush(place)
                .and_then(|a| {
                    a.affordable_damage(w.corp, 0)
                        .map(|n| (n - self.access_shield(a.kind(), n), i64::from(a.cost)))
                })
                .unwrap_or_default();
            if hits > w.grip {
                lost += WIN * sample.probability;
                continue;
            }
            let agenda = id.card().kind == Kind::Agenda;
            if !agenda && hits == 0 {
                continue;
            }
            let bank = w.corp - price;
            // A surviving hit can still leave us short of a future
            // steal. Recovery and immediate danger describe the same
            // missing cards. A paid steal already prices its own cost.
            let shortfall = match repair.iter().find(|(count, _)| *count == hits) {
                Some((_, value)) => *value,
                None => {
                    let value = self.lost_preparation(w.grip, hits);
                    repair.push((hits, value));
                    value
                }
            };
            let leave = ((risk(w.grip - hits, w.clicks, bank, w.cash) - base) * WIN).max(shortfall);
            let mut cost = leave;
            if agenda && let Some((spend, points, stake)) = self.priced_stake(site, id) {
                let face = Seen {
                    id: Some(id),
                    ..Default::default()
                };
                let mut b = before;
                let optional =
                    spend.credits > 0 || spend.clicks > 0 || crate::prizes::steal_cards(d) > 0;
                // Forgo the award and leave the points in Corp hands.
                // A mandatory theft has no such way to avoid the reply.
                let forgone = stake + points as f64;
                cost = match b.visit(self, site, &face, false) {
                    Some(Outcome::Steal) if b.points >= r.goal => 0.,
                    Some(Outcome::Steal) => {
                        let hit = (risk(b.funds.cards, b.clicks, bank, b.funds.cash) - base)
                            .max(0.)
                            * WIN;
                        if optional {
                            hit.min(leave + forgone)
                        } else {
                            hit
                        }
                    }
                    Some(Outcome::Leave) if spend.cards > 0 => leave + forgone,
                    // A prevention or uncertain damage-triggered draw
                    // does not establish a fatal or a funded theft.
                    _ => leave,
                };
            }
            lost += cost * sample.probability;
        }
        Some(lost)
    }
}
