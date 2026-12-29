//! A payoff requiring all three central successes can justify a run
//! that produces no access. Budget the whole turn before starting it.
use super::*;
use trace7_rules::cards::{
    Event, effects,
    selection::{RunInstruction, RunnerPile},
};

fn reset(d: &Definition) -> bool {
    d.requires_all_centrals()
        && d.play
            .contains(&Effect::RunInstruction(RunInstruction::TrashDefenses))
}
fn cache(d: &Definition) -> bool {
    d.ai.iter().any(|h| matches!(h, Hint::RemoveForClicks(1..)))
}
fn install_host(d: &Definition, id: PrintId) -> bool {
    d.program_host
        .is_some_and(|h| h.waive_memory && (h.accepts)(id))
}

impl Seat<'_> {
    /// Carry program credits between visits, with ordinary money
    /// and any qualifiers on it budgeted separately for each site.
    pub(super) fn sweep_accounts(&self) -> AbilityFunds {
        let mut held = self
            .missing_centrals()
            .next()
            .map(|site| self.runner_accounts(site).program)
            .unwrap_or_default();
        held.retain_ordinary(0);
        held
    }

    /// Allocate limited payments once across all unfinished visits. Keep
    /// one card for the payoff and spend no extra clicks on subroutines.
    pub(super) fn sweep_allocation(&self, held: &AbilityFunds) -> Option<allocation::Plan<'_>> {
        self.allocate_prepared(
            self.missing_centrals().flat_map(|s| s.ice.iter().rev()),
            (self.hand.len() as i64 - 1).max(0),
            Some(allocation::Bank::Sweep(held)),
            0,
            None,
            BreakGoal::Pass,
        )
    }

    /// Both the payoff search and the grade of an individual setup
    /// run must reach the same central successes. Keep allowance for
    /// one stored break across the whole plan, and spend a site's
    /// temporary balance only on that visit.
    pub(super) fn sweep_payment(
        &self,
        site: &Server,
        mut temporary: i64,
        deny_outer: bool,
        held: &mut AbilityFunds,
        stored: &mut bool,
        grip: &mut i64,
        plan: Option<&allocation::Plan<'_>>,
    ) -> Option<i64> {
        if !self.arrival_succeeds(&site.id) {
            return None;
        }
        let mut total = tolls::passing(site) * site.ice.len() as i64;
        for (i, ice) in site.ice.iter().rev().enumerate() {
            if !ice.rezzed {
                if !deny_outer || i != 0 {
                    total += 2;
                }
                continue;
            }
            *grip -= tolls::layer_damage(ice);
            if *grip < 1 {
                return None;
            }
            let cost = LayerCost::enter(ice);
            let cost = if self.breaks_needed(ice) == 0 {
                cost
            } else if let Some(payment) = plan.and_then(|p| p.layer(ice)) {
                let payment = payment?;
                *grip -= payment.price.grip;
                if *grip < 1 || payment.clicks > 0 {
                    return None;
                }
                cost.plus(payment.bill(ice))
            } else if let Some(rows) = self.row_bill(ice, 0, BreakGoal::Pass, held) {
                cost.plus(rows)
            } else if *stored {
                let (_, price) = self.stored_break(ice, held)?;
                *stored = false;
                cost.plus(price)
            } else {
                return None;
            };
            let bill = cost.quote(temporary, held);
            bill.debit(held)?;
            temporary -= bill.temporary;
            total += bill.pool;
        }
        Some((total - temporary).max(0))
    }

    pub(crate) fn keep_sweep(&self, a: &Offer, d: &Definition) -> Option<i64> {
        let has_sweep = self
            .own
            .is_some_and(|deck| deck.keys().any(|id| definition(*id).is_some_and(reset)));
        if !has_sweep {
            return None;
        }
        if d.requires_all_centrals()
            && !self
                .hand
                .iter()
                .any(|p| p.id == a.id && Some(&p.uid) != a.card.as_ref())
        {
            return Some(-240);
        }
        crate::accounts::enters_from_heap(a.id?).then_some(280)
    }
    /// Compare defenses lost to the active rig removed. Facedown
    /// strategies pay a lower price for the same reset.
    fn valuable_reset(&self, paid: Option<&str>) -> bool {
        let defending = self
            .view
            .servers
            .iter()
            .map(|s| s.root.len() + s.ice.len())
            .sum::<usize>();
        let installed = self
            .rig()
            .filter(|p| {
                Some(p.uid.as_str()) != paid
                    && !p.suppressed
                    && !rules(*p).is_some_and(|d| d.modifiers.contains(&Modifier::TurnDownOnTrash))
            })
            .count();
        let recovers = self.view.runner.active_identity.is_some_and(|id| {
            effects(id, Event::TurnStarted)
                .any(|e| matches!(e, Effect::RunnerPile(RunnerPile::InstallFacedown)))
        });
        defending >= 3.max(installed + if recovers { 0 } else { 2 })
    }

    fn missing_centrals(&self) -> impl Iterator<Item = &Server> {
        self.view.servers.iter().filter(|s| {
            matches!(s.id.as_str(), "hq" | "rd" | "archives")
                && !self.view.central_runs.contains(&s.id)
        })
    }

    pub(super) fn sweep(&self) -> Option<usize> {
        let v = self.view;
        if self.level == APPRENTICE
            || !self.practice
            || v.run.is_some()
            || !matches!(v.phase, "action" | "response")
            || v.active.is_corp()
        {
            return None;
        }
        let payoff = self.hand.iter().find(|p| rules(*p).is_some_and(reset))?;
        let needed = self.missing_centrals().count();
        if self.clicks < needed as i64 + 1 || self.missing_centrals().any(boundary::denies_success)
        {
            return None;
        }
        if needed == 0 {
            return self.valuable_reset(None).then(|| {
                v.offers.iter().position(|a| {
                    a.kind == "play"
                        && a.card.as_ref() == Some(&payoff.uid)
                        && !a.secondary
                        && !a.play_warning
                })
            })?;
        }
        let mut grip = self.hand.len() as i64;
        let deny = (!v.runner.passage.outer_ice_block
            && self
                .missing_centrals()
                .any(|s| s.ice.last().is_some_and(|p| !p.rezzed)))
        .then(|| {
            v.offers.iter().position(|a| {
                a.kind == "ability"
                    && !a.early_answer
                    && rules(a).is_some_and(|d| {
                        d.abilities.iter().any(|b| {
                            b.effects()
                                .contains(&Effect::Runner(RunnerEffect::BlockOuterIce))
                        })
                    })
            })
        })
        .flatten();
        if v.phase == "response" && deny.is_none() {
            return None;
        }
        if !self.valuable_reset(deny.and_then(|i| v.offers[i].card.as_deref())) {
            return None;
        }
        let mut cash = self.credits - i64::from(printed(payoff)?.cost.unwrap_or_default());
        let mut clicks = self.clicks - 1;
        let mut selected = None;
        let mut best = i64::MIN;
        let mut held = self.sweep_accounts();
        let plan = self.sweep_allocation(&held);
        for site in self.missing_centrals() {
            let offered = v.offers.iter().enumerate().find(|(_, a)| {
                a.kind == "run" && !a.early_answer && a.server.as_ref() == Some(&site.id)
            });
            if let Some((index, a)) = offered {
                clicks -= a.click_cost.max(1);
                cash -= cost(a);
                let value = self.rank(a);
                if value > best {
                    best = value;
                    selected = Some(index);
                }
            } else if v.phase == "response" {
                // Paid abilities precede click menus. Recheck live offers
                // and all costs after the outermost rez denial resolves.
                clicks -= 1;
            } else {
                return None;
            }
            let deny_outer = v.runner.passage.outer_ice_block || deny.is_some();
            cash -= self.sweep_payment(
                site,
                v.corp.bad_pub,
                deny_outer,
                &mut held,
                &mut false,
                &mut grip,
                plan.as_ref(),
            )?;
        }
        if cash < 0 || clicks < 0 {
            return None;
        }
        deny.or(selected)
    }

    pub(crate) fn success_payoff(&self, server: &str) -> bool {
        self.success_payoff_after(server, self.clicks)
    }

    /// The current success covers one missing central. Each other
    /// central costs a click and the payoff event needs the last one.
    pub(super) fn success_payoff_after(&self, server: &str, remaining: i64) -> bool {
        if !self.practice
            || self.level == APPRENTICE
            || !matches!(server, "hq" | "rd" | "archives")
            || self.view.central_runs.iter().any(|s| s == server)
            || self.missing_centrals().any(boundary::denies_success)
        {
            return false;
        }
        self.hand.iter().any(|p| {
            rules(p).is_some_and(reset)
                && printed(p).is_some_and(|c| i64::from(c.cost.unwrap_or_default()) <= self.credits)
        }) && remaining >= self.missing_centrals().count() as i64
            && self.valuable_reset(None)
    }

    pub(super) fn facedown_offer(&self) -> Option<usize> {
        let v = self.view;
        if v.phase == "action" {
            return self.refill_sacrifices();
        }
        if v.phase != "choice"
            || !effects(v.focus.as_ref()?.id?, Event::TurnStarted)
                .any(|e| matches!(e, Effect::RunnerPile(RunnerPile::InstallFacedown)))
        {
            return None;
        }
        let skip = || {
            v.offers
                .iter()
                .position(|a| a.answer == Some(false) || a.mode.as_deref() == Some("decline"))
        };
        if self.hand.len() <= 2
            || self.sacrifice_supply() >= 3 && self.hand.len() as i64 <= v.runner.limit
        {
            return skip();
        }
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == "select" && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
            })
            .max_by_key(|(_, a)| {
                if self
                    .hand
                    .iter()
                    .any(|p| p.id == a.id && Some(&p.uid) != a.card.as_ref())
                {
                    return 12;
                }
                if self.rig().any(|p| p.id == a.id && !p.suppressed) {
                    return 11;
                }
                if rules(*a).is_some_and(|d| reset(d) || self.needs_sacrifice_shield(d)) {
                    return -35;
                }
                if printed(*a).is_some_and(|p| p.kind == Kind::Program) {
                    return -10;
                }
                if rules(*a).is_some_and(|d| income(d) || d.pays_after_run()) {
                    return -10;
                }
                -3
            })
            .map(|(i, _)| i)
    }

    pub(super) fn reserve_clicks(&self) -> Option<usize> {
        let v = self.view;
        if self.level == APPRENTICE || !self.practice || v.run.is_some() {
            return None;
        }
        if let Some(p) = v.focus.as_ref().filter(|p| rules(*p).is_some_and(cache)) {
            if let Some(index) = v.offers.iter().position(|a| a.answer == Some(true)) {
                return Some(index);
            }
            let id = p.id?;
            return v.offers.iter().position(|a| {
                a.pick_purpose == Some("host") && rules(a).is_some_and(|d| install_host(d, id))
            });
        }
        if v.phase != "action" || v.active.is_corp() {
            return None;
        }
        let burst = self.hand.iter().find(|p| rules(*p).is_some_and(cache))?;
        let id = burst.id?;

        let play =
            |a: &Offer| a.kind == "play" && !a.secondary && !a.play_warning && !a.early_answer;
        if self.grip_install(id).space() >= 0
            || self.rig().filter_map(rules).any(|d| install_host(d, id))
        {
            return v
                .offers
                .iter()
                .position(|a| play(a) && a.card.as_ref() == Some(&burst.uid));
        }
        v.offers.iter().position(|a| {
            play(a)
                && rules(a).is_some_and(|d| install_host(d, id))
                && a.id
                    .is_some_and(|host| self.grip_install(host).space() >= 0)
        })
    }
}
