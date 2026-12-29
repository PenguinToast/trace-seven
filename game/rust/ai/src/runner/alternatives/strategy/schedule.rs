//! Compare ordered contests with at most one additional installation.
//! The chosen tool persists. A stopped attack or repeated look at a
//! known depth is not a second opportunity. Replan after observing it.
use super::*;
use crate::plans::budget::{Budget, Timeline};

#[cfg(test)]
mod tests;

const INSTALL: usize = 3;
#[derive(Clone)]
struct State {
    bank: Budget,
    funds: RunFunds,
    first: (i64, i64),
    grip: i64,
    stack: i64,
    draws: i64,
    depth: usize,
    missed_hq: f64,
    next_hq: usize,
    next_rd: usize,
    tagged: bool,
    left: u8,
}

impl State {
    fn fill(self, grip: i64) -> Option<Self> {
        let draws = (grip - self.grip).max(0);
        if draws == 0 {
            return Some(self);
        }
        if draws > self.stack.min(self.draws) {
            return None;
        }
        Some(Self {
            bank: self.bank.pay(draws, 0)?,
            grip,
            stack: self.stack - draws,
            draws: self.draws - draws,
            ..self
        })
    }
}

struct Schedule<'a> {
    model: &'a Pressure,
    time: &'a Timeline<'a>,
    live: &'a Path,
    upgrade: Option<(&'a Path, [(i64, crate::accounts::InstallSpend); 2])>,
    draw: bool,
    wait: bool,
    limit: i64,
    draw_limit: i64,
    reserve: i64,
    clear: (i64, i64),
    tagged_reserve: i64,
    required: Option<usize>,
    // Bit for each site whose installed guard cannot be bought even
    // with the opponent's income clicks on that turn.
    dark: [u8; 3],
    trigger: bool,
}

impl Contest {
    /// Each paid band funds one theft. Free prizes remain available
    /// across the whole sample without a second payment.
    fn funded_share(&self, band: &Band, hits: f64, turn: usize) -> f64 {
        let value = |b: &Band| if turn == 0 { b.now } else { b.later };
        let stake = value(band);
        let mass = band.rate * hits;
        if mass > 1. {
            let free = self
                .bands
                .first()
                .filter(|b| b.spend == planning::Spend::default())
                .map_or(0., value);
            free + (stake - free) / mass
        } else {
            stake
        }
    }
}

impl Schedule<'_> {
    /// The live route has already committed all its passage costs. No
    /// remaining income click can pay an access fee during that breach.
    fn start(&self, at: State, visit: Option<(&Arrival, Option<&access::Breach>, usize)>) -> f64 {
        let Some((v, settled, width)) = visit else {
            return self.continue_from(at);
        };
        let Some((i, site)) = self
            .model
            .sites
            .iter()
            .enumerate()
            .find(|(_, q)| q.name == v.site)
        else {
            return self.continue_from(at);
        };
        if site.known_prize && settled.is_none_or(|b| b.claims.count == 0) {
            return self.continue_from(at);
        }
        let passage = if site.concealed {
            let Some(layer) = self.live.lanes[i].as_ref().and_then(|q| {
                q.tolls
                    .iter()
                    .filter(|(_, p)| p[0] == 1.)
                    .map(|(price, _)| price[0])
                    .min()
            }) else {
                return self.continue_from(at);
            };
            layer
        } else {
            0
        };
        let Some((mut after, hits)) = self.sample(at.clone(), i, width) else {
            return self.continue_from(at);
        };
        if self.trigger
            && v.certain
            && let Some(lane) = &self.live.lanes[i]
        {
            after.next_rd = lane.growth.next_rd;
            after.next_hq = lane.growth.next_hq;
        }
        // The first opportunity already entered the tactical bid.
        // Foreclose those samples and reserve an affordable steal fee,
        // but count only the subsequent attacks as future value.
        let temporary = settled.map_or(v.temporary, |b| b.funds.temporary);
        let crossing = crate::accounts::run_charge(passage, temporary);
        let Some(bank) = after
            .bank
            .pay(0, crossing.pool)
            .filter(|_| crossing.pool <= v.wallet.cash)
        else {
            return self.continue_from(at);
        };
        after.bank = bank;
        after
            .funds
            .retain_balances(&v.funding_site, crossing.left, v.run_stealth);
        // A publicly known breach was already paid by the tactical
        // branch, including any theft fees, cards and clicks.
        if settled.is_some() {
            return self.continue_from(after);
        }
        // A known wide breach may pay for several prizes. A rare hit need not
        // consume the fee on every projected line. Keep integer money
        // in both branches; weight the resulting opportunities instead.
        let budget = planning::Spend {
            credits: v.wallet.cash + v.temporary - passage,
            clicks: v.wallet.clicks.min(bank.clicks),
            cards: v.wallet.grip.min(at.grip),
        };
        let mut total = 0.;
        let mut value = 0.;
        for band in &site.bands {
            let mass = band.exact * hits;
            let cost = band.spend;
            if mass <= 0. || !budget.covers(cost) {
                continue;
            }
            let count = budget.purchases(cost, (band.rate * hits).ceil() as i64);
            let theft = crate::accounts::run_charge(count * cost.credits, crossing.left);
            let Some(bank) = after.bank.pay(count * cost.clicks, theft.pool) else {
                continue;
            };
            let mut hit = State {
                bank,
                grip: after.grip - count * cost.cards,
                ..after.clone()
            };
            hit.funds
                .retain_balances(&v.funding_site, theft.left, v.run_stealth);
            let hit = self.continue_from(hit);
            if self.required.is_some() && !hit.is_finite() {
                return f64::NEG_INFINITY;
            }
            value += mass * hit.max(0.);
            total += mass;
        }
        if total >= 1. {
            return value / total;
        }
        let other = self.continue_from(after);
        if total == 0. || self.required.is_some() && !other.is_finite() {
            return other;
        }
        value + (1. - total) * other.max(0.)
    }

    /// A mandatory draw takes away today's R&D top card. Reaching
    /// that prefix while it is available fulfills part of the original
    /// schedule. Zero out at most that loss of future opportunities.
    /// HQ revisits still sample randomly among the surviving cards.
    fn redeemed(
        &self,
        at: State,
        visit: Option<(&Arrival, Option<&access::Breach>, usize)>,
    ) -> Option<f64> {
        let (v, _, width) = visit?;
        if !v.certain || v.site != "rd" {
            return None;
        }
        let i = self
            .model
            .sites
            .iter()
            .position(|q| q.name == v.site && !q.concealed)?;
        let site = &self.model.sites[i];
        let (_, fresh) = self.sample(at, i, width)?;
        let budget = planning::Spend {
            credits: v.wallet.cash + v.temporary,
            clicks: v.wallet.clicks,
            cards: v.wallet.grip,
        };
        site.bands
            .iter()
            .filter(|b| budget.covers(b.spend))
            .map(|b| fresh * site.funded_share(b, fresh, 0))
            .max_by(f64::total_cmp)
    }

    fn sample(&self, mut at: State, i: usize, width: usize) -> Option<(State, f64)> {
        let site = &self.model.sites[i];
        let t = at.bank.turn;
        if site.until <= t || at.left == 0 {
            return None;
        }
        at.left -= 1;
        if site.name == "hq" {
            // Within each breach sample without replacement. A later
            // hand also contains the intervening mandatory draws. They
            // dilute the original unseen slots, but cannot award their
            // prizes both here and on earlier R&D attacks.
            if at.missed_hq == 0. {
                return None;
            }
            let total = site.width + t;
            let hit = width.min(total) as f64 / total as f64;
            let fresh = site.width as f64 * at.missed_hq * hit;
            at.missed_hq *= 1. - hit;
            return Some((at, fresh));
        }
        let width = width.min(site.width);
        if site.name != "rd" {
            at.bank = at.bank.once(i)?;
            return Some((at, width as f64));
        }
        let end = (t + width).min(self.model.fresh.len());
        let start = t.max(at.depth);
        let n = self
            .model
            .fresh
            .get(start..end)?
            .iter()
            .filter(|&&x| x)
            .count();
        at.depth = end;

        Some((at, n as f64))
    }

    /// A current attack and a second contest can fit the same turn.
    /// Admit just one attack per future turn. The bank either pays
    /// for a newly useful tool now or waits, keeping the old rig.
    fn continue_from(&self, at: State) -> f64 {
        let t = at.bank.turn;
        let path = if at.bank.used(INSTALL) {
            self.upgrade.as_ref().unwrap().0
        } else {
            self.live
        };
        let mut best = f64::NEG_INFINITY;
        if self.required.is_none_or(|room| at.bank.used(room))
            && let Some(end) = self.recover(&at)
        {
            best = 0.;
            if t < 2
                && !self
                    .model
                    .sites
                    .iter()
                    .enumerate()
                    .any(|(i, room)| room.wins_score && room.until <= t + 1 && !at.bank.used(i))
            {
                let rolled = self
                    .time
                    .earn(end.bank, end.bank.clicks)
                    .and_then(|b| self.time.next(b));
                if let Some(mut bank) = rolled {
                    let draw = i64::from(t == 0 && self.draw);
                    if bank.clicks >= draw && end.stack >= draw && self.draw_limit >= draw {
                        bank.clicks -= draw;
                        best = best.max(self.continue_from(State {
                            bank,
                            grip: end.grip.min(self.limit) + draw,
                            stack: end.stack - draw,
                            draws: self.draw_limit - draw,
                            left: 1,
                            first: self.model.renewed,
                            funds: end.funds.refreshed(),
                            ..end
                        }));
                    }
                }
            }
        }
        if let Some((path, purchase)) = &self.upgrade
            && !at.bank.used(INSTALL)
            && at.grip >= path.tool.as_ref().unwrap().grip
            && (t > 0 || !self.wait)
        {
            let (price, debit) = &purchase[usize::from(t > 0)];
            let mut funds = at.funds.clone();
            let due = price + funds.purchase(debit);
            if let Some(bank) = self.time.pay(at.bank, 1, due).and_then(|b| b.once(INSTALL)) {
                best = best.max(self.continue_from(State {
                    bank,
                    funds: funds.after_install(&path.now),
                    grip: at.grip - path.tool.as_ref().unwrap().grip,
                    ..at
                }));
            }
        }
        if at.left == 0 || at.bank.clicks == 0 {
            return best;
        }
        for (i, lane) in path.lanes.iter().enumerate() {
            let Some(lane) = lane else { continue };
            let site = &self.model.sites[i];
            let extra = if t == 0 {
                let (first, growth) = match site.name.as_str() {
                    "hq" => (at.missed_hq == 1., at.next_hq),
                    "rd" => (at.depth == 0, at.next_rd),
                    _ => (false, 0),
                };
                // Before the next opponent turn, a newly tagged
                // Runner can still use their installed connections.
                lane.growth.virus
                    + growth
                    + usize::from(first) * lane.growth.once
                    + usize::from(at.tagged) * lane.tagged
            } else {
                // One attack per future turn. Printed first-breach
                // allowances refresh; spendable counters do not.
                lane.refresh
            };
            let Some((after, hits)) = self.sample(at.clone(), i, (lane.width + extra).min(4))
            else {
                continue;
            };
            if hits == 0. && (lane.growth.next_rd == 0 || at.left < 2) {
                continue;
            }
            let mut prior = None;
            for (cost, odds) in &lane.tolls {
                let (cap, prob) = if self.dark[t] & (1 << i) != 0 {
                    (0, 1.)
                } else {
                    (cost[t], odds[t])
                };
                if prob <= 0. || prior == Some((cap, prob)) {
                    continue;
                }
                prior = Some((cap, prob));
                for band in &site.bands {
                    let stake = if t == 0 { band.now } else { band.later };
                    if stake <= 0. {
                        continue;
                    }
                    // Only unconditional success income pays a theft;
                    // it cannot buy passage on this same attack.
                    // An uncertain success may earn an opportunity,
                    // but do not spend its proceeds on the next one.
                    let income = if prob == 1. { lane.income } else { 0 };
                    let theft = if hits > 0. {
                        band.spend
                    } else {
                        planning::Spend::default()
                    };
                    let passage = crate::accounts::run_charge(cap, lane.grant);
                    let theft_due = crate::accounts::run_charge(theft.credits, passage.left).pool;
                    // Buy any missing cover before the attack. The
                    // post-steal defense can use only the draws left.
                    let Some(mut after) = after.clone().fill(theft.cards) else {
                        continue;
                    };
                    let crossing = after.funds.pay(&site.name, lane.passage + passage.pool);
                    let fee = after.funds.pay(&site.name, theft_due);
                    let price = lane.entry + crossing + (fee - income).max(0) + at.first.0;
                    let Some(bank) =
                        self.time
                            .pay(after.bank, lane.actions + at.first.1 + theft.clicks, price)
                    else {
                        continue;
                    };
                    let bank = bank.gain((income - fee).max(0));
                    let bank = if prob == 1. {
                        self.time.success(bank)
                    } else {
                        bank
                    };

                    let result = hits * prob * site.funded_share(band, hits, t)
                        + self.continue_from(State {
                            bank,
                            grip: after.grip - theft.cards,
                            first: (0, 0),
                            next_rd: if prob == 1. { lane.growth.next_rd } else { 0 },
                            next_hq: if prob == 1. { lane.growth.next_hq } else { 0 },
                            ..after
                        });
                    best = best.max(result);
                }
            }
        }
        best
    }

    fn recover(&self, at: &State) -> Option<State> {
        // Extra cards and tag removal can be competing defenses. Share
        // the actual bank and protect the grip left *after* installation.
        let pay = |reserve: i64, clear: bool| {
            if reserve > self.limit {
                return None;
            }
            let at = at.clone().fill(reserve)?;
            let (clicks, fee) = if clear { self.clear } else { (0, 0) };
            let bank = self.time.pay(at.bank, clicks, fee)?;
            Some(State {
                bank,
                tagged: at.tagged && !clear,
                ..at
            })
        };
        if !at.tagged || self.tagged_reserve <= self.reserve {
            return pay(self.reserve, false);
        }
        let keep = pay(self.tagged_reserve, false);
        if self.clear.0 == 0 {
            return keep;
        }
        keep.into_iter()
            .chain(pay(self.reserve, true))
            .max_by_key(|end| {
                self.time
                    .earn(end.bank, end.bank.clicks)
                    .map(|b| (b.cash, !end.tagged))
            })
    }
}

impl Pressure {
    pub(super) fn reach(
        &self,
        s: &Seat<'_>,
        w: Wallet,
        drawn: usize,
        visit: Option<(&Arrival, Option<&access::Breach>)>,
        aim: Aim,
    ) -> f64 {
        let trigger = aim != Aim::WithoutSetup;
        let required = match aim {
            Aim::Preserve(i) => Some(i),
            _ => None,
        };
        let r = &s.view.runner;
        let time = s.runner_timeline(w.cash, w.clicks);
        let live = self
            .paths
            .iter()
            .find(|p| p.tool.as_ref().is_some_and(|t| s.installed(t.id.name())))
            .unwrap_or(&self.paths[0]);
        let mut bank = time.start();
        // The arrival wallet includes liquid success income. Hosted
        // proceeds still require a withdrawal on their own click.
        if trigger && visit.is_some_and(|(v, _)| v.succeeds && v.certain) {
            bank = time.success(bank);
        }
        // Do not refute a deadline using an intermediate theft
        // whose mandatory reactions we cannot carry to the next site.
        if required.is_some()
            && (bank == time.start()
                || s.after_steal(&mut 0, &mut 0) > 0
                || s.first_agenda_damage() > 0)
        {
            return f64::NEG_INFINITY;
        }
        // Keep a paid guard lit. A different server may lose its
        // defense, but only until the Corp can earn its rez cost again.
        let mut dark = [0; 3];
        if trigger
            && w.corp < s.view.corp.credits
            && let Some((v, _)) = visit
            && (v.certain || v.stopped.is_some())
        {
            for (i, site) in self.sites.iter().enumerate() {
                let Some(fee) = site.rez else { continue };
                if site.name == v.site || w.corp >= fee {
                    continue;
                }
                for (t, mask) in dark.iter_mut().enumerate() {
                    let time = 3 * t as i64;
                    if s.corp_reply_at(w.corp, time, t).bank(time) < fee {
                        *mask |= 1 << i;
                    }
                }
            }
        }
        let mut funds = s.run_funds();
        if let Some((v, settled)) = visit {
            funds.retain_balances(
                &v.funding_site,
                settled.map_or(v.temporary, |b| b.funds.temporary),
                v.run_stealth,
            );
        } else if let Some(site) = s.view.access_server.as_deref() {
            // An unpriced live access has no committed split. Reserve its
            // eligible accounts on both sides of the pool-only comparison.
            funds.retain_unspent(site, 0);
        }
        let first = match visit {
            None => self.first,
            Some((v, _)) if v.source.is_some() => (0, self.first.1),
            Some(_) => (0, 0),
        };
        let visit = visit.and_then(|(v, paid)| {
            let access = v.access?;
            if !v.succeeds || access.source == Access::Bottom {
                return None;
            }
            let width = s.access_width(v.site == "rd", access, v.source).max(1) as usize;
            Some((v, paid, width))
        });
        let due = s.tags_at_corp_action(w.tags);
        let tagged_reserve = if !r.tagged_with(due) {
            0
        } else if s.fatal_tag_swap(w.tags) {
            r.limit + 1
        } else {
            s.tag_reply(w.tags, false, Some(w.corp)) + s.turn_end_hit()
        };
        let clear = if r.tagged_with(0) { 0 } else { due };
        let start = State {
            bank,
            funds,
            first,
            draws: r
                .draw_limit
                .map_or(i64::MAX, |n| (n as i64 - drawn as i64).max(0)),
            grip: w.grip,
            stack: self.stack.saturating_sub(drawn) as i64,
            depth: 0,
            missed_hq: 1.,
            next_rd: 0,
            next_hq: 0,
            tagged: r.tagged_with(w.tags),
            left: 2,
        };
        let mut schedule = Schedule {
            required,
            model: self,
            trigger,
            dark,
            time: &time,
            live,
            upgrade: None,
            draw: false,
            wait: false,
            limit: r.limit,
            draw_limit: self.draw_cap,
            reserve: self.reserve,
            tagged_reserve,
            clear: (clear, clear * r.basic_remove_tag_cost()),
        };
        if required.is_some() {
            // A funded room on the existing rig can refute a static
            // deadline quote. No hypothetical purchase can do so.
            return schedule.start(start, visit);
        }
        // The timeline already includes the committed purchase. A
        // further purchase must fit beside it without disabling any
        // of the turn-start payments used on that same timeline.
        let free = s.projected_memory().unused();
        let can_draw = live.tool.is_none()
            && self.stack > drawn
            && self
                .paths
                .iter()
                .any(|p| p.tool.as_ref().is_some_and(|t| t.stack > 0));
        let mut best = 0_f64;
        for extra in 0..=usize::from(can_draw) {
            schedule.draw = extra > 0;
            schedule.upgrade = None;
            let mut firm = schedule.start(start.clone(), visit).max(0.);
            let mut draws = Vec::new();
            for p in self.paths.iter().skip(1).filter(|_| live.tool.is_none()) {
                let tool = p.tool.as_ref().unwrap();

                let held = w.grip >= s.hand.len() as i64
                    && s.hand.iter().any(|q| q.print() == Some(tool.id));
                let install = if held {
                    s.grip_install(tool.id)
                } else {
                    s.new_install(tool.id)
                };
                if install.space() < 0
                    || s.rig()
                        .filter(|p| !p.suppressed)
                        .filter_map(rules)
                        .filter_map(|d| d.reaction(Event::TurnStarted))
                        .any(|q| {
                            q.enabled_by_memory(free) && !q.enabled_by_memory(install.unused())
                        })
                {
                    continue;
                }
                if !held && (drawn + extra == 0 || tool.stack == 0) {
                    continue;
                }
                let (Some(now), Some(next)) = (
                    install.price(0, None),
                    s.opening_install_price(tool.id, None, None),
                ) else {
                    continue;
                };
                schedule.upgrade = Some((p, [now, next]));
                schedule.wait = !held && extra > 0;
                let v = schedule.start(start.clone(), visit);
                if held {
                    firm = firm.max(v)
                } else if v > firm {
                    draws.push((v, tool.stack));
                }
            }
            // Union disjoint copies in descending utility order. Finding two
            // different tools grants the better purchase, never both lines.
            draws.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            let mut chance = Chances::new(self.stack);
            let mut prior = 0.;
            let mut score = firm;
            for (value, count) in draws.into_iter().take_while(|p| p.0 > firm) {
                chance.add(count, drawn + extra);
                let hit = chance.hit();
                score += (hit - prior) * (value - firm);
                prior = hit;
            }
            best = best.max(score);
        }
        if best < self.before
            && let Some(kept) = schedule.redeemed(start, visit)
        {
            return (best + kept).min(self.before);
        }
        best
    }
}
