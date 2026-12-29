//! Evaluate projected consequences, never the localized text or row order.
use super::*;
use trace7_rules::cards::ice::AfterBreak;
use trace7_rules::cards::{CorpEffect, Event, Selection, effects};
use trace7_rules::observation::row::Sequence;

/// Even after the Runner breaks or bypasses this layer, the Corp
/// can sacrifice it during a run on its own server. A forecast of
/// a future rez checks the terms; a live stop also requires the rez.
pub(crate) fn local_stop(ice: &Seen) -> bool {
    use trace7_rules::cards::ability::{Cost, Requirement};
    !ice.suppressed
        && rules(ice).is_some_and(|d| {
            d.abilities.iter().any(|a| {
                matches!(a.cost, Cost::TrashAndAdvance(0))
                    && matches!(a.requirement, Some(Requirement::DuringLocalRun))
                    && matches!(a.effects(), [Effect::Corp(CorpEffect::EndRun)])
            })
        })
}

/// Only the rez window can take this payment before the Runner
/// encounters or bypasses the ice. Discard-to-stop rows wait to fire.
pub(crate) fn hq_rez(id: PrintId) -> Option<&'static [Effect]> {
    use trace7_rules::cards::orders::Rule;
    let Rule::TrashFromHq { effects: paid, .. } = definition(id)?.order_rule? else {
        return None;
    };
    effects(id, Event::RezzedAgainstThisServer)
        .any(|e| {
            matches!(
                e,
                Effect::Corp(CorpEffect::SelectCards(Selection::TrashFromHq))
            )
        })
        .then_some(*paid)
}

pub(crate) fn hq_rez_hit(id: PrintId) -> Option<i64> {
    use trace7_rules::cards::behavior::Damage;
    let [Effect::Damage(Damage::Net, amount)] = hq_rez(id)? else {
        return None;
    };
    Some(i64::from(*amount))
}

pub(crate) fn hq_break_lock(id: PrintId) -> bool {
    use trace7_rules::cards::Orders;
    matches!(
        hq_rez(id),
        Some([Effect::Corp(CorpEffect::Orders(Orders::PreventBreaking))])
    )
}

/// Passing ice and accessing a card behind it require different tools.
#[derive(Clone, Copy)]
pub(crate) enum BreakGoal {
    Pass,
    Access,
}

impl BreakGoal {
    pub(crate) fn allows(self, tool: &impl Visible) -> bool {
        matches!(self, Self::Pass)
            || !rules(tool)
                .and_then(|d| d.breaker)
                .is_some_and(|b| b.after_break == AfterBreak::PreventAccess)
    }
}

mod cost;
pub(crate) use cost::LayerCost;

impl Seat<'_> {
    pub(crate) fn break_locked(&self, uid: &str) -> bool {
        self.break_locks.iter().any(|locked| locked == uid)
    }

    pub(super) fn ice(&self) -> Option<&Seen> {
        let ice = self.view.run.as_ref()?.ice.as_ref()?;
        let projected = self.estimates.live_guard.get_or_init(|| {
            let stops = self
                .project_hq_stop(ice, None)
                .or_else(|| self.conditional_stop(ice, self.view.runner.hand_size, None));
            self.targetless_trashes(stops.as_ref().unwrap_or(ice), None)
                .or(stops)
                .map(Box::new)
        });
        Some(projected.as_deref().unwrap_or(ice))
    }

    /// Pure typed trashes cannot fire on a held or facedown card.
    /// Use the installed rig (including hosted programs), plus any
    /// purchase being considered before the run. Do not suppress a
    /// modal penalty when its trash target is unavailable.
    pub(crate) fn targetless_trashes(&self, ice: &Seen, install: Option<&Seen>) -> Option<Seen> {
        use trace7_rules::{
            cards::ice::{Subroutine, TrashChoice, TrashTarget},
            observation::row::Passage,
        };
        if ice.suppressed || !ice.subs.iter().any(|r| r.unresolved() && r.effect.trash) {
            return None;
        }
        let printed_rows = rules(ice)?.ice?.subs;
        if ice.subs.len() != printed_rows.len() || ice.subs.iter().any(|r| r.granted) {
            return None;
        }
        let mut result: Option<Seen> = None;
        for (n, (row, sub)) in ice.subs.iter().zip(printed_rows).enumerate() {
            if !row.unresolved() || !row.effect.trash {
                continue;
            }
            let target = match sub {
                Subroutine::Trash(rule) if rule.alternative == TrashChoice::None => rule.target,
                Subroutine::TrashAll(target) => *target,
                _ => continue,
            };
            // Untyped targets include facedown cards. AI status may
            // also be granted independently of the printed subtype.
            if matches!(
                target,
                TrashTarget::Installed | TrashTarget::OneInstalled | TrashTarget::AiProgram
            ) || self
                .rig()
                .chain(install)
                .filter_map(printed)
                .any(|c| target.accepts(c))
            {
                continue;
            }
            let row = &mut result.get_or_insert_with(|| ice.clone()).subs[n];
            row.effect.trash = false;
            row.effect.safe_to_fire = true;
            row.passage = Passage::Dormant;
        }
        result
    }

    /// Evaluate printed stops on the public balances when the earlier
    /// unbroken rows fire. A costly break can still be necessary even
    /// when the printed consequence is only a conditional stop.
    pub(crate) fn conditional_stop(
        &self,
        ice: &Seen,
        grip: usize,
        installing: Option<&Seen>,
    ) -> Option<Seen> {
        use trace7_rules::{
            cards::ice::{StopCondition, Subroutine},
            observation::row::Passage,
        };
        let instructions = rules(ice)?.ice?.subs;
        if ice.suppressed
            || !instructions
                .iter()
                .any(|s| matches!(s, Subroutine::EndIf(StopCondition::When(_))))
        {
            return None;
        }
        let rows = ice.forecast_rows(None);
        if rows.len() != instructions.len() || rows.iter().any(|r| r.granted) {
            return None;
        }
        let mut stats = self.agenda_stats(grip);
        if self.corp() && installing.is_some_and(|i| self.hand.iter().any(|q| q.uid == i.uid)) {
            stats.hq = stats.hq.saturating_sub(1);
        }
        let initial = stats;
        let mut sequence = Sequence::new(&self.view.runner);
        let mut result: Option<Seen> = None;
        for (index, (row, instruction)) in rows.iter().zip(instructions).enumerate() {
            if !row.unresolved() {
                continue;
            }
            let hit = sequence.fire(row).damage;
            stats.grip = stats.grip.saturating_sub(hit.max(0) as usize);
            if let Subroutine::Resolve([Effect::OptionalDraw(n)]) = instruction
                && self.view.corp.deck >= i64::from(*n)
            {
                stats.hq += usize::from(*n);
            }
            if let Subroutine::EndIf(StopCondition::When(test)) = instruction
                && row.effect.end == Some("conditional")
                && test(stats)
            {
                let projected = result.get_or_insert_with(|| {
                    let mut projected = ice.clone();
                    // Retain dormant stable rows when another conditional
                    // stop is live. Pricing every unresolved row as active
                    // would overcharge a printed credit break.
                    projected.subs = ice.forecast_rows(Some(initial)).into_owned();
                    projected
                });
                let stop = &mut projected.subs[index];
                stop.effect.end = Some("run");
                stop.effect.safe_to_fire = false;
                stop.passage = Passage::EndRun;
            }
        }
        result
    }

    /// One card funds any unbroken discard-to-stop row. After one fires,
    /// the run is over. The Runner can rely only on public HQ size.
    pub(crate) fn project_hq_stop(&self, ice: &Seen, installing: Option<&Seen>) -> Option<Seen> {
        use trace7_rules::cards::orders::Rule;
        use trace7_rules::observation::row::Passage;

        if ice.suppressed
            || !matches!(
                rules(ice)?.order_rule,
                Some(Rule::TrashFromHq {
                    effects: [Effect::Corp(CorpEffect::EndRun)],
                    ..
                })
            )
        {
            return None;
        }
        let funded = if self.corp() && self.view.run.is_none() {
            // Keep the agenda and exclude the card about to leave HQ.
            self.hand.iter().any(|p| {
                !agenda(p) && p.uid != ice.uid && installing.is_none_or(|i| p.uid != i.uid)
            })
        } else {
            self.view.corp.hand_size > 0
        };
        let mut projected = ice.clone();
        if projected.subs.is_empty() {
            projected.subs = ice.forecast_rows(None).into_owned();
        }
        for row in projected
            .subs
            .iter_mut()
            .filter(|r| !r.granted && r.unresolved() && r.effect.end == Some("conditional"))
        {
            if funded && row.displayed_end {
                row.effect.end = Some("run");
                row.passage = Passage::EndRun;
            } else {
                row.effect.end = None;
                row.effect.safe_to_fire = true;
                row.passage = Passage::Dormant;
            }
        }
        Some(projected)
    }
    fn row_damage(&self, row: &Row) -> i64 {
        if !row.unresolved() {
            return 0;
        }
        Sequence::new(&self.view.runner).fire(row).damage
    }

    /// Owed once on an incomplete encounter, even when the only
    /// unbroken row has no immediate harmful effect.
    pub(crate) fn incomplete_damage(ice: &Seen) -> i64 {
        let Some(id) = ice.print().filter(|_| !ice.suppressed) else {
            return 0;
        };
        effects(id, Event::EncounterNotBroken)
            .filter_map(|effect| {
                if let Effect::Damage(_, n) = effect {
                    Some(i64::from(n))
                } else {
                    None
                }
            })
            .sum()
    }

    pub(super) fn unbroken_damage(&self, ice: &Seen) -> i64 {
        self.unbroken_hit(ice).0
    }

    /// Damage and new tags from the same ordered subroutine projection.
    pub(super) fn unbroken_hit(&self, ice: &Seen) -> (i64, i64) {
        let mut sequence = Sequence::new(&self.view.runner);
        let mut damage = 0;
        let mut tags = 0;
        for row in ice.subs.iter().filter(|row| row.unresolved()) {
            let hit = sequence.fire(row);
            damage += hit.damage;
            if let trace7_rules::observation::row::Passage::Tags(n) = hit.passage {
                tags += i64::from(n);
            }
        }
        if ice.subs.iter().any(|r| !r.broken) {
            damage += Self::incomplete_damage(ice);
        }
        (damage, tags)
    }

    /// The current damage has already been applied. Emptying the grip is
    /// survivable if the last remaining hit leaves no further exposure.
    pub(super) fn escape_hit(&self) -> bool {
        if self.fatal_jack() {
            return false;
        }
        self.ice().is_some_and(|ice| {
            let hit = self.unbroken_damage(ice);
            if hit <= 0 {
                return false;
            }
            if self.practice
                && self.level == ARCHITECT
                && let Some(run) = &self.view.run
            {
                let after = self.hand.len() as i64 - hit;
                if after < 0 {
                    return true;
                }
                let site = self.server(&run.server);
                // Do not pay the hit just to jack out in movement. On
                // the last layer use that window's own estimate, including
                // income, draws and the Corp's bank after success effects.
                if run.position <= 1 && self.opponent.is_some() {
                    if self.exit_before_success(site, after) {
                        return true;
                    }
                    if matches!(site.id.as_str(), "hq" | "rd") && site.root.is_empty() {
                        return false;
                    }
                }
                if self.ambush_shortfall(site, after + self.access_cover(&site.id, 0)) {
                    return !self.last_remote_chance(site, after, run.position.saturating_sub(1));
                }
                return after < self.known_access_damage(site)
                    || self.dangerous_steal(site, after)
                    || !self
                        .finish_after_hit(site, ice, after)
                        .unwrap_or(after >= i64::from(run.position > 1));
            }
            hit >= self.hand.len() as i64
                || self.level == ARCHITECT && hit + 1 >= self.hand.len() as i64 && self.clicks == 0
        })
    }

    pub(super) fn exit_before_success(&self, site: &Server, grip: i64) -> bool {
        self.escape_success(site, grip) || self.last_access_risk(site, grip)
    }

    /// An optional damage cost is paid before reaching the server.
    /// With no registered opposing list, use only public faction and
    /// score. The Runner need not budget for post-win retaliation.
    pub(super) fn dangerous_steal(&self, site: &Server, grip: i64) -> bool {
        if self.opponent.is_some() {
            return matches!(
                self.central_danger(&site.id, grip),
                Some(crate::runner::danger::Danger::Steal)
            );
        }
        let v = self.view;
        matches!(site.id.as_str(), "hq" | "rd" | "archives")
            && v.runner.deck > 0
            && v.corp
                .identity
                .is_some_and(|id| id.card().faction == "jinteki")
            && v.runner.goal - v.runner.points > 3
            && grip < 2
            && (site.id != "archives"
                || v.corp
                    .discard
                    .iter()
                    .any(|p| p.print().is_none_or(|id| id.card().kind == Kind::Agenda)))
    }

    /// The pass effect survives a full break or bypass. Neither seat
    /// should mistake payment for the rows for permission to steal.
    pub(crate) fn pass_reserve(ice: &Seen) -> i64 {
        if ice.suppressed {
            return 0;
        }
        rules(ice).map_or(0, |d| i64::from(d.timing.pass_access_clicks))
    }

    pub(super) fn no_clicks_to_lose(&self, row: &Row) -> bool {
        self.inert_click_loss(row, None)
    }

    /// A prepared run may have spent extra clicks buying its tools.
    pub(super) fn inert_click_loss(&self, row: &Row, clicks: Option<i64>) -> bool {
        !self.corp()
            && row.loses_clicks
            && clicks.unwrap_or_else(|| self.clicks - i64::from(self.view.phase == "action")) <= 0
    }

    pub(super) fn threat(&self, row: &Row) -> i64 {
        let risk = &row.effect;
        if row.broken || row.fired || risk.safe_to_fire || self.no_clicks_to_lose(row) {
            return 0;
        }
        if row.loses_clicks
            && self.clicks > 0
            && self
                .ice()
                .is_some_and(|ice| Self::pass_reserve(ice) == self.clicks)
        {
            return 90;
        }
        if risk.advance {
            // Ice-only advancement is incidental. A concealed content
            // card can turn the same instruction into a scoring window.
            return if self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.id.is_none() || agenda(p))
            {
                55
            } else {
                0
            };
        }
        if let Some(risk) = self.installation_risk(row) {
            return risk;
        }
        let damage = self.row_damage(row);
        if damage > self.hand.len() as i64 {
            return 150;
        }
        if risk.end == Some("run") || risk.no_steal {
            return 90;
        }
        if risk.core || risk.trash || risk.return_to_grip && !self.view.rig.is_empty() {
            return 62;
        }
        if damage > 0 {
            return 28 + damage * 8;
        }
        if risk.tag {
            return if self.clicks == 0 { 56 } else { 31 };
        }
        if risk.end.is_some() || risk.no_spend {
            return 32;
        }
        if risk.credit {
            return 7 + row.credit_loss().unwrap_or_default() * 4;
        }
        12
    }

    /// With a limited break, paying for the stop buys no access if
    /// taking the hit would make us withdraw. Save the grip first.
    /// A second funded break can still open the lane.
    pub(super) fn break_priority(&self, index: usize) -> Option<i64> {
        let run = self.view.run.as_ref()?;
        let ice = self.ice()?;
        let row = ice.subs.get(index)?;
        let danger = if self.destination_stop(ice) == Some(index) {
            90
        } else {
            self.threat(row)
        };
        let damage = self.row_damage(row);
        if danger > 0
            && damage > 0
            && let Some(stop) = ice.subs.iter().find(|s| {
                s.unresolved() && s.passage == trace7_rules::observation::row::Passage::EndRun
            })
            && self.threat(stop) >= danger
            && !self.reward_without_access(run)
            && self.exit_before_success(self.server(&run.server), self.hand.len() as i64 - damage)
        {
            return Some(self.threat(stop) + damage);
        }
        Some(danger)
    }

    pub(super) fn ice_threat(&self, ice: &Seen) -> i64 {
        if self.break_would_divert(ice) {
            return 0;
        }
        let rows = &ice.subs;
        if rows.is_empty() {
            return 13;
        }
        if self.unbroken_damage(ice) > self.hand.len() as i64 {
            return 150;
        }
        if rows.iter().any(|r| !r.broken && !r.fired) && crate::visits::resets_run(ice) {
            // Returning outside all the ice can repeat the whole approach.
            // Price a funded bypass like breaking an end-the-run instruction.
            return 90;
        }
        let threat = rows.iter().map(|s| self.threat(s)).max().unwrap_or(0);
        if Self::incomplete_damage(ice) > 0 && rows.iter().any(|r| r.unresolved()) {
            return threat.max(28 + 8 * self.unbroken_damage(ice));
        }
        threat
    }

    pub(super) fn possible_inward_ice(&self) -> bool {
        let corp = &self.view.corp;
        let held = || self.memory.knowledge.known_hq().take(corp.hand_size);
        if held().any(|p| p.card().kind == Kind::Ice)
            || corp
                .discard
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice))
        {
            return true;
        }
        let hidden =
            held().count() < corp.hand_size || corp.discard.iter().any(|p| p.print().is_none());
        hidden
            && self.opponent.is_none_or(|list| {
                list.keys().any(|id| {
                    id.card().kind == Kind::Ice
                        && self.memory.knowledge.possible(Some(list), id.name()) > 0
                })
            })
    }

    /// Some ice can add a layer inside itself. Price that optional
    /// protection separately from the stops that must be broken.
    fn inward_install(&self, action: &Offer, cost: i64) -> Option<bool> {
        let run = self.view.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        if !ice.subs.iter().any(|row| {
            !row.broken
                && !row.fired
                && row.effect.ice_only == Some("inward")
                && row.effect.install_from.as_deref() == Some("hqArchives")
        }) {
            return None;
        }
        if !self.possible_inward_ice() {
            return Some(false);
        }
        let site = self.server(&run.server);
        let accounts = self.runner_accounts(site);
        let mut bank = self.credits + run.credits + accounts.ordinary;
        let mut held = accounts.program;
        // The present encounter is already paid. Traverse the remaining
        // layers outside in, preserving the distinction between accounts.
        if LayerCost::offered(ice, action, cost)
            .pay(&mut bank, &mut held)
            .is_none()
        {
            return Some(false);
        }
        let index = site
            .ice
            .iter()
            .position(|p| p.uid == ice.uid)
            .unwrap_or(site.ice.len());
        Some(
            site.ice[..index]
                .iter()
                .rev()
                .filter(|p| p.rezzed)
                .all(|p| {
                    self.funded_rows(p, &held).is_some_and(|bill| {
                        LayerCost::enter(p)
                            .plus(bill)
                            .pay(&mut bank, &mut held)
                            .is_some()
                    })
                }),
        )
    }

    /// Compare payable prefixes of the same threat order used by the
    /// row picker. Buy whole activations, including necessary boosts.
    /// The next paid window gets a fresh quote, so continuing can also
    /// be the right choice after the last necessary batch.
    pub(super) fn selective_break(&self) -> Option<usize> {
        use trace7_rules::cards::ice::BreakPayment;

        let v = self.view;
        if self.level != ARCHITECT || v.phase != "encounter-ice" {
            return None;
        }
        let ice = self.ice()?;
        if Self::incomplete_damage(ice) > 0 {
            return None;
        }
        let mut required = Vec::new();
        let mut unbroken = Vec::new();
        for (i, row) in ice.subs.iter().enumerate().filter(|(_, r)| r.unresolved()) {
            if self.threat(row) > 0 {
                required.push(i);
            } else {
                unbroken.push(i);
            }
        }
        if required.is_empty() {
            return None;
        }
        let floats = self.float_candidates(ice);
        if unbroken.is_empty() && floats.is_empty() {
            return None;
        }
        let plan = self.encounter_payment(ice, BreakGoal::Access);
        let funds = self.runner_funds(self.server(&v.run.as_ref()?.server));
        let bill = |i: usize, fee| {
            let a = &v.offers[i];
            LayerCost::offered(ice, a, fee)
        };
        let key = |q: LayerCost| (q.ordinary(&funds.program), q.total());
        let cheapest = |rows: &[usize]| {
            if rows.is_empty() {
                return v
                    .offers
                    .iter()
                    .position(|a| a.kind == "continue")
                    .map(|i| (LayerCost::paid(), i));
            }
            v.offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let q = a.break_quote.as_deref()?;
                    if !matches!(a.kind, "ability" | "runner-ability")
                        || a.early_answer
                        || a.auto_break
                        || q.ice != ice.uid
                        || q.pump.is_some_and(|(n, _, _, _)| n <= 0)
                        || q.rate.payment != BreakPayment::Credits
                        || q.rate.clicks > 0
                        || q.rate.grip > 0
                        || q.rate.ability.is_some()
                        || !BreakGoal::Access.allows(a)
                        || printed(a).is_none_or(|p| p.kind != Kind::Program)
                    {
                        return None;
                    }
                    let cost = q.cost(rows)?;
                    if let Some((kind, n)) = cost.counter_boost
                        && !plan.is_some_and(|p| p.funds_boost(a, kind, n))
                    {
                        return None;
                    }
                    Some((bill(i, i64::from(cost.credits)), i))
                })
                .min_by_key(|(q, _)| key(*q))
        };
        let auto = v
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.auto_break && BreakGoal::Access.allows(*a))
            .map(|(i, a)| bill(i, cost(a)))
            .min_by_key(|q| key(*q));
        let normal = cheapest(&required);
        // A sequence of weakens, discards or counter payments may
        // preserve more cash than any single shortcut in this menu.
        let allocated = plan.map(|p| p.bill(ice));
        let full = auto
            .into_iter()
            .chain(normal.map(|(p, _)| p))
            .chain(allocated)
            .min_by_key(|q| key(*q));
        let safe = normal.filter(|(p, i)| {
            // With only enough cash for the stops, a full shortcut
            // disappears. The offered counter pump still quotes a subset.
            let manual = v.offers[*i]
                .break_quote
                .as_ref()
                .is_some_and(|q| q.counter_pump.is_some());
            !unbroken.is_empty()
                && auto.map_or(manual, |n| key(*p) < key(n))
                && allocated.is_none_or(|n| key(*p) <= key(n))
        });

        // Leave the fewest threats firing. Dropping more rows at the
        // same price cannot fund another layer or a steal.
        let mut price = full;
        for row in floats {
            required.retain(|&i| i != row);
            unbroken.push(row);
            let Some((payment, index)) = cheapest(&required) else {
                continue;
            };
            if price.is_none() && required.is_empty()
                || price.is_some_and(|p| key(payment) >= key(p))
            {
                continue;
            }
            price = Some(payment);
            if self.float_live(ice, &unbroken, payment, full) {
                return Some(index);
            }
        }
        safe.map(|(_, i)| i)
    }

    /// Some programs offer one paid activation for a boost and a batch
    /// of breaks. The initial price can be just the minimum bid. Compare
    /// the full cost, including further activations, with automatic breaks.
    pub(super) fn combined_break(&self, action: &Offer) -> Option<i64> {
        if self.corp() || self.view.phase != "encounter-ice" || action.kind != "ability" {
            return None;
        }
        let tool = self.rig().find(|p| Some(&p.uid) == action.card.as_ref())?;
        let ice = self.ice()?;
        let modifiers = rules(tool)?.modifiers;
        let combined = modifiers
            .iter()
            .any(|m| matches!(m, Modifier::BoostAndBreak { .. }));
        // A manually funded pump has no whole-ice shortcut. Use the
        // same conservative pump and break cost as the launch planner.
        if !combined
            && !(action.pump_strength > 0
                && tool.strength? < ice.strength?
                && modifiers.iter().any(|m| {
                    matches!(m, Modifier::StealthPump(_))
                        || matches!(m, Modifier::ManualPump(p)
                        if matches!(p.cost, trace7_rules::cards::ice::InterfaceCost::Credits(_)))
                }))
        {
            return None;
        }
        let rows = ice.subs.iter().filter(|s| self.threat(s) > 0).count();
        if rows == 0 {
            return None;
        }
        let price = self.breaker_quote_at(tool, ice, ice.strength?, rows)?;
        let funds = self.runner_funds(self.server(&self.view.run.as_ref()?.server));
        if LayerCost::ability(ice, tool, price).ordinary(&funds.program) > funds.ordinary {
            return None;
        }
        Some(self.clear_value(action, price.credits, 0))
    }

    pub(super) fn full_break(&self, action: &Offer) -> i64 {
        self.clear_value(action, cost(action), action.counters_spent)
    }

    /// A whole-ice quote buys protection from every remaining hit.
    /// Compare it with the same ordered total we use to test survival.
    pub(super) fn break_risk(&self, ice: &Seen) -> i64 {
        if self.destination_stop(ice).is_some() {
            return 90;
        }
        let risk = self.ice_threat(ice);
        if self.level == ARCHITECT && risk > 0 && risk < 60 {
            let damage = self.unbroken_damage(ice);
            if damage > 0 {
                return risk.max(28 + 8 * damage);
            }
        }
        risk
    }

    /// The first row's breaker can determine what happens on passing.
    /// A harmless credit loss is a stop when the resulting tag lets
    /// the Corp end the run before success. Use the launch predicate.
    fn encounter_risk(&self, action: &Offer) -> i64 {
        let Some(ice) = self.ice() else { return 90 };
        if self.view.runner.tags == 0
            && ice.subs.first().is_some_and(|row| row.unresolved())
            && action.id.is_some_and(|id| id.card().has_subtype("decoder"))
            && self
                .view
                .run
                .as_ref()
                .is_some_and(|r| self.needs_decoder(&r.server, ice))
        {
            return 90;
        }
        self.break_risk(ice)
    }

    fn clear_value(&self, action: &Offer, price: i64, counters: i64) -> i64 {
        if self.practice
            && self.level != ARCHITECT
            && price > 0
            && self.ice().is_some_and(|ice| {
                !ice.subs
                    .iter()
                    .any(|row| !row.broken && !row.fired && row.effect.end == Some("run"))
            })
            && let Some(cover) = self.inward_install(action, price)
        {
            return if cover { 210 - price.min(35) * 2 } else { 0 };
        }
        let risk = self.encounter_risk(action);
        if self.level > APPRENTICE && risk < 60 {
            let worth = risk as f64 / 5.;
            if risk == 0
                || price as f64 > worth
                    && (counters > 0 || !self.prevent_hq_return(action, price, worth))
            {
                return 0;
            }
        }
        210 - price.min(35) * 2 - counters.min(12)
    }
    pub(super) fn partial_break(&self, action: &Offer) -> i64 {
        let Some(quote) = action.direct_break() else {
            return 0;
        };
        let clicks = i64::from(quote.rate.clicks);
        if clicks > 0
            && action.kind == "runner-ability"
            && action.credit_cost == 0
            && self.ice().is_some_and(|ice| {
                action.card.as_ref() == Some(&ice.uid) && self.click_to_keep_steal(ice)
            })
        {
            return 235;
        }
        if clicks > 0
            && let Some(run) = &self.view.run
            && !self.view.servers.iter().any(|s| s.id == run.server)
        {
            return 0;
        }
        if clicks > 0
            && self
                .ice()
                .is_some_and(|ice| self.reserve_inner_clicks(ice, clicks))
        {
            return 0;
        }
        let risk = self.encounter_risk(action);
        if risk == 0 {
            return 0;
        }
        if self.practice
            && clicks > 0
            && let Some(cover) = self.inward_install(action, 0)
            && let Some(ice) = self.ice()
        {
            let stops = ice
                .subs
                .iter()
                .filter(|row| !row.broken && !row.fired && row.effect.end == Some("run"))
                .count() as i64;
            if stops == 0 {
                return if cover && self.level == ARCHITECT {
                    61
                } else {
                    0
                };
            }
            if self.clicks < stops * clicks {
                return 0;
            }
            // Keep temporary credits for the next encounter when
            // breaking the whole ice strands the inner passage.
            let price = self.row_price(ice);
            if self.level != APPRENTICE
                && price.is_none_or(|p| p > 5 && self.inward_install(action, p) == Some(false))
            {
                return 220;
            }
            return 61;
        }
        if clicks > 0
            && self.practice
            && self.level != ARCHITECT
            && let Some(ice) = self.ice()
        {
            let stops = ice
                .subs
                .iter()
                .filter(|row| !row.broken && !row.fired && row.effect.end == Some("run"))
                .count() as i64;
            let capacity = quote.max as i64;
            // Save the clicks when they cannot cover all the mandatory
            // stops. A complete paid break is ranked separately.
            if stops > capacity
                && ice.subs.iter().all(|row| {
                    row.broken || row.fired || self.row_damage(row) == 0 && !row.effect.trash
                })
            {
                return 0;
            }
        }
        if self.level > APPRENTICE && risk < 30 && (clicks > 0 || cost(action) > 1) {
            return 0;
        }
        113 - cost(action).min(12) - clicks * 2
            + quote.per_activation().min(quote.max).min(6) as i64
    }

    /// Price the fewest breaks needed to survive a fresh encounter.
    /// A previous encounter's broken rows refresh. Optional damage
    /// paid in lieu of ending a run can be declined.
    pub(super) fn survival_price(
        &self,
        ice: &Seen,
        grip: i64,
        held: &crate::accounts::AbilityFunds,
    ) -> Option<i64> {
        if !ice.rezzed || ice.suppressed {
            return Some(0);
        }
        let mut sequence = Sequence::new(&self.view.runner);
        let mut damage: Vec<_> = ice
            .subs
            .iter()
            .filter(|row| row.effect.end != Some("unless"))
            .map(|row| sequence.fire(row).damage)
            .filter(|&n| n > 0)
            .collect();
        let mut remaining = damage.iter().sum::<i64>() + Self::incomplete_damage(ice);
        if remaining <= grip {
            return Some(0);
        }
        damage.sort_unstable_by(|a, b| b.cmp(a));
        let mut rows = 0;
        for hit in damage {
            rows += 1;
            remaining -= hit;
            if remaining <= grip {
                break;
            }
        }
        if remaining > grip {
            rows = ice.subs.len();
        }
        let strength = ice
            .strength
            .or_else(|| printed(ice)?.strength.map(i64::from))
            .unwrap_or_default();
        self.rig()
            .filter_map(|tool| {
                let q = self.breaker_quote_at(tool, ice, strength, rows)?;
                Some(LayerCost::ability(ice, tool, q).ordinary(held))
            })
            .min()
    }

    fn lethal_encounter(&self, ice: &Seen, cash: i64, grip: i64) -> bool {
        // With no breaker, a funded toll on every row still
        // prevents the hit. Do not count breaker-restricted money.
        if let Some(run) = self.view.run.as_ref().filter(|r| !r.no_spend)
            && let Some(fee) = tolls::row_tolls(&ice.forecast_rows(None))
            && fee + LayerCost::enter(ice).total()
                <= cash + self.runner_accounts(self.server(&run.server)).ordinary
        {
            return false;
        }
        self.survival_price(
            ice,
            grip,
            &self
                .view
                .run
                .as_ref()
                .map(|r| self.runner_accounts(self.server(&r.server)).program)
                .unwrap_or_default(),
        )
        .is_none_or(|price| price > cash)
    }

    pub(super) fn current_break_funds(&self) -> Option<crate::accounts::RunnerAccounts> {
        let run = self.view.run.as_ref()?;
        let site = self.view.servers.iter().find(|s| s.id == run.server)?;
        Some(self.runner_funds(site))
    }

    pub(super) fn pump_to_survive(&self, action: &Offer) -> bool {
        // An encounter-length boost paid on approach expires before
        // breaking becomes possible. Keep that money for the encounter.
        if self.view.phase != "encounter-ice" {
            return false;
        }
        let Some(ice) = self.ice() else {
            return false;
        };
        let grip = self.view.runner.hand_size as i64;
        if self.unbroken_damage(ice) <= grip {
            return false;
        }
        let Some(tool) = self.rig().find(|p| Some(&p.uid) == action.card.as_ref()) else {
            return false;
        };
        let Some(strength) = ice.strength else {
            return false;
        };
        let funds = self
            .view
            .run
            .as_ref()
            .map(|r| self.runner_funds(self.server(&r.server)))
            .unwrap_or_default();
        if tool.strength.is_some_and(|n| n >= strength) {
            return false;
        }
        self.breaker_quote_at(tool, ice, strength, 1)
            .is_some_and(|q| {
                LayerCost::ability(ice, tool, q).ordinary(&funds.program) <= funds.ordinary
            })
    }

    /// A toll is paid before a break opportunity. Abort when it
    /// strands the Runner at a stop that clicks cannot open.
    fn stranded_after_toll(&self, ice: &Seen, cash: i64) -> bool {
        if !ice.rezzed {
            return false;
        }
        let entry = LayerCost::enter(ice);
        let accounts = self
            .view
            .run
            .as_ref()
            .map(|r| self.runner_accounts(self.server(&r.server)))
            .unwrap_or_default();
        let mut left = cash + accounts.ordinary;
        let mut held = accounts.program;
        match entry.pay(&mut left, &mut held) {
            Some(0) => return false,
            None => return true,
            _ => (),
        }
        let stops = ice
            .subs
            .iter()
            .filter(|row| row.effect.end == Some("run"))
            .count();
        // A limited aid can still break the stop after the encounter
        // toll consumes our entire credit pool.

        stops > 0
            && !ice.printed_break(&self.view.runner).is_some_and(|b| {
                let (clicks, _) = b.price(stops);
                clicks > 0 && clicks <= self.clicks
            })
            && self
                .funded_rows(ice, &held)
                .is_none_or(|price| price.ordinary(&held) > left)
            && self
                .allocation(
                    std::iter::once(ice),
                    self.hand.len() as i64,
                    Some(left + held.total()),
                )
                .and_then(|plan| plan.layer(ice).flatten())
                .is_none_or(|pay| pay.bill(ice).ordinary(&held) > left)
    }

    fn fatal_jack(&self) -> bool {
        let hand = self.hand.len() as i64;
        let pending = self.pending_exit_damage(hand);
        pending > 0 && pending + self.jack_effects().1 > hand && !self.flatline_blocked()
    }

    /// These runs pay on success or replace the breach. The breaker
    /// can forfeit every normal access without losing the objective.
    fn reward_without_access(&self, run: &trace7_rules::observation::Run) -> bool {
        self.independent_run_reward(&run.server, run.source, run.instruction.as_ref())
    }

    pub(super) fn needs_access(&self, run: &trace7_rules::observation::Run) -> bool {
        !run.no_access && !self.reward_without_access(run)
    }

    /// All remaining damage rows must quote a payment. Share the same
    /// total with the projection that reserves money for later steals.
    pub(crate) fn damage_toll(ice: &Seen) -> Option<i64> {
        ice.subs
            .iter()
            .filter(|s| s.unresolved() && s.effect.damage.is_some())
            .map(|s| s.effect.pay_instead)
            .sum()
    }

    /// Keep an ordinary breach alive if we can fully break with a
    /// different tool or let the ice resolve without risking the rig,
    /// grip or tags. Otherwise the break can still protect us.
    pub(super) fn sacrifices_access(&self, a: &Offer) -> bool {
        let locks = |o: &Offer| !BreakGoal::Access.allows(o);
        if self.view.phase != "encounter-ice"
            || !(a.auto_break || a.direct_break().is_some() || a.pump_strength > 0)
            || !locks(a)
        {
            return false;
        }
        let Some(run) = &self.view.run else {
            return false;
        };
        if !self.needs_access(run) {
            return false;
        }
        // Combined boosts have no whole-ice button. Only defer to an
        // alternative we can pay for and would actually choose.
        if self.view.offers.iter().any(|o| {
            !o.early_answer
                && !locks(o)
                && (o.auto_break
                    || self.level == ARCHITECT && self.combined_break(o).is_some_and(|v| v > 0))
        }) {
            return true;
        }
        let Some(ice) = self.ice() else { return false };
        if run
            .source
            .and_then(definition)
            .and_then(|d| d.run_notes.first_matching_break)
            .is_some_and(|class| crate::runner::removable_match(ice, class))
        {
            return false;
        }
        let site = self.server(&run.server);
        // A payable toll and an affordable hit can both preserve the
        // access. Keep a grip buffer for hidden damage. Absorbing a
        // hit earns nothing when another unresolved row stops the run.
        let can_take_damage = Self::damage_toll(ice)
            .is_some_and(|price| !run.no_spend && price <= self.runner_funds(site).ordinary)
            || ice
                .subs
                .iter()
                .filter(|r| r.unresolved())
                .all(|r| r.effect.end.is_none())
                && self.hand.len() as i64 - self.unbroken_damage(ice)
                    >= self.known_access_damage(site).max(3);
        ice.subs.iter().filter(|r| r.unresolved()).all(|r| {
            let fx = &r.effect;
            !fx.trash
                && !fx.core
                && (fx.damage.is_none() || can_take_damage)
                && !fx.damage_per_tag
                && !fx.tag
                && !fx.return_to_grip
        })
    }

    pub(crate) fn lethal_pass(&self, hit: i64) -> bool {
        self.lethal_pass_at(hit, self.view.runner.hand_size as i64)
    }

    pub(crate) fn lethal_pass_at(&self, hit: i64, grip: i64) -> bool {
        hit > grip && !self.flatline_blocked() && hit - self.net_prevention(hit, true) > grip
    }

    /// A fully broken layer still fires its pass trigger. If a rez
    /// revealed lethal damage, letting a clean stop fire can save the
    /// Runner even at the first ice, before there is a jack-out window.
    pub(crate) fn survive_pass(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "encounter-ice" || v.run.as_ref()?.temporary {
            return None;
        }
        let ice = self.ice()?;
        if !self.lethal_pass(tolls::layer_damage(ice)) {
            return self.stop_before_retreat(ice);
        }
        if v.runner.deck > 0
            && v.runner.draw_limit != Some(0)
            && let Some(i) = v.offers.iter().position(|a| {
                a.kind == "ability"
                    && a.direct_ability()
                        .is_some_and(|b| matches!(b.effects(), [Effect::Draw(1..)]))
            })
        {
            return Some(i);
        }
        let next = ice.subs.iter().find(|r| r.unresolved())?;
        if next.effect.end == Some("run") && next.effect.damage.is_none() {
            v.offers.iter().position(|a| a.kind == "continue")
        } else {
            None
        }
    }

    /// A newly rezzed last guard can change the cost of reaching the
    /// server. A clean stop saves the payment and any on-pass damage if
    /// the next window would already require us to retreat.
    fn stop_before_retreat(&self, ice: &Seen) -> Option<usize> {
        use trace7_rules::observation::row::Passage;
        let run = self.view.run.as_ref()?;
        let site = self.server(&run.server);
        if self.level != ARCHITECT
            || run.ice_ahead != 1
            || run.source.is_some()
            || !ice.subs.iter().any(|r| r.unresolved())
            || ice
                .subs
                .iter()
                .any(|r| r.unresolved() && r.passage != Passage::EndRun)
            || !ice.hosted.is_empty()
            || rules(ice)?
                .triggers
                .iter()
                .any(|t| t.on != Event::PassedIce)
            || self.breach_reward(&site.id).is_some()
        {
            return None;
        }
        let advance = self.view.offers.iter().position(|a| a.kind == "continue")?;
        let hit = tolls::layer_damage(ice);
        let funds = self.runner_funds(site);
        let (fee, cards, clicks) = if let Some(p) = self.encounter_payment(ice, BreakGoal::Access) {
            if p.trash.is_some() {
                return None;
            }
            (p.bill(ice), p.price.grip, p.clicks)
        } else if let Some(price) = self.funded_rows(ice, &funds.program) {
            (price, 0, 0)
        } else {
            // The allocator can skip a layer with only a printed
            // click break. Passage still consumes those clicks.
            let (clicks, 0) = runner::printed_break(ice, &self.view.runner)? else {
                return None;
            };
            if clicks > self.clicks {
                return None;
            }
            (LayerCost::paid(), 0, clicks)
        };
        let payment = fee
            .with_pool(tolls::passing(site))
            .quote(funds.ordinary - self.credits, &funds.program);
        let cash = self.credits - payment.pool;
        let lost = cards + (hit - self.net_prevention(hit, true)).max(0);
        if cash < 0
            || payment.temporary > run.credits
            || lost == 0 && payment.pool == 0 && clicks == 0
        {
            return None;
        }
        // An extra receipt can make passage worthwhile by itself.
        let refund = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .chain(self.view.runner.active_identity)
            .chain(self.hand.iter().filter_map(|p| p.id))
            .filter_map(definition)
            .any(|d| {
                if d.breaker.is_some_and(|b| {
                    matches!(
                        b.after_break,
                        AfterBreak::PreventAccess | AfterBreak::OfferBothDrawIfBroken
                    )
                }) {
                    return true;
                }
                d.triggers.iter().any(|t| {
                    matches!(
                        t.on,
                        Event::Break
                            | Event::FirstWeakBreak
                            | Event::FirstFullBreak
                            | Event::FullBreak
                            | Event::FullBreakObserved
                            | Event::FirstFullBreakObserved
                            | Event::FirstIcePassed
                            | Event::PassedIce
                            | Event::PassedRezzedAtCentralDepth
                            | Event::PassedWithRezzedCopy
                            | Event::FirstBrokenOuterPassed
                            | Event::FirstFullOuterBreak
                            | Event::FirstMatchingIcePassed
                            | Event::PassedFullyBroken
                            | Event::NetOrMeatDamageTrash
                            | Event::NetDamageSuffered
                            | Event::JackedOut
                    )
                })
            });
        if refund {
            return None;
        }
        // The layer can appear *after* the last chance to jack out.
        // A clean stop preserves exactly the alternatives that paying
        // and then retreating can no longer recover.
        if self.preserve_contest(site, run.ice_ahead) {
            return Some(advance);
        }
        let grip = self.hand.len() as i64 - lost;
        if grip < 0 && !self.flatline_blocked() {
            return Some(advance);
        }
        // Keep unknown damage discards unidentified. Price the breach
        // from the remaining count and the unspent run credits.
        let mut view = self.view.clone();
        view.phase = "movement";
        view.runner.credits = cash;
        view.runner.clicks -= clicks;
        if lost > 0 {
            view.hand = vec![Seen::default(); grip.max(0) as usize];
            view.runner.hand_size = view.hand.len();
        }
        let run = view.run.as_mut()?;
        run.phase = "movement";
        run.ice_ahead = 0;
        run.broke_subroutine = true;
        run.credits -= payment.temporary;
        let after = Seat {
            view: &view,
            hand: &view.hand,
            credits: cash,
            clicks: self.clicks - clicks,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        // Judge follow-up events with the clicks left after breaking.
        (after.feeds_empty_breach(site, clicks) || after.jack_out() > 0).then_some(advance)
    }

    pub(super) fn jack_out(&self) -> i64 {
        if self.corp() || self.practice && self.level != ARCHITECT {
            return 0;
        }
        let Some(run) = &self.view.run else {
            return 0;
        };
        if self.fatal_jack() {
            // A voluntary exit flatlines us. Continuing may let a success
            // draw or winning steal resolve first.
            return -200;
        }
        if (run.no_access || run.no_steal) && !self.reward_without_access(run) {
            if run.ice_ahead == 0
                && self.success_payoff(&run.server)
                && !self.lethal_success(self.server(&run.server))
            {
                return 0;
            }
            return 107;
        }
        let site = self.server(&run.server);
        let ahead = run.ice_ahead;
        if self.exit_with_payment() {
            return 200;
        }
        if ahead > 0
            && site
                .ice
                .get(ahead - 1)
                .is_some_and(|ice| ice.rezzed && self.lethal_pass(tolls::layer_damage(ice)))
        {
            return 150;
        }
        if ahead > 0 && self.withdraw_before_rez(site, ahead) {
            return 150;
        }
        if ahead > 0 && self.bypass_remaining(site) {
            return 0;
        }
        if ahead == 0
            && (self.lethal_success(site) || self.escape_success(site, self.hand.len() as i64))
        {
            return 150;
        }
        if ahead == 0 && self.breach_reward(&site.id).is_some() && self.payout_beats_jack(site) {
            return 0;
        }
        if ahead == 0
            && (self.fatal_open_arrival(site, self.hand.len() as i64)
                || self.last_access_risk(site, self.hand.len() as i64))
        {
            return 150;
        }
        if ahead == 0 && self.free_archives_access(site) {
            return 0;
        }
        let budget = self.credits + run.credits;
        let ice = &site.ice;
        if self.opponent.is_none()
            && self.practice
            && self.ambush_shortfall(
                site,
                self.hand.len() as i64 + self.access_cover(&site.id, 0),
            )
        {
            return 150;
        }
        if self.opponent.is_some() {
            // A blocked run alone is no reason to abandon it. Reconsider
            // immediate dangers at each movement window as the rig changes.
            let grip = self.hand.len() as i64;
            if self.forced_loss(site, ahead, budget, grip)
                || (ahead == 0 && self.protect_follow_up(site))
                || self.preserve_contest(site, ahead)
            {
                return 150;
            }
            let escape = if ahead > 0 {
                ice.get(ahead - 1).is_some_and(|p| {
                    self.stranded_after_toll(p, budget)
                        || self.lethal_encounter(p, budget, grip)
                            && !self.covered_to_arrival(site, ahead)
                })
            } else {
                let forced = site
                    .root
                    .iter()
                    .filter(|p| !p.suppressed)
                    .filter_map(|p| p.id)
                    .flat_map(|id| effects(id, Event::AccessedOutsideArchives))
                    .any(|fx| {
                        matches!(
                            fx,
                            Effect::Corp(CorpEffect::SelectCards(Selection::EncounterLocalIce))
                        )
                    });
                forced && ice.iter().any(|p| self.lethal_encounter(p, budget, grip))
            };
            return if escape
                || self.ambush_shortfall(site, grip + self.access_cover(&site.id, 0))
                    && !self.last_remote_chance(site, grip, ahead)
            {
                150
            } else {
                0
            };
        }
        if self
            .passage(&ice[..ahead.min(ice.len())], budget, self.hand.len() as i64)
            .is_none()
        {
            119
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Side::Runner, observation::Run};

    #[test]
    fn movement_rechecks_lethal_ice_but_does_not_concede_a_blocked_route() {
        let mut v = crate::tests::position(Runner, "movement");
        v.hand.resize_with(2, Seen::default);
        v.run = Some(Run {
            server: "hq".into(),
            ice_ahead: 1,
            ..Default::default()
        });
        let mut face = Seen {
            rezzed: true,
            ..Default::default()
        };
        let mut row = Row::default();
        row.effect.end = Some("run");
        face.subs.push(row);
        v.servers.push(Server {
            id: "hq".into(),
            ice: vec![face],
            ..Default::default()
        });
        let leave = |v: &Observation| {
            Seat::new(
                v,
                &Memory::default(),
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&List::new()),
                    ..Default::default()
                },
            )
            .jack_out()
                > 0
        };
        assert!(!leave(&v));
        let hit = &mut v.servers[0].ice[0].subs[0];
        hit.effect.end = None;
        hit.effect.damage = Some(3);
        assert!(leave(&v));
        v.servers[0].ice[0].subs[0].fired = true;
        v.run.as_mut().unwrap().ice_ahead = 0;
        assert!(!leave(&v));
        v.servers[0].root.push(Seen {
            id: Some(trace7_rules::id("ganked").unwrap()),
            rezzed: true,
            ..Default::default()
        });
        assert!(leave(&v));
        v.hand.push(Seen::default());
        assert!(!leave(&v));
    }

    #[test]
    fn surviving_the_last_row_is_enough_unless_more_ice_or_an_ambush_remains() {
        let mut v = crate::tests::position(Runner, "choice");
        v.hand.resize_with(2, Seen::default);
        let mut hit = Row::default();
        hit.effect.damage = Some(2);
        v.run = Some(Run {
            server: "hq".into(),
            position: 1,
            ice: Some(Seen {
                subs: vec![hit],
                ..Default::default()
            }),
            ..Default::default()
        });
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        let leave = |v: &Observation| {
            Seat::new(
                v,
                &Memory::default(),
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            )
            .escape_hit()
        };
        assert!(!leave(&v));
        v.run.as_mut().unwrap().position = 2;
        assert!(leave(&v));
        v.run.as_mut().unwrap().position = 1;
        v.run.as_mut().unwrap().server = "remote1".into();
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![Seen::default()],
            ..Default::default()
        });
        assert!(leave(&v));
        v.run.as_mut().unwrap().ice.as_mut().unwrap().subs[0].broken = true;
        assert!(!leave(&v));
    }

    #[test]
    fn an_inward_install_is_worth_covering_only_when_possible_and_affordable() {
        let mut v = crate::tests::position(Runner, "encounter-ice");
        v.runner.credits = 6;
        v.runner.clicks = 1;
        v.corp.hand_size = 1;
        let mut install = Row::default();
        install.effect.install_from = Some("hqArchives".into());
        install.effect.ice_only = Some("inward");
        let stopped = || Row {
            broken: true,
            ..Default::default()
        };
        v.run = Some(Run {
            server: "hq".into(),
            ice: Some(Seen {
                subs: vec![install, stopped(), stopped()],
                ..Default::default()
            }),
            ..Default::default()
        });
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                kind: "ability",
                break_quote: Some(Box::new(trace7_rules::observation::ObservedBreak {
                    rate: trace7_rules::terms::BreakRate {
                        clicks: 1,
                        per: trace7_rules::cards::ice::BreakLimit::Fixed(1),
                        ..Default::default()
                    },
                    max: 1,
                    ..Default::default()
                })),
                ..Default::default()
            },
            Offer {
                kind: "continue",
                ..Default::default()
            },
        ];
        let pick = |v: &Observation, level| {
            crate::decide(
                v,
                &Memory::default(),
                Context {
                    level,
                    practice: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .index
        };
        assert_eq!(pick(&v, APPRENTICE), 1);
        assert_eq!(pick(&v, ARCHITECT), 0);
        v.corp.hand_size = 0;
        assert_eq!(pick(&v, ARCHITECT), 1);
        v.corp.hand_size = 1;
        v.offers.push(Offer {
            kind: "dynamic-ability",
            auto_break: true,
            credit_cost: 6,
            ..Default::default()
        });
        assert_eq!(pick(&v, 1), 2);
        v.corp.hand_size = 0;
        assert_eq!(pick(&v, 1), 1);
        v.corp.discard.push(Seen::default());
        assert_eq!(pick(&v, 1), 2);
        v.servers[0].ice.push(Seen {
            uid: "inside".into(),
            rezzed: true,
            ..Default::default()
        });
        assert_eq!(pick(&v, 1), 1);
    }
}

#[test]
fn projected_passage_uses_effective_tags_and_only_unbroken_predecessors() {
    let mut view = crate::tests::position(trace7_rules::Side::Runner, "encounter");
    let memory = crate::Memory::default();
    let ice = |name| {
        let id = trace7_rules::id(name).unwrap();
        Seen {
            id: Some(id),
            subs: trace7_rules::observation::row::printed_rows(id, None),
            ..Default::default()
        }
    };
    let mut guard = ice("doomscroll");
    let pilot = Seat::new(&view, &memory, Context::default());
    assert_eq!(pilot.unbroken_damage(&guard), 1);
    view.runner.additional_tags = 1;
    let pilot = Seat::new(&view, &memory, Context::default());
    assert_eq!(pilot.unbroken_damage(&guard), 3);
    assert_eq!(pilot.unbroken_damage(&ice("vicsek")), 1);
    guard.subs[0].broken = true;
    assert_eq!(pilot.unbroken_damage(&guard), 1);
    guard.subs[0].broken = false;
    guard.subs[0].fired = true;
    assert_eq!(pilot.unbroken_damage(&guard), 1);
}
