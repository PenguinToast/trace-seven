//! Search short itineraries ending in a known win. Only the next offered
//! click is taken. A rez, new reveal or changed price starts a fresh search.
use super::*;
use trace7_rules::cards::{Event, Subroutine, effects};

#[cfg(test)]
mod tests;
mod trace;

pub(super) struct Itinerary<'a> {
    pub(super) first: usize,
    target: &'a str,
    visits: u8,
    clicks: i64,
}

/// Price a prefix of one run. Only bank credits survive the exit. The
/// high-water mark keeps later payouts from paying an earlier launch fee.
#[derive(Clone, Copy)]
struct Passage {
    action: usize,
    required: Spend,
    debit: i64,
    temporary: i64,
}

impl Passage {
    fn launch(action: usize, offer: &Offer, temporary: i64) -> Self {
        let required = Spend {
            credits: cost(offer),
            clicks: offer.click_cost.max(1),
            cards: 0,
        };
        Self {
            action,
            required,
            debit: required.credits,
            temporary,
        }
    }

    fn pay(&mut self, fee: Spend) {
        let expiring = fee.credits.min(self.temporary);
        self.temporary -= expiring;
        self.debit += fee.credits - expiring;
        self.required.credits = self.required.credits.max(self.debit);
        self.required.cards += fee.cards;
        self.required.clicks += fee.clicks;
    }

    fn before(self, next: Spend) -> Spend {
        Spend {
            credits: self.required.credits.max(next.credits + self.debit),
            clicks: self.required.clicks + next.clicks,
            cards: self.required.cards + next.cards,
        }
    }
}

fn payout(p: &Seen, event: Event) -> i64 {
    routes::gain_on(p.id.filter(|_| !p.suppressed), event)
}

impl Seat<'_> {
    fn pass_layer(&self, site: &Server, trip: &mut Passage, ice: &Seen) -> Option<()> {
        if !ice.rezzed
            || ice
                .print()
                .is_none_or(|id| effects(id, Event::Encountered).next().is_some())
        {
            return None;
        }
        let mut fee = self.cross_layer(ice, None, true)?;
        fee.credits += tolls::passing(site);
        trip.pay(fee);
        trip.debit -= ice
            .hosted
            .iter()
            .map(|p| payout(p, Event::HostPassed))
            .sum::<i64>();
        Some(())
    }

    fn funding_trips(&self) -> Vec<Passage> {
        let (jack, damage) = self.jack_effects();
        let mut trips = Vec::new();
        for (action, a) in self.view.offers.iter().enumerate() {
            if a.kind != OfferKind::Run || a.early_answer {
                continue;
            }
            let Some(server) = a.server.as_deref() else {
                continue;
            };
            let mut trip = Passage::launch(action, a, self.view.corp.bad_pub);
            for ice in self.server(server).ice.iter().rev() {
                if self
                    .pass_layer(self.server(server), &mut trip, ice)
                    .is_none()
                {
                    break;
                }
                let mut exit = trip;
                exit.debit -= jack;
                exit.required.cards += damage;
                if exit.debit < 0 {
                    trips.push(exit);
                }
            }
        }
        trips
    }

    // Price only a stop whose rez does not also destroy cards, damage the
    // Runner, or otherwise change the answer. Every affordable identity of
    // the hidden layer must fit. Never use the actual face-down card.
    fn stop_price(&self, ice: &Seen, possible: &List) -> Option<i64> {
        let mut minimum = None;
        for id in ice
            .print()
            .into_iter()
            .chain(possible.keys().copied().filter(|_| ice.print().is_none()))
        {
            let price = ice.rez_cost.unwrap_or(i64::from(id.card().cost?));
            if price <= self.view.corp.credits {
                let d = definition(id)?;
                if !d.triggers.is_empty()
                    || d.ice?.subs.iter().any(|s| !matches!(s, Subroutine::EndRun))
                {
                    return None;
                }
            }
            minimum = Some(price.min(minimum.unwrap_or(price)));
        }
        minimum
    }

    fn probe(&self, run: &Run<'_>, possible: &List) -> Option<(Passage, i64)> {
        let (wall, outer) = run.server.ice.split_first()?;
        if wall.rezzed || site_tolls(run.server).next().is_some() {
            return None;
        }
        let price = self.stop_price(wall, possible)?;
        let mut trip = Passage::launch(
            run.action,
            &self.view.offers[run.action],
            self.view.corp.bad_pub,
        );
        for ice in outer.iter().rev() {
            self.pass_layer(run.server, &mut trip, ice)?;
        }
        Some((trip, price))
    }

    pub(super) fn sequence<'a>(&self, runs: &[Run<'a>], need: i64) -> Option<Itinerary<'a>> {
        self.opponent?;
        if self.clicks < 2 {
            return None;
        }
        let mut best: Option<Itinerary<'a>> = None;
        let mut consider = |action, spend, target: &'a str, visits| {
            if let Some((clicks, first)) = self.setup(action, spend, None)
                && best.as_ref().is_none_or(|old| {
                    (clicks, visits, target) < (old.clicks, old.visits, old.target)
                })
            {
                best = Some(Itinerary {
                    first,
                    target,
                    visits,
                    clicks,
                });
            }
        };
        let goals = || runs.iter().filter(|r| r.prize.points >= need);
        let mut trips = None;
        let mut pool = None;
        for goal in goals() {
            let target = goal.server.id.as_str();
            if let Some(finish) = self.route_cost(goal, None, true) {
                // The reference policy bounds the search at three visits.
                let trips = trips.get_or_insert_with(|| self.funding_trips());
                for &last in trips.iter() {
                    let tail = last.before(finish);
                    consider(last.action, tail, target, 2);
                    if tail.clicks < self.clicks {
                        for &first in trips.iter() {
                            consider(first.action, first.before(tail), target, 3);
                        }
                    }
                }
                continue;
            }
            let pool = pool.get_or_insert_with(|| self.available_guards());
            let Some((mut final_run, guard)) = self.probe(goal, pool) else {
                continue;
            };
            final_run.pay(goal.prize.spend);
            if guard > self.view.corp.credits {
                consider(goal.action, final_run.required, target, 1);
                continue;
            }
            for first in goals().filter(|r| r.server.id != target) {
                let Some((probe, price)) = self.probe(first, pool) else {
                    continue;
                };
                if price > self.view.corp.credits || price + guard <= self.view.corp.credits {
                    continue;
                }
                // Declining concedes this agenda. Rezzing leaves too little
                // for the next defense. Both replies must be winning.
                let mut pass = probe;
                pass.pay(first.prize.spend);
                let stop = probe.before(final_run.required);
                consider(
                    first.action,
                    Spend {
                        credits: stop.credits.max(pass.required.credits),
                        cards: stop.cards.max(pass.required.cards),
                        clicks: stop.clicks.max(pass.required.clicks),
                    },
                    target,
                    2,
                );
            }
        }
        best.or_else(|| {
            goals()
                .filter_map(|r| {
                    let (first, visits) = self.charging_visits(r.server, r.prize.spend)?;
                    Some(Itinerary {
                        first,
                        visits,
                        target: &r.server.id,
                        clicks: i64::from(visits),
                    })
                })
                .min_by_key(|line| (line.clicks, line.visits))
        })
    }
}
