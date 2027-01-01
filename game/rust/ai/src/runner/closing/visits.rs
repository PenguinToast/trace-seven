//! Bound a short sequence by public costs. Each actual movement is still a
//! fresh decision. In particular, accessing HQ twice can hit the same card.
use super::*;
use crate::runner::{
    access::{Breach, Funding},
    passage::Route,
};
use crate::runs::VisitGoal;
use planning::Spend;
use trace7_rules::cards::Central;

const WIN: f64 = 48.;
const MIN_VALUE: f64 = 6.;
const VISITS: usize = 3;
mod exposure;
mod followup;
mod fresh;
mod progress;

#[cfg(test)]
mod tests;

pub(crate) struct Proposal {
    pub index: usize,
    pub goal: VisitGoal,
    pub value: f64,
}

#[derive(Clone, Copy)]
struct Preparation {
    first: usize,
    clicks: i64,
    cash: i64,
    grip: i64,
    extra: usize,
    one_shot: bool,
    repeat: usize,
}

impl Preparation {
    fn spent(self) -> Spend {
        Spend {
            credits: -self.cash,
            clicks: self.clicks,
            cards: -self.grip,
        }
    }
}

#[derive(Clone, Copy)]
struct Line {
    first: usize,
    visits: usize,
    value: f64,
    shorter: Option<f64>,
}

impl Spend {
    /// The common terminal cost of a sequence, including missed accesses.
    /// Only permanent expenses carry across runs. A profitable setup may
    /// offset expenses, but cannot create value from an empty itinerary.
    fn sequence_cost(self, seat: &Seat<'_>, visits: usize, installed: bool) -> f64 {
        let grip = (seat.hand.len() as i64 - self.cards).max(0);
        let cash = seat.cash_price(seat.credits, self.credits)
            + seat.funded_followup(seat.credits, self.credits, grip, seat.clicks - self.clicks);
        (0.7 * self.clicks as f64 + 0.38 * cash + 0.45 * seat.grip_price(grip, self.cards)
            - 0.55 * f64::from(installed))
        .max(0.)
            + 0.5 * visits as f64
    }
}

impl Pool {
    /// A hand is sampled without replacement within a breach, but any
    /// card retained in HQ can appear again on the next run. Track the
    /// distribution over distinct locations seen, including earlier misses.
    fn hq_chances(&self, size: usize, known: usize, first: usize, later: usize) -> [f64; VISITS] {
        let mut chances = [0.; VISITS];
        if known > size || size == 0 || known == size && self.held_wins == 0 {
            return chances;
        }
        let held_wins = known.min(self.held_wins);
        let remaining = size - held_wins;
        let mut miss = 1.;
        let mut mass = vec![0.; size - known + 1];
        mass[0] = 1.;
        for (visit, chance) in chances.iter_mut().enumerate() {
            let width = if visit == 0 { first } else { later }.min(size);
            // Survive each visit only when every known winner is missed.
            // Conditional on that, sample from the same smaller hand.
            let (_, absent) = Pile::Hq { size, held: known }.miss_held(width, held_wins);
            miss *= absent;
            if miss == 0. {
                *chance = 1.;
                continue;
            }
            let total = combinations(remaining, width);
            // Descend so that newly seen cards are never drawn twice on
            // this visit. Known misses can consume any of the accesses.
            for seen in (0..mass.len()).rev() {
                let before = std::mem::take(&mut mass[seen]);
                if before == 0. {
                    continue;
                }
                let familiar = known - held_wins + seen;
                for fresh in width.saturating_sub(familiar)..=width.min(remaining - familiar) {
                    mass[seen + fresh] += before
                        * combinations(remaining - familiar, fresh)
                        * combinations(familiar, width - fresh)
                        / total;
                }
            }
            let unknown = mass
                .iter()
                .enumerate()
                .map(|(n, p)| {
                    p * self.win(
                        Pile::Hq {
                            size: size - known,
                            held: 0,
                        },
                        n,
                    )
                })
                .sum::<f64>();
            *chance = (1. - miss) + miss * unknown;
        }
        chances
    }
}

impl Breach {
    fn approach(mut self, pass: Spend, route: Option<&Route<'_>>) -> Option<Self> {
        if let Some(route) = route {
            let (mut arrival, clicks) = route.at_access();
            arrival.trashed = self.funds.trashed;
            arrival.restricted_spent = self.funds.restricted_spent;
            self.funds = arrival;
            self.clicks = clicks;
        } else {
            self.clicks -= pass.clicks;
            self.funds.cash -= pass.credits;
            self.funds.cards -= pass.cards;
        }
        (self.clicks >= 0 && self.funds.cash >= 0 && self.funds.cards >= 0).then_some(self)
    }

    fn return_sample(self, pass: Spend, route: Option<&Route<'_>>) -> Option<Self> {
        match route {
            Some(route) => {
                let next = route.after_sample(self.funds, self.clicks)?;
                self.approach(pass, Some(&next))
            }
            None => self.approach(pass, None),
        }
    }
}

impl Seat<'_> {
    /// The scalar estimate is for permanent expenses. When temporary
    /// money could remain at access, replay the known layers and keep
    /// the actual holders across visits. Leave unknown defenses to the
    /// conservative estimate, without assuming any leftover grants.
    fn sample_route<'a>(&'a self, site: &'a Server, setup: Spend) -> Option<Route<'a>> {
        if self.view.corp.bad_pub == 0 && self.runner_accounts(site).ordinary == 0 {
            return None;
        }
        self.access_route(site, setup, 1)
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

    fn first_sample(&self, trip: &Trip<'_>) -> Option<Breach> {
        let route = self.sample_route(trip.site, Spend::default());
        self.opening_budget().approach(trip.pass, route.as_ref())
    }

    fn preparations(&self, run: usize) -> Vec<Preparation> {
        let mut plans = vec![Preparation {
            first: run,
            clicks: 0,
            cash: 0,
            grip: 0,
            extra: 0,
            one_shot: false,
            repeat: 0,
        }];
        let site = self.view.offers[run].server.as_deref().unwrap_or_default();
        for (i, a) in self.view.offers.iter().enumerate() {
            if a.secondary || a.early_answer || a.play_warning {
                continue;
            }
            // The basic trip already buys the run click and passage. Add
            // only the event and prerequisites; width lasts one breach.
            let mut event = |id: PrintId, fee: i64, clicks: i64| {
                if let Some((_, name, extra)) = self.widening_event(id)
                    && name == site
                {
                    plans.push(Preparation {
                        first: i,
                        clicks: clicks - 1,
                        cash: -fee,
                        grip: -i64::from(a.kind == OfferKind::Play),
                        extra,
                        repeat: 0,
                        one_shot: true,
                    });
                }
            };
            if let Some(clicks) = self.replay_clicks(a) {
                for id in self.view.runner.discard.iter().filter_map(|p| p.id) {
                    if !self.hand.iter().any(|p| p.id == Some(id))
                        && let Some(price) = id.card().cost
                    {
                        event(id, cost(a) + i64::from(price), clicks);
                    }
                }
            } else if a.kind == OfferKind::Play
                && a.click_cost <= 1
                && let Some(id) = a.id
                && a.run_targets.iter().any(|s| s == site)
            {
                event(id, cost(a), 1);
            }
            if a.click_cost > 1 {
                continue;
            }
            if a.kind == OfferKind::Play
                && let Some(d) = rules(a)
            {
                let extra =
                    crate::runs::breach_width(d, site, !self.view.runner.passage.breached_hq)
                        as usize;
                let repeat = crate::runs::breach_width(d, site, false) as usize;
                if extra > 0
                    && a.id.is_some_and(|id| {
                        !self.installed(id.name()) || self.widens_access(id.card(), d)
                    })
                {
                    plans.push(Preparation {
                        first: i,
                        clicks: 1,
                        cash: -cost(a),
                        grip: -1,
                        extra,
                        one_shot: false,
                        repeat,
                    });
                    continue;
                }
            }
            let Some(p) = self.step(a) else { continue };
            if p.income <= 0 || p.install.is_some() {
                continue;
            }
            plans.push(Preparation {
                first: i,
                clicks: 1,
                cash: p.income,
                grip: -i64::from(p.used.is_some()),
                extra: 0,
                one_shot: false,
                repeat: 0,
            });
        }
        // Pay for the approach and any steal after the installation.
        // Take an offered payout first, while its activation is funded.
        // The actual next menu is always priced again.
        if self.clicks >= 2 {
            let count = plans.len();
            for i in 0..count {
                let install = plans[i];
                if install.extra == 0 || install.clicks + 2 > self.clicks {
                    continue;
                }
                for j in 0..count {
                    let fund = plans[j];
                    if fund.cash <= 0 || fund.extra != 0 {
                        continue;
                    }
                    plans.push(Preparation {
                        first: fund.first,
                        clicks: fund.clicks + install.clicks,
                        cash: fund.cash + install.cash,
                        grip: fund.grip + install.grip,
                        ..install
                    });
                }
            }
        }
        if let Some(draw) = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.early_answer)
        {
            let cards = self.basic_cards(1);
            if cards > 0 {
                let count = plans.len();
                for i in 0..count {
                    let prep = plans[i];
                    if prep.extra > 0 || prep.clicks + 2 > self.clicks {
                        continue;
                    }
                    // Spend only the known cards in hand. Reconsider the
                    // rest of the setup when the actual draw is visible.
                    plans.push(Preparation {
                        first: draw,
                        clicks: prep.clicks + 1,
                        grip: prep.grip + cards,
                        ..prep
                    });
                }
            }
        }
        plans
    }

    /// Re-evaluate only after the seat observes the new score. A remote
    /// steal can turn a routine single access into the last click of a win.
    pub(crate) fn visit_plan(&self, pilot: usize) -> Option<Proposal> {
        let v = self.view;
        self.opponent?;
        let selected = v.offers.get(pilot)?;
        if self.corp() || v.active.is_corp() || self.clicks <= 0 {
            return None;
        }
        if v.phase == "movement" && selected.kind == OfferKind::JackOut {
            return self.exit_visit(pilot);
        }
        if v.phase != "action"
            || v.run.is_some()
            || (selected.kind == OfferKind::Draw && self.refill_for_retry().is_some())
        {
            return None;
        }
        if !near_win(&v.runner, 3) {
            return self.follow_known_rd(pilot);
        }
        if self.winning_run().is_some() {
            return None;
        }
        let after = self.memory.runs.follow_steal(v);
        let offered = crate::runs::run_plan(selected);
        if offered.is_some_and(|plan| plan.extra_access != Access::None)
            && selected.id.and_then(|id| self.widening_event(id)).is_none()
        {
            return None;
        }
        let mut best: Option<(Central, Line)> = None;
        for (site, server) in [("hq", Central::Hq), ("rd", Central::Rd)] {
            let warm = after || self.memory.runs.following(server);
            if !warm && self.clicks < 2 {
                continue;
            }
            let Some(trip) = self.trip(site) else {
                continue;
            };
            let Some(line) = self.choose_visits(&trip, pilot, warm) else {
                continue;
            };
            if best.is_none_or(|(_, prior)| line.preferred(prior, pilot)) {
                best = Some((server, line))
            }
        }
        let (server, line) = best?;
        if server == Central::Hq
            && let Some(opening) = self.fresh_before_repeat(pilot, line)
        {
            return Some(opening);
        }
        // Only the first trip to R&D is unconditional. Once there, a
        // second attempt depends on both removing the top card and
        // paying for a fresh approach. A prior remote visit does not
        // consume the intention to enter R&D.
        let planned =
            if server == Central::Rd && v.offers[line.first].server.as_deref() == Some("rd") {
                1
            } else {
                line.visits as u8
            };
        Some(Proposal {
            index: line.first,
            value: line.value,
            goal: self.memory.runs.plan(server, planned),
        })
    }

    /// A voluntary exit, including a recorded one, can open a final attack
    /// with just one click. Keep only a goal. Re-price the actual offer after
    /// all run-end effects have resolved, just as after a setup click.
    fn exit_visit(&self, index: usize) -> Option<Proposal> {
        if !near_win(&self.view.runner, 3) {
            return None;
        }
        let mut best = None;
        let mut value = MIN_VALUE;
        for server in [Central::Hq, Central::Rd] {
            let site = self.server(server.id());
            let Some((_, width)) = self.visit_pile(site) else {
                continue;
            };
            let Some(entry) = self.after_jack(site) else {
                continue;
            };
            let Some(goal) = self.breach_goal(site, width) else {
                continue;
            };
            let access = goal.evaluate(self, entry.funds, entry.clicks, 0);
            let spent = Spend {
                clicks: self.clicks - entry.clicks,
                credits: self.credits - entry.funds.cash,
                cards: self.hand.len() as i64 - entry.funds.cards,
            };
            let gain = access.value - (1. - access.win) * spent.sequence_cost(self, 1, false);
            if access.safe && access.win > 0. && gain > value {
                value = gain;
                best = Some(Proposal {
                    index,
                    value: gain,
                    goal: self.memory.runs.plan(server, 1),
                });
            }
        }
        best
    }

    fn trip(&self, name: &str) -> Option<Trip<'_>> {
        let v = self.view;
        let run = v.offers.iter().position(|a| {
            a.kind == OfferKind::Run && !a.early_answer && a.server.as_deref() == Some(name)
        })?;
        let site = self.server(name);
        let (pile, first) = self.visit_pile(site)?;
        let pass = self.repeat_cost(site, run)?;
        let alternative = self
            .absorbable(site)
            .max_by_key(|&(cash, damage)| (cash, -damage));
        let repeat = 1 + self.installed_multiaccess(name == "rd", false) as usize;
        Some(Trip {
            run,
            site,
            pass,
            alternative,
            first,
            repeat,
            pile,
        })
    }

    fn visit_pile(&self, site: &Server) -> Option<(Pile, usize)> {
        let v = self.view;
        let name = site.id.as_str();
        if !matches!(name, "rd" | "hq") {
            return None;
        }
        let rd = name == "rd";
        let size = if rd {
            v.corp.deck.max(0) as usize
        } else {
            v.corp.hand_size
        };
        let known = if rd {
            self.memory.knowledge.prefix().count()
        } else {
            self.memory.knowledge.known_hq().count()
        };
        let first = self.access_width(rd, Access::None, None) as usize;
        // A route that shuffles the pile cannot promise a second
        // sample using this size and the original known cards.
        if size == 0
            || self.changes_known_pile(site, None)
            || size < known
            || rd && size == known
            || rd
                && self.memory.runs.repeated(v, name, self.level, true, false)
                && (known == 0
                    || known >= first
                        && !v
                            .offers
                            .iter()
                            .position(|a| {
                                a.kind == OfferKind::Run && a.server.as_deref() == Some(name)
                            })
                            .is_some_and(|run| {
                                self.preparations(run)
                                    .iter()
                                    .any(|prep| first + prep.extra > known)
                            }))
        {
            return None;
        }
        // A hypothetical repeat may not assume the Corp declines a rez,
        // or that a disposable breaker survives the first trip.
        if site.ice.iter().any(|ice| {
            !ice.rezzed
                || ice.print().is_none_or(|id| {
                    trace7_rules::cards::effects(id, trace7_rules::Event::Encountered)
                        .next()
                        .is_some()
                })
        }) || !site.root_slots().is_empty()
            || self.memory.runs.repeats_stop(v, site, None, 1)
        {
            return None;
        }
        let pile = if rd {
            Pile::Rd { seen: known }
        } else {
            Pile::Hq { size, held: known }
        };
        Some((pile, first))
    }

    /// On the final click at match point next turn's purchase may
    /// never happen. Compare a planned second breach to the actual
    /// fallback instead of requiring a fresh sequence's premium.
    fn finish_floor(&self, trip: &Trip<'_>, pilot: usize, warm: bool) -> f64 {
        let offer = &self.view.offers[pilot];
        if warm
            && self.clicks == trip.pass.clicks
            && near_win(&self.view.corp, 2)
            && offer.kind == OfferKind::Credit
        {
            let cash = self.credits + 1;
            0.38 * (self.cash_price(cash, 1)
                + self.funded_followup(cash, 1, self.hand.len() as i64, 0))
        } else {
            MIN_VALUE
        }
    }
    fn choose_visits(&self, trip: &Trip<'_>, pilot: usize, warm: bool) -> Option<Line> {
        let selected = &self.view.offers[pilot];
        let refill = matches!(trip.pile, Pile::Hq { .. })
            && selected.kind == OfferKind::Draw
            && self
                .view
                .servers
                .iter()
                .any(|remote| self.ambush_shortfall(remote, self.hand.len() as i64));
        // The two single-card branch model cannot price a newly drawn
        // multiaccess option. Compare every affordable width on that menu.
        let preparations = self.preparations(trip.run);
        let wider = preparations.iter().any(|p| {
            p.extra > 0
                && p.clicks + trip.pass.clicks <= self.clicks
                && self.credits + p.cash >= trip.pass.credits
        });
        if !wider && let Some(quote) = self.progress_quote(trip, warm) {
            return self.progress_plan(quote, trip, pilot, warm, refill);
        }
        let pilot_score = self.menu_score(selected) as f64 / 100.;
        let same = pilot == trip.run || selected.run_targets.contains(&trip.site.id);
        let mut best = self.probe_before(trip, pilot_score);
        let max = if matches!(trip.pile, Pile::Rd { .. }) {
            1
        } else {
            VISITS
        };
        for prep in preparations {
            if refill && prep.first != pilot {
                continue;
            }
            let mut previous = None;
            for visits in 1..=max {
                if (prep.first == trip.run || prep.extra > 0)
                    && trip.alternative.is_none()
                    && !self.can_repeat_layers(trip.site, visits)
                {
                    break;
                }
                let Some(value) = self.line_value(trip, prep, visits) else {
                    break;
                };
                if let Some(line) = self.repeat_rd(trip, prep, value)
                    && line.value >= MIN_VALUE
                    && (warm || same || line.value > pilot_score + 0.25)
                    && best.is_none_or(|prior| line.preferred(prior, pilot))
                {
                    best = Some(line);
                }
                let shorter = previous.replace(value);
                if value < self.finish_floor(trip, pilot, warm)
                    || shorter.is_some_and(|p| p >= value)
                {
                    continue;
                }
                if !warm && visits == 1 && prep.extra == 0 {
                    continue;
                }
                if !warm && !same && value <= pilot_score + 0.25 {
                    continue;
                }
                let line = Line {
                    first: if self.can_defer_credit(trip, prep, visits) {
                        trip.run
                    } else {
                        prep.first
                    },
                    visits,
                    value,
                    shorter,
                };
                if best.is_none_or(|prior| line.preferred(prior, pilot)) {
                    best = Some(line)
                }
            }
        }
        let line = best?;
        // A marginal second look need not justify abandoning setup if
        // the ordinary pilot prefers it to a single breach.
        if !warm
            && line.first == trip.run
            && crate::runs::run_plan(selected).is_none()
            && selected.server.is_none()
            && let Some(shorter) = line.shorter
            && line.value - shorter
                < pilot_score - self.menu_score(&self.view.offers[trip.run]) as f64 / 100.
        {
            return None;
        }
        Some(line)
    }

    /// A basic credit can wait until a miss. The first success may charge
    /// a better income ability, and a winning steal saves the click. The
    /// first breach must already be safe with at least the final budget.
    fn can_defer_credit(&self, trip: &Trip<'_>, prep: Preparation, visits: usize) -> bool {
        if prep.extra > 0
            || visits < 2
            || self.view.offers[prep.first].kind != OfferKind::Credit
            || trip.pass.credits < prep.cash
            || self.credits < trip.pass.credits
            || !self.can_repeat_layers(trip.site, visits)
        {
            return false;
        }
        let Some(goal) = self.breach_goal(trip.site, trip.first) else {
            return false;
        };
        let Some(first) = self.first_sample(trip) else {
            return false;
        };
        let result = goal.evaluate(self, first.funds, first.clicks, 0);
        result.safe && result.win > 0.
    }

    fn line_value(&self, trip: &Trip<'_>, prep: Preparation, visits: usize) -> Option<f64> {
        let n = visits as i64;
        let (mut cash, temporary, mut grip, actions) =
            if let Some(route) = self.sample_route(trip.site, prep.spent()) {
                let (funds, clicks) = route.repeat_route(visits)?.at_access();
                (
                    funds.cash,
                    funds.temporary,
                    funds.cards,
                    self.clicks - clicks,
                )
            } else {
                (
                    self.credits + prep.cash - trip.pass.credits * n,
                    0,
                    self.hand.len() as i64 + prep.grip - trip.pass.cards * n,
                    prep.clicks + n * trip.pass.clicks,
                )
            };
        if cash < 0
            && let Some((saved, damage)) = trip.alternative
        {
            // The final approach can take damage in place of the full break.
            // Preserve the entry fee and each earlier permanent payment.
            cash += saved.min((trip.pass.credits - cost(&self.view.offers[trip.run])).max(0));
            grip -= damage;
        }
        if actions > self.clicks
            || cash < 0
            || grip < 0
            || prep.extra > 0 && self.central_danger(&trip.site.id, grip).is_some()
        {
            return None;
        }
        let pool = self.prize_pool(trip.site, cash + temporary, self.clicks - actions, grip)?;
        if pool.wins + pool.held_wins == 0 {
            return None;
        }
        let win = match trip.pile {
            Pile::Hq { size, held } => pool.hq_chances(
                size,
                held,
                trip.first + prep.extra,
                trip.repeat + prep.repeat,
            )[visits - 1],
            Pile::Rd { .. } => pool.win(
                trip.pile,
                (trip.first + prep.extra).min(self.view.corp.deck.max(0) as usize),
            ),
        };
        // A projected draw above hand size can absorb a hit, but the
        // excess isn't a lasting rebate on a missed line.
        let kept = grip.min(self.view.runner.limit.max(self.hand.len() as i64));
        let spent = Spend {
            clicks: actions,
            credits: self.credits - cash,
            cards: self.hand.len() as i64 - kept,
        }
        .sequence_cost(self, visits, prep.extra > 0 && !prep.one_shot);
        Some(win * (WIN - 0.25 * n as f64) - (1. - win) * spent)
    }
}

struct Trip<'a> {
    run: usize,
    site: &'a Server,
    pass: Spend,
    alternative: Option<(i64, i64)>,
    first: usize,
    repeat: usize,
    pile: Pile,
}

impl Line {
    fn preferred(self, other: Self, pilot: usize) -> bool {
        if (self.value - other.value).abs() < 0.01 && (self.first == pilot || other.first == pilot)
        {
            self.first == pilot && other.first != pilot
        } else {
            self.value > other.value
        }
    }
}
