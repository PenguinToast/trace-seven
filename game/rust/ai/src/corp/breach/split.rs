//! Forecast one Runner turn across two distinct piles. The Corp cannot
//! spend the same rez money twice and a hosted credit is a single balance,
//! even if it would have been legal on either of the two visits.
use super::*;
use defense::Guard;
use tools::{Entry, Tools};
mod odds;
mod replies;

/// The same restricted balance may be accepted by either route.
/// It is available only once in the combined payment.
fn joint_cost([one, two]: [f64; 2], [a, b]: [i64; 2]) -> f64 {
    (one - a as f64)
        .max(two - b as f64)
        .max(one + two - a.max(b) as f64)
        .max(0.)
}

/// Cheapest continuation per click expenditure. The zero-indexed entry
/// means no click spent yet. Bad publicity refreshes on each run.
pub(super) fn cross(routes: &[f64], wall: Guard, bad: f64) -> Vec<f64> {
    let mut best = vec![f64::INFINITY; routes.len()];
    if wall.stop {
        return best;
    }
    let (gate, extra) = wall.gate.unwrap_or_default();
    for (n, &prev) in routes.iter().enumerate().filter(|(_, v)| v.is_finite()) {
        for (spent, tax) in wall.passages() {
            for (paid, delay) in [(gate, 0), (0, extra)] {
                if let Some(slot) = best.get_mut(n + 1 + (spent + delay) as usize) {
                    *slot = slot.min(prev + (tax + paid as f64 - bad).max(0.));
                }
                if extra == 0 {
                    break;
                }
            }
        }
    }
    best
}

struct Visit<'a> {
    target: &'a Server,
    via: Entry<'a>,
    funds: i64,
    prizes: Option<&'a odds::Prizes>,
}
#[derive(Default)]
struct Frontier {
    // Ordered by deepest R&D position seen, not number of visits.
    samples: BTreeMap<usize, f64>,
    best: f64,
}
struct Plan<'a> {
    staging: Option<(&'a Server, &'a Seen)>,
    placed: Option<Placement<'a>>,
    seat: &'a Seat<'a>,
    tools: Tools,
    bank: Vec<i64>,
    hq: usize,
    walls: Option<[Guard; 2]>,
}

impl<'a> Plan<'a> {
    fn new(seat: &'a Seat<'a>, hq: usize, walls: Option<[Guard; 2]>) -> Self {
        let tools = Tools::new(seat);
        let bank = (0..tools.clicks)
            .map(|n| seat.contest_bank(n as i64))
            .collect();
        Self {
            staging: None,
            placed: None,
            seat,
            tools,
            bank,
            hq: seat.reply_hq_size(hq),
            walls,
        }
    }
    fn guard(&self, site: &Server, budget: i64, prior_rez: i64) -> Guard {
        if prior_rez == 0
            && let Some(walls) = self.walls
            && let Some(index) = ["hq", "rd"].iter().position(|&s| s == site.id)
            && budget >= walls[index].paid
        {
            return walls[index];
        }
        if let Some(placed) = self.placed {
            return self
                .seat
                .guard_after(site, budget, placed.change(site), prior_rez);
        }
        let wall = self
            .seat
            .guard_after(site, budget, defense::Layer::Current, prior_rez);
        if !wall.stop
            && self.staging.is_some_and(|(s, _)| s.id == site.id)
            && self.seat.shared_hard_policy()
        {
            let mut guarded = self.seat.scoring_guard(site, wall, budget);
            // The prize odds already charge all active steal prices.
            let paid = self
                .seat
                .steal_taxes(site)
                .pool
                .min(guarded.toll - wall.toll);
            guarded.toll -= paid;
            guarded.tax -= paid as f64;
            return guarded;
        }
        wall
    }
    fn evaluate(
        &self,
        legs: [&Visit<'_>; 2],
        stock: [&Tools; 2],
        runs: [usize; 2],
        costs: [f64; 2],
        spare: usize,
        result: &mut Frontier,
    ) {
        let [first, last] = legs;
        let price = |visit: &Visit<'_>| visit.prizes.map_or_else(odds::Cost::default, |p| p.price);
        let p = price(first);
        let q = price(last);
        let entrance = |visit: &Visit<'_>, count: usize, first: bool, basic: bool| {
            self.seat.projected_entry(visit.via.site).visits(
                count as i64,
                first,
                basic && visit.via.basic(),
            )
        };
        let a = entrance(first, runs[0], true, true);
        let b = entrance(last, runs[1], false, !first.via.basic());
        let Some(spare) = spare.checked_sub(p.clicks + q.clicks + (a.clicks + b.clicks) as usize)
        else {
            return;
        };
        if p.programs + q.programs > usize::from(self.tools.program) {
            return;
        }
        let one = costs[0] + p.credits as f64;
        let two = costs[1] + q.credits as f64;
        let needed =
            (a.credits + b.credits) as f64 + joint_cost([one, two], [first.funds, last.funds]);
        if needed > self.bank[spare] as f64 {
            return;
        }
        let charged = |leg: &Visit<'_>, cost: f64| {
            self.tools.charge && (leg.via.stealth || cost > 0. && leg.funds > 0)
        };
        let early = charged(first, costs[0]);
        let total = self.tools.power + usize::from(early || charged(last, costs[1]));
        let available = self.tools.power + usize::from(early);
        let take = if matches!(first.target.id.as_str(), "hq" | "rd") {
            available.min(self.tools.limit)
        } else {
            0
        };
        for used in 0..=take {
            let depth = stock[0].width(first.target, first.via, runs[0], used);
            let count = stock[1].pile_width(
                last.target,
                last.via,
                runs[1],
                total - used,
                None,
                matches!(first.target.id.as_str(), "hq" | "rd"),
            );
            let samples = (runs[1] > 1 && last.target.id == "hq")
                .then(|| stock[1].sample_hq(self.hq, count, runs[1], total - used));
            if let (Some(a), Some(b)) = (first.prizes, last.prizes) {
                let chance = |n| a.paired(depth, b, n, self.seat.needed());
                let win = samples.map_or_else(
                    || chance(count),
                    |distribution| {
                        distribution
                            .into_iter()
                            .enumerate()
                            .filter(|(_, p)| *p > 0.)
                            .map(|(n, p)| p * chance(n))
                            .sum()
                    },
                );
                result.best = result.best.max(win);
            } else {
                let (rd, hq) = if first.target.id == "rd" {
                    (depth, count)
                } else {
                    (count, depth)
                };
                let rd = rd.min(self.seat.view.corp.deck.max(0) as usize);
                let seen = samples.map_or_else(
                    || hq.min(self.hq) as f64,
                    |distribution| {
                        distribution
                            .into_iter()
                            .enumerate()
                            .map(|(n, p)| p * n as f64)
                            .sum()
                    },
                );
                let best = result.samples.entry(rd).or_default();
                *best = best.max(seen);
            }
        }
    }
    fn sequence(&self, first: &Visit<'_>, last: &Visit<'_>, result: &mut Frontier) {
        // A redirect and a direct attack can be paired. The same
        // once-per-turn route cannot open both centrals.
        if !first.via.direct && !last.via.direct {
            return;
        }
        let clicks = self.tools.clicks;
        let bad = self.seat.view.corp.bad_pub as f64;
        let budget = self.seat.credits - self.placed.map_or(0, Placement::price);
        let start = self.guard(first.via.site, budget, 0);
        if start.stop {
            return;
        }
        let (reserve, prior_rez) = if first.via.site.id == last.via.site.id {
            (budget, 0)
        } else {
            (budget - start.paid, start.shared_rez)
        };
        let end = self.guard(last.via.site, reserve, prior_rez);
        if end.stop {
            return;
        }
        // Clearing on the first route affects both piles. Clearing on
        // the second cannot change a sample already taken on the first.
        let cleared = (start.purged || end.purged).then(|| Tools::project(self.seat, true));
        let last_tools = cleared.as_ref().unwrap_or(&self.tools);
        let first_tools = if start.purged {
            last_tools
        } else {
            &self.tools
        };
        let routes = |visit: &Visit<'_>, wall: Guard| {
            let mut line = vec![f64::INFINITY; clicks];
            if let Some(x) = line.get_mut(visit.via.clicks.saturating_sub(1)) {
                *x = 0.;
            }
            cross(&line, wall, bad)
        };
        let mut a = routes(first, start);
        let mut n = 1;
        loop {
            let mut b = routes(last, end);
            let mut m = 1;
            loop {
                for (i, &cost_a) in a.iter().enumerate().filter(|(_, v)| v.is_finite()) {
                    for (j, &cost_b) in b
                        .iter()
                        .enumerate()
                        .take(clicks + 1 - i)
                        .filter(|(_, v)| v.is_finite())
                    {
                        self.evaluate(
                            [first, last],
                            [first_tools, last_tools],
                            [n, m],
                            [cost_a, cost_b],
                            clicks - i - j,
                            result,
                        );
                    }
                }
                if !last.via.direct || !self.tools.grows(last.target) || m + n >= clicks {
                    break;
                }
                b = cross(&b, end, bad);
                if b.iter().all(|p| !p.is_finite()) {
                    break;
                }
                m += 1;
            }
            if !first.via.direct
                || first.target.id != "rd"
                || !self.tools.grows(first.target)
                || n + 2 >= clicks
            {
                break;
            }
            a = cross(&a, start, bad);
            if a.iter().all(|p| !p.is_finite()) {
                break;
            }
            n += 1;
        }
    }
    /// The scheduling horizon also needs the two all-in alternatives.
    /// Price them with the same gates, account balances and growth as a split.
    fn single(&self, visit: &Visit<'_>) -> f64 {
        let clicks = self.tools.clicks;
        let mut paths = vec![f64::INFINITY; clicks + 1];
        let Some(start) = paths.get_mut(visit.via.clicks.saturating_sub(1)) else {
            return 0.;
        };
        *start = 0.;
        let mut best = 0_f64;
        let guard = self.guard(visit.via.site, self.seat.credits, 0);
        let cleared = guard.purged.then(|| Tools::project(self.seat, true));
        let tools = cleared.as_ref().unwrap_or(&self.tools);
        for k in 1..=clicks {
            paths = cross(&paths, guard, self.seat.view.corp.bad_pub as f64);
            let entry = guard.entry.visits(k as i64, true, visit.via.basic());
            let Some(cost) = paths
                .iter()
                .enumerate()
                .skip(1)
                .filter(|(spent, cost)| {
                    clicks
                        .checked_sub(*spent + entry.clicks as usize)
                        .is_some_and(|free| {
                            let bank = self.bank[free] - entry.credits;
                            bank >= 0 && **cost <= (visit.funds + bank) as f64
                        })
                })
                .map(|(_, cost)| *cost)
                .next()
            else {
                break;
            };
            let power = tools.power
                + usize::from(tools.charge && (visit.via.stealth || cost > 0. && visit.funds > 0));
            let width = tools.width(visit.target, visit.via, k, power);
            let seen = if visit.target.id == "hq" {
                tools
                    .sample_hq(self.hq, width, k, power)
                    .iter()
                    .enumerate()
                    .map(|(n, p)| n as f64 * p)
                    .sum::<f64>()
            } else {
                width as f64
            };
            best = best.max(seen);
            if !visit.via.direct || !tools.grows(visit.target) {
                break;
            }
        }
        best
    }
    fn forecast(&self, inspect: bool) -> Frontier {
        let mut result = Frontier::default();
        if self.tools.clicks < 2 && self.walls.is_none() {
            return result;
        }
        let sources = self
            .seat
            .view
            .servers
            .iter()
            .filter(|s| self.staging.is_none_or(|(room, _)| s.id != room.id))
            .chain(self.staging.map(|(room, _)| room))
            .filter(|s| !inspect || matches!(s.id.as_str(), "hq" | "rd"))
            .map(|s| {
                (
                    s,
                    if inspect {
                        vec![]
                    } else {
                        let removed = self
                            .staging
                            .filter(|_| s.id == "hq")
                            .map(|(_, card)| card)
                            .or_else(|| self.placed.map(|p| p.ice));
                        odds::targets(self.seat, s, removed)
                    },
                )
            })
            .collect::<Vec<_>>();
        let mut visits = vec![];
        for (site, prices) in &sources {
            if !inspect && prices.is_empty() {
                continue;
            }
            let funds = self.seat.next_run_funds(site);
            for via in self.seat.entries(site) {
                let mut visit = |prizes| {
                    visits.push(Visit {
                        target: site,
                        via,
                        funds,
                        prizes,
                    })
                };
                if inspect {
                    visit(None);
                } else {
                    for p in prices {
                        visit(Some(p));
                    }
                }
            }
        }
        for first in &visits {
            if self.walls.is_some() {
                let solo = self.single(first);
                if first.target.id == "hq" {
                    let best = result.samples.entry(0).or_default();
                    *best = best.max(solo);
                } else if solo > 0. {
                    result.samples.entry(solo as usize).or_default();
                }
            }

            for last in &visits {
                if first.target.id != last.target.id {
                    self.sequence(first, last, &mut result);
                    if result.best >= 1. {
                        return result;
                    }
                }
            }
        }
        result
    }
}
impl Seat<'_> {
    /// Keep R&D's physical copy counts fixed. Move the specific HQ
    /// card only in the breach samples, and test both orders of attack
    /// with the bank left after the first advances.
    pub(in crate::corp) fn staging_relief(
        &self,
        site: &Server,
        card: &Seen,
        advances: i64,
        bank: i64,
    ) -> f64 {
        let mut room = Server {
            id: site.id.clone(),
            ice: site.ice.clone(),
            marked: site.marked,
            lingering: site.lingering.clone(),
            root: site
                .root_slots()
                .iter()
                .filter(|p| printed(*p).is_some_and(|c| c.kind == Kind::Upgrade))
                .cloned()
                .collect(),
        };
        let mut target = card.clone();
        target.counters.advancement += advances;
        room.root.push(target);
        let after = Seat {
            credits: bank,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let mut pairs = Plan::new(&after, self.hand.len().saturating_sub(1), None);
        pairs.staging = Some((&room, card));
        let hq = after.server("hq");
        let thin = after
            .central_turn_exposure(hq, after.guard(hq, bank), Some(card))
            .map_or(0., |grade| grade.win);
        self.central_exposure_risk()
            - pairs
                .forecast(false)
                .best
                .max(thin)
                .max(after.central_exposure("rd").1)
    }

    pub(super) fn paired_risk(&self, placed: Option<Placement<'_>>) -> f64 {
        if self.opponent.is_none() || !self.view.active.is_corp() || !self.corp() {
            return 0.;
        }
        let mut plan = Plan::new(
            self,
            self.hand
                .len()
                .saturating_sub(usize::from(placed.is_some())),
            None,
        );
        plan.placed = placed;
        plan.forecast(false).best
    }
    pub(in crate::corp) fn split_access(
        &self,
        size: usize,
        walls: Option<[Guard; 2]>,
    ) -> Vec<(usize, f64)> {
        let mut best = if walls.is_some() { -1. } else { 0. };
        Plan::new(self, size, walls)
            .forecast(true)
            .samples
            .into_iter()
            .rev()
            .filter(|&(rd, hq)| {
                if (walls.is_none() && rd == 0) || hq <= best {
                    return false;
                }
                best = hq;
                true
            })
            .collect()
    }
    pub(in crate::corp) fn redirected_exposure(&self, site: &Server) -> (f64, f64) {
        let mut best = (0_f64, 0_f64);
        for path in self.entries(site).into_iter().filter(|p| !p.direct) {
            let (hit, win, _) = self.alternate_breach_risk(site, path);
            best.0 = best.0.max(hit);
            best.1 = best.1.max(win);
        }
        best
    }
    fn alternate_breach_risk(&self, site: &Server, path: Entry<'_>) -> (f64, f64, usize) {
        let mut best = (0_f64, 0_f64, 0);

        let guard = self.guard(path.site, self.credits);
        if guard.stop {
            return best;
        }
        let tools = Tools::project(self, guard.purged);
        let mut routes = vec![f64::INFINITY; tools.clicks + 1];
        let Some(zero) = routes.get_mut(path.clicks.saturating_sub(1)) else {
            return best;
        };
        *zero = 0.;
        let funds = self.next_run_funds(path.site);
        let entry = guard.entry.visits(1, true, path.basic());
        for (n, cost) in cross(&routes, guard, self.view.corp.bad_pub as f64)
            .into_iter()
            .enumerate()
        {
            let Some(spare) = tools.clicks.checked_sub(n + entry.clicks as usize) else {
                continue;
            };
            let bank = self.contest_bank(spare as i64) - entry.credits;
            if !cost.is_finite() || bank < 0 || cost > (funds + bank) as f64 {
                continue;
            }
            let stock =
                tools.power + usize::from(tools.charge && (path.stealth || cost > 0. && funds > 0));
            let width = tools.width(site, path, 1, stock);
            let (hit, win) = if site.id == "rd" {
                self.rd_risk(width).unwrap_or_default()
            } else {
                self.hq_risk(None, width)
            };
            best = (hit, win, width);
            break;
        }
        best
    }

    /// A redirected breach leaves the pile's own ice irrelevant. Protect
    /// the entry server when this layer materially raises its price.
    pub(in crate::corp) fn protect_approach(
        &self,
        site: &Server,
        ice: &Seen,
        bank: i64,
    ) -> Option<f64> {
        if self.opponent.is_none() || self.view.phase != "action" {
            return None;
        }
        let mut risk: Option<f64> = None;
        for pile in ["hq", "rd"] {
            let target = self.server(pile);
            for entry in self
                .entries(target)
                .into_iter()
                .filter(|p| !p.direct && p.site.id == site.id)
            {
                let (hit, win, n) = self.alternate_breach_risk(target, entry);
                if hit > 0. && (win > 0. || n > 1) {
                    risk = Some(risk.unwrap_or(0.).max(win));
                }
            }
        }
        let win = risk?;
        let before = self.coverage_after(site, bank, None);
        if before.stop || before.tax > self.view.runner.credits as f64 + 2. {
            return None;
        }
        let after = self.coverage_after(site, bank - site.ice.len() as i64, Some(ice));
        (after.stop || after.tax >= before.tax + 2.)
            .then_some(10. + 2. * win + 0.15 * after.tax.min(8.))
    }
}
