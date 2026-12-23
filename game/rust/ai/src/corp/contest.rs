//! Price a direct next-turn contest using only visible resources.
//! A costly encounter need not cost credits: damage may be survivable
//! and a bioroid can trade otherwise unused clicks for passage.
use super::*;
use defense::Guard;
use trace7_rules::cards::{CompanionSpend, Cost, Event, RunnerEffect, bonuses::Spend, effects};

impl Seat<'_> {
    pub(super) fn run_funding(&self, site: &Server) -> i64 {
        let spend = Spend::Run {
            central: !remote(site),
            hq: site.id == "hq",
        };
        self.view.corp.bad_pub
            + self
                .rig()
                .filter(|p| !p.suppressed && p.counters.credit > 0)
                .filter_map(|p| {
                    let d = rules(p)?;
                    // This is the budget available to operate breakers on
                    // the route. Count each physical balance at most once.
                    let accepts = d.hosted_credits.is_some_and(|f| f(spend))
                        || d.bonuses.recurring.is_some_and(|r| (r.accepts)(spend))
                        || d.modifiers.iter().any(|m| {
                            matches!(
                                m,
                                Modifier::RunCredits
                                    | Modifier::AbilityCredits(_)
                                    | Modifier::CompanionCredits {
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
        let mut bank = self.view.runner.credits + spare;
        let mut payouts = Vec::new();
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let Some(d) = definition(id) else { continue };
            let mut viruses = p.counters.virus;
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
        bank + payouts.into_iter().take(spare as usize).sum::<i64>()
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

    pub(super) fn exposes_score(&self, id: PrintId, site: &Server, guard: Guard) -> bool {
        let c = &self.view.corp;
        let r = &self.view.runner;
        if c.deck <= 2 || guard.stop {
            return false;
        }
        if crate::prizes::prize(id, false).is_some_and(|points| near_win(r, points as i64))
            && self.can_contest(site, id, guard, true)
        {
            return true;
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
