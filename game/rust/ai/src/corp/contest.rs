//! Price a direct next-turn contest using only visible resources.
//! A costly encounter need not cost credits: damage may be survivable
//! and a bioroid can trade otherwise unused clicks for passage.
use super::*;
use defense::Guard;
use trace7_rules::cards::{Cost, Event, RunnerEffect, effects};

/// Turn income and the ordered net returns from spending spare clicks.
/// Independent of which site the Runner is considering.
pub(super) struct Income {
    base: i64,
    rate: i64,
    payouts: Vec<i64>,
}

impl Income {
    fn available(&self, spare: i64) -> i64 {
        self.base + spare * self.rate + self.payouts.iter().take(spare.max(0) as usize).sum::<i64>()
    }
}

impl Seat<'_> {
    pub(super) fn run_funding(&self, site: &Server) -> i64 {
        self.view.corp.bad_pub + self.runner_accounts(site).ordinary
    }

    pub(crate) fn contest_bank(&self, spare: i64) -> i64 {
        self.contest_funds(spare, false)
    }

    pub(super) fn contest_funds(&self, spare: i64, purged: bool) -> i64 {
        if purged {
            return self.contest_income(true).available(spare);
        }
        self.estimates
            .income
            .get_or_init(|| self.contest_income(false))
            .available(spare)
    }

    fn contest_income(&self, purged: bool) -> Income {
        let mut bank = self.view.runner.credits;
        let mut payouts = Vec::new();
        let rate = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id.map(crate::income::repeatable_rate))
            .max()
            .unwrap_or(1);
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let Some(d) = definition(id) else { continue };
            let mut viruses = if purged { 0 } else { p.counters.virus };
            if self.view.active.is_corp() {
                bank += crate::income::rig_income(
                    id,
                    self.view.runner.link,
                    self.view.runner.max_memory - self.view.runner.memory,
                );
                for effect in effects(id, Event::TurnStarted) {
                    match effect {
                        Effect::Take(n) => bank += p.counters.credit.min(i64::from(n)),
                        Effect::AddVirus(n) => viruses += i64::from(n),
                        _ => (),
                    }
                }
            }
            // Do not withdraw the same balance twice through two
            // different modes or a start-of-turn trigger.
            if let [a] = d.abilities
                && matches!(a.cost, Cost::Click(1))
                && a.extra.is_none()
                && !a.once
                && let [Effect::Take(amount)] = a.effects()
                && i64::from(*amount) > rate
                && !d.triggers.iter().any(|t| t.on == Event::TurnStarted)
            {
                let mut left = p.counters.credit;
                for _ in 0..16 {
                    if left <= rate {
                        break;
                    }
                    let drawn = left.min(i64::from(*amount));
                    payouts.push(drawn - rate);
                    left -= drawn;
                }
            }
            for ability in d.abilities {
                match (ability.cost, ability.effects()) {
                    (Cost::Power(1), [Effect::Gain(amount)]) => {
                        bank += p.counters.power * i64::from(*amount)
                    }
                    (_, [Effect::Runner(RunnerEffect::CashInVirus(amount))]) if viruses > 0 => {
                        payouts.push((viruses * i64::from(*amount) - rate).max(0));
                    }
                    _ => (),
                }
            }
        }
        payouts.sort_unstable_by(|a, b| b.cmp(a));
        Income {
            base: bank,
            rate,
            payouts,
        }
    }

    /// Account for both wallets at the next contest. Use only visible
    /// prizes and the same public tools and recovery clicks as staging.
    pub(super) fn joint_income_rank(&self, a: &Offer) -> Option<i64> {
        if !self.shared_hard_policy() || a.kind != "play" || a.server.is_some() {
            return None;
        }
        let d = rules(a)?;
        let grant = d.play_income().find_map(|p| match p {
            trace7_rules::cards::economy::Income::Joint { runner, .. } => Some(i64::from(runner)),
            _ => None,
        })?;
        let net = self.operation_income(a, d).credits - cost(a);
        let mut v = self.view.clone();
        v.runner.credits += grant;
        v.corp.credits = self.credits + net;
        let next = Seat {
            view: &v,
            credits: v.corp.credits,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let prizes = self.hand.iter().map(|p| (self.server("hq"), p)).chain(
            self.view
                .servers
                .iter()
                .flat_map(|s| s.root.iter().map(move |p| (s, p))),
        );
        for (site, prize) in prizes {
            let Some(id) = prize.id else { continue };
            if crate::prizes::prize(id, false).is_some_and(|n| near_win(&v.runner, n as i64))
                && !self.can_contest(
                    site,
                    id,
                    self.scoring_guard(site, self.guard(site, self.credits), self.credits),
                    true,
                )
                && next.can_contest(
                    site,
                    id,
                    next.scoring_guard(site, next.guard(site, next.credits), next.credits),
                    true,
                )
            {
                return Some(0);
            }
        }
        Some(self.net_income_priority(net) - grant)
    }

    /// Price the theft, separately from the route. Global prices remain
    /// payable once on either path. A persistent local price can instead
    /// be trashed on the first access and crossed again on the second.
    pub(super) fn scoring_guard(&self, site: &Server, mut wall: Guard, funds: i64) -> Guard {
        use crate::prizes::SiteTax;
        if !self.shared_hard_policy() || !remote(site) {
            return wall;
        }
        let global = self.taxes_with_local(SiteTax::default()).pool;
        let mut direct = 0;
        let mut return_trip = 0;
        let mut trash_boost = 0;
        let mut protected = 0;
        let mut region_fee = 0;
        for p in &site.root {
            if p.rezzed || p.suppressed {
                continue;
            }
            if let Some(n) = rules(p).and_then(|d| {
                d.modifiers.iter().find_map(|m| {
                    if let Modifier::RootTrashCostHere(n) = m {
                        Some(i64::from(*n))
                    } else {
                        None
                    }
                })
            }) {
                trash_boost = n;
                region_fee = defense::fee(p);
                break;
            }
        }
        for p in site.root.iter().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let fee = defense::fee(p);
            if wall.paid + fee > funds {
                continue;
            }
            let trace = crate::runner::access_trace::restriction(p)
                .filter(|_| self.arrival_succeeds(&site.id))
                .map_or(0, |base| self.trace_floor(base).max(0));
            let burden = SiteTax::from_print(id).credits + trace;
            if burden <= 0 {
                continue;
            }
            wall.paid += fee;
            direct += burden;
            // Count the unboosted trace only. If it fires instead,
            // the Runner can trash the source and return. Let them
            // choose which taxes to remove, paying the route just once.
            let tool = self.rig().any(|r| {
                !r.suppressed
                    && r.access_tool_grip
                        .is_some_and(|n| n as usize <= self.view.runner.hand_size)
            });
            let trash = if tool {
                0
            } else {
                self.trash_price(p, id, true).unwrap_or(burden)
            };
            return_trip += burden.min(trash);
            protected += if tool {
                0
            } else {
                burden.min(trash + trash_boost)
            };
        }
        let repeat = if direct > 0 {
            (wall.toll - self.view.corp.bad_pub - self.successful_run_income(&site.id)).max(0)
        } else {
            0
        };
        let mut local = direct.min(return_trip + repeat);
        let with_region = direct.min(protected + repeat);
        if local < with_region && wall.paid + region_fee <= funds {
            wall.paid += region_fee;
            local = with_region;
        }
        // A lock does not prevent a free theft. It denies one
        // requiring a positive payment on every visit, including
        // defeating a trace or paying to clear its source.
        wall.stop |= wall.no_spend && (global > 0 || return_trip > 0);
        let price = global + local;
        wall.toll += price;
        wall.tax += price as f64;
        wall
    }

    fn can_contest(&self, site: &Server, id: PrintId, wall: Guard, race: bool) -> bool {
        let Some(text) = definition(id) else {
            return false;
        };
        if wall.stop
            || (text.steal_trash.is_some()
                && !self
                    .rig()
                    .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Program)))
        {
            return false;
        }
        let r = &self.view.runner;
        let (toll, clicks) = wall.gate.unwrap_or_default();
        let gate = (toll as f64).min(clicks as f64 * 1.5);
        let mut spare = 3 - i64::from(text.steal_clicks) - self.shuffle_shortfall(text);
        let mut price = wall.tax - gate;
        if wall.click_required && wall.bioroid > spare {
            return false;
        }
        if wall.click_required
            || !race && wall.bioroid <= spare && wall.bioroid_tax > wall.bioroid as f64
        {
            spare -= wall.bioroid;
            price -= wall.bioroid_tax;
        }
        let funds = self.run_funding(site) - self.access_and_steal(site, text);
        let payable = |n: i64, cash: i64| {
            if n < 0 {
                return false;
            }
            let cost = price + (cash - funds) as f64;
            let forced = (wall.passage - r.hand_size as i64).max(0);
            if forced > n || forced > r.deck {
                return false;
            }
            if self.contest_bank(n - forced) as f64 >= cost - wall.passage as f64 {
                return true;
            }
            let extra = (wall.damage - r.hand_size as i64).max(0);
            let saving = wall.damage_tax.min(price - wall.toll as f64);
            saving > 0.
                && extra <= r.deck
                && n >= extra
                && self.contest_bank(n - extra) as f64 >= cost - saving
        };
        payable(spare, toll) || (clicks > 0 && payable(spare - clicks, 0))
    }

    #[cfg(test)]
    pub(super) fn exposes_score(&self, id: PrintId, site: &Server, guard: Guard) -> bool {
        self.exposes_score_behind(id, site, defense::Layer::Current, guard, guard.paid)
    }

    pub(super) fn exposes_score_behind(
        &self,
        id: PrintId,
        site: &Server,
        change: defense::Layer<'_>,
        guard: Guard,
        funds: i64,
    ) -> bool {
        let c = &self.view.corp;
        let r = &self.view.runner;
        if c.deck <= 2 {
            return false;
        }
        if crate::prizes::prize(id, false).is_some_and(|points| near_win(r, points as i64)) {
            if self.stops_by_clicks(site, change, id, funds) {
                return false;
            }
            if self.can_contest(site, id, guard, true)
                || self.can_draw_for_steal(site, change, id, funds)
            {
                return true;
            }
            if let Some(p) = self.hand.iter().find(|p| p.id == Some(id)) {
                let wins = near_win(c, i64::from(id.card().points.unwrap_or_default()));
                let threshold = if wins { 0.5 } else { 1. / 3. };
                if self.contest_risk(site, change, funds, p) >= threshold {
                    return true;
                }
            }
        }
        if guard.stop {
            return false;
        }
        if c.deck <= 2 * (c.goal - c.points) || !r.stolen_from.contains(&site.id) {
            return false;
        }
        // A hand full of agendas only forces a sacrifice if the Runner
        // can actually reach HQ with the available clicks and credits.
        let hq = self.server("hq");
        let (_, win) = self
            .central_odds(hq, self.guard(hq, c.credits), None)
            .unwrap_or_default();
        win < 0.5 && self.can_contest(site, id, guard, false)
    }
}

impl Seat<'_> {
    /// Use spare clicks to tax a developing rig only when ignoring the
    /// threat still leaves the Corp a fully funded score next turn.
    pub(super) fn pressure_install(
        &self,
        id: PrintId,
        site: &Server,
        guard: Guard,
        funds: i64,
        advances: i64,
    ) -> Option<i64> {
        let list = self.opponent?;
        let c = &self.view.corp;
        let r = &self.view.runner;
        let target = self.hand.iter().find(|p| p.id == Some(id))?;
        if self.view.phase != "action" {
            return None;
        }
        let points = i64::from(id.card().points?);
        let prize = crate::prizes::prize(id, false)? as i64;
        let text = definition(id)?;
        let reserve = funds - guard.paid;
        let later = (left(target) - advances).max(0);
        let winning = near_win(r, prize);
        // The fixed ice-tax floor misses windows where a steal costs
        // credits, clicks or cards. Check the whole attempt even when
        // HQ is safe. Waiting gives the Runner another turn to rebuild.
        if !winning
            && later <= 3
            && reserve + self.start_income() + 3 - later >= later
            && !self.can_contest(site, id, guard, false)
        {
            let success = self
                .successful_run_income(&site.id)
                .min(self.access_and_steal(site, text));
            let risk =
                self.funded_reveal_risk(site, defense::Layer::Current, funds, 0, target, success);
            if risk < 1. / 3. {
                return Some(110 + points * 4);
            }
        }
        if reserve + self.bank().refund < later {
            return None;
        }
        let exposure = |name| {
            let central = self.server(name);
            self.central_odds(central, self.guard(central, funds), None)
                .unwrap_or_default()
        };
        let hq = exposure("hq");
        let rd = exposure("rd");
        if hq.0.max(rd.0) >= 0.5 {
            if self.reveal_risk(site, defense::Layer::Current, funds, 0, target) < 1. / 3. {
                return Some(110 + points * 4);
            }
            let favorable = near_win(c, points)
                || points > prize
                || text
                    .scoring
                    .is_some_and(|rule| rule.score_effect == Some(trace7_rules::Side::Runner));
            if !winning && favorable && guard.tax >= 2. && self.clicks == 1 {
                return Some(60);
            }
        }
        if winning {
            return None;
        }
        let toll = (guard.toll - self.run_funding(site)).max(0);
        let first = toll + self.access_and_steal(site, text);
        if first == 0 {
            return None;
        }
        let rebate = list
            .keys()
            .filter(|id| self.memory.knowledge.possible(self.opponent, id.name()) > 0)
            .filter_map(|id| {
                let run = definition(*id)?.play_runs().next()?.run;
                matches!(
                    run.target,
                    trace7_rules::cards::Target::Any
                        | trace7_rules::cards::Target::Remote
                        | trace7_rules::cards::Target::Protected
                )
                .then(|| {
                    i64::from(run.credits).min(first)
                        - i64::from(id.card().cost.unwrap_or_default())
                })
            })
            .max()
            .unwrap_or(0)
            .max(0);
        let burden = first - rebate + i64::from(text.steal_clicks);
        let follow = self.hand.iter().any(|p| {
            p.uid != target.uid
                && agenda(p)
                && left(p) <= reserve.min(5)
                && p.id
                    .and_then(|id| crate::prizes::prize(id, false))
                    .is_some_and(|other| !near_win(r, prize + other as i64))
        });
        // A rich Runner can enter now. Price what they can *recover*
        // before having to attack this same funded room again. Count
        // only the mandatory toll without a possible run event. Refund
        // successful-run income. If neither steal would win, pressure
        // that outlasts a full turn can beat more idle credits.
        if follow && toll > 0 && rebate == 0 {
            let forced = if guard.click_required {
                guard.bioroid
            } else {
                0
            };
            let spare = 3 - i64::from(text.steal_clicks) - forced;
            let refill = self.rebuild_cash(r.credits, spare.max(0), 0) - r.credits;
            let drained = first - self.successful_run_income(&site.id) - refill;
            if drained > 0 {
                let urgent = r.credits - drained < toll;
                return Some(if urgent {
                    36 + toll.min(9)
                } else {
                    21 + drained.min(9)
                });
            }
        }
        if first < 4 {
            return None;
        }
        if toll >= 5 && burden + toll >= r.credits + 4 && follow {
            return Some(36 + toll.min(9));
        }
        if burden < r.credits + 2 {
            return None;
        }
        let developing = list.keys().any(|id| {
            self.memory.knowledge.possible(self.opponent, id.name()) > 0
                && definition(*id).is_some_and(|d| {
                    d.income_abilities().next().is_some()
                        || d.ai
                            .iter()
                            .any(|h| matches!(h, Hint::ExtraAccess | Hint::Setup(_)))
                })
        });
        (near_win(c, points) || advances == 0 && developing).then_some(36 + toll.min(9))
    }
}
