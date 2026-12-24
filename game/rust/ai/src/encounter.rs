//! Evaluate projected consequences, never the localized text or row order.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, Selection, effects};
use trace7_rules::observation::row::Sequence;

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
                .is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::BreakPreventsAccess)))
    }
}

mod cost;
pub(crate) use cost::LayerCost;

impl Seat<'_> {
    pub(super) fn ice(&self) -> Option<&Seen> {
        let ice = self.view.run.as_ref()?.ice.as_ref()?;
        let projected = self
            .estimates
            .live_guard
            .get_or_init(|| self.project_hq_stop(ice, None).map(Box::new));
        Some(projected.as_deref().unwrap_or(ice))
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

    pub(super) fn unbroken_damage(&self, ice: &Seen) -> i64 {
        let mut sequence = Sequence::new(&self.view.runner);
        ice.subs
            .iter()
            .filter(|row| row.unresolved())
            .map(|row| sequence.fire(row).damage)
            .sum()
    }

    /// The current damage has already been applied. Emptying the grip is
    /// survivable if the last remaining hit leaves no further exposure.
    pub(super) fn escape_hit(&self) -> bool {
        if self.fatal_jack() {
            return false;
        }
        self.ice().is_some_and(|ice| {
            let hit = self.unbroken_damage(ice);
            if self.practice
                && self.level == ARCHITECT
                && let Some(run) = &self.view.run
            {
                let after = self.hand.len() as i64 - hit;
                let site = self.server(&run.server);
                return hit > 0
                    && (after < i64::from(run.position > 1)
                        || after < self.known_access_damage(site)
                        || self.dangerous_steal(site, after)
                        || self.ambush_shortfall(site, after + self.access_cover(&site.id, 0)));
            }
            hit > 0
                && (hit >= self.hand.len() as i64
                    || self.level == ARCHITECT
                        && hit + 1 >= self.hand.len() as i64
                        && self.clicks == 0)
        })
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

    pub(super) fn no_clicks_to_lose(&self, row: &Row) -> bool {
        !self.corp() && row.loses_clicks && self.clicks <= i64::from(self.view.phase == "action")
    }

    pub(super) fn threat(&self, row: &Row) -> i64 {
        let risk = &row.effect;
        if row.broken || row.fired || risk.safe_to_fire || self.no_clicks_to_lose(row) {
            return 0;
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

    pub(super) fn ice_threat(&self, ice: &Seen) -> i64 {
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
        rows.iter().map(|s| self.threat(s)).max().unwrap_or(0)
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
    fn inward_install(&self, cost: i64) -> Option<bool> {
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
        if LayerCost::paid()
            .with_break(cost)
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
                    self.layer_cost(p)
                        .is_some_and(|bill| bill.pay(&mut bank, &mut held).is_some())
                }),
        )
    }

    // A printed harmless row can still be bundled into a whole-ice
    // shortcut. Price the legal subset against the same pump and break
    // terms before spending on the first boost. Recheck after every use.
    pub(super) fn selective_break(&self, a: &Offer) -> Option<i64> {
        let q = a
            .direct_break()
            .or_else(|| a.break_quote.as_deref().filter(|q| q.pump.is_some()))?;
        if self.corp() || self.level != ARCHITECT || q.rate.clicks != 0 || q.rate.exact {
            return None;
        }
        let ice = self.ice()?;
        if q.ice != ice.uid {
            return None;
        }
        let mut needed = 0usize;
        let mut saved = false;
        for (i, row) in ice.subs.iter().enumerate() {
            if row.broken || row.fired {
                continue;
            }
            if self.threat(row) == 0 {
                saved = true;
                continue;
            }
            if !q.eligible.contains(&i) {
                return None;
            }
            needed += 1;
        }
        if !saved || needed == 0 || needed > q.max {
            return None;
        }
        let activations = needed.div_ceil(q.rate.capacity(needed).max(1));
        let payment = i64::from(q.pump.map_or(0, |(_, boost, _, _)| boost))
            + i64::from(q.rate.credits) * activations as i64;
        let cheapest = self
            .view
            .offers
            .iter()
            .filter(|b| b.auto_break)
            .map(cost)
            .min()?;
        (payment < cheapest).then_some(212 - payment.min(35) * 2)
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
                    matches!(m, Modifier::ManualPump(p)
                        if matches!(p.cost, trace7_rules::cards::ice::InterfaceCost::Credits(_)))
                }))
        {
            return None;
        }
        let rows = ice.subs.iter().filter(|s| self.threat(s) > 0).count();
        if rows == 0 {
            return None;
        }
        let price = self.breaker_price_at(tool, ice, ice.strength?, rows)?;
        if price > self.current_break_budget()? {
            return None;
        }
        Some(self.clear_value(price, 0))
    }

    pub(super) fn full_break(&self, action: &Offer) -> i64 {
        self.clear_value(cost(action), action.counters_spent)
    }

    fn clear_value(&self, price: i64, counters: i64) -> i64 {
        if self.practice
            && self.level != ARCHITECT
            && price > 0
            && self.ice().is_some_and(|ice| {
                !ice.subs
                    .iter()
                    .any(|row| !row.broken && !row.fired && row.effect.end == Some("run"))
            })
            && let Some(cover) = self.inward_install(price)
        {
            return if cover { 210 - price.min(35) * 2 } else { 0 };
        }
        let risk = self.ice().map_or(90, |ice| self.ice_threat(ice));
        if self.level > APPRENTICE && (risk == 0 || price * 5 > risk && risk < 60) {
            return 0;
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
        let risk = self.ice().map_or(90, |ice| self.ice_threat(ice));
        if risk == 0 {
            return 0;
        }
        if self.practice
            && clicks > 0
            && let Some(cover) = self.inward_install(0)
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
                && price.is_none_or(|p| p > 5 && self.inward_install(p) == Some(false))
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
    pub(super) fn survival_price(&self, ice: &Seen, grip: i64) -> Option<i64> {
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
        let mut remaining: i64 = damage.iter().sum();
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
        let strength = ice
            .strength
            .or_else(|| printed(ice)?.strength.map(i64::from))
            .unwrap_or_default();
        self.rig()
            .filter_map(|tool| self.breaker_price_at(tool, ice, strength, rows))
            .min()
    }

    fn lethal_encounter(&self, ice: &Seen, cash: i64, grip: i64) -> bool {
        self.survival_price(ice, grip)
            .is_none_or(|price| price > cash)
    }

    pub(super) fn current_break_budget(&self) -> Option<i64> {
        let run = self.view.run.as_ref()?;
        if run.no_spend {
            return Some(0);
        }
        let site = self.view.servers.iter().find(|s| s.id == run.server)?;
        let funds = self.runner_funds(site);
        Some(funds.ordinary + funds.program)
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
        let available = self.current_break_budget().unwrap_or(0);
        if tool.strength.is_some_and(|n| n >= strength) {
            return false;
        }
        self.breaker_price_at(tool, ice, strength, 1)
            .is_some_and(|n| n <= available)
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
        let left = left + held;
        stops > 0
            && !rules(ice).and_then(|d| d.ice).is_some_and(|b| {
                b.break_clicks > 0
                    && i64::from(b.break_clicks)
                        * stops.div_ceil(usize::from(b.break_count.max(1))) as i64
                        <= self.clicks
            })
            && self.row_price(ice).is_none_or(|price| price > left)
            && self
                .allocation(std::iter::once(ice), self.hand.len() as i64, Some(left))
                .and_then(|plan| plan.layer(ice).flatten())
                .is_none_or(|pay| pay.credits > left)
    }

    fn fatal_jack(&self) -> bool {
        let hand = self.hand.len() as i64;
        let pending = self.pending_exit_damage(hand);
        pending > 0 && pending + self.jack_effects().1 > hand && !self.flatline_blocked()
    }

    /// These runs pay on success or replace the breach. The breaker
    /// can forfeit every normal access without losing the objective.
    fn reward_without_access(&self, run: &trace7_rules::observation::Run) -> bool {
        use trace7_rules::cards::selection::Instead;
        if let Some(p) = run.instruction {
            if runs::fixed(p.target).is_some_and(|target| target != run.server) {
                return false;
            }
            if p.gain_after_success > 0 || p.take_on_success > 0 {
                return true;
            }
        }
        match run
            .source
            .and_then(definition)
            .and_then(|d| d.run_notes.instead)
        {
            Some(Instead::TrashTopRd(_)) => self.view.corp.deck > 0,
            Some(Instead::PayForTagAccess) | None => false,
            Some(_) => true,
        }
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
        if run.no_access || self.reward_without_access(run) || self.success_payoff(&run.server) {
            return false;
        }
        if self.view.offers.iter().any(|o| o.auto_break && !locks(o)) {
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
        ice.subs.iter().filter(|r| r.unresolved()).all(|r| {
            let fx = &r.effect;
            !fx.trash
                && !fx.core
                && fx.damage.is_none()
                && !fx.damage_per_tag
                && !fx.tag
                && !fx.return_to_grip
        })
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
        if ahead == 0 && self.fatal_open_arrival(site, self.hand.len() as i64) {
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
                || (ahead == 0 && self.last_access_risk(site, grip))
                || (ahead == 0 && self.protect_follow_up(site))
            {
                return 150;
            }
            let escape = if ahead > 0 {
                ice.get(ahead - 1).is_some_and(|p| {
                    self.stranded_after_toll(p, budget) || self.lethal_encounter(p, budget, grip)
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
            return if escape || self.ambush_shortfall(site, grip + self.access_cover(&site.id, 0)) {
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
