//! Estimate whether rezzing or giving up an existing layer materially
//! changes the Runner's options during this approach.
use super::*;
use trace7_rules::observation::Run;

impl Guard {
    /// Do not treat optional pressure (taking damage, tags or discarding
    /// a program) as a guaranteed stop. A spare click can substitute for
    /// credits on some layers, but cannot pay a second toll as well.
    fn denies_entry(self, credits: i64, clicks: i64) -> bool {
        let clicks = clicks - if self.click_required { self.bioroid } else { 0 };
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
    fn approach_routes(&self, run: &Run, site: &Server, pos: usize) -> Approach {
        let opened = usize::from(self.view.runner.passage.encounters);
        let via = run.source.filter(|&id| {
            definition(id).is_some_and(|d| {
                d.run_notes.automatic.is_some() || !d.run_notes.bypasses.is_empty()
            })
        });
        let mut bypass = false;
        let mut forecast = |pay: bool| {
            let count = pos + usize::from(pay);
            let Some(source) = via else {
                return self.coverage_with(site, self.credits, Layer::Inside(count));
            };
            let inners = site.ice.iter().take(count).rev();
            let route = self.event_route(site, inners, self.credits, source, opened);
            bypass |= pay && route.bypass;
            route.evaluate(self.credits, |budget, layers| {
                self.coverage_with(site, budget, layers)
            })
        };
        Approach {
            pay: forecast(true),
            pass: forecast(false),
            bypass,
        }
    }

    /// Compare the post-run race for a different agenda. Use the mandatory
    /// toll only. Soft pressure is no guarantee of spending, and the Runner
    /// may accept a stop to save their bank for the scoring room.
    fn contest_elsewhere(
        &self,
        site: &Server,
        pass: Guard,
        pay: Guard,
        price: i64,
    ) -> Option<bool> {
        use crate::runner::race::Wallet;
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
        let mut staged = v
            .servers
            .iter()
            .filter_map(|s| Some((s, s.root.iter().find(|p| agenda(*p))?)));
        let (room, target) = staged.next()?;
        if room.id == site.id || staged.next().is_some() {
            return None;
        }
        let r = &v.runner;
        let funds = self.runner_funds(site).ordinary;
        let reward = self.successful_run_income(&site.id);
        let ahead = |corp, cash| {
            let wallet = Wallet {
                corp,
                cash,
                clicks: r.clicks,
                grip: r.hand_size as i64,
                tags: r.tags,
            };
            Some(self.contest_timing(room, target, wallet)?.ahead())
        };
        let race = |guard: Guard, bank| -> Option<bool> {
            if guard.gate.is_some() || guard.bioroid > 0 || guard.grip > 0 || guard.damage > 0 {
                return None;
            }
            let decline = ahead(bank, r.credits)?;
            if guard.denies_entry(funds, r.clicks) {
                return Some(decline);
            }
            // Give expiring money and live accounts priority over the
            // pool. Remaining account uses and unseen tools can only help
            // the Runner, so this is a forecast, not a guaranteed score.
            let spent = (guard.toll - (funds - r.credits).max(0)).max(0);
            Some(decline && ahead(bank, r.credits - spent + reward)?)
        };
        let save = race(pass, self.credits)?;
        let spend = race(pay, self.credits - price)?;
        if save == spend {
            return None;
        }
        // An immediate winning access takes priority over a future score.
        if !spend
            && !run.no_access
            && !run.no_steal
            && self
                .purchasable_breach(site)
                .is_none_or(|(_, win)| win > 0.)
        {
            return None;
        }
        Some(spend)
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
            && site.root.iter().any(agenda)
            && self.scoring_guard(site, pay, self.credits).stop
        {
            return 160;
        }
        let on_rez = self.valuable_reaction(action);
        if bypass && !on_rez && (held || !stops && pay.tax <= pass.tax) {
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
            && self.view.offers.iter().any(|a| a.kind == "continue")
            && self.breaks_reserve(after, Some(site))
        {
            return 0;
        }
        if price > 0 && self.level > APPRENTICE {
            if held && (!stops || (!on_rez && pass.paid > after && pay.tax <= pass.tax))
                || self.reserve_upgrade(site, price)
                || objective.is_none() && self.hold_wall(site, ice, price, on_rez)
            {
                return 0;
            }
            if self.level == ARCHITECT
                && objective.is_none()
                && !on_rez
                && !bypass
                && !held
                && let Some(rez) = self.contest_elsewhere(site, pass, pay, price)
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
                || !site.root.is_empty()
                || self.theft_risk(site) && !run.no_access && !run.no_steal
                || run.source.is_some()
                || self.successful_run_income(&site.id) > 0
                || site.id == "hq" && self.hq_income();
            if !prize && (after < 3 || self.credits < 6 || remote(site)) {
                return 0;
            }
            // A player can jack out before a later encounter. Compare
            // marginal pressure only if both purchases remain possible.
            // Spending a grip card costs a future draw. Count it here
            // without charging it again to the Runner's credit pool.
            let pressure = |g: Guard| g.tax + g.grip as f64;
            let baseline = if pass.paid <= after {
                pressure(pass)
            } else {
                0.
            };
            if !on_rez && !bypass && !stops && !held && price > 0 && pressure(pay) <= baseline {
                return 0;
            }
        }
        objective.unwrap_or(if stops && !held { 160 } else { 110 })
    }
}

impl Seat<'_> {
    /// Prefer immediate pressure over merely loading this layer with
    /// power or taking bad publicity, especially on a bypassed encounter.
    fn valuable_reaction(&self, action: &Offer) -> bool {
        use trace7_rules::observation::IceRez;
        action.rez.ice.iter().any(|effect| match *effect {
            IceRez::Tag(n) | IceRez::Damage(n) => n > 0,
            IceRez::Gain(n) => n > 0,
            IceRez::LoseClicks(n) => n > 0 && self.view.runner.clicks > 0,
            IceRez::Purge => self.rig().any(|p| p.counters.virus > 0),
            IceRez::MayTrashFromHq => self.hand.iter().any(|p| !agenda(p)),
            IceRez::MayTrashRunnerCard => true,
        })
    }

    fn hold_wall(&self, site: &Server, ice: &Seen, price: i64, on_rez: bool) -> bool {
        if !remote(site)
            || price <= 0
            || self.view.run.as_ref().is_none_or(|r| r.source.is_some())
            || !self.view.offers.iter().any(|a| a.kind == "continue")
        {
            return false;
        }
        let rows = ice.forecast_rows(None);
        let mut live = rows.iter().filter(|r| r.unresolved()).peekable();
        if on_rez || live.peek().is_none() || !live.all(|row| row.passage == Passage::EndRun) {
            return false;
        }
        let [gate] = site.root.as_slice() else {
            return site.root.is_empty();
        };
        if gate.rezzed || gate.suppressed {
            return false;
        }
        let Some((toll, _)) = gate.id.and_then(crate::tolls::approach_toll) else {
            return false;
        };
        let Some(rez) = self.offer("rez", gate) else {
            return false;
        };
        let reserve = self.view.offers[rez].rez_pool_cost();
        let funds = self.runner_funds(site);
        reserve > 0
            && reserve < price
            && self.credits - price < reserve
            && self
                .layer_cost(ice)
                .is_some_and(|q| q.ordinary(funds.program) <= funds.ordinary.min(toll))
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
        if let Some(price) = self.layer_cost(ice) {
            let funds = self.runner_funds(site);
            return current && price.ordinary(funds.program) > funds.ordinary;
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
            s.ice
                .iter()
                .chain(&s.root)
                .find(|p| p.uid == *uid)
                .map(|p| (s, p))
        })?;
        if self.view.runner.clicks == 0 {
            return Some(-1);
        }
        let price = i64::from(printed(target)?.cost.unwrap_or_default());
        let threatened = self.view.servers.iter().any(|s| {
            let current = s.id == run.server;
            if !current && (self.view.runner.clicks < 2 || !s.root.iter().any(agenda)) {
                return false;
            }
            s.ice
                .iter()
                .take(if current { run.position } else { s.ice.len() })
                .any(|p| self.lock_matters(s, p, target, lock.subtype, current))
        });
        let exposed = price > self.credits && site.root.iter().any(agenda);
        if (!threatened && price > 0)
            || (exposed && site.id != run.server && self.hq_risk(None, 1).1 == 0.)
        {
            return Some(-1);
        }
        Some(100 / (1 + price + 5 * i64::from(exposed)))
    }
}
