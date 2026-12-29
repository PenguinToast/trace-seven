//! Predict the benefits tied to a particular route and reserve the cost
//! of a follow-up event before committing the last spare click.
use super::*;
use trace7_rules::cards::{
    Central, Cost, Event, Redirect,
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
    /// Each attachment can spend its own counters, plus one shared pool
    /// for the entire ice. Count that pool only on the copy it helps most.
    pub(crate) fn hosted_coverage(&self, ice: &Seen, next_turn: bool, purged: bool) -> usize {
        let mut own = 0;
        let mut shared = 0;
        for tool in ice
            .hosted
            .iter()
            .filter(|p| !p.suppressed && !self.break_locked(&p.uid))
        {
            let Some(d) = rules(tool) else { continue };
            let refill = if next_turn {
                tool.id
                    .into_iter()
                    .flat_map(|id| trace7_rules::cards::effects(id, Event::TurnStarted))
                    .filter_map(|e| match e {
                        Effect::AddVirus(n) => Some(i64::from(n)),
                        _ => None,
                    })
                    .sum::<i64>()
            } else {
                0
            };
            let local = hosted_breaks(d, self.virus_stock(tool, purged) + refill);
            own += local;
            shared =
                shared.max(hosted_breaks(d, self.counted_viruses(tool, purged) + refill) - local);
        }
        own + shared
    }

    /// Across an open approach the redirect payment cannot be spent
    /// breaking ice first. Compare the resulting central samples, with
    /// the same allowance and paid-access budget as an ordinary arrival.
    /// Reconsider when the actual redirect menu opens.
    pub(crate) fn open_redirect(&self, via: PrintId) -> Option<Central> {
        let Redirect::Optional {
            from: Central::Archives,
            only_on_success: false,
            stealth,
            choices,
            ..
        } = *definition(via)?.run_notes.redirect?
        else {
            return None;
        };
        if self.corp()
            || self.level != ARCHITECT
            || self.opponent.is_none()
            || self.view.mission.is_some()
            || self.view.heist.is_some()
        {
            return None;
        }
        let live = self.view.run.as_ref();
        if let Some(run) = live
            && run.source == Some(via)
            && run.server != "archives"
        {
            return choices
                .iter()
                .find(|o| o.destination.id() == run.server)
                .map(|o| o.destination);
        }
        let entry = self.server("archives");
        if !entry.ice.is_empty()
            || !entry.root.is_empty()
            || self.view.corp.discard.iter().any(agenda)
            || !self
                .rig()
                .any(|p| p.id == Some(via) && p.redirect_funding.now)
        {
            return None;
        }
        let grip = self.hand.len() as i64;
        let clicks = self.clicks - i64::from(live.is_none());
        let mut best = None;
        let mut stay = None;
        for option in choices {
            let target = option.destination;
            if target == Central::Archives {
                stay = Some(target);
                continue;
            }
            let site = self.server(target.id());
            if !site.root.is_empty() {
                // This short comparison can't certify the destination
                // toll or an opportunity to remove its root.
                return None;
            }
            if self.central_danger(target.id(), grip).is_some() {
                continue;
            }
            let rd = target == Central::Rd;
            let empty = if rd {
                self.view.corp.deck == 0
            } else {
                self.view.corp.hand_size == 0
            };
            if empty {
                continue;
            }
            let extra = self.unbroken_bonus(rd, Some(true)) - self.unbroken_bonus(rd, None);
            let quota = Access::Extra(extra.clamp(0, 255) as u8);
            let bank = self.credits + self.successful_run_income(target.id());
            // Reserve the redirect from installed accounts, then
            // price any optional purchase from what remains.
            let paid = self.paid_access_bonus(
                site,
                self.access_width(rd, quota, None),
                None,
                bank,
                i64::from(stealth),
            );
            let (width, price) = paid.map_or((extra, 0), |p| (extra + p.extra, p.pool));
            let funds = access::Funding {
                cash: bank - price,
                temporary: self.view.corp.bad_pub,
                restricted_spent: 0,
                cards: grip,
            };
            let quota = Access::Extra(width.clamp(0, 255) as u8);
            let sample = self.central_sample(site, quota, None, funds, clicks)?;
            let value = sample.reward - 58 * price;
            let rank = (sample.includes_winner, value);
            if value > 0 && best.is_none_or(|(_, v)| rank > v) {
                best = Some((target, rank));
            }
        }
        best.map(|(target, _)| target).or(stay)
    }

    /// A Runner can plan an approach redirect only with the stealth
    /// credits actually available. The target itself is selected later.
    pub(super) fn redirect_bonus(&self, lane: &str, via: Option<PrintId>) -> Option<i64> {
        let route = *definition(via?)?.run_notes.redirect?;
        if route.origin().id() != lane {
            return None;
        }
        match route {
            Redirect::Forced { .. } => None,
            Redirect::Optional {
                stealth, choices, ..
            } => {
                if self.open_redirect(via?) == Some(Central::Archives) {
                    return Some(0);
                }
                if stealth > 0 && !self.rig().any(|p| p.id == via && p.redirect_funding.now) {
                    return None;
                }
                // A redirect can collect the first HQ bonus even on an
                // Archives approach. Ice on the new server was never met.
                let hq = self.view.corp.hand_size > 0 && self.first_hq_bonus();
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
        if let Some(target) = self.open_redirect(self.view.run.as_ref()?.source?) {
            return Some(if option.destination == target { 150 } else { 0 });
        }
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
            Central::Hq if self.first_hq_bonus() => 80,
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
            .filter(|p| {
                !p.suppressed
                    && !self.break_locked(&p.uid)
                    && p.marked_ice.as_ref() == Some(&ice.uid)
            })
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
        let coverage = self.hosted_coverage(ice, false, false);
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
            .filter_map(|r| r.credit_loss())
            .collect();
        fees.sort_unstable();
        Some(fees.get(..unpaid)?.iter().sum())
    }

    pub(crate) fn central_payoff(&self, d: &Definition) -> bool {
        d.requires_all_centrals()
            && (d
                .score_on(Event::Played, trace7_rules::Side::Runner)
                .is_some_and(|n| n > 0)
                || d.play.iter().any(|fx| match fx {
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
                }))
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
        let mut grip = self.hand.len() as i64;
        let mut remaining = self.credits - fee - reserve;
        let mut stored = true;
        let mut held = self.sweep_accounts();
        let plan = self.sweep_allocation(&held);
        for server in self.view.servers.iter().filter(|s| {
            matches!(s.id.as_str(), "hq" | "rd" | "archives")
                && !self.view.central_runs.contains(&s.id)
        }) {
            let extra = if server.id == target.id { funding } else { 0 };
            remaining -= self.sweep_payment(
                server,
                self.view.corp.bad_pub + extra,
                self.view.runner.passage.outer_ice_block,
                &mut held,
                &mut stored,
                &mut grip,
                plan.as_ref(),
            )?;
        }
        if remaining < 0 {
            return None;
        }
        // The movement budget above pays the cheapest eligible payoff.
        // Check the actual point event's price before promoting the route.
        if self.hand.iter().any(|p| {
            let price = i64::from(printed(p).and_then(|f| f.cost).unwrap_or(0));
            price <= remaining + reserve
                && rules(p).is_some_and(|d| {
                    self.central_payoff(d)
                        && d.score_on(Event::Played, trace7_rules::Side::Runner)
                            .is_some_and(|n| near_win(&self.view.runner, n.into()))
                })
        }) {
            return Some(1600);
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
        // A successful run may grant two distinct rewards. Value the
        // printed choices once, never as money for the approach.
        if let Some(menu) = Self::success_menu(via)
            && Self::mode_draw(via) > 0
        {
            let useful = menu
                .choices
                .iter()
                .filter(|o| self.run_mode_value(o.reward) > 0)
                .count();
            return payoff + 175 * useful.min(menu.limit(0)) as i64;
        }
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
        payoff + 100 * refund
    }
}
