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
    /// Reserve a grip card for the payoff and carry each physical balance
    /// across all unfinished visits. The requested event grant is local
    /// to its target, as is each visit's fresh bad publicity allowance.
    pub(super) fn sweep_balance(
        &self,
        cash: i64,
        extra: Option<(&Server, i64)>,
        deny_outer: bool,
        mut stored: bool,
    ) -> Option<i64> {
        use allocation::Crossing::*;
        let mut grip = self.hand.len() as i64;
        if cash < 0 || grip < 1 {
            return None;
        }
        let first = self.missing_centrals().next()?;
        let held = self.runner_accounts(first).program;
        let mut funds = RouteFunds::sweep(cash, held, self.run_funds());
        let mut steps = Vec::new();
        for site in self.missing_centrals() {
            if !self.arrival_succeeds(&site.id) {
                return None;
            }
            let bonus = extra
                .filter(|(target, _)| target.id == site.id)
                .map_or(0, |(_, n)| n);
            steps.push(Visit(&site.id, self.view.corp.bad_pub + bonus));
            for (i, ice) in site.ice.iter().rev().enumerate() {
                let mut fee = tolls::passing(site);
                if ice.rezzed {
                    grip -= tolls::layer_damage(ice);
                    if grip < 1 {
                        return None;
                    }
                    fee += LayerCost::enter(ice).total();
                } else if !deny_outer || i != 0 {
                    fee += 2;
                }
                if fee > 0 {
                    steps.push(Fee(fee));
                }
                if ice.rezzed && self.breaks_needed(ice) > 0 {
                    steps.push(Layer(ice));
                }
            }
        }
        // Allocate limited payments and settle the chosen route against
        // the same sequence, including entry costs before every break.
        let plan = self.allocate_prepared(
            steps.iter().filter_map(|step| match *step {
                Layer(ice) => Some(ice),
                _ => None,
            }),
            grip - 1,
            allocation::Bank::Sweep(&funds, &steps),
            0,
            None,
            BreakGoal::Pass,
        );
        for step in steps {
            let Layer(ice) = step else {
                funds.advance(step, allocation::Limit::Funded)?;
                continue;
            };
            let bill = if let Some(payment) = plan.as_ref().and_then(|p| p.layer(ice)) {
                let payment = payment?;
                grip -= payment.price.grip;
                if grip < 1 || payment.clicks > 0 {
                    return None;
                }
                payment.bill(ice)
            } else if let Some(rows) = self.row_bill(ice, 0, BreakGoal::Pass, &funds.held) {
                rows
            } else if stored {
                let (_, price) = self.stored_break(ice, &funds.held)?;
                stored = false;
                price
            } else {
                return None;
            };
            funds.pay(bill)?;
        }
        Some(funds.pool)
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
        let recovers = self.identities().any(|source| {
            effects(source.print, Event::TurnStarted)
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
                    a.kind == OfferKind::Play
                        && a.card.as_ref() == Some(&payoff.uid)
                        && !a.secondary
                        && !a.play_warning
                })
            })?;
        }
        let deny = (!v.runner.passage.outer_ice_block
            && self
                .missing_centrals()
                .any(|s| s.ice.last().is_some_and(|p| !p.rezzed)))
        .then(|| {
            v.offers.iter().position(|a| {
                a.kind == OfferKind::Ability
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
        for site in self.missing_centrals() {
            let offered = v.offers.iter().enumerate().find(|(_, a)| {
                a.kind == OfferKind::Run && !a.early_answer && a.server.as_ref() == Some(&site.id)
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
        }
        if clicks < 0 {
            return None;
        }
        let deny_outer = v.runner.passage.outer_ice_block || deny.is_some();
        self.sweep_balance(cash, None, deny_outer, false)?;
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
                a.kind == OfferKind::Select
                    && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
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
                a.pick_purpose == Some(PickPurpose::Host)
                    && rules(a).is_some_and(|d| install_host(d, id))
            });
        }
        if v.phase != "action" || v.active.is_corp() {
            return None;
        }
        let burst = self.hand.iter().find(|p| rules(*p).is_some_and(cache))?;
        let id = burst.id?;

        let play = |a: &Offer| {
            a.kind == OfferKind::Play && !a.secondary && !a.play_warning && !a.early_answer
        };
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
