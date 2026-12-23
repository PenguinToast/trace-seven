//! Compare protected scoring lanes only in practice games where deck
//! composition is public. Card order is never a policy input.
use super::*;
use defense::Guard;
use schedule::{Bank, Window, regular};

#[derive(Default, Clone, Copy)]
struct Risk {
    hit: f64,
    win: f64,
}

#[derive(Clone, Copy)]
struct Start<'a> {
    index: usize,
    room: &'a Server,
    first: Option<&'a Seen>,
    layer: Option<&'a Seen>,
    bank: Bank,
}

/// Sampling without replacement. A fractional last access is a mixture
/// of two adjacent sample sizes, as an extra-access event may be unknown.
fn sample(size: usize, good: usize, draws: f64) -> f64 {
    if size == 0 || good == 0 {
        return 0.;
    }
    let mut miss = 1.;
    for i in 0..size.min(draws.ceil() as usize) {
        let chance = (good as f64 / (size - i) as f64).min(1.);
        miss *= 1. - chance * (draws - i as f64).clamp(0., 1.);
    }
    1. - miss
}

impl Seat<'_> {
    /// An installed access bonus affects the immediate breach. An event
    /// that might still be in grip only affects longer-term forecasts.
    pub(super) fn installed_accesses(&self, name: &str) -> f64 {
        use trace7_rules::cards::Target;
        if self.level != ARCHITECT {
            return 1.;
        }
        1. + self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
            .map(|m| match *m {
                Modifier::FirstBreachHq(n) if name == "hq" => f64::from(n),
                Modifier::ExtraCentralWhenTagged(n) if self.view.runner.tags > 0 => f64::from(n),
                Modifier::ExtraBreach(t, n)
                    if matches!(
                        (t, name),
                        (Target::Hq, "hq")
                            | (Target::Rd, "rd")
                            | (Target::Any | Target::Central | Target::HqOrRd, _)
                    ) =>
                {
                    f64::from(n)
                }
                _ => 0.,
            })
            .sum::<f64>()
    }

    /// Installing a defender removes one non-agenda from HQ.
    pub(super) fn hq_after_install(&self) -> (f64, f64) {
        self.hq_risk(
            self.hand.iter().find(|p| !agenda(*p)),
            self.installed_accesses("hq") as usize,
        )
    }

    fn central_risk(&self, bank: i64, removed: Option<&Seen>, drawn: bool) -> Risk {
        let visible = self
            .hand
            .iter()
            .filter(|p| !removed.is_some_and(|r| r.uid == p.uid));
        let top = self.memory.knowledge.top();
        let draws = self.view.runner.credits + 3 + self.view.corp.bad_pub;
        let mut exposure = Risk::default();
        for name in ["hq", "rd"] {
            let wall = self.guard(self.server(name), bank);
            if wall.stop || wall.tax > draws as f64 {
                continue;
            }
            let accesses = self.installed_accesses(name)
                + self
                    .memory
                    .knowledge
                    .expected_extra_accesses(self.view, self.opponent, name);
            let win = |id: PrintId| {
                id.card().kind == Kind::Agenda
                    && near_win(
                        &self.view.runner,
                        i64::from(id.card().points.unwrap_or_default()),
                    )
            };
            if name == "hq" {
                let hq = visible
                    .clone()
                    .filter_map(|p| p.id)
                    .chain(top.filter(|_| drawn));
                let total = hq.clone().count();
                exposure.hit = sample(
                    total,
                    hq.clone()
                        .filter(|id| id.card().kind == Kind::Agenda)
                        .count(),
                    accesses,
                );
                exposure.win = sample(total, hq.filter(|id| win(*id)).count(), accesses);
            } else if let Some(id) = top.filter(|_| !drawn) {
                if id.card().kind == Kind::Agenda {
                    exposure.hit = 1.
                }
                if win(id) {
                    exposure.win = 1.
                }
            }
        }
        exposure
    }

    /// A hard stop can still be answered by a single affordable install.
    /// Sample eligible copies from the *same* unknown grip and stack.
    fn reveal_risk(&self, s: Start<'_>, wall: Guard, w: Window) -> f64 {
        let Some(list) = self.opponent else { return 0. };
        let runner = &self.view.runner;
        let bank = runner.credits + self.view.corp.bad_pub + 3 + 4 * w.install;
        if !wall.stop && wall.tax <= bank as f64 {
            return 1.;
        }
        let ice = s
            .room
            .ice
            .iter()
            .chain(s.layer)
            .filter(|p| defense::stop(p));
        let mut chances = [0_usize; 4];
        for &id in list.keys() {
            let Some(_) = definition(id).and_then(|d| d.breaker) else {
                continue;
            };
            let copies = self.memory.knowledge.possible(self.opponent, id.name()) as usize;
            if copies == 0 {
                continue;
            }
            let tool = Seen {
                id: Some(id),
                ..Seen::default()
            };
            let mut total = 1 + i64::from(id.card().cost.unwrap_or(0));
            let feasible = ice.clone().all(|p| {
                let price = self
                    .route_price(p)
                    .into_iter()
                    .chain(self.breaker_price(&tool, p))
                    .min();
                if let Some(price) = price {
                    total += price;
                    total <= bank
                } else {
                    false
                }
            });
            if !feasible {
                continue;
            }
            if self.memory.knowledge.held(id.name()) {
                return 1.;
            }
            for (n, tally) in chances.iter_mut().enumerate() {
                if total + n as i64 <= bank {
                    *tally += copies
                }
            }
        }
        let stack = runner.deck.max(0) as usize;
        let pool = runner.hand_size + stack;
        let free = (4 * w.install) as usize;
        chances
            .into_iter()
            .enumerate()
            .take(1 + stack.min(2))
            .map(|(n, good)| sample(pool, good, (runner.hand_size + n + free) as f64))
            .fold(0., f64::max)
    }

    fn forecast(&self, start: Start<'_>, agendas: &[&Seen], current: bool) -> Option<(f64, f64)> {
        let guard = self.coverage_after(start.room, i64::MAX / 2, start.layer);
        if !guard.stop && guard.tax < 2. {
            return None;
        }
        let mut best = None;
        for &first in agendas {
            if start.first.is_some_and(|f| f.uid != first.uid) {
                continue;
            }
            let [Some(w)] = start.bank.schedule([first], guard.paid) else {
                continue;
            };
            if w.install > if start.first.is_some() { 0 } else { 2 } {
                continue;
            }
            let risk = self.reveal_risk(start, guard, w);
            if risk >= 0.99 {
                continue;
            }
            let cash = if w.install > 0 {
                start.bank.credits + start.bank.clicks
            } else {
                w.at_install - guard.paid
            };
            let central = self.central_risk(cash, (w.install == 0).then_some(first), false);
            let reply = if w.points >= start.bank.goal {
                0.
            } else {
                self.central_risk(w.after_score, Some(first), true).win
            };
            for &second in agendas {
                if first.uid == second.uid {
                    continue;
                }
                let windows = start.bank.schedule([first, second], guard.paid);
                let needed =
                    guard.paid + windows.iter().flatten().map(|w| 3 + w.exposed).sum::<i64>();
                if !current
                    && self.view.offers[start.index].kind == "credit"
                    && self.credits >= needed
                {
                    continue;
                }
                let later = windows[1].map_or(0., |w| self.reveal_risk(start, guard, w));
                let reward = schedule::reward(
                    start.bank,
                    windows,
                    [risk, later],
                    central.win,
                    central.hit,
                    reply,
                );
                if best.is_none_or(|(r, _)| reward > r) {
                    best = Some((reward, central.win))
                }
            }
        }
        best
    }

    pub(super) fn scoring_schedule(&self) -> Option<usize> {
        if self.opponent.is_none()
            || self.memory.knowledge.flood_turns() < 2
            || self.clicks <= 0
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        let agendas: Vec<_> = self.hand.iter().filter(|p| regular(p)).collect();
        if agendas.len() < 2 {
            return None;
        }
        let acts = &self.view.offers;
        let mut order: Vec<_> = acts
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a))
            .map(|(i, a)| (i, self.rank(a)))
            .collect();
        order.sort_by_key(|&(_, rank)| std::cmp::Reverse(rank));
        let (current, _) = *order.first()?;
        let a = &acts[current];
        if !matches!(a.kind, "credit" | "draw")
            && !(a.kind == "play"
                && printed(a).is_some_and(|p| matches!(p.kind, Kind::Ice | Kind::Agenda)))
        {
            return None;
        }
        let rooms = || {
            self.view.servers.iter().filter(|s| {
                remote(s)
                    && !s.ice.is_empty()
                    && s.root
                        .iter()
                        .all(|p| printed(p).is_some_and(|c| c.kind == Kind::Upgrade))
            })
        };
        let mut best = None;
        let mut incumbent = None;
        let mut seen = Vec::new();
        for (i, rank) in order {
            if rank <= 0 || seen.len() >= 8 {
                break;
            }
            let a = &acts[i];
            let p = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref());
            let gain = self.cash_gain(a);
            if gain <= 0 && !(a.kind == "play" && p.is_some()) {
                continue;
            }
            for s in rooms().chain(std::iter::once(&self.new_server)) {
                let new = std::ptr::eq(s, &self.new_server);
                let name = if new { "new" } else { s.id.as_str() };
                let mut bank = self.bank();
                let mut start = Start {
                    index: i,
                    room: s,
                    first: None,
                    layer: None,
                    bank,
                };
                if gain > 0 && !new {
                    bank.credits += gain;
                    bank.clicks -= a.click_cost.max(1)
                } else if let Some(card) = p.filter(|_| a.server.as_deref() == Some(name)) {
                    if regular(card) && !new {
                        start.first = Some(card)
                    } else if printed(card).is_some_and(|f| f.kind == Kind::Ice)
                        && self.payable_layer(card, 0)
                    {
                        bank.credits -= cost(a);
                        bank.clicks -= 1;
                        start.layer = Some(card)
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
                let key = (a.kind, a.id, &s.id);
                if seen.contains(&key) || seen.len() >= 8 {
                    continue;
                }
                seen.push(key);
                start.bank = bank;
                let Some((value, loss)) = self.forecast(start, &agendas, i == current) else {
                    continue;
                };
                if i == current && incumbent.is_none_or(|(v, _)| value > v) {
                    incumbent = Some((value, loss))
                }
                if best.is_none_or(|(v, _, _)| value > v) {
                    best = Some((value, loss, i))
                }
            }
        }
        let (value, loss, i) = best?;
        let (prior, base) =
            incumbent.unwrap_or_else(|| (0., self.central_risk(self.credits, None, false).win));
        (i != current && value > prior + 0.15 && loss <= base + 0.05).then_some(i)
    }
}
