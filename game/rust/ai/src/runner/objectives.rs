//! Predict the benefits tied to a particular route and reserve the cost
//! of a follow-up event before committing the last spare click.
use super::*;
use trace7_rules::cards::{
    Central, Condition, Cost, Event, Redirect,
    ability::Encounter,
    selection::{Aside, RunnerPile},
};

pub(super) fn hosted_breaks(rule: &Definition, counters: i64) -> usize {
    rule.abilities
        .iter()
        .filter_map(|a| {
            let Encounter::Break {
                count,
                host_only: true,
                repeatable,
            } = a.encounter()?
            else {
                return None;
            };
            let Cost::Virus(price) = a.cost else {
                return None;
            };
            let batches = counters.checked_div(i64::from(price))?;
            Some(
                usize::from(count)
                    * usize::try_from(if repeatable { batches } else { batches.min(1) }).ok()?,
            )
        })
        .max()
        .unwrap_or(0)
}

impl Seat<'_> {
    /// A Runner can plan an approach redirect only with the stealth
    /// credits actually available. The target itself is selected later.
    pub(super) fn redirect_bonus(&self, lane: &str, via: Option<PrintId>) -> Option<i64> {
        let route = *definition(via?)?.run_notes.redirect?;
        if route.origin().id() != lane {
            return None;
        }
        match route {
            Redirect::Forced { .. } => Some(280),
            Redirect::Optional {
                stealth, choices, ..
            } => {
                let bank: i64 = self
                    .rig()
                    .filter(|p| {
                        !p.suppressed && printed(*p).is_some_and(|id| id.has_subtype("stealth"))
                    })
                    .map(|p| p.counters.credit)
                    .sum();
                if bank < i64::from(stealth) {
                    return None;
                }
                // A redirect can collect the first HQ bonus even on an
                // Archives approach. Ice on the new server was never met.
                let hq = self.view.corp.hand_size > 0
                    && !self.memory.runs.reached_server("hq")
                    && self
                        .rig()
                        .filter(|p| !p.suppressed)
                        .filter_map(rules)
                        .any(|d| {
                            d.modifiers
                                .iter()
                                .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
                        });
                let unbroken = self.server(lane).ice.is_empty()
                    && self.view.runner.identity_used.first() != Some(&true)
                    && self
                        .view
                        .runner
                        .active_identity
                        .and_then(definition)
                        .is_some_and(|d| {
                            choices.iter().any(|choice| {
                                let event = match choice.destination {
                                    Central::Hq => Event::HqBreach,
                                    Central::Rd => Event::RdBreach,
                                    Central::Archives => return false,
                                };
                                d.reaction(event)
                                    .and_then(|r| r.unbroken_access_count())
                                    .is_some()
                            })
                        });
                Some(390 + 150 * (i64::from(hq) + i64::from(unbroken)))
            }
        }
    }

    pub(crate) fn redirect_choice(&self, a: &Offer) -> Option<i64> {
        let route = *definition(self.view.run.as_ref()?.source?)?
            .run_notes
            .redirect?;
        let Redirect::Optional { choices, .. } = route else {
            return None;
        };
        let option = choices
            .iter()
            .find(|o| Some(o.destination.id()) == a.mode.as_deref())?;
        let site = option.destination.id();
        if option.destination == Central::Archives {
            return Some(if self.view.corp.discard.iter().any(agenda) {
                150
            } else {
                0
            });
        }
        let value = match option.destination {
            Central::Hq if self.view.corp.hand_size == 0 => -10,
            Central::Hq
                if self.rig().filter_map(rules).any(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
                }) =>
            {
                80
            }
            Central::Hq => 40,
            _ => 50,
        };
        Some(value - 30 * i64::from(self.memory.runs.reached_server(site)))
    }

    pub(super) fn accessory_price(&self, ice: &Seen) -> Option<i64> {
        let needs = ice
            .subs
            .iter()
            .filter(|r| !r.fired && !r.broken && self.threat(r) > 0)
            .count();
        if needs == 0 {
            return None;
        }
        let marked = self
            .rig()
            .filter(|p| !p.suppressed && p.marked_ice.as_ref() == Some(&ice.uid))
            .filter_map(rules)
            .flat_map(|d| d.abilities)
            .filter_map(|a| match (a.cost, a.encounter()) {
                (
                    Cost::TrashAndPay(0),
                    Some(Encounter::Break {
                        count,
                        host_only: false,
                        ..
                    }),
                ) => Some(usize::from(count)),
                _ => None,
            })
            .sum::<usize>();
        let coverage = ice
            .hosted
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(|p| Some(hosted_breaks(rules(p)?, p.counters.virus)))
            .sum::<usize>();
        // A limited breaker can leave a harmless credit loss unbroken.
        // Reserve its value before deciding whether the access is affordable.
        let available = marked + coverage;
        if available == 0 {
            return None;
        }
        let unpaid = needs.saturating_sub(available);
        if unpaid == 0 {
            return Some(0);
        }
        let mut fees: Vec<_> = ice
            .subs
            .iter()
            .filter(|r| {
                self.threat(r) > 0
                    && r.effect.end.is_none()
                    && !r.effect.no_steal
                    && r.effect.damage.is_none()
            })
            .filter_map(|r| r.effect.credit_loss)
            .collect();
        fees.sort_unstable();
        Some(fees.get(..unpaid)?.iter().sum())
    }

    pub(crate) fn central_payoff(&self, d: &Definition) -> bool {
        d.requires.contains(&Condition::AllCentrals)
            && d.play.iter().any(|fx| match fx {
                Effect::Aside(Aside::FromTop(_)) => self.view.corp.deck > 0,
                Effect::RunnerPile(RunnerPile::TrashCorp(n)) => {
                    self.view
                        .servers
                        .iter()
                        .map(|s| s.ice.len() + s.root.len())
                        .sum::<usize>()
                        >= usize::from(*n)
                }
                _ => false,
            })
    }

    fn central_reward(&self, target: &Server, funding: i64, fee: i64) -> Option<i64> {
        if self.level != ARCHITECT
            || self.view.heist.is_some()
            || self.view.mission.is_some()
            || !matches!(target.id.as_str(), "hq" | "rd" | "archives")
            || self.view.central_runs.contains(&target.id)
        {
            return None;
        }
        let completed = self.view.central_runs.len();
        if self.clicks <= 3 - completed as i64 || (target.id == "archives" && completed < 2) {
            return None;
        }
        let reserve = self
            .hand
            .iter()
            .filter(|p| rules(*p).is_some_and(|d| self.central_payoff(d)))
            .map(|p| i64::from(printed(p).and_then(|f| f.cost).unwrap_or(0)))
            .min()?;
        let mut remaining = self.credits - fee - reserve;
        let mut allocated = false;
        for server in self.view.servers.iter().filter(|s| {
            matches!(s.id.as_str(), "hq" | "rd" | "archives")
                && !self.view.central_runs.contains(&s.id)
        }) {
            let mut toll = 0;
            for ice in server.ice.iter().rev() {
                if !ice.rezzed {
                    toll += 2;
                } else if ice.subs.iter().any(|row| self.threat(row) > 0) {
                    toll += self.route_price(ice).or_else(|| {
                        if allocated {
                            return None;
                        }
                        let (_, price) = self.stored_break(ice)?;
                        allocated = true;
                        Some(price)
                    })?;
                }
            }
            remaining -= (toll - if server.id == target.id { funding } else { 0 }).max(0);
        }
        if remaining < 0 {
            return None;
        }
        // An extra paid access is only valuable if the breach remains
        // affordable after the other centrals and defensive follow-up.
        let spare = self.clicks - (4 - completed as i64);
        let threat = self.view.runner.points.max(self.view.corp.points);
        if self.opponent.is_some()
            && self.view.corp.deck > 0
            && (spare > 0 || threat >= 4)
            && self
                .hand
                .iter()
                .filter_map(rules)
                .flat_map(|d| d.play)
                .any(|e| matches!(e, Effect::Aside(Aside::FromTop(_))))
            && (self.view.runner.points >= 4
                || self.can_recover(
                    self.hand.len() as i64 - 1,
                    remaining,
                    spare,
                    self.view.runner.deck,
                    threat,
                    false,
                ))
        {
            [450, 800, 1400].get(completed).copied()
        } else {
            [200, 500, 1400].get(completed).copied()
        }
    }

    pub(super) fn run_objective(
        &self,
        site: &Server,
        via: Option<PrintId>,
        funding: i64,
        fee: i64,
        refund: i64,
    ) -> i64 {
        let payoff = self.central_reward(site, funding, fee).unwrap_or_default();
        let Some(rule) = via.and_then(definition) else {
            return payoff;
        };
        if rule
            .hosted_credits
            .is_some_and(|spend| spend(trace7_rules::cards::bonuses::Spend::OwnRun))
            && self
                .rig()
                .any(|p| p.id == via && !p.suppressed && p.counters.credit > 0)
        {
            return payoff + 35;
        }
        if let Some(n) = rule.modifiers.iter().find_map(|m| match *m {
            Modifier::ReplaceRevealTrash(n) => Some(n),
            _ => None,
        }) && self.view.corp.deck >= i64::from(n)
        {
            return payoff + 230;
        }
        for hint in rule.ai {
            if let Hint::SuccessTransfer {
                maximum,
                multiplier,
                tags,
            } = *hint
            {
                let credits = self.view.corp.credits.min(i64::from(maximum));
                let gain = credits * i64::from(multiplier);
                let likes_tags = self
                    .rig()
                    .filter_map(rules)
                    .any(|d| d.tagged_central_access().is_some());
                let premium = if tags == 0 {
                    0
                } else if likes_tags {
                    100
                } else if self.clicks <= 1 {
                    -280
                } else {
                    -100
                };
                return payoff + gain * 75 + credits * 35 + premium;
            }
        }
        payoff + 100 * refund
    }
}
