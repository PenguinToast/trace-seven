//! Price a direct next-turn contest using only visible resources.
//! A costly encounter need not cost credits: damage may be survivable
//! and a bioroid can trade otherwise unused clicks for passage.
use super::*;
use defense::Guard;
use trace7_rules::cards::{CompanionSpend, Cost, Event, RunnerEffect, bonuses::Spend, effects};

/// Turn income and the ordered net returns from spending spare clicks.
/// Independent of which site the Runner is considering.
pub(super) struct Income {
    base: i64,
    payouts: Vec<i64>,
}

impl Income {
    fn available(&self, spare: i64) -> i64 {
        self.base + spare + self.payouts.iter().take(spare as usize).sum::<i64>()
    }
}

impl Seat<'_> {
    pub(super) fn run_funding(&self, site: &Server) -> i64 {
        self.view.corp.bad_pub + self.run_accounts(site, true)
    }

    /// Credits actually available on the current run. Temporary credits
    /// replace the starting bad publicity allowance, which can be spent
    /// before the next layer. A spending prohibition also blocks accounts.
    pub(super) fn runner_cash(&self, site: &Server, program: bool) -> i64 {
        let run = self.view.run.as_ref().filter(|r| r.server == site.id);
        if run.is_some_and(|r| r.no_spend) {
            return 0;
        }
        self.view.runner.credits
            + run.map_or(self.view.corp.bad_pub, |r| r.credits)
            + self.run_accounts(site, program)
    }

    /// Spendable hosted balances for this route. A psi bid cannot
    /// consume credits restricted to operating a program.
    pub(crate) fn run_accounts(&self, site: &Server, program: bool) -> i64 {
        let spend = Spend::Run {
            central: !remote(site),
            hq: site.id == "hq",
        };
        self.rig()
            .filter(|p| !p.suppressed && p.counters.credit > 0)
            .filter_map(|p| {
                let d = rules(p)?;
                // This is the budget available to operate breakers on
                // the route. Count each physical balance at most once.
                let issued = self.view.run.as_ref().is_some_and(|run| {
                    run.server == site.id && run.source_handle.as_ref() == Some(&p.uid)
                });
                let accepts = d
                    .hosted_credits
                    .is_some_and(|f| f(spend) || issued && f(Spend::OwnRun))
                    || program && self.breaker_funding(d)
                    || d.bonuses.recurring.is_some_and(|r| (r.accepts)(spend))
                    || d.modifiers.iter().any(|m| {
                        matches!(m, Modifier::RunCredits)
                            || program
                                && matches!(
                                    m,
                                    Modifier::CompanionCredits {
                                        spend: CompanionSpend::ProgramAbilityDuringRun,
                                        ..
                                    }
                                )
                    });
                accepts.then_some(p)
            })
            .map(|p| p.counters.credit)
            .sum::<i64>()
    }

    pub(super) fn contest_bank(&self, spare: i64) -> i64 {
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
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let Some(d) = definition(id) else { continue };
            let mut viruses = if purged { 0 } else { p.counters.virus };
            if self.view.active.is_corp() {
                for effect in effects(id, Event::TurnStarted) {
                    match effect {
                        Effect::Take(n) => bank += p.counters.credit.min(i64::from(n)),
                        Effect::AddVirus(n) => viruses += i64::from(n),
                        _ => (),
                    }
                }
            }
            for ability in d.abilities {
                match (ability.cost, ability.effects()) {
                    (Cost::Power(1), [Effect::Gain(amount)]) => {
                        bank += p.counters.power * i64::from(*amount)
                    }
                    (_, [Effect::Runner(RunnerEffect::CashInVirus(amount))]) if viruses > 0 => {
                        payouts.push(viruses * i64::from(*amount) - 1);
                    }
                    _ => (),
                }
            }
        }
        payouts.sort_unstable_by(|a, b| b.cmp(a));
        Income {
            base: bank,
            payouts,
        }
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
        let mut spare = 3 - i64::from(text.steal_clicks);
        let mut price = wall.tax - gate;
        if !race && wall.bioroid <= spare && wall.bioroid_tax > wall.bioroid as f64 {
            spare -= wall.bioroid;
            price -= wall.bioroid_tax;
        }
        let funds = self.run_funding(site) - i64::from(text.steal_fee);
        let payable = |n: i64, cash: i64| {
            if n < 0 {
                return false;
            }
            let cost = price + (cash - funds) as f64;
            if self.contest_bank(n) as f64 >= cost {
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
            if self.can_contest(site, id, guard, true) || self.can_draw_for_steal(site, change, id)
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
        if reserve + self.bank().refund < later {
            return None;
        }
        let winning = near_win(r, prize);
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
        let first = toll + i64::from(text.steal_fee);
        if first < 4 {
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
