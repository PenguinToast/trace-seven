//! Compare buying equipment with funding the purchase first.
use super::*;

impl Seat<'_> {
    /// A held transaction can fund the equipment, while buying that
    /// equipment first can put the transaction out of reach. Price
    /// the entire line, including the time and card spent raising cash.
    pub(in crate::runner) fn finance_install(
        &self,
        index: usize,
        baseline: f64,
        plans: &mut preparation::Proposals,
    ) {
        use crate::plans::budget::Budget;
        let a = &self.view.offers[index];
        if self.opponent.is_none()
            || self.clicks < 2
            || a.kind != "play"
            || a.secondary
            || a.early_answer
            || a.play_warning
            || baseline <= 0.
        {
            return;
        }
        let Some(p) = a.id else { return };
        let card = p.card();
        if !matches!(card.kind, Kind::Program | Kind::Hardware | Kind::Resource)
            || card.has_subtype("priority")
            || self.needs_release(a, card)
            || rules(a).is_none_or(|d| d.has_play_restrictions())
            || !self.hand.iter().any(|c| a.card.as_ref() == Some(&c.uid))
        {
            return;
        }
        let price = self.install_debit(a, p);
        if price <= 0 {
            return;
        }
        let budget = Budget::new(self.credits, self.clicks);
        let mut quoted = Vec::new();
        for c in self.hand {
            let Some(id) = c.id else { continue };
            if !matches!(rules(c).map(|d| d.play), Some([Effect::Gain(_)])) || quoted.contains(&id)
            {
                continue;
            }
            let play = self.view.offers.iter().position(|o| {
                o.kind == "play"
                    && o.card.as_ref() == Some(&c.uid)
                    && !o.early_answer
                    && !o.secondary
                    && !o.play_warning
            });
            let e = match play {
                Some(i) => economy::Income::from_offer(self, &self.view.offers[i]),
                None => economy::Income::from_print(id, None),
            };
            let Some(e) = e else { continue };
            // One event and one installation. Their dedicated
            // accounts are disjoint. Mixed-use funds stay unspent.
            let fee = e.cost - self.event_payment(id, e.cost);
            if e.draw != 0 || e.credits - e.cost <= e.clicks + 1 || self.credits - price >= fee {
                continue;
            }
            let (first, start) = if let Some(i) = play {
                (i, budget)
            } else {
                // One legal wage before an otherwise unrestricted play.
                if id.card().has_subtype("priority") || fee != self.credits + 1 {
                    continue;
                }
                let Some(i) = self.view.offers.iter().position(|o| {
                    o.kind == "credit"
                        && !o.early_answer
                        && self.step(o).is_some_and(|s| s.income == 1)
                }) else {
                    continue;
                };
                let Some(start) = budget.pay(action_clicks(&self.view.offers[i]), 0) else {
                    continue;
                };
                (i, start.gain(1))
            };
            let Some(bank) = start.pay(e.clicks, fee).map(|b| b.gain(e.credits)) else {
                continue;
            };
            if bank.pay(action_clicks(a), price).is_none() {
                continue;
            }
            quoted.push(id);
            let value = self.after_prefix(index, baseline, None, true, Some((&c.uid, &bank)));
            plans.retain(preparation::Proposal {
                first,
                value,
                parameter: None,
            });
        }
    }
}
