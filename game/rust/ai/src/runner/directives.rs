//! Payoff timing for active Runner tools. End-of-run income is valuable
//! when choosing to break ice but is never added to the breach budget.
use super::*;
use trace7_rules::cards::{Event, ability::Encounter, effects, ice::InterfaceCost};
use trace7_rules::observation::{Orientation, row::Passage};

mod valuation;

pub(super) fn click_interface(a: &trace7_rules::cards::Ability) -> Option<(usize, i64)> {
    let Cost::Click(price) = a.cost else {
        return None;
    };
    let Encounter::Break {
        count,
        host_only: false,
        ..
    } = a.encounter()?
    else {
        return None;
    };
    (a.once && a.requirement.is_none() && price > 0 && count > 0)
        .then_some((usize::from(count), i64::from(price)))
}

fn click_break(d: &Definition) -> bool {
    d.abilities.iter().any(|a| click_interface(a).is_some())
}

/// A directive is spent for the turn, regardless of which server is
/// attacked next. During Corp development forecast the refreshed copy.
pub(crate) fn ready_click_break(tool: &Seen, refresh: bool) -> Option<(usize, i64)> {
    if tool.suppressed {
        return None;
    }
    rules(tool)?
        .abilities
        .iter()
        .enumerate()
        .find_map(|(i, a)| {
            if !refresh && tool.used.get(i) == Some(&true) {
                return None;
            }
            click_interface(a)
        })
}
pub(super) fn sacrifice(d: &Definition) -> bool {
    d.modifiers.iter().any(|m| {
        matches!(m,Modifier::ManualBreak(interface)
        if interface.cost==InterfaceCost::TrashInstalled)
    })
}

/// A persistent shield can use the same installed cards as a breaker.
/// Probe the printed payment, independently of the ability label.
fn sacrifice_shield(d: &Definition) -> bool {
    use trace7_rules::cards::{behavior::Damage, prevention};
    d.prevention.is_some_and(|prevent| {
        prevent(prevention::Facts {
            kind: Damage::Net,
            first: true,
            remaining: 1,
            power: 0,
            funds: 0,
            copies: 1,
            access: false,
            during_run: false,
        })
        .is_some_and(|o| o.cost == prevention::Cost::TrashInstalled)
    })
}

/// A visible replacement leaves the same card facedown for a later
/// payment. Never consult the print of a facedown card.
fn sacrifice_uses(p: &Seen) -> usize {
    if p.orientation == Some(Orientation::Facedown) {
        1
    } else if !p.suppressed
        && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::TurnDownOnTrash))
    {
        2
    } else {
        0
    }
}

impl Seat<'_> {
    /// The rebate pays on successful run end. It cannot fund a break
    /// or a steal during that run.
    pub(super) fn click_repayment(&self, spent: i64) -> i64 {
        if spent <= 0 {
            return 0;
        }
        spent
            * self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .filter(|d| {
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::ReimburseClicksOnSuccess))
                })
                .count() as i64
    }
    fn supplies_sacrifices(&self, a: &trace7_rules::cards::Ability) -> bool {
        matches!(a.cost, Cost::TrashAndPay(0))
            && matches!(a.effects(), [Effect::InstallStackFacedown(n)]
                if *n > 1 && i64::from(*n) <= self.view.runner.deck)
    }

    pub(super) fn needs_sacrifice_shield(&self, d: &Definition) -> bool {
        self.level == ARCHITECT
            && sacrifice_shield(d)
            && (self.start_damage() > 0 || self.score_exposure() > 0 || self.net_reply(0, true))
    }

    fn sacrifice_consumer(&self, d: &Definition) -> bool {
        sacrifice(d) || self.needs_sacrifice_shield(d)
    }

    pub(super) fn sacrifice_install(&self, d: &Definition) -> Option<i64> {
        let supplier = |d: &Definition| d.abilities.iter().any(|a| self.supplies_sacrifices(a));
        if self.sacrifice_consumer(d) {
            // Prefer an available payment or a live source of new ones.
            return (self.sacrifice_supply() > 0
                || self
                    .rig()
                    .filter(|p| !p.suppressed)
                    .filter_map(rules)
                    .any(supplier))
            .then_some(90);
        }
        let refill = supplier(d);
        if !refill && !d.modifiers.contains(&Modifier::TurnDownOnTrash) {
            return None;
        }
        let live = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .any(|d| self.sacrifice_consumer(d));
        (self.sacrifice_supply() < 2
            && (live
                || self
                    .hand
                    .iter()
                    .filter_map(rules)
                    .any(|d| self.sacrifice_consumer(d))))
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
            a.kind == OfferKind::Ability
                && !a.early_answer
                && a.click_cost == 0
                && a.credit_cost == 0
                && a.direct_ability()
                    .is_some_and(|b| self.supplies_sacrifices(b))
        })?;
        (self.sacrifice_supply() < 2
            && self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(|d| self.sacrifice_consumer(d)))
        .then_some(offer)
    }

    pub(crate) fn sacrifice_supply(&self) -> usize {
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
        // A printed break on inner ice can need the same clicks as
        // this directive. When we can let the run end safely, require
        // one funded route through both layers. Include this layer so
        // a once-per-turn break cannot also pay for an inner stop.
        // Other threats can be left unbroken to reach the target.
        let stop =
            |r: &Row| r.unresolved() && !r.effect.safe_to_fire && r.passage == Passage::EndRun;
        let stops_safely = ice.subs.iter().any(stop)
            && ice
                .subs
                .iter()
                .all(|r| !r.unresolved() || r.loses_clicks || stop(r));
        if site.ice[..i].iter().any(|guard| {
            guard.rezzed
                && self.breaks_needed(guard) > 0
                && (stops_safely && guard.subs.iter().any(stop)
                    || self.row_price(guard).is_none()
                        && printed_break(guard, &self.view.runner).is_none())
        }) && self
            .finish_inner(site, &site.ice[..=i], self.encounter_wallet(site))
            .is_none()
        {
            return false;
        }
        if site.id != "hq"
            || self.view.corp.hand_size == 0
            || price <= 1
            || self.access_width(false, Access::None, None) > 1
            || self.click_repayment(price) > 0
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

    /// An interface payment exposes the source and the remaining physical
    /// picks, without restating the cost on each pick. Only interpret a
    /// forced grip menu. A pump can require several picks before any card
    /// leaves the hand, so retention uses the remaining offers for copies.
    pub(crate) fn pays_with_grip(&self, a: &Offer) -> bool {
        if a.kind != OfferKind::Select || a.question.is_some() || self.view.ordering {
            return false;
        }
        let trash = match a.pick_purpose {
            Some(PickPurpose::Trash) => true,
            None if self.view.run.as_ref().is_some_and(|r| r.ice.is_some()) => {
                self.view.focus.as_ref().and_then(rules).is_some_and(|d| {
                    d.modifiers.iter().any(|m| {
                        matches!(m, Modifier::ManualBreak(t) | Modifier::ManualPump(t)
                        if matches!(t.cost, InterfaceCost::TrashGrip(_)))
                    })
                })
            }
            _ => false,
        };
        trash
            && self.view.offers.iter().all(|o| {
                o.kind == OfferKind::Select
                    && o.pick_purpose == a.pick_purpose
                    && self.hand.iter().any(|p| Some(&p.uid) == o.card.as_ref())
            })
    }

    /// Both a paid break and damage prevention can request an
    /// installed card. The latter can happen outside a run. Keep
    /// the source when disposable cards can pay for further uses.
    pub(super) fn sacrifice_payment(&self) -> Option<usize> {
        let v = self.view;
        let source = v.focus.as_ref()?;
        let d = rules(source)?;
        if !(sacrifice_shield(d) || sacrifice(d) && v.run.is_some()) {
            return None;
        }
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Select && a.prevention_cost.is_none())
            .filter_map(|(i, a)| {
                let p = v.rig.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
                let uses = sacrifice_uses(p);
                (uses > 0 && p.uid != source.uid).then_some((uses, i))
            })
            .max_by_key(|&(uses, _)| uses)
            .map(|(_, i)| i)
    }

    pub(super) fn encounter_tools(&self) -> Option<usize> {
        let v = self.view;
        let run = v.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        if let Some(trace) = v.focus.as_ref().and_then(rules).and_then(|d| d.trace)
            && matches!(trace.failure, [Effect::BypassEncounter])
            && v.offers.iter().any(|a| a.answer.is_some())
        {
            let floor = self.trace_floor(i64::from(trace.base));
            let site = self.server(&run.server);
            let held = self.runner_accounts(site).program;
            let use_bypass = !bypass_blocked(ice, site)
                && floor + v.corp.credits <= self.runner_funds(site).ordinary
                && self
                    .funded_rows(ice, &held)
                    .is_none_or(|price| price.ordinary(&held) > floor.max(0));
            return v.offers.iter().position(|a| a.answer == Some(use_bypass));
        }
        let offer = v.offers.iter().find(|a| {
            a.kind == OfferKind::Ability && a.click_cost > 0 && rules(a).is_some_and(click_break)
        })?;
        // When a newly rezzed wall offers nothing but stops, spending
        // two clicks for the first row buys nothing unless the rest
        // can also be covered. Program-only funds cannot pay an
        // optional hardware trigger.
        if let Some((width, _)) = offer.direct_ability().and_then(click_interface)
            && ice
                .subs
                .iter()
                .filter(|r| r.unresolved())
                .all(|r| r.effect.end == Some("run"))
            && v.offers
                .iter()
                .all(|a| a.kind == OfferKind::Continue || std::ptr::eq(a, offer))
            && self
                .extend_break(self.breaks_needed(ice), width)
                .is_none_or(|n| n > self.runner_funds(self.server(&run.server)).ordinary)
        {
            return v.offers.iter().position(|a| a.kind == OfferKind::Continue);
        }
        if !self.click_break_value(run, ice, offer.click_cost)
            && self.row_price(ice).is_none()
            && printed_break(ice, &self.view.runner).is_none()
        {
            return v.offers.iter().position(|a| a.kind == OfferKind::Continue);
        }
        None
    }

    /// An unaffordable or aborted route normally scores zero because
    /// a useful basic action beats it. When the only actions are runs,
    /// zero can beat a cheaper lane with a small projected loss. Count
    /// the cost of surviving the outer ice before the first exit.
    pub(super) fn required_attack(&self, menu: &crate::Menu) -> Option<usize> {
        let v = self.view;
        if v.phase != "action"
            || v.run.is_some()
            || v.active.is_corp()
            || v.offers
                .iter()
                .any(|a| !a.secondary && a.kind != OfferKind::Run && runs::run_plan(a).is_none())
        {
            return None;
        }
        let scores = self.menu_scores(menu);
        if scores.iter().any(|&n| n > 0) {
            return None;
        }
        v.offers
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, a)| a.kind == OfferKind::Run && !a.secondary)
            .filter_map(|(i, a)| {
                let site = self.server(a.server.as_deref()?);
                let mut value = scores[i];
                // With no guard or root, the basic run reaches a
                // movement window before the compulsory pile hits.
                let early_exit = site.id == "archives"
                    && site.ice.is_empty()
                    && site.root.is_empty()
                    && self.known_access_damage(site) > 0
                    && self.jack_effects().1 == 0;
                if value == 0 || early_exit {
                    let mut loss = cost(a) + self.entry_damage(site);
                    if let Some(ice) = site.ice.last().filter(|p| p.rezzed && !p.suppressed) {
                        let grants =
                            self.encounter_rows(ice, &site.id, self.hand.len(), v.runner.tags);
                        let ice = grants.as_ref().unwrap_or(ice);
                        let damage = self.unbroken_damage(ice);
                        let cover = self.row_price(ice).unwrap_or(damage);
                        loss += damage.min(cover);
                    }
                    value = -100 * loss;
                }
                Some((i, value))
            })
            .max_by_key(|&(_, value)| value)
            .map(|(i, _)| i)
    }

    pub(super) fn collect_income(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "action" || v.run.is_some() || v.active.is_corp() {
            return None;
        }
        if self.credits < 4
            && let Some(i) = v.offers.iter().position(|a| {
                a.kind == OfferKind::Ability
                    && !a.secondary
                    && !a.play_warning
                    && a.click_cost == 0
                    && self.savings_choice(a).is_some_and(|score| score > 0)
            })
        {
            return Some(i);
        }
        let ready = || self.rig().filter(|p| !p.suppressed);
        let find = |hint: fn(&Hint) -> bool| {
            v.offers.iter().position(|a| {
                a.kind == OfferKind::Play && rules(a).is_some_and(|d| d.ai.iter().any(hint))
            })
        };
        if self.clicks == 1 {
            if let Some(i) = find(|h| matches!(h, Hint::IncomeAfterSuccessfulRun)) {
                if v.runner.successful_run {
                    return Some(i);
                }
                return v.offers.iter().position(|a| a.kind == OfferKind::Credit);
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
                && ready()
                    .filter_map(|p| p.id)
                    .any(|id| valuation::discard_draw(id, grip, v.runner.limit) > 0)
            {
                return v.offers.iter().position(|a| a.kind == OfferKind::Credit);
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
                .position(|a| a.kind == OfferKind::Run && a.server.as_deref() == Some("hq"));
        }
        None
    }
}
