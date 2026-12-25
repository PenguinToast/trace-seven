//! A steal that falls short of the goal may still put the next agenda
//! within reach. Value that branch with its own remaining grip and bank.
//! An HQ miss can recur. R&D offers a fresh sample only after removal.
use super::*;
use crate::runner::access::{Breach, Funding, Outcome};

pub(super) struct Quote<'a> {
    pool: Breaches<'a>,
    direct: f64,
    with_return: f64,
}

struct Breaches<'a> {
    samples: Vec<access::Row>,
    site: &'a Server,
    pass: Spend,
    stock: Pool,
}

impl Breaches<'_> {
    fn approach(&self, mut before: Breach) -> Option<Breach> {
        before.clicks -= self.pass.clicks;
        before.funds.cash -= self.pass.credits;
        before.funds.cards -= self.pass.cards;
        (before.clicks >= 0 && before.funds.cash >= 0 && before.funds.cards >= 0).then_some(before)
    }

    fn price(&self, seat: &Seat<'_>, b: Breach, visits: usize, incentive: f64) -> f64 {
        let r = &seat.view.runner;
        if b.points >= r.goal {
            return WIN - 0.25 * visits as f64;
        }
        let gain = b.points - r.points;
        let stake = if gain > 0 {
            13. + gain as f64
        } else {
            incentive
        };
        let cost = Spend {
            credits: seat.credits - b.funds.cash,
            clicks: seat.clicks - b.clicks,
            cards: seat.hand.len() as i64 - b.funds.cards,
        };
        stake - cost.sequence_cost(seat, visits, false)
    }

    fn second(&self, seat: &Seat<'_>, prior: Breach, first: PrintId, left: bool) -> Option<f64> {
        let repeat = match self.site.id.as_str() {
            "rd" if left || seat.view.corp.deck < 2 => return None,
            "hq" if seat.view.corp.hand_size < 2 => return None,
            "hq" if left => 1. / seat.view.corp.hand_size as f64,
            _ => 0.,
        };
        let next = self.approach(prior)?;
        let miss = self.price(seat, next, 2, 0.);
        // The public read changes *where* a prize is likely to be.
        // Removing a print changes its physical count, not the odds.
        let hit = usize::from(first.card().kind == Kind::Agenda);
        let remaining = self.stock.agendas.checked_sub(hit)?;
        if remaining == 0 {
            return Some(miss);
        }
        let agenda = access::next_hit(
            self.stock.placement,
            self.stock.pile_odds,
            [hit, 1 - hit],
            remaining,
            (self.stock.slots - 1).checked_sub(remaining)?,
        )?;
        let mut value = miss;
        for sample in &self.samples {
            let id = sample.cards.first()?.print;
            if id.card().kind != Kind::Agenda {
                continue;
            }
            let count = seat
                .memory
                .knowledge
                .unlocated(seat.opponent?, id)?
                .checked_sub(usize::from(id == first))?;
            if count == 0 {
                continue;
            }
            let chance = (1. - repeat) * agenda * count as f64 / remaining as f64;
            let mut after = next;
            after.visit(
                seat,
                self.site,
                &Seen {
                    id: Some(id),
                    ..Default::default()
                },
                false,
            )?;
            value += chance * (self.price(seat, after, 2, 0.) - miss);
        }
        Some(value)
    }

    fn estimate(&self, seat: &Seat<'_>, start: Breach, prep: Option<f64>) -> Option<(f64, f64)> {
        let budget = self.approach(start)?;
        let mut direct = 0.;
        let mut total = 0.;
        for sample in &self.samples {
            let print = sample.cards.first()?.print;
            let card = Seen {
                id: Some(print),
                ..Default::default()
            };
            let mut settled = budget;
            let out = settled.visit(seat, self.site, &card, false)?;
            if settled.points > seat.view.runner.points
                && settled.points < seat.view.runner.goal
                && !seat.can_recover(
                    settled.funds.cards,
                    settled.funds.cash,
                    settled.clicks,
                    seat.view.runner.deck,
                    settled.points.max(seat.view.corp.points),
                    false,
                )
            {
                return None;
            }
            let value = self.price(
                seat,
                settled,
                if prep.is_some() { 2 } else { 1 },
                prep.unwrap_or(0.),
            );
            direct += sample.probability * value;
            // Choose whether to return after learning this particular card.
            // A win, an unaffordable second entry or a retained top ends it.
            let again = if prep.is_none() && settled.points < seat.view.runner.goal {
                self.second(seat, settled, print, out == Outcome::Leave)
            } else {
                None
            };
            total += sample.probability * again.map_or(value, |n| n.max(value));
        }
        Some((direct, total))
    }
}

impl Seat<'_> {
    /// A known breach can put a second server in winning range even
    /// when no single agenda would do so from the starting score. Keep
    /// only a conditional intention. The next menu checks the actual
    /// score and reprices every route from the resources left over.
    pub(super) fn follow_known_rd(&self, pilot: usize) -> Option<Proposal> {
        let v = self.view;
        let selected = &v.offers[pilot];
        if self.clicks < 2 || selected.kind != "run" || selected.server.as_deref() != Some("rd") {
            return None;
        }
        self.memory.knowledge.top()?;
        let site = self.server("rd");
        let pass = self.repeat_cost(site, pilot)?;
        let mut budget = self.opening_budget();
        budget.funds.cash -= pass.credits;
        budget.funds.cards -= pass.cards;
        budget.clicks -= pass.clicks;
        if budget.funds.cash < 0 || budget.funds.cards < 0 || budget.clicks <= 0 {
            return None;
        }
        let width = self.access_width(true, Access::None, None);
        for id in self.memory.knowledge.prefix().take(width as usize) {
            budget.visit(
                self,
                site,
                &Seen {
                    id: Some(id),
                    ..Default::default()
                },
                false,
            )?;
            if budget.points >= v.runner.goal {
                return None;
            }
        }
        (budget.clicks > 0 && budget.points + 3 >= v.runner.goal).then_some(Proposal {
            index: pilot,
            value: 0.,
            goal: VisitGoal::AfterSteal {
                points_before: v.runner.points,
            },
        })
    }

    fn opening_budget(&self) -> Breach {
        Breach::start(
            self,
            Funding {
                cash: self.credits,
                cards: self.hand.len() as i64,
                ..Default::default()
            },
            self.clicks,
        )
    }

    /// Remember a promising conditional return when passing priority.
    /// The first action window prices it again against the real offers.
    pub(crate) fn start_visit_goal(&self) -> Option<VisitGoal> {
        if self.view.active.is_corp()
            || self.view.offers.len() < 2
            || self.clicks < 2
            || !near_win(&self.view.runner, 3)
            || self.access_width(true, Access::None, None) != 1
        {
            return None;
        }
        let site = self.view.servers.iter().find(|s| s.id == "rd")?;
        let pass = self.return_crossing(site)?;
        let pool = self.progress_breaches(site, pass, false)?;
        let (one, both) = pool.estimate(self, self.opening_budget(), None)?;
        (both > one && both >= MIN_VALUE).then(|| self.memory.runs.plan(Central::Rd, 2))
    }

    fn progress_breaches<'a>(
        &self,
        site: &'a Server,
        pass: Spend,
        continuing: bool,
    ) -> Option<Breaches<'a>> {
        if !site.root.is_empty()
            || !self.can_repeat_layers(site, 2)
            || self.memory.knowledge.known_hq().next().is_some() && site.id == "hq"
            || self.memory.knowledge.prefix().next().is_some() && site.id == "rd"
        {
            return None;
        }
        let pool = self.eligible_prizes(site, None)?;
        if pool.slots < 2 || pool.wins == 0 {
            return None;
        }
        let samples = self.access_samples(&site.id, 1)?;
        // The aggregate winning-copy search is exact when every payable
        // agenda wins. Only split the distribution for mixed point values.
        if !continuing
            && !samples.iter().any(|s| {
                s.cards.first().is_some_and(|c| {
                    prize(c.print, false)
                        .is_some_and(|n| n > 0 && !near_win(&self.view.runner, n as i64))
                })
            })
        {
            return None;
        }
        Some(Breaches {
            samples,
            site,
            pass,
            stock: pool,
        })
    }

    pub(super) fn progress_quote<'a>(&self, trip: &Trip<'a>, warm: bool) -> Option<Quote<'a>> {
        if trip.first != 1 || trip.repeat != 1 {
            return None;
        }
        let pool = self.progress_breaches(
            trip.site,
            trip.pass,
            warm || trip.site.id == "rd" && self.clicks == trip.pass.clicks + 1,
        )?;
        let (direct, with_return) = pool.estimate(self, self.opening_budget(), None)?;
        Some(Quote {
            pool,
            direct,
            with_return,
        })
    }

    fn detour_value(&self, action: &Offer, pool: &Breaches<'_>) -> Option<f64> {
        if action.kind != "run" || action.early_answer || action.secondary || action.play_warning {
            return None;
        }
        let remote = self.server(action.server.as_deref()?);
        let asset = self.exposed_asset(remote)?;
        let mut before = self.opening_budget();
        before.clicks -= action.click_cost.max(1);
        before.funds.cash -= cost(action);
        before.funds.temporary = self.view.corp.bad_pub;
        let cash = before.funds.cash;
        if before.visit(self, remote, asset, true) != Some(Outcome::Trash) {
            return None;
        }
        before.funds.temporary = 0;
        let incentive = self.trash_offer_value(
            self.trash_value(asset, true),
            cash - before.funds.cash,
            cash,
            self.remote_denial(remote, asset),
        )?;
        Some(pool.estimate(self, before, Some(incentive))?.0)
    }

    pub(super) fn progress_plan(
        &self,
        quote: Quote<'_>,
        trip: &Trip<'_>,
        pilot: usize,
        warm: bool,
        refill: bool,
    ) -> Option<Line> {
        let Quote {
            pool,
            direct: one,
            with_return: both,
        } = quote;
        let selected = &self.view.offers[pilot];
        let pilot_score = self.menu_score(selected) as f64 / 100.;
        let mut result = if warm && one >= self.finish_floor(trip, pilot, warm) {
            Some(Line {
                first: trip.run,
                visits: 1,
                value: one,
                shorter: None,
            })
        } else {
            None
        };
        let slack = self.clicks - 2 * trip.pass.clicks;
        // An earlier income action can leave a spare click before both
        // entries. Reprice the pilot's defensive draw using only its size.
        // We will reconsider the route after seeing the actual cards.
        if warm && refill && slack >= selected.click_cost.max(1) {
            let mut start = self.opening_budget();
            start.clicks -= selected.click_cost.max(1);
            start.funds.cards += self.basic_cards(1);
            if let Some((shorter, value)) = pool.estimate(self, start, None)
                && value >= MIN_VALUE
                && value > shorter
            {
                return Some(Line {
                    first: pilot,
                    visits: 2,
                    value,
                    shorter: Some(shorter),
                });
            }
        }
        // If we can still fund both blind attacks after the preferred
        // setup, there is no reason to displace that first click. Reprice
        // the next action from the real draw or installation.
        let keep_setup = !warm
            && slack >= selected.click_cost.max(1)
            && self.credits - cost(selected) >= 2 * trip.pass.credits
            && matches!(selected.kind, "play" | "draw" | "run");
        if both > one
            && both >= MIN_VALUE
            && !keep_setup
            && (warm
                || pilot == trip.run
                || both > pilot_score + 0.25
                    && (selected.server.is_some()
                        || both - one
                            >= pilot_score
                                - self.menu_score(&self.view.offers[trip.run]) as f64 / 100.))
        {
            result = Some(Line {
                first: trip.run,
                visits: 2,
                value: both,
                shorter: Some(one),
            });
        }
        if self.clicks == trip.pass.clicks + 1 && one >= MIN_VALUE {
            for (i, a) in self.view.offers.iter().enumerate() {
                let Some(value) = self.detour_value(a, &pool) else {
                    continue;
                };
                if value > one
                    && (warm || value > pilot_score + 0.25)
                    && result.is_none_or(|l| value > l.value)
                {
                    result = Some(Line {
                        first: i,
                        visits: 2,
                        value,
                        shorter: Some(one),
                    });
                }
            }
        }
        result
    }
}
