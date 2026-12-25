//! Price the upgrade at the last window where its trigger can still apply.
//! A paid toll, a discard gate and a power counter are alternative stops.
use super::*;
use trace7_rules::cards::{Event, ability::Requirement, effects, orders::Rule};

fn power_tax(d: &Definition) -> bool {
    d.modifiers
        .iter()
        .any(|m| matches!(m, Modifier::RunTollPerPower { credits, clicks: 0 } if *credits > 0))
}
fn protected_copies(d: &Definition) -> bool {
    d.abilities
        .iter()
        .any(|a| matches!(a.requirement, Some(Requirement::RevealFromHqDuringRun(_))))
}
fn score_counter(d: &Definition) -> bool {
    d.triggers.iter().any(|t| t.on == Event::FirstAgenda)
        && d.abilities.iter().any(|a| {
            a.effects()
                .contains(&Effect::Corp(trace7_rules::cards::CorpEffect::EndRun))
        })
}
fn value(p: &impl Visible) -> i64 {
    printed(p).and_then(|c| c.points).map_or(0, i64::from)
}
fn ice_tax(p: &Seen) -> Option<i64> {
    effects(p.id?, Event::ApproachServer).find_map(|e| {
        if let Effect::PayPerAdvancedIce(n) = e {
            Some(i64::from(n))
        } else {
            None
        }
    })
}
fn denial_rank(burden: i64, denies: bool, prize: f64, win: f64) -> i64 {
    44 + 4 * burden.min(5) + 8 * i64::from(denies) + (26. * prize + 24. * win).round() as i64
}

impl Seat<'_> {
    /// A global tax competes with a local upgrade at the threatened
    /// room. Count the best protected prize once. A current can also
    /// give installed ice a stop under its own variable-row formula.
    pub(super) fn current_denial(&self, a: &Offer, price: i64) -> Option<i64> {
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
        let due = (a.kind == "play")
            .then(|| {
                self.view.servers.iter().find(|s| {
                    s.root
                        .iter()
                        .any(|p| agenda(p) && self.needs_score_credit(s, p))
                })
            })
            .flatten();
        let mut best = None;
        for site in &self.view.servers {
            let draws = self.installed_accesses(&site.id) as usize;
            let (prize, win) = match site.id.as_str() {
                "hq" => self.hq_risk(source, draws),
                "rd" => self.rd_risk(draws).unwrap_or_default(),
                _ => {
                    if let Some(p) = site.root.iter().find(|p| agenda(*p)) {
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

    /// A success hit taxes repeated central breaches. A bid to stop
    /// the run is worth more behind paid layers that must be crossed again.
    /// The install caller has already checked duplicate and unique copies.
    pub(super) fn contested_upgrade(&self, a: &Offer, d: &Definition, s: &Server) -> Option<i64> {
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
        let denial = matches!(s.id.as_str(), "hq" | "rd")
            && (cost.credits + cost.clicks + cost.grip + cost.net > 0 || trace.is_some());
        if !denial
            && (self.opponent.is_none() || !bid && (hit == 0 || !self.arrival_succeeds(&s.id)))
        {
            return None;
        }
        if id.card().has_subtype("region")
            && s.root
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.has_subtype("region")))
        {
            return Some(0);
        }
        let bank = self.credits - a.credit_cost - i64::from(id.card().cost.unwrap_or_default());
        if bank < i64::from(bid) || bid && s.ice.is_empty() {
            return None;
        }
        let guard = self.guard(s, bank - i64::from(bid));
        if guard.stop || guard.tax > self.view.runner.credits as f64 + 3. {
            return None;
        }
        if remote(s) {
            let scoring = s.root.iter().any(agenda)
                || self.hand.iter().any(agenda)
                    && s.root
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

    pub(super) fn theft_risk(&self, s: &Server) -> bool {
        match s.id.as_str() {
            "hq" => self.hand.iter().any(agenda),
            "rd" => self.view.corp.deck > 0,
            "archives" => self.view.corp.discard.iter().any(agenda),
            _ => s.root.iter().any(agenda),
        }
    }
    fn can_use_gate(&self, s: &Server, (fee, needed): (i64, i64), bank: i64) -> bool {
        if bank < fee || self.hand.len() < (needed as usize) {
            return false;
        }
        if self.level != ARCHITECT {
            return true;
        }
        let spare = self.hand.iter().filter(|p| !agenda(*p)).count() as i64;
        let prize = s.root.iter().find(|p| agenda(*p));
        if prize.is_none() && remote(s) {
            return spare >= needed + 2 && bank >= fee + 4;
        }
        let points = prize.map_or(0, value);
        spare >= needed
            || [&self.view.corp, &self.view.runner]
                .into_iter()
                .any(|p| p.points + points >= p.goal)
    }
    fn guaranteed_gate(&self, s: &Server, p: &Seen) -> bool {
        let v = self.view;
        let liquid = self.runner_funds(s).ordinary;
        if let Some((fee, clicks)) = p.id.and_then(crate::tolls::approach_toll) {
            return v.runner.clicks < clicks && liquid < fee;
        }
        if let Some(n) = ice_tax(p) {
            return liquid < n * s.ice.iter().filter(|i| i.counters.advancement > 0).count() as i64;
        }
        defense::stop_price(p).is_some_and(|price| self.can_use_gate(s, price, self.credits))
    }
    fn service_reserve(&self, s: &Server, bank: i64) -> i64 {
        let Some(room) = self.view.servers.iter().find(|s| s.root.iter().any(agenda)) else {
            return bank.min(4);
        };
        if room.id == s.id && 2 * bank.min(4) > self.view.runner.credits + 3 {
            return bank.min(4);
        }
        (bank - self.guard(room, bank).paid).clamp(0, 4)
    }
    fn recall(&self, s: &Server) -> Option<PrintId> {
        let shown = match s.id.as_str() {
            "hq" => self.hand,
            "archives" => self.view.corp.discard.as_slice(),
            _ => s.root.as_slice(),
        };
        self.hand
            .iter()
            .filter(|p| agenda(*p) && shown.iter().any(|q| q.id == p.id))
            .max_by_key(|p| value(*p))?
            .id
    }
    pub(super) fn save_counter(&self) -> Option<usize> {
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "rez" && rules(a).is_some_and(score_counter))
    }
    pub(super) fn upgrade_before(&self, pick: &Offer) -> Option<usize> {
        let v = self.view;
        // A discounted install at action-phase end saves a click only
        // if the upgrade is active before ending the turn. Leave a rez
        // reserve for at least one piece in HQ.
        if self.practice && self.level == ARCHITECT && pick.kind == "end-turn" && self.clicks == 0 {
            use trace7_rules::cards::{CorpEffect, Orders, Origin, orders::Filter};
            return v.offers.iter().position(|a| {
                a.kind == "rez"
                    && legal(a)
                    && a.id.is_some_and(|id| {
                        definition(id)
                            .and_then(|d| d.install_order(false))
                            .is_some_and(|spec| spec.optional && matches!(spec.filter, Filter::Ice))
                            && effects(id, Event::CorpActionPhaseEnded).any(|e| {
                                matches!(
                                    e,
                                    Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(
                                        Origin::Hand
                                    )))
                                )
                            })
                            && self.hand.iter().filter_map(printed).any(|ice| {
                                ice.kind == Kind::Ice
                                    && ice.cost.is_some_and(|fee| {
                                        i64::from(fee) <= self.credits - a.rez_pool_cost()
                                    })
                            })
                    })
            });
        }
        if pick.kind == "rez" && printed(pick).is_some_and(|p| p.kind == Kind::Ice) {
            // Buy the support only for the ice we actually intend to
            // rez, after comparing its price with the direct purchase.
            return v
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a))
                .filter_map(|(i, a)| Some((a.rez.with_ice?, i)))
                .filter(|&(price, _)| price < pick.rez_pool_cost())
                .min()
                .map(|(_, i)| i);
        }
        if pick.kind != "play" || printed(pick)?.kind == Kind::Ice {
            return None;
        }
        let server = v.servers.iter().find(|s| {
            Some(&s.id) == pick.server.as_ref() && !s.root.iter().any(|p| p.installed_this_turn)
        })?;
        v.offers.iter().position(|a| {
            a.kind == "rez"
                && legal(a)
                && a.rez_pool_cost() < 2
                && self.credits - a.rez_pool_cost() >= cost(pick)
                && server.root.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                && rules(a).is_some_and(|d| {
                    d.triggers
                        .iter()
                        .any(|t| t.on == Event::FirstRootInstallHere)
                })
        })
    }

    /// Even when an approach and its preceding window share a pass, the
    /// Corp can act now if the next ice already has its text active.
    pub(super) fn next_encounter(&self, s: &Server) -> Option<&Seen> {
        let r = self.view.run.as_ref().filter(|r| r.server == s.id)?;
        let p = match self.view.window? {
            "approach-ice" => r.ice.as_ref()?,
            "initiation" | "inward" => {
                self.server(&r.server).ice.get(r.position.checked_sub(1)?)?
            }
            _ => return None,
        };
        p.rezzed.then_some(p)
    }

    pub(super) fn upgrade_window(&self, a: &Offer) -> Option<i64> {
        if !matches!(a.kind, "rez" | "ability") || printed(a)?.kind != Kind::Upgrade {
            return None;
        }
        let v = self.view;
        let (s, f) = v.servers.iter().find_map(|s| {
            s.root
                .iter()
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map(|p| (s, p))
        })?;
        let d = rules(f)?;
        if purge::purge_upgrade(d) {
            return Some(self.local_purge(s, a.kind == "rez"));
        }
        if let Some(rank) = self.local_defense(a, d, s) {
            return Some(rank);
        }
        let bank = self.credits
            - if a.kind == "rez" {
                a.rez_pool_cost()
            } else {
                cost(a)
            };
        if power_tax(d) {
            return Some(
                if v.active.is_corp()
                    && v.phase == "end-window"
                    && self.theft_risk(s)
                    && self.service_reserve(s, bank) > 0
                {
                    95
                } else {
                    0
                },
            );
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::RezDiscountAfterAgenda(_)))
        {
            return Some(if v.phase == "end-window" && cost(a) == 0 {
                101
            } else {
                0
            });
        }
        if ice_tax(f).is_some()
            && v.active.is_corp()
            && v.window == Some("start-window")
            && !s.ice.is_empty()
        {
            return Some(98);
        }
        let run = v.run.as_ref();
        let local = run.filter(|r| r.server == s.id);
        let approach = run
            .filter(|r| r.phase == "approach-server")
            .map(|r| self.server(&r.server));
        let stopped = |s: &Server| {
            s.root
                .iter()
                .any(|p| p.rezzed && !p.suppressed && self.guaranteed_gate(s, p))
        };
        let breach =
            local.is_some_and(|r| r.phase == "approach-server" && !r.no_access) && !stopped(s);
        let steal = || {
            a.rez.can_steal
                && !stopped(s)
                && self.theft_risk(s)
                && self.purchasable_breach(s).is_none_or(|(hit, _)| hit > 0.)
        };
        if a.kind == "rez" {
            use crate::prizes::SiteTax;
            // Steal prices never help outside an actual theft. In
            // particular, preserve a second defense once a first price
            // already exceeds the Runner's visible budget.
            if SiteTax::from_print(a.id?) != SiteTax::default() {
                return Some(if steal() { 117 } else { 0 });
            }
            if d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::ClickRunToll(_) | Modifier::CreditRunToll(_) | Modifier::NoRunHere
                )
            }) {
                let imminent = !v.active.is_corp() && v.window == Some("start-window");
                return Some(
                    if imminent && self.theft_risk(s) && !self.breaks_reserve(bank, Some(s)) {
                        98
                    } else {
                        0
                    },
                );
            }
            if d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::IceStrengthHere(_)
                        | Modifier::BreakFeeHere(_)
                        | Modifier::LockNonBreakerAbilities
                )
            }) {
                let useful = self
                    .next_encounter(s)
                    .is_some_and(|p| !p.subs.is_empty() && self.row_price(p).is_some());
                return Some(if useful && !self.breaks_reserve(bank, Some(s)) {
                    99
                } else {
                    0
                });
            }
        }
        // An access cap has no effect before the final approach. Keep the
        // funds available for ice while the Runner can still withdraw.
        if d.modifiers.contains(&Modifier::LimitOtherAccess) {
            let useful = breach;
            return Some(if useful { 120 } else { 0 });
        }
        // A payoff for a steal only needs to be active at the breach.
        // Keep it hidden while the Runner can jack out or a gate can stop entry.
        if d.triggers.iter().any(|t| t.on == Event::RunEndedWithSteal) {
            let useful = steal();
            return Some(if useful { 90 } else { 0 });
        }
        if score_counter(d) {
            return Some(
                if a.kind == "ability"
                    && approach.is_some_and(|s| self.theft_risk(s) && !stopped(s))
                {
                    107
                } else {
                    0
                },
            );
        }
        if protected_copies(d) {
            return Some(
                if approach.is_some_and(|s| !stopped(s) && self.recall(s).is_some()) {
                    119
                } else {
                    0
                },
            );
        }
        if let Some(price) = defense::stop_price(f) {
            return Some(
                if approach.is_some()
                    && local.is_some()
                    && !stopped(s)
                    && self.can_use_gate(s, price, bank)
                {
                    126
                } else {
                    0
                },
            );
        }
        if ice_tax(f).is_some() || f.id.and_then(crate::tolls::approach_toll).is_some() {
            return Some(
                if !breach
                    || (!self.theft_risk(s) && self.breaks_reserve(bank, None))
                    || (ice_tax(f).is_some() && !s.ice.iter().any(|i| i.counters.advancement > 0))
                {
                    0
                } else if self.guaranteed_gate(s, f) {
                    138
                } else {
                    120
                },
            );
        }
        if matches!(d.order_rule, Some(Rule::ReplaceIce { .. })) {
            return Some(
                if local.is_some_and(|r| r.position > 0)
                    && matches!(v.window, Some("initiation" | "inward"))
                {
                    130
                } else {
                    0
                },
            );
        }
        if d.triggers.iter().any(|t| t.on == Event::EncounteredHere) {
            let useful = self.next_encounter(s).is_some_and(|i| {
                i.subs.iter().any(|row| row.effect.end == Some("run"))
                    && self.row_price(i).is_some()
            });
            return Some(if useful { 124 } else { 0 });
        }
        if let Some(hit) = a.rez.access_damage
            && !stopped(s)
        {
            // A free rider on an optional purge can wait for access.
            // Don't spend the source clearing counters before a lethal hit.
            if usize::from(hit.amount) > v.runner.hand_size {
                return Some(145);
            }
            if hit.credits > 0 || self.level == ARCHITECT && bank >= 5 {
                return Some(92);
            }
        }
        if a.kind == "rez"
            && let Some(event) = a.rez.reaction
        {
            // Use eligibility from the same card predicates that the
            // engine rechecks after priority closes. Run success and
            // reaching a server are independent of a subsequent access.
            let ready = match event {
                Event::PassedAllIceHere | Event::PassedIceHere | Event::PassedHere => true,
                Event::SuccessfulRun | Event::ServerReached | Event::FirstApproachHere => {
                    !stopped(s)
                }
                _ => false,
            };
            if ready
                && event == Event::SuccessfulRun
                && !self.flatline_blocked()
                && self.hit_on_success(std::iter::once(a.id?)) > v.runner.hand_size as i64
            {
                return Some(145);
            }
            if ready && (self.theft_risk(s) || !self.breaks_reserve(bank, None)) {
                return Some(96);
            }
        }
        None
    }
    pub(super) fn upgrade_answer(&self, a: &Offer) -> Option<i64> {
        let f = self.view.focus.as_ref()?;
        if printed(f)?.kind != Kind::Upgrade {
            return None;
        }
        let d = rules(f)?;
        let room = || {
            self.view
                .servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == f.uid))
        };
        if d.triggers
            .iter()
            .any(|t| t.on == Event::FirstRootInstallHere)
        {
            return Some(if a.mode.as_deref() == Some("gain") {
                115
            } else {
                0
            });
        }
        if let Some(yes) = a.answer {
            if let Some(price) = d.access_damage_price().map(i64::from)
                && price > 0
                && self.view.accessing.is_some()
            {
                return Some(if yes == (self.credits >= price) {
                    128
                } else {
                    0
                });
            }
            if d.triggers.iter().any(|t| t.on == Event::EncounteredHere)
                && self
                    .view
                    .run
                    .as_ref()
                    .and_then(|r| r.ice.as_ref())
                    .is_some_and(|ice| {
                        ice.subs.iter().any(|s| s.effect.end == Some("run"))
                            && self.row_price(ice).is_some()
                    })
            {
                return Some(if yes { 128 } else { 0 });
            }
        }
        if protected_copies(d) && a.kind == "select" {
            let s = self.server(&self.view.run.as_ref()?.server);
            return Some(if a.id == self.recall(s) { 150 } else { 0 });
        }
        if let Some(price) = defense::stop_price(f) {
            if let Some(answer) = a.answer {
                return Some(
                    if self.can_use_gate(room()?, price, self.credits) == answer {
                        140
                    } else {
                        0
                    },
                );
            }
            if a.kind == "select" {
                return Some(if agenda(a) { 20 - value(a) } else { 100 });
            }
        }
        if power_tax(d)
            && let Some(n) = a.amount
        {
            return Some(140 - (self.service_reserve(room()?, self.credits) - n).abs());
        }
        if ice_tax(f).is_some()
            && let Some(p) = room()?.ice.iter().find(|p| Some(&p.uid) == a.card.as_ref())
        {
            return Some(120 - p.counters.advancement);
        }
        if matches!(d.order_rule, Some(Rule::ReplaceIce { .. }))
            && let Some(yes) = a.answer
        {
            return Some(if yes { 125 } else { 0 });
        }
        None
    }
}
