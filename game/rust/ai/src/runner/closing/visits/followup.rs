//! Value only the branches that can expose another card. The next real
//! decision always prices the revealed position again.
use super::*;

impl Seat<'_> {
    /// Translate the offset twentieths of the paid access menu to the
    /// same scale as itinerary payoffs. Leaving the card is worth 0.7.
    pub(super) fn trash_offer_value(
        &self,
        value: i64,
        paid: i64,
        cash: i64,
        denial: f64,
    ) -> Option<f64> {
        let reward = (self.denial_score(value, paid, cash, denial) - 61) as f64 / 20.;
        (paid <= cash && reward > 0.7).then_some(reward)
    }

    pub(super) fn exposed_asset<'a>(&self, site: &'a Server) -> Option<&'a Seen> {
        let [asset] = site.root.as_slice() else {
            return None;
        };
        if !site.id.starts_with("remote")
            || !site.ice.is_empty()
            || !asset.rezzed
            || !asset.hosted.is_empty()
            || printed(asset)?.kind != Kind::Asset
            || self.known_access_damage(site) > 0
        {
            return None;
        }
        Some(asset)
    }

    /// The menu has already chosen to contest this exposed asset. Compare
    /// reaching the very same access with a one-shot credit event. A paid
    /// event uses one grip card; only the unused bank survives a miss.
    pub(in crate::runner) fn fund_trash_run(&self, basic: &Offer) -> Option<usize> {
        self.opponent?;
        if basic.kind != OfferKind::Run || self.hand.is_empty() {
            return None;
        }
        let site = self.server(basic.server.as_deref()?);
        let asset = self.exposed_asset(site)?;
        let price = self.trash_price(asset, asset.print()?, true)?;
        let fee =
            (price - self.trash_credits(asset.print()?, true) - self.view.corp.bad_pub).max(0);
        let value = self.trash_value(asset, true);
        if value == 0 || fee == 0 {
            return None;
        }
        // Ordinary economy assets alone don't start a tactical search.
        // Compare alternate payments when a win is in reach or this
        // exposed prize itself is a priority target.
        let denial = self.remote_denial(site, asset);
        let ordinary = self.remaining_bank_value(asset).is_some()
            && !rules(asset).is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::TrashPriority)));
        if (ordinary || value < 7 * 20) && denial == 0. && !near_win(&self.view.runner, 3) {
            return None;
        }
        let score = |offer: &Offer, temporary: i64, event: bool| {
            let credit = cost(offer);
            let cash = self.credits - credit;
            let paid = (fee - temporary).max(0);
            let reward = self.trash_offer_value(value, paid, cash, denial)?;
            let spent = Spend {
                clicks: offer.click_cost.max(1),
                credits: credit + paid,
                cards: i64::from(event),
            };
            // A lone exposed asset cannot end play on points. Pay the
            // same printed exit cost as the original route comparison.
            let grip = self.hand.len() as i64 - spent.cards + self.access_cover(&site.id, 0);
            let hit = routes::exit_damage(offer.id).against(self, grip);
            (hit.cards <= grip)
                .then_some(reward - spent.sequence_cost(self, 1, false) - hit.price() as f64 / 100.)
        };
        let mut best = score(basic, 0, false).unwrap_or_default();
        let mut result = None;
        for (i, event) in self.view.offers.iter().enumerate() {
            if event.kind != OfferKind::Play
                || event.early_answer
                || event.secondary
                || event.play_warning
                || !event.run_targets.contains(&site.id)
            {
                continue;
            }
            let Some(d) = rules(event) else { continue };
            let Some(run) = d.play_runs().standalone() else {
                continue;
            };
            if run.credits <= 0
                || run.success_server.is_some()
                || d.run_notes.instead.is_some()
                || !d.pay_extra.is_empty()
            {
                continue;
            }
            if let Some(quote) = score(event, i64::from(run.credits), true)
                && quote >= MIN_VALUE
                && quote > best
            {
                result = Some(i);
                best = quote;
            }
        }
        result
    }

    /// When a single breach covers all of HQ, repeating HQ cannot expose
    /// a second sample. Price an open remote first, with enough resources
    /// for the central even if the install is an ambush.
    pub(super) fn probe_before(&self, trip: &Trip<'_>, pilot_score: f64) -> Option<Line> {
        let Pile::Hq { size, .. } = trip.pile else {
            return None;
        };
        if size > trip.first {
            return None;
        }
        let v = self.view;
        let mut best = None;
        for (i, a) in v.offers.iter().enumerate() {
            if a.kind != OfferKind::Run || a.early_answer || a.secondary || a.play_warning {
                continue;
            }
            let Some(name) = a.server.as_deref().filter(|s| s.starts_with("remote")) else {
                continue;
            };
            let remote = self.server(name);
            let [root] = remote.root.as_slice() else {
                continue;
            };
            if !remote.ice.is_empty() || !self.unknown_prize(root) {
                continue;
            }
            let clicks = trip.pass.clicks + a.click_cost.max(1);
            // Preserve the pilot's setup while both visits can still fit.
            if clicks != self.clicks {
                continue;
            }
            let cash = self.credits - trip.pass.credits - cost(a);
            let grip = self.hand.len() as i64 - trip.pass.cards;
            if cash < 0 || grip < 0 || self.ambush_shortfall(remote, grip) {
                continue;
            }
            let Some(forecast) = self.remote_forecast(remote) else {
                continue;
            };
            let Some(pool) = self.prize_pool(trip.site, cash, 0, grip) else {
                continue;
            };
            let Some(open) = self.prize_pool(
                remote,
                self.credits - cost(a),
                self.clicks - a.click_cost.max(1),
                self.hand.len() as i64,
            ) else {
                continue;
            };
            let hit = forecast.agenda * open.hidden_win_share;
            if hit <= 0. || pool.slots <= 1 || pool.wins == 0 {
                continue;
            }
            // Conditional on missing in the root, that copy is no longer
            // a candidate for an HQ slot. Don't reserve it a second time.
            let later = trip
                .pile
                .hit(pool.slots - 1, pool.wins.min(pool.slots - 1), trip.first);
            let spent = Spend {
                clicks,
                credits: self.credits - cash,
                cards: trip.pass.cards,
            }
            .sequence_cost(self, 2, false);
            let value =
                hit * (WIN - 0.25) + (1. - hit) * (later * (WIN - 0.5) - (1. - later) * spent);
            if value >= MIN_VALUE
                && value > pilot_score + 0.25
                && best.is_none_or(|l: Line| l.value < value)
            {
                best = Some(Line {
                    first: i,
                    visits: 2,
                    value,
                    shorter: None,
                })
            }
        }
        best
    }

    /// R&D is ordered. A second single access can see a fresh top only
    /// in branches that paid to remove the first one. Charge permanent
    /// credits across both approaches and use the observed list only.
    pub(super) fn repeat_rd(
        &self,
        trip: &Trip<'_>,
        prep: Preparation,
        first_value: f64,
    ) -> Option<Line> {
        if prep.extra > 0 || !matches!(trip.pile, Pile::Rd { seen: 0 })
            || trip.first != 1
            || self.view.corp.deck < 2
            // Keep ordinary setup for after the first access. Spend a
            // click now only for an efficient payout or a required fee.
            || prep.clicks>0 && prep.cash<=prep.clicks && self.credits>=trip.pass.credits
        {
            return None;
        }
        let route = self.sample_route(trip.site, prep.spent());
        let mut opening = self.opening_budget();
        opening.funds.cash += prep.cash;
        opening.funds.cards += prep.grip;
        opening.clicks -= prep.clicks;
        let first = opening.approach(trip.pass, route.as_ref())?;
        let prizes = |b: Breach| {
            self.prize_pool(
                trip.site,
                b.funds.cash + b.funds.temporary,
                b.clicks,
                b.funds.cards,
            )
        };
        let pool = prizes(first.return_sample(trip.pass, route.as_ref())?)?;
        if pool.slots < 2 || pool.wins == 0 {
            return None;
        }
        let before = Spend {
            clicks: self.clicks - first.clicks,
            credits: self.credits - first.funds.cash,
            cards: self.hand.len() as i64 - first.funds.cards,
        }
        .sequence_cost(self, 1, false);
        let mut gain = 0.;
        for &id in self.opponent?.keys() {
            let Some(price) = self.pile_trash_price(id) else {
                continue;
            };
            let count = usize::from(self.memory.knowledge.copies(self.opponent, id))
                .saturating_sub(
                    self.memory
                        .knowledge
                        .known_hq()
                        .filter(|&p| p == id)
                        .count(),
                );
            if count == 0 {
                continue;
            }
            let due = (price - self.trash_credits(id, false)).max(0);
            let paid = crate::accounts::run_charge(due, first.funds.temporary);
            if paid.pool > first.funds.cash {
                continue;
            }
            let card = Seen {
                id: Some(id),
                ..Default::default()
            };
            if self
                .trash_offer_value(
                    self.trash_value(&card, false),
                    paid.pool,
                    first.funds.cash,
                    0.,
                )
                .is_none()
            {
                continue;
            }
            let mut removed = first;
            let Some(funds) = self.purchase(&card, false, true, first.funds) else {
                continue;
            };
            removed.funds = funds;
            let Some(later) = removed.return_sample(trip.pass, route.as_ref()) else {
                continue;
            };
            let Some(mut remaining) = prizes(later) else {
                continue;
            };
            remaining.slots -= 1;
            let next = remaining.win(trip.pile, 1);
            let spent = Spend {
                clicks: self.clicks - later.clicks,
                credits: self.credits - later.funds.cash,
                cards: self.hand.len() as i64 - later.funds.cards,
            }
            .sequence_cost(self, 2, false);
            let incremental = next * (WIN - 0.5) - (1. - next) * spent + before;
            gain += count as f64 / pool.slots as f64 * incremental.max(0.);
        }
        (gain > 0.).then_some(Line {
            first: prep.first,
            visits: 2,
            value: first_value + gain,
            shorter: Some(first_value),
        })
    }
}
