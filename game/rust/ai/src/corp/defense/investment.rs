//! Estimate whether rezzing or giving up an existing layer materially
//! changes the Runner's options during this approach.
use super::*;
use trace7_rules::observation::Run;

impl Guard {
    fn pressure(self) -> f64 {
        self.tax + self.grip as f64
    }

    /// Do not treat optional pressure (taking damage, tags or discarding
    /// a program) as a guaranteed stop. A spare click can substitute for
    /// credits on some layers, but cannot pay a second toll as well.
    fn denies_entry(self, credits: i64, clicks: i64) -> bool {
        let clicks = clicks - self.forced_clicks;
        self.stop
            || clicks < 0
            || self.toll > credits
            || self.gate.is_some_and(|(pay, spend)| {
                self.toll + pay > credits && (spend == 0 || spend > clicks)
            })
    }
}

/// Compare the routes that remain after paying and passing. Price only
/// the approached ice and what lies inside it. Both routes share the
/// normal coverage model (including search, finite powers and upgrades).
struct Approach {
    pay: Guard,
    pass: Guard,
    bypass: bool,
}

impl Seat<'_> {
    /// Only the unpassed part of the route can still change. Keep any
    /// automatic bypass and the rez order when comparing two defenses.
    fn remaining_defense(
        &self,
        run: &Run,
        site: &Server,
        count: usize,
        price: impl FnOnce(i64, Layer<'_>) -> Guard,
    ) -> (Guard, bool) {
        let opened = usize::from(self.view.runner.passage.encounters);
        let via = run.source.filter(|&id| {
            definition(id).is_some_and(|d| {
                d.run_notes.automatic.is_some() || !d.run_notes.bypasses.is_empty()
            })
        });
        let Some(source) = via else {
            return (price(self.credits, Layer::Inside(count)), false);
        };
        let inners = site.ice.iter().take(count).rev();
        let route = self.event_route(site, inners, self.credits, source, opened);
        (route.evaluate(self.credits, price), route.bypass)
    }

    fn approach_routes(&self, run: &Run, site: &Server, pos: usize) -> Approach {
        let forecast = |count| {
            self.remaining_defense(run, site, count, |budget, layers| {
                self.coverage_with(site, budget, layers)
            })
        };
        let (pay, bypass) = forecast(pos + 1);
        let (pass, _) = forecast(pos);
        Approach { pay, pass, bypass }
    }

    /// The HQ payment and the later installed-card prompt buy the same
    /// effect. Price it once per observation, then requote after payment
    /// in case a trash reaction changed the rig or the remaining ice.
    pub(in crate::corp) fn break_lock_choice(&self, a: &Offer) -> Option<i64> {
        if !crate::encounter::hq_break_lock(self.view.focus.as_ref()?.id?) {
            return None;
        }
        if a.answer == Some(false) {
            return Some(1);
        }
        if a.kind != OfferKind::Select {
            return None;
        }
        let uid = a.card.as_ref()?;
        let run = self.view.run.as_ref()?;
        if self.hand.iter().any(|p| &p.uid == uid) {
            return Some(self.break_lock_value(run) - self.hq_preservation(a.id?));
        }
        let bids = self
            .estimates
            .break_locks
            .get_or_init(|| self.break_lock_bids(run, false));
        Some(
            bids.iter()
                .find(|(id, _)| id == uid)
                .map_or(0, |&(_, value)| value),
        )
    }

    fn break_lock_value(&self, run: &Run) -> i64 {
        self.estimates
            .break_locks
            .get_or_init(|| self.break_lock_bids(run, true))
            .iter()
            .map(|(_, value)| *value)
            .max()
            .unwrap_or(0)
    }

    fn break_lock_bids(&self, run: &Run, paying: bool) -> Vec<(String, i64)> {
        let site = self.server(&run.server);
        let cash = self.runner_funds(site).ordinary;
        let runner = &self.view.runner;
        let denied = |g: Guard| g.denies_entry(cash, runner.clicks);
        // A lock is narrower than removing or blanking a card. Leave
        // accounts, bypasses, hosted cards and other copies intact.
        let route = |break_locks: &[String], include_replacements: bool| {
            let probe = Seat {
                break_locks,
                estimates: Default::default(),
                new_server: Server::default(),
                ..*self
            };
            probe
                .remaining_defense(run, site, run.ice_ahead, |budget, layers| {
                    if include_replacements {
                        probe.coverage_with(site, budget, layers)
                    } else {
                        probe.price_defense(site, budget, layers, None)
                    }
                })
                .0
        };
        let gain = |before: Guard, after: Guard| {
            // Use the same HQ preservation scale as other optional
            // discards. A stop beats a tax, but keep an agenda in hand.
            if denied(before) {
                0
            } else if denied(after) {
                160
            } else {
                (20. * (after.pressure() - before.pressure()))
                    .round()
                    .min(120.) as i64
            }
        };
        let tools = || {
            self.rig()
                .filter(|p| !p.suppressed && !self.break_locked(&p.uid))
        };
        let mut locks = self.break_locks.to_vec();
        let before = route(&locks, true);
        let mut bids = Vec::new();
        if !denied(before) {
            for tool in tools() {
                locks.push(tool.uid.clone());
                let value = gain(before, route(&locks, true));
                locks.pop();
                if value > 0 {
                    bids.push((tool.uid.clone(), value));
                }
            }
        }
        // A resumed or interrupted payment can leave a compulsory
        // choice with only redundant tools. A future replacement is not
        // a target. Prefer the cheapest installed copy that could open
        // the route alone. Never use this fallback to justify paying.
        if !paying && bids.is_empty() {
            locks.extend(tools().map(|p| p.uid.clone()));
            let blocked = route(&locks, false);
            let mut cheapest = f64::INFINITY;
            for i in self.break_locks.len()..locks.len() {
                let uid = locks.remove(i);
                let alone = route(&locks, false);
                locks.insert(i, uid.clone());
                if gain(alone, blocked) > 0 && alone.pressure() < cheapest {
                    cheapest = alone.pressure();
                    bids.clear();
                    bids.push((uid, 1));
                }
            }
        }
        bids
    }

    /// Compare the surviving scoring plans across rooms. The Runner may
    /// accept a stop and keep their bank, or pay and collect a reward.
    /// Neither a discretionary payment nor a rebate is assured.
    fn contest_elsewhere(
        &self,
        site: &Server,
        pass: Guard,
        pay: Guard,
        price: i64,
    ) -> Option<bool> {
        use crate::{plans::Value, runner::race::Wallet};
        let v = self.view;
        let run = v.run.as_ref()?;
        if run.source.is_some()
            || run.no_spend
            || site.id == "hq" && self.hq_income()
            || pass.paid != 0
            || pay.paid != price
        {
            return None;
        }
        if site.root_contents().any(agenda)
            || !v.servers.iter().any(|s| s.root_contents().any(agenda))
        {
            return None;
        }
        let start = self.balances();
        let funds = self.runner_funds(site).ordinary;
        let reward = self.successful_run_income(&site.id);
        let value =
            |wallet| Value::new(0.).contest(self.projected_race(wallet, Some(&site.id), &[], None));
        let race = |guard: Guard, corp| {
            if guard.gate.is_some() || guard.bioroid > 0 || guard.grip > 0 || guard.damage > 0 {
                return None;
            }
            let bank = Wallet { corp, ..start };
            let retreat = value(bank);
            if guard.denies_entry(funds, bank.clicks) {
                return Some((retreat, Some(0.)));
            }
            // Expiring run money remains usable for this steal only.
            let access = if guard.no_spend {
                0
            } else {
                funds - guard.toll + reward
            };
            let win = if run.no_access || run.no_steal {
                Some(0.)
            } else {
                self.purchasable_breach_at(site, access, guard.purged)
                    .map(|(_, win)| win)
            };
            // Give expiring money and live accounts priority over the
            // pool. Remaining account uses and unseen tools can only help
            // the Runner, so this is a forecast, not a guaranteed score.
            let spent = (guard.toll - (funds - bank.cash).max(0)).max(0);
            let through = value(Wallet {
                cash: bank.cash - spent + reward,
                ..bank
            })
            .loss(win == Some(1.));
            Some((retreat.worst(through), win))
        };
        let (save, pass_win) = race(pass, self.credits)?;
        let (spend, pay_win) = race(pay, self.credits - price)?;
        if save == spend {
            return None;
        }
        // Leave uncertain breaches to the normal risk comparison when
        // this layer could reduce the chance of an immediate win.
        if spend < save && pass_win.is_none_or(|win| win > pay_win.unwrap_or_default()) {
            return None;
        }
        Some(spend > save)
    }

    pub(in crate::corp) fn ice_rez(&self, action: &Offer) -> i64 {
        let Some(run) = &self.view.run else { return 0 };
        let Some(current) = run
            .ice
            .as_ref()
            .filter(|ice| Some(&ice.uid) == action.card.as_ref())
        else {
            return 0;
        };
        let site = self.server(&run.server);
        let Some(pos) = site.ice.iter().position(|p| p.uid == current.uid) else {
            return 0;
        };
        let ice = &site.ice[pos];
        if self.level == ARCHITECT
            && !ice.suppressed
            && ice.id.is_some_and(|id| self.lethal_rez_discard(id))
        {
            return 200;
        }
        let objective = self.defense_objective(site, ice, action);
        let price = action.rez_pool_cost();
        let after = self.credits - price;
        let r = &self.view.runner;
        let credits = self.runner_funds(site).ordinary;
        let Approach { pay, pass, bypass } = self.approach_routes(run, site, pos);
        let stops = pay.denies_entry(credits, r.clicks) || Self::pass_reserve(ice) > r.clicks;
        let held = pass.denies_entry(credits, r.clicks);
        if pay.no_spend
            && !pass.no_spend
            && !held
            && site.root_contents().any(agenda)
            && self.scoring_guard(site, pay, self.credits).stop
        {
            return 160;
        }
        let on_rez = self.valuable_reaction(action, run);
        let refund = self.level == ARCHITECT && self.exchange_income(ice) >= price.max(1);
        if bypass && !on_rez && !refund && (held || !stops && pay.tax <= pass.tax) {
            return 0;
        }
        // A lethal row matters even on an empty central or before an
        // already active wall. Check the actual break alternatives first.
        if !bypass
            && pass_damage(ice, r).is_some_and(|n| n > r.hand_size as i64)
            && !self.flatline_blocked()
            && self
                .coverage_with(site, self.credits, Layer::Alone(ice))
                .damage
                > r.hand_size as i64
        {
            return 200;
        }
        if price > 0
            && objective.is_none()
            && self.opponent.is_none()
            && self
                .view
                .offers
                .iter()
                .any(|a| a.kind == OfferKind::Continue)
            && self.breaks_reserve(after, Some(site))
        {
            return 0;
        }
        if price > 0 && self.level > APPRENTICE {
            if held && (!stops || (!on_rez && pass.paid > after && pay.tax <= pass.tax))
                || self.reserve_upgrade(site, price)
                || self.shared_hard_policy()
                    && !on_rez
                    && !refund
                    && self.preserve_access_defense(site, pass, pay)
                || objective.is_none() && self.hold_wall(site, ice, price, on_rez)
            {
                return 0;
            }
            if self.level == ARCHITECT
                && objective.is_none()
                && !on_rez
                && !bypass
                && !held
                && let Some(rez) = self
                    .contest_elsewhere(site, pass, pay, price)
                    .or_else(|| self.protect_held(site, price, stops, pay.toll))
            {
                return if rez { 110 } else { 0 };
            }
            if objective.is_none() && self.reserve_score(site, after, stops && !held) {
                return 0;
            }
            // The same money can advance the very agenda under attack
            // when the protected lane will still stop this attempt.
            if held && self.loses_score(after) {
                return 0;
            }
        }
        if self.level == ARCHITECT {
            let prize = objective.is_some()
                || !site.root_slots().is_empty()
                || self.theft_risk(site) && !run.no_access && !run.no_steal
                || run.source.is_some()
                || self.successful_run_income(&site.id) > 0
                || site.id == "hq" && self.hq_income();
            let recurring = if bypass {
                0
            } else {
                self.investment_pressure(ice, site).0
            };
            // A layer that earns back its purchase on encounter or
            // takes at least its price from the opposing economy can
            // be worth activating even on an otherwise empty central.
            let pays_us = refund
                || !bypass
                    && (pressure::encounter_income(ice) >= price.max(1)
                        || !remote(site)
                            && after >= 3
                            && recurring + pay.toll - pass.toll >= price.max(1));
            if !prize && !pays_us && (after < 3 || self.credits < 6 || remote(site)) {
                return 0;
            }
            // A player can jack out before a later encounter. Compare
            // marginal pressure only if both purchases remain possible.
            // Spending a grip card costs a future draw. Count it here
            // without charging it again to the Runner's credit pool.
            let baseline = if pass.paid <= after {
                pass.pressure()
            } else {
                0.
            };
            if !on_rez
                && !refund
                && !bypass
                && !stops
                && !held
                && price > 0
                && pay.pressure() + recurring as f64 <= baseline
            {
                return 0;
            }
        }
        objective.unwrap_or(if stops && !held { 160 } else { 110 })
    }
}

impl Seat<'_> {
    /// Prefer immediate pressure over merely loading this layer with
    /// power or taking bad publicity, especially on a bypassed encounter.
    fn valuable_reaction(&self, action: &Offer, run: &Run) -> bool {
        use trace7_rules::observation::IceRez;
        action.rez.ice.iter().any(|effect| match *effect {
            IceRez::Tag(n) | IceRez::Damage(n) => n > 0,
            IceRez::Gain(n) => n > 0,
            IceRez::LoseClicks(n) => n > 0 && self.view.runner.clicks > 0,
            IceRez::Purge => self.rig().any(|p| p.counters.virus > 0),
            IceRez::MayTrashFromHq if action.id.is_some_and(crate::encounter::hq_break_lock) => {
                let value = self.break_lock_value(run);
                self.hand
                    .iter()
                    .filter_map(|p| p.id)
                    .any(|id| value > self.hq_preservation(id))
            }
            IceRez::MayTrashFromHq => self.hand.iter().any(|p| !agenda(p)),
            IceRez::MayTrashRunnerCard => true,
        })
    }

    fn hold_wall(&self, site: &Server, ice: &Seen, price: i64, on_rez: bool) -> bool {
        if !remote(site)
            || price <= 0
            || self.view.run.as_ref().is_none_or(|r| r.source.is_some())
            || !self
                .view
                .offers
                .iter()
                .any(|a| a.kind == OfferKind::Continue)
        {
            return false;
        }
        let rows = ice.forecast_rows(None);
        let mut live = rows.iter().filter(|r| r.unresolved()).peekable();
        if on_rez || live.peek().is_none() || !live.all(|row| row.passage == Passage::EndRun) {
            return false;
        }
        let [gate] = site.root_slots() else {
            return site.root_slots().is_empty();
        };
        if gate.rezzed || gate.suppressed {
            return false;
        }
        let Some((toll, _)) = gate.id.and_then(crate::tolls::approach_toll) else {
            return false;
        };
        let Some(rez) = self.offer(OfferKind::Rez, gate) else {
            return false;
        };
        let reserve = self.view.offers[rez].rez_pool_cost();
        let funds = self.runner_funds(site);
        reserve > 0
            && reserve < price
            && self.credits - price < reserve
            && self.funded_rows(ice, &funds.program).is_some_and(|q| {
                crate::encounter::LayerCost::enter(ice)
                    .plus(q)
                    .ordinary(&funds.program)
                    <= funds.ordinary.min(toll)
            })
    }

    fn lock_matters(
        &self,
        site: &Server,
        ice: &Seen,
        target: &Seen,
        subtype: &str,
        current: bool,
    ) -> bool {
        if !ice.rezzed || ice.suppressed || ice.uid == target.uid || !ice.ice_has_type(subtype) {
            return false;
        }
        let Some(ability @ trace7_rules::cards::ice::PrintedBreak::Clicks { .. }) =
            ice.printed_break(&self.view.runner)
        else {
            return false;
        };
        let funds = self.runner_funds(site);
        if let Some(price) = self.funded_rows(ice, &funds.program) {
            return current
                && crate::encounter::LayerCost::enter(ice)
                    .plus(price)
                    .ordinary(&funds.program)
                    > funds.ordinary;
        }
        let stops = ice
            .forecast_rows(None)
            .iter()
            .filter(|row| {
                row.unresolved() && (row.effect.end == Some("run") || row.effect.no_steal)
            })
            .count();
        let bill = ability.price(stops).0;
        bill > 0
            && bill <= self.view.runner.clicks - i64::from(!current)
            && self.grip_answer_risk(ice, site) < 0.5
    }

    pub(in crate::corp) fn paid_lock(&self, action: &Offer) -> Option<i64> {
        self.opponent?;
        let run = self.view.run.as_ref()?;
        let lock = rules(self.view.focus.as_ref()?)?.ice?.paid_lock?;
        let Some(uid) = action.card.as_ref() else {
            return Some(0);
        };
        let (site, target) = self.view.servers.iter().find_map(|s| {
            s.corp_installations()
                .find(|p| p.uid == *uid)
                .map(|p| (s, p))
        })?;
        if self.view.runner.clicks == 0 {
            return Some(-1);
        }
        let price = i64::from(printed(target)?.cost.unwrap_or_default());
        let threatened = self.view.servers.iter().any(|s| {
            let current = s.id == run.server;
            if !current && (self.view.runner.clicks < 2 || !s.root_contents().any(agenda)) {
                return false;
            }
            s.ice
                .iter()
                .take(if current { run.position } else { s.ice.len() })
                .any(|p| self.lock_matters(s, p, target, lock.subtype, current))
        });
        let exposed = price > self.credits && site.root_contents().any(agenda);
        if (!threatened && price > 0)
            || (exposed && site.id != run.server && self.hq_risk(None, 1).1 == 0.)
        {
            return Some(-1);
        }
        Some(100 / (1 + price + 5 * i64::from(exposed)))
    }
}

#[cfg(test)]
mod tests {
    use crate::corp::tests::office::Office;
    use trace7_rules::{
        Action,
        Side::{Corp, Runner},
    };

    fn approach(t: &mut Office) {
        let ice = t.put("ice_wall", "hq");
        t.game.active = Runner;
        t.game.side = Runner;
        t.apply(Action::Run("hq".into()));
        t.ai_both_until(10, |t| {
            t.game.side == Corp
                && t.observe()
                    .offers
                    .iter()
                    .any(|o| o.kind == "rez" && o.card == t.handle(ice))
        });
    }

    #[test]
    fn spend_the_score_money_if_the_toll_denies_an_immediate_paid_win() {
        for temporary in [0, 1] {
            let mut t = Office::listed(&[("corroder", 1), ("sure_gamble", 8)]);
            t.put("project_atlas", "new");
            t.add("napd_contract");
            t.rig("corroder");
            t.game.corp.credits = 3;
            t.game.runner.credits = 3;
            t.game.runner.points = t.game.goal - 2;
            t.game.runner.clicks = 1;
            t.game.bad_pub = temporary;
            approach(&mut t);
            // Without the fourth credit the steal is already unpayable.
            assert_eq!(t.step().kind == "rez", temporary == 1);
            t.ai_both_until(40, |t| t.game.run.is_none());
            assert_eq!(t.game.runner.points, t.game.goal - 2);
        }
    }

    #[test]
    fn a_second_staged_agenda_does_not_hide_the_fundable_score() {
        for bank in [3, 4] {
            let mut t = Office::listed(&[("corroder", 1), ("sure_gamble", 8)]);
            let ready = t.put("project_atlas", "new");
            t.live("wall_of_static", &t.site(ready));
            let slow = t.put("priority_requisition", "new");
            t.live("wall_of_static", &t.site(slow));
            t.add("project_beale");
            t.rig("corroder");
            t.game.corp.credits = bank;
            t.game.runner.credits = 1;
            t.game.runner.clicks = 2;
            approach(&mut t);
            // Whether the Runner keeps the credit or pays to get into HQ,
            // neither room is reachable on the last click. Next turn both are.
            assert_eq!(t.step().kind == "rez", bank == 4);
            t.ai_both_until(60, |t| t.game.active == Corp);
            t.ai_both_until(30, |t| t.scored(ready) || t.game.active == Runner);
            assert!(t.scored(ready));
        }
    }
}
