//! Payoff timing for active Runner tools. End-of-run income is valuable
//! when choosing to break ice but is never added to the breach budget.
use super::*;
use trace7_rules::cards::{Event, ability::Encounter, effects, ice::InterfaceCost};
use trace7_rules::observation::Orientation;

fn click_break(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        a.once
            && matches!(a.cost, Cost::Click(n) if n>0)
            && matches!(a.encounter(), Some(Encounter::Break { .. }))
    })
}
pub(super) fn sacrifice(d: &Definition) -> bool {
    d.modifiers.iter().any(|m| {
        matches!(m,Modifier::ManualBreak(interface)
        if interface.cost==InterfaceCost::TrashInstalled)
    })
}

/// A visible replacement leaves the same card facedown for a later
/// payment. Never consult the print of a facedown card.
fn sacrifice_uses(p: &Seen) -> usize {
    if p.orientation == Some(Orientation::Facedown) {
        1
    } else if !p.suppressed && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::TurnDownOnTrash)) {
        2
    } else {
        0
    }
}

impl Seat<'_> {
    fn supplies_sacrifices(&self, a: &trace7_rules::cards::Ability) -> bool {
        matches!(a.cost, Cost::TrashAndPay(0))
            && matches!(a.effects(), [Effect::InstallStackFacedown(n)]
                if *n > 1 && i64::from(*n) <= self.view.runner.deck)
    }

    pub(super) fn sacrifice_install(&self, d: &Definition) -> Option<i64> {
        let supplier = |d: &Definition| {
            d.abilities.iter().any(|a| self.supplies_sacrifices(a))
        };
        if sacrifice(d) {
            // Grip and installed-card payments can cover disjoint rows.
            return (self.sacrifice_supply() > 0
                || self.rig().filter(|p| !p.suppressed).filter_map(rules).any(supplier))
                .then_some(90);
        }
        let refill = supplier(d);
        if !refill && !d.modifiers.contains(&Modifier::TurnDownOnTrash) {
            return None;
        }
        let live = self.rig().filter(|p| !p.suppressed).filter_map(rules).any(sacrifice);
        (self.sacrifice_supply() < 2
            && (live || self.hand.iter().filter_map(rules).any(sacrifice)))
            .then_some(if live { 80 } else { 66 })
    }

    /// Keep the supplier's passive effects while two or more fuel
    /// cards remain. Reassess before spending the next click.
    pub(super) fn refill_sacrifices(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "action" || v.run.is_some() || v.active.is_corp() {
            return None;
        }
        let offer = v.offers.iter().position(|a| {
            a.kind == "ability"
                && !a.early_answer
                && a.click_cost == 0
                && a.credit_cost == 0
                && a.direct_ability().is_some_and(|b| self.supplies_sacrifices(b))
        })?;
        (self.sacrifice_supply() < 2
            && self.rig().filter(|p| !p.suppressed).filter_map(rules).any(sacrifice))
            .then_some(offer)
    }

    pub(in crate::runner) fn sacrifice_supply(&self) -> usize {
        self.view.rig.iter().map(sacrifice_uses).sum()
    }

    /// An open Archives has no installed card to trash. A missed steal
    /// can charge a breaker or show the next R&D card. Count that option
    /// once, and only while there is a fresh discard to check.
    pub(super) fn archive_follow_up(&self, site: &Server, left: i64) -> bool {
        let v = self.view;
        if !site.ice.is_empty()
            || !site.root.is_empty()
            || !v.corp.discard.iter().any(|p| p.print().is_none())
            || v.corp.discard.iter().any(agenda)
        {
            return false;
        }
        let look = left > 0
            && v.corp.deck > 0
            && !v.runner.successful_run
            && self.memory.knowledge.top().is_none();
        self.rig().filter(|p| !p.suppressed).any(|tool| {
            let Some(id) = tool.print() else { return false };
            let Some(d) = definition(id) else {
                return false;
            };
            if look && d.first_success_look() {
                return true;
            }
            let (Some(breaker), Some(strength)) = (d.breaker, tool.strength) else {
                return false;
            };
            d.strength.is_some()
                && effects(id, Event::CleanBreach).any(|e| matches!(e, Effect::AddVirus(1..)))
                && self.layers().any(|ice| {
                    ice.rezzed
                        && matches_class(ice, breaker.class)
                        && self.encounter_strength(ice) > strength
                })
        })
    }

    fn click_break_value(
        &self,
        run: &trace7_rules::observation::Run,
        ice: &Seen,
        price: i64,
    ) -> bool {
        let site = self.server(&run.server);
        let Some(i) = site.ice.iter().position(|p| p.uid == ice.uid) else {
            return false;
        };
        if site.ice[..i].iter().any(|guard| {
            guard.rezzed
                && self.breaks_needed(guard) > 0
                && self.row_price(guard).is_none()
                && printed_break(guard, &self.view.runner).is_none()
        }) {
            return false;
        }
        if site.id != "hq"
            || self.view.corp.hand_size == 0
            || price <= 1
            || self.access_width(false, Access::None, None) > 1
            || self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(|d| {
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::ReimburseClicksOnSuccess))
                })
        {
            return true;
        }
        let Some(list) = self.opponent else {
            return true;
        };
        let cash = self.runner_funds(site).ordinary
            + self.successful_run_income("hq")
            + self.designated_income("hq");
        let mut payable = 0u32;
        let mut total = 0u32;
        for &id in list.keys() {
            let Some((cost, clicks, cards)) = self.future_steal(site, id) else {
                continue;
            };
            let copies = u32::from(self.memory.knowledge.copies(Some(list), id));
            total += copies;
            if cost <= cash && clicks <= self.clicks - price && cards <= self.hand.len() as i64 {
                payable += copies;
            }
        }
        total == 0 || 2 * payable > total || near_win(&self.view.runner, 3)
    }

    pub(super) fn encounter_tools(&self) -> Option<usize> {
        let v = self.view;
        let run = v.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        if v.focus.as_ref().and_then(rules).is_some_and(sacrifice) {
            return v.offers.iter().position(|a| {
                a.kind == "select"
                    && v.rig.iter().any(|p| {
                        sacrifice_uses(p) > 0 && a.card.as_ref() == Some(&p.uid)
                    })
            });
        }
        if let Some(trace) = v.focus.as_ref().and_then(rules).and_then(|d| d.trace)
            && matches!(trace.failure, [Effect::BypassEncounter])
            && v.offers.iter().any(|a| a.answer.is_some())
        {
            let floor = self.trace_floor(i64::from(trace.base));
            let site = self.server(&run.server);
            let use_bypass = !bypass_blocked(ice, site)
                && floor + v.corp.credits <= self.runner_funds(site).ordinary
                && self
                    .row_price(ice)
                    .is_none_or(|price| price - self.runner_accounts(site).program > floor.max(0));
            return v.offers.iter().position(|a| a.answer == Some(use_bypass));
        }
        let offer = v.offers.iter().find(|a| {
            a.kind == "ability" && a.click_cost > 0 && rules(a).is_some_and(click_break)
        })?;
        if !self.click_break_value(run, ice, offer.click_cost)
            && self.row_price(ice).is_none()
            && printed_break(ice, &self.view.runner).is_none()
        {
            return v.offers.iter().position(|a| a.kind == "continue");
        }
        None
    }

    pub(super) fn collect_income(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "action" || v.run.is_some() || v.active.is_corp() {
            return None;
        }
        let ready = || self.rig().filter(|p| !p.suppressed);
        let find = |hint: fn(&Hint) -> bool| {
            v.offers
                .iter()
                .position(|a| a.kind == "play" && rules(a).is_some_and(|d| d.ai.iter().any(hint)))
        };
        if self.clicks == 1 {
            if let Some(i) = find(|h| matches!(h, Hint::IncomeAfterSuccessfulRun)) {
                if v.runner.successful_run {
                    return Some(i);
                }
                return v.offers.iter().position(|a| a.kind == "credit");
            }
            if ready().filter_map(rules).any(click_break)
                && self.hand.len() > 1
                && let Some(i) = find(|h| matches!(h, Hint::ReimburseClicksOnSuccess))
            {
                return Some(i);
            }
            let grip = self.hand.len() as i64;
            if grip + 1 == v.runner.limit
                && v.runner.deck > 0
                && ready().filter_map(|p| p.id).any(|id| {
                    effects(id, Event::DiscardEnded).any(|e| matches!(e, Effect::Draw(1)))
                })
            {
                return v.offers.iter().position(|a| a.kind == "credit");
            }
        }
        // A free double access also reveals the other central's top. When
        // HQ holds one card the second access is capped, but the reveal is
        // still available to guide the next click.
        if self.clicks >= 2
            && !v.runner.successful_run
            && v.corp.hand_size > 0
            && v.corp.deck > 0
            && self.memory.knowledge.top().is_none()
            && self.opponent.is_some()
            && ready().filter_map(rules).any(|d| d.first_success_look())
            && self.installed_multiaccess(false, true) > 0
            && ["rd", "hq"]
                .iter()
                .all(|name| self.server(name).ice.is_empty() && self.server(name).root.is_empty())
        {
            return v
                .offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some("hq"));
        }
        None
    }
}
