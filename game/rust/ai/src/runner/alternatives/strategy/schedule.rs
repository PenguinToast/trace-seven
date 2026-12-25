//! Price each distinct subset of current and future attacks. The
//! attack schedule shares one install, bank, and sequence of R&D depths.
use super::*;
use crate::plans::window::Window;

struct Schedule<'a> {
    path: &'a Path,
    purchase: Option<i64>,
    later_draw: bool,
    can_defer: bool,
    windows: [Window<'a>; 3],
    /// Clicks available on each turn, net of any committed draw.
    visits: [i64; 3],
    fresh: &'a [bool],
    /// Width, cash and expiring funds of an attack already priced.
    arrived: Option<(usize, i64, i64)>,
    unknown_first: Option<&'a Path>,
}

impl Schedule<'_> {
    fn best(&self, prizes: &[(i64, f64)]) -> f64 {
        let mut best = 0_f64;
        for &(fee, density) in prizes {
            for &(cap, odds) in &self.path.tolls {
                for subset in 1..8 {
                    if self.arrived.is_some() && subset & 1 == 0 {
                        continue;
                    }
                    let fresh = self.funded(subset, fee, cap, odds);
                    best = best.max(fresh * density);
                }
            }
        }
        best
    }

    fn funded(&self, subset: u8, fee: i64, cap: [i64; 3], odds: [f64; 3]) -> f64 {
        let p = self.path;
        let mut purchase = self.purchase;
        let mut through = 0;
        let mut fresh = 0.;
        let mut paid = 0;
        let mut spare = 0;
        for (t, mut chance) in odds.into_iter().enumerate() {
            spare += self.visits[t];
            if subset & (1 << t) == 0 {
                continue;
            }
            let arrived = self.arrived.filter(|_| t == 0);
            let width = arrived.map_or(p.width, |a| a.0);
            let end = (t + width).min(self.fresh.len());
            let start = t.max(through);
            if end <= start {
                continue;
            }
            let hits = self.fresh[start..end].iter().filter(|&&x| x).count();
            through = end;
            if let Some((_, cash, temporary)) = arrived {
                // Reserve the fee if a fresh prize could be taken. A
                // payout after the run cannot pay it. Expiring funds
                // never increase the bank for subsequent attacks.
                let fee = if hits > 0 { fee } else { 0 };
                // An unknown first rez was priced as risk, without
                // debiting a break. Only the rig already on the board
                // at this arrival can answer it. A tool bought later
                // cannot fund passage now.
                let mut layer = 0;
                if let Some(live) = self.unknown_first {
                    chance = 0.;
                    for (price, clear) in &live.tolls {
                        if price[0] + fee <= cash + temporary && clear[0] > chance {
                            chance = clear[0];
                            layer = price[0];
                        }
                    }
                } else {
                    // All known passage costs were paid on arrival.
                    chance = 1.;
                }
                let due = (fee + layer - temporary).max(0);
                if due > cash {
                    continue;
                }
                paid += due;
            } else {
                // A guard the Corp could install tomorrow may justify
                // a tool after, rather than before, today's open run.
                let defer = t == 0 && self.can_defer && purchase.is_some();
                if t == 0 && self.later_draw && !defer {
                    break;
                }
                if !defer && let Some(cost) = purchase.take() {
                    spare -= 1;
                    paid += cost;
                }
                spare -= p.actions;
                paid += p.cost + fee + cap[t];
                if p.actions > self.visits[t] || spare < 0 || self.windows[t].bank(spare) < paid {
                    break;
                }
            }
            fresh += hits as f64 * chance;
        }
        fresh
    }
}

impl Pressure {
    pub(super) fn reach(
        &self,
        s: &Seat<'_>,
        w: Wallet,
        drawn: usize,
        visit: Option<&Arrival>,
    ) -> f64 {
        let reached = visit.map_or(0, |_| (1 + s.breach_bonus("rd", false)).clamp(1, 4)) as usize;
        let next = s.runner_turn_clicks();
        let clocks = [w.clicks, w.clicks + next, w.clicks + 2 * next];
        let windows = [0, 1, 2].map(|i| s.runner_window_at(w.cash, clocks[i], i));
        let ordinary = self.paths.first().filter(|p| p.tool.is_none());
        let unknown_first =
            if visit.is_some() && s.server("rd").ice.iter().any(|p| p.print().is_none()) {
                self.paths
                    .iter()
                    .find(|p| p.tool.as_ref().is_some_and(|t| s.installed(t.id.name())))
                    .or(ordinary)
            } else {
                None
            };
        let can_draw = self.stack > drawn
            && next > 0
            && self
                .paths
                .iter()
                .any(|p| p.tool.as_ref().is_some_and(|t| t.stack > 0));
        // Compare paying one future draw in every outcome (including
        // misses) with using just the cards the first step draws now.
        let mut best = 0_f64;
        for extra in 0..=usize::from(can_draw) {
            let mut firm = 0_f64;
            let mut draws = Vec::new();
            for p in &self.paths {
                let mut stack = 0;
                let mut install = None;
                if let Some(t) = &p.tool
                    && !s.installed(t.id.name())
                {
                    if s.projected_install.is_some_and(|q| {
                        q.id.is_some_and(|id| {
                            s.view.runner.memory + s.install_memory(id) + s.install_memory(t.id)
                                > s.view.runner.max_memory
                        })
                    }) {
                        continue;
                    }
                    if !s.hand.iter().any(|q| q.print() == Some(t.id)) {
                        if drawn + extra == 0 || t.stack == 0 {
                            continue;
                        }
                        stack = t.stack;
                    }
                    install = Some(t.install);
                }
                let schedule = Schedule {
                    path: p,
                    purchase: install,
                    later_draw: extra > 0 && stack > 0,
                    can_defer: s.server("rd").ice.iter().all(|ice| ice.rezzed)
                        && ordinary.is_some_and(|q| {
                            (q.width, q.cost, q.actions) == (p.width, p.cost, p.actions)
                        }),
                    windows,
                    unknown_first,
                    visits: [w.clicks, next - extra as i64, next],
                    fresh: &self.fresh,
                    arrived: visit.map(|v| (reached, w.cash.min(v.wallet.cash), v.temporary)),
                };
                let value = schedule.best(&self.prizes);
                if stack > 0 {
                    draws.push((value, stack))
                } else {
                    firm = firm.max(value)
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
        best
    }
}
