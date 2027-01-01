//! Compare protected agenda placements with central defense using
//! the funding and theft estimates used when the server is attacked.
use super::*;

fn denial_rank(burden: i64, denies: bool, prize: f64, win: f64) -> i64 {
    44 + 4 * burden.min(5) + 8 * i64::from(denies) + (26. * prize + 24. * win).round() as i64
}

impl Seat<'_> {
    /// A global tax competes with a local upgrade at the threatened
    /// room. Count the best protected prize once. A current can also
    /// give installed ice a stop under its own variable-row formula.
    pub(in crate::corp) fn current_denial(&self, a: &Offer, price: i64) -> Option<i64> {
        let id = a.id?;
        if !self.shared_hard_policy()
            || !id.card().has_subtype("current")
            || self.view.corp.active_current.is_some()
        {
            return None;
        }
        let bank = self.credits - price;
        if bank < 0 || price > 0 && self.breaks_reserve(bank, None) {
            return None;
        }
        let mut v = self.view.clone();
        v.corp.active_current = Some(id);
        v.runner.active_current = None;
        v.corp.other.push(Seen {
            id: Some(id),
            ..Default::default()
        });
        let next = Seat {
            view: &v,
            credits: bank,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let source = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref());
        // A granted current uses no action. A normal play can cost
        // the last click needed to pay for defense and advancement.
        let due = (a.kind == OfferKind::Play)
            .then(|| {
                self.view.servers.iter().find(|s| {
                    s.root_contents()
                        .any(|p| agenda(p) && self.needs_score_credit(s, p))
                })
            })
            .flatten();
        let mut best = if due.is_none() && a.kind == OfferKind::Play {
            self.enable_held_defense(&next, a, None)
        } else {
            None
        };
        for site in &self.view.servers {
            let draws = self.installed_accesses(&site.id) as usize;
            let (prize, win) = match site.id.as_str() {
                "hq" => self.hq_risk(source, draws),
                "rd" => self.rd_risk(draws).unwrap_or_default(),
                _ => {
                    if let Some(p) = site.root_contents().find(|p| agenda(*p)) {
                        let pts = printed(p)?.points.unwrap_or_default();
                        (
                            1.,
                            if near_win(&self.view.runner, i64::from(pts)) {
                                1.
                            } else {
                                0.
                            },
                        )
                    } else {
                        continue;
                    }
                }
            };
            if prize <= 0. {
                continue;
            }
            let before = self.guard(site, self.credits);
            if before.stop {
                continue;
            }
            let mut room = site.clone();
            // Rezzed rows are normally authoritative. Only replace them
            // when changing the current actually adds an end-the-run row.
            for p in &mut room.ice {
                let mut probe = p.clone();
                probe.rezzed = false;
                probe.subs.clear();
                let old = self
                    .forecast_stop_rows(&probe, site)
                    .map_or(0, |q| q.subs.len());
                if let Some(q) = next.forecast_stop_rows(&probe, site)
                    && q.subs.len() > old
                {
                    p.subs = q.subs;
                }
            }
            let guard = next.guard(&room, bank);
            let tax = self.steal_taxes(site);
            let extra = next.steal_taxes(&room).pool - tax.pool;
            let spare = 3 - tax.clicks;
            if spare < 0 {
                continue;
            }
            let cash = self.contest_bank(spare) + self.run_funding(site) - tax.pool;
            if cash < before.toll {
                continue;
            }
            let burden = extra + guard.toll - before.toll;
            if guard.stop || burden > 0 {
                let denies = guard.stop || cash < extra + guard.toll;
                if let Some(scoring) = due
                    && !(denies && (win > 0. || site.id == scoring.id))
                {
                    continue;
                }
                let value = denial_rank(if guard.stop { 5 } else { burden }, denies, prize, win);
                best = Some(best.unwrap_or(0_i64).max(value));
            }
        }
        best.or_else(|| due.map(|_| 0))
    }

    /// A costly agenda can need both layers today and a full turn to
    /// stage. Require a stop or a price the Runner cannot save up in
    /// two turns. Recheck public answers and immediate central danger.
    pub(in crate::corp) fn prepare_scoring_room(
        &self,
        site: &Server,
        ice: &Seen,
        p: &Seen,
        protected: defense::Guard,
    ) -> Option<i64> {
        let face = printed(p)?;
        let needed = self.staging_need(p.id, face, site);
        if self.clicks > schedule::Advances::early(needed, self.delayed_advances())
            || self.view.corp.deck < 3
            || !protected.stop && protected.toll <= self.contest_bank(7) + self.run_funding(site)
            || self.central_exposure_risk() >= 0.25
        {
            return None;
        }
        let turn = Seat {
            clicks: 3,
            // A full turn is needed to stage, so the clicks remaining
            // after buying this layer can fund the score instead.
            credits: self.credits + self.clicks + self.start_income(),
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        if turn.stage_agenda(p.id, face, site) >= 100 {
            return None;
        }
        let rank = turn.stage_behind(p.id, face, site, defense::Layer::Outside(ice));
        (rank >= 100).then_some(rank - 20)
    }

    /// Compare the two orders that add protection before a held ice:
    /// a Current can give it a stop, or a local upgrade can price
    /// theft beyond the remaining approach budget.
    fn enable_held_defense(
        &self,
        next: &Seat<'_>,
        source: &Offer,
        room: Option<&Server>,
    ) -> Option<i64> {
        let clicks = self.clicks - source.click_cost.max(1);
        if clicks < 2
            || !self.hand.iter().any(agenda)
            || room.is_none() && self.view.runner.active_current.is_some()
        {
            return None;
        }
        let mut best = None;
        for install in self.view.offers.iter().filter(|a| {
            a.kind == OfferKind::Play
                && legal(a)
                && printed(*a).is_some_and(|p| p.kind == Kind::Ice)
        }) {
            let Some(site) = install.server.as_deref().map(|name| self.server(name)) else {
                continue;
            };
            if !remote(site)
                || !install::vacant(site)
                || room.is_some() && source.server != install.server
            {
                continue;
            }
            let Some(ice) = self
                .hand
                .iter()
                .find(|p| Some(&p.uid) == install.card.as_ref())
            else {
                continue;
            };
            let defended = room.unwrap_or(site);
            let projected = next.forecast_stop_rows(ice, defended);
            let enabled = projected.as_ref().unwrap_or(ice);
            if room.is_none() {
                let old = self.forecast_stop_rows(ice, site);
                if enabled.subs.len() <= old.as_ref().unwrap_or(ice).subs.len()
                    && !crate::runner::payment_lock(enabled)
                {
                    continue;
                }
            }
            let bank = next.credits - cost(install);
            let hand: Vec<_> = self
                .hand
                .iter()
                .filter(|p| Some(&p.uid) != source.card.as_ref() && p.uid != ice.uid)
                .cloned()
                .collect();
            let ready = Seat {
                hand: &hand,
                clicks: clicks - install.click_cost.max(1),
                credits: bank,
                estimates: Default::default(),
                new_server: Server::default(),
                ..*next
            };
            if ready.clicks <= 0 || bank < 0 || self.coverage_after(site, bank, Some(ice)).stop {
                continue;
            }
            let route = ready.coverage_after(defended, bank, Some(enabled));
            let protected = ready.scoring_guard(defended, route, bank);
            if room.is_some() {
                if route.stop
                    || !protected.stop && protected.toll <= route.toll
                    || bank - protected.paid < 3
                {
                    continue;
                }
            } else if !route.stop
                && (!route.no_spend
                    || !protected.stop
                    || self.scoring_guard(site, route, bank).stop
                    || bank - protected.paid < 3
                    || self.central_exposure_risk() >= 0.25)
            {
                // A central theft can remove a global price.
                continue;
            }
            for target in self.hand.iter().filter(agenda) {
                let face = printed(target)?;
                let stage = |s: &Server| {
                    ready.stage_behind(target.id, face, s, defense::Layer::Outside(enabled))
                };
                if room.is_some()
                    && (stage(site) >= 100 || next.stage_agenda(target.id, face, defended) >= 100)
                {
                    continue;
                }
                let rank = stage(defended);
                let value = if rank >= 100 {
                    Some(rank - 7)
                } else if room.is_some() {
                    ready.prepare_scoring_room(defended, enabled, target, protected)
                } else {
                    None
                };
                if let Some(value) = value {
                    best = Some(best.unwrap_or(0_i64).max(value));
                }
            }
        }
        best
    }

    /// Buying a protected scoring window competes with defending HQ or
    /// R&D. Compare the same agenda and remaining actions in both rooms,
    /// with and without this copy. Installing it does not prepay the rez.
    fn scoring_upgrade(&self, a: &Offer, source: &Seen, site: &Server) -> Option<i64> {
        let staged = site.root_contents().find(|p| agenda(*p));
        if staged.is_none()
            && (site
                .root_slots()
                .iter()
                .any(|p| printed(p).is_none_or(|c| c.kind != Kind::Upgrade))
                || self
                    .view
                    .servers
                    .iter()
                    .any(|s| s.root_contents().any(agenda))
                || !self.hand.iter().any(agenda))
        {
            return None;
        }
        let bank = self.credits - a.credit_cost;
        let after = Seat {
            credits: bank,
            clicks: (self.clicks - a.click_cost.max(1)).max(0),
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let mut room = site.clone();
        let mut installed = source.clone();
        installed.trash_cost = self
            .projected_trash_price(source.id?, Some(site))
            .and_then(|n| n.try_into().ok());
        room.root.push(installed);
        let wall = |s: &Server| after.scoring_guard(s, after.coverage_after(s, bank, None), bank);
        let before = wall(site);
        let improved = wall(&room);
        let gain = (improved.tax - before.tax).round() as i64;
        if before.stop {
            return None;
        }
        if gain <= 0 && !improved.stop {
            // A free first trash still costs a second crossing after
            // installing another layer. Reprice the pair before rejecting it.
            return if staged.is_none() {
                self.enable_held_defense(&after, a, Some(&room))
            } else {
                None
            };
        }

        if let Some(p) = staged {
            let points = value(p);
            let win = near_win(&self.view.runner, points) || near_win(&self.view.corp, points);
            let denies =
                improved.stop || improved.toll > self.contest_bank(3) + self.run_funding(site);
            return Some(denial_rank(
                gain.max(1),
                denies,
                1.,
                f64::from(u8::from(win)),
            ));
        }

        let mut best = self.enable_held_defense(&after, a, Some(&room));
        for p in self.hand.iter().filter(agenda) {
            let face = printed(p)?;
            // A shorter waiting window is safer. If a new turn is
            // needed, the Runner can remove the source or improve first.
            for next_turn in [false, true] {
                let clicks = if next_turn { 3 } else { after.clicks };
                let credits = bank + if next_turn { self.start_income() } else { 0 };
                let turn = Seat {
                    clicks,
                    credits,
                    estimates: Default::default(),
                    new_server: Server::default(),
                    ..after
                };
                let ready = turn.stage_agenda(p.id, face, &room);
                if ready < 100 || turn.stage_agenda(p.id, face, site) >= 100 {
                    continue;
                }
                let rank = ready - if next_turn { 32 } else { 7 };
                best = Some(best.unwrap_or(0_i64).max(rank));
                break;
            }
        }
        // Behind porous ice, even a partial increase can make a future
        // score cheaper to defend. Don't seed a bare remote on that basis.
        best.or_else(|| (!site.ice.is_empty()).then_some(56 + 3 * gain.clamp(0, 6)))
    }

    /// A success hit taxes repeated central breaches. A bid to stop
    /// the run is worth more behind paid layers that must be crossed again.
    /// The install caller has already checked duplicate and unique copies.
    pub(in crate::corp) fn contested_upgrade(
        &self,
        a: &Offer,
        d: &Definition,
        s: &Server,
    ) -> Option<i64> {
        use trace7_rules::cards::psi::Stakes;
        if !self.shared_hard_policy() {
            return None;
        }
        let id = a.id?;
        let bid = d.psi.is_some_and(|q| q.stakes == Stakes::EndRun)
            && d.triggers.iter().any(|t| t.on == Event::PassedAllIceHere);
        let hit = self.hit_on_success(std::iter::once(id));
        let source = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref());
        let trace = source
            .and_then(crate::runner::access_trace::restriction)
            .filter(|_| self.arrival_succeeds(&s.id));
        let cost = crate::prizes::SiteTax::from_print(id);
        let restricts = cost.credits + cost.clicks + cost.grip + cost.net > 0 || trace.is_some();
        let denial = matches!(s.id.as_str(), "hq" | "rd") && restricts;
        let protects = remote(s)
            && (restricts
                || d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::RootTrashCostHere(1..))));
        if !denial
            && !protects
            && (self.opponent.is_none() || !bid && (hit == 0 || !self.arrival_succeeds(&s.id)))
        {
            return None;
        }
        if id.card().has_subtype("region")
            && s.root_slots()
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.has_subtype("region")))
        {
            return Some(0);
        }
        let bank = self.credits - a.credit_cost - i64::from(id.card().cost.unwrap_or_default());
        if bank < i64::from(bid) || bid && s.ice.is_empty() {
            return None;
        }
        if protects && let Some(rank) = self.scoring_upgrade(a, source?, s) {
            return Some(rank);
        }
        let guard = self.guard(s, bank - i64::from(bid));
        if guard.stop || guard.tax > self.view.runner.credits as f64 + 3. {
            return None;
        }
        if remote(s) {
            let scoring = s.root_contents().any(agenda)
                || self.hand.iter().any(agenda)
                    && s.root_slots()
                        .iter()
                        .all(|p| printed(p).is_some_and(|c| c.kind == Kind::Upgrade));
            return (bid && scoring).then_some(65 + guard.tax.min(6.) as i64);
        }
        let draws = self.installed_accesses(&s.id) as usize;
        let (prize, win) = match s.id.as_str() {
            "hq" => self.hq_risk(source, draws),
            "rd" => self.rd_risk(draws)?,
            _ => return None,
        };
        if prize == 0. {
            return None;
        }
        if denial {
            // Reserve the approach and any existing steal cost before
            // comparing an additional price with a source-only trace.
            // A second run after trashing the source is still possible.
            let fees = self.steal_taxes(s);
            let spare = 3 - fees.clicks;
            if spare < 0 {
                return None;
            }
            let budget = self.contest_bank(spare) + self.run_funding(s) - guard.toll;
            if budget < fees.pool {
                return None;
            }
            let mut burden = cost.credits + 2 * cost.clicks + cost.net + cost.grip;
            let mut denies = cost.clicks > spare
                || cost.credits > budget - fees.pool
                || fees.grip + cost.grip + cost.net > self.view.runner.limit;
            if let Some(base) = trace {
                let needed = crate::trace::lock_bid(budget, self.trace_floor(base), fees.pool);
                if needed > bank - guard.paid {
                    return None;
                }
                // The Corp can afford the bid after rezzing this
                // upgrade and the ice that made the trace winnable.
                denies = true;
                burden += (guard.toll + 1).min(4);
            }
            return Some(denial_rank(burden, denies, prize, win));
        }
        let tax = if bid {
            guard.tax.min(6.) as i64
        } else {
            6 * hit.min(2)
        };
        Some(37 + tax + (20. * prize + 24. * win).round() as i64)
    }
}
