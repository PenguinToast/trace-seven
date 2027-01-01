//! A Corp bid high enough to deny a known steal can leave a second
//! scoring remote undefended. Quote both continuations from the same
//! bank and hand. Recheck the second route on the actual access menu.
use super::*;
use crate::runner::access::{Breach, Funding};
use horizon::layers::defense;

impl Seat<'_> {
    /// Bound every hidden stop, including a remembered copy, against
    /// remaining cash. Unsupported replies cannot certify a win.
    pub(in crate::runner::planning) fn open_after_bid(
        &self,
        site: &Server,
        bank: i64,
        pool: &List,
    ) -> bool {
        if site.ice.is_empty()
            || site_tolls(site).next().is_some()
            || !site.root_contents().all(agenda)
        {
            return false;
        }
        site.ice.iter().all(|p| {
            if p.rezzed {
                return false;
            }
            let affordable = |id| defense::fee(&horizon::possible_layer(p, id, &site.id)) <= bank;
            if let Some(id) = p.print() {
                !affordable(id)
            } else {
                !pool.is_empty() && !pool.keys().copied().any(affordable)
            }
        })
    }

    /// Compare the largest tie that still pays for the first steal with
    /// the cheapest Corp win. All larger Corp bids leave less rez money.
    pub(in crate::runner) fn trace_detour(&self) -> Option<(usize, &str)> {
        self.opponent?;
        let need = self.view.runner.goal - self.view.runner.points;
        if self.clicks < 2 || need <= 0 {
            return None;
        }
        let runs = self.prize_runs();
        let goals = || runs.iter().filter(|run| run.prize.points >= need);
        for first in goals() {
            let Some((upgrade, base)) = access_trace::guard(first.server) else {
                continue;
            };
            let Some(trip) = self.return_crossing(first.server) else {
                continue;
            };
            let first_offer = &self.view.offers[first.action];
            let clicks = self.clicks - trip.clicks - (first_offer.click_cost - 1).max(0);
            let cards = self.hand.len() as i64 - trip.cards;
            let bank =
                self.credits - cost(first_offer) - (trip.credits - self.view.corp.bad_pub).max(0);
            if bank < 0 || clicks < 1 || cards < 0 {
                continue;
            }
            let funds = Funding {
                cash: bank + self.successful_run_income(&first.server.id),
                temporary: (self.view.corp.bad_pub - trip.credits).max(0),
                cards,
                ..Default::default()
            };
            let prize = first.prize.spend;
            let room = funds.cash + funds.temporary - prize.credits;
            if room < 0 || prize.cards > cards || prize.clicks > clicks {
                continue;
            }
            let contest = room + self.view.runner.link + self.trace_accounts()
                - base
                - self.corp_trace_accounts();
            if contest < 0 || contest >= self.view.corp.credits {
                continue;
            }
            let forced = Breach::start(self, funds, clicks).must_trash(self, upgrade, true);
            let after = if forced {
                self.purchase(upgrade, true, true, funds).unwrap_or(funds)
            } else {
                funds
            };
            let left = self.view.corp.credits - contest - 1;
            let pool = self.available_guards();
            for next in goals().filter(|next| next.server.id != first.server.id) {
                let offer = &self.view.offers[next.action];
                let cost_to_enter = cost(offer);
                let spend = next.prize.spend;
                if after.cash >= cost_to_enter
                    && clicks >= offer.click_cost.max(1) + spend.clicks
                    && after.cards >= spend.cards
                    && after.cash - cost_to_enter
                        + self.view.corp.bad_pub
                        + self.successful_run_income(&next.server.id)
                        >= spend.credits
                    && self.open_after_bid(next.server, left, &pool)
                {
                    return Some((first.action, next.server.id.as_str()));
                }
            }
        }
        None
    }

    pub(crate) fn reserve_second_steal(&self, site: &Server, source: &Seen, price: i64) -> bool {
        if self.clicks < 1
            || price == 0
            || self.opponent.is_none()
            || self.view.run.is_none()
            || access_trace::guard(site).is_none_or(|(p, _)| p.uid != source.uid)
        {
            return false;
        }
        let need = self.view.runner.goal - self.view.runner.points;
        let bank = self.credits + self.view.corp.bad_pub;
        let pool = self.available_guards();
        self.view
            .servers
            .iter()
            .filter(|s| s.id != site.id)
            .any(|s| {
                let cash = bank + self.successful_run_income(&s.id);
                let prize = self.prize(s);
                prize.points >= need
                    && prize.spend.clicks < self.clicks
                    && prize.spend.cards <= self.hand.len() as i64
                    && cash - price < prize.spend.credits
                    && cash >= prize.spend.credits
                    && self.open_after_bid(s, self.view.corp.credits, &pool)
            })
    }
}
