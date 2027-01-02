//! Corp support cards whose value depends on the next use of a server,
//! the cards left in Archives, or the Runner's visible scoring locks.
use super::*;
use crate::income::credit_mode;
use trace7_rules::cards::{CorpEffect, Event, ability::Cost, effects};

use trace7_rules::cards::orders::{
    Batch, Orders, Rule,
    modes::{Benefit, Count, Menu, ModeId, Target},
};

fn operation_menu(d: &Definition) -> Option<&Menu> {
    let Rule::Modes(menu) = d.order_rule? else {
        return None;
    };
    (d.triggers.is_empty()
        && d.pay_extra.is_empty()
        && matches!(d.play, [Effect::Corp(CorpEffect::Orders(Orders::Modes(_)))]))
    .then_some(menu)
}

pub(crate) struct PlacementPlay {
    /// Cash first, then placement. A direct batch needs no mode pick.
    pub modes: [Option<ModeId>; 2],
    pub(crate) amount: i64,
    pub(crate) income: i64,
}

pub(crate) fn placement_play(d: &Definition) -> Option<PlacementPlay> {
    // Batch recipients must be distinct. Only price this agenda's share.
    let share = |effect| match effect {
        Effect::Corp(CorpEffect::Batch(Batch::Advance { max: 1.., each, .. })) => {
            Some(i64::from(each))
        }
        _ => None,
    };
    if let [instruction] = d.play
        && let Some(amount) = share(*instruction)
        && d.triggers.is_empty()
        && d.pay_extra.is_empty()
    {
        return Some(PlacementPlay {
            amount,
            income: 0,
            modes: [None; 2],
        });
    }
    let menu = operation_menu(d)?;
    let (advance, amount) = menu
        .rows
        .iter()
        .filter_map(|(mode, benefit)| {
            let amount = match benefit {
                Benefit::Advance(_) => 1,
                Benefit::Targeted {
                    requires: Target::Advanceable,
                    effect,
                    ..
                } => share(*effect)?,
                _ => return None,
            };
            Some((*mode, amount))
        })
        .max_by_key(|(id, n)| (*n, id.name()))?;
    // With an optional second benefit, price only the guaranteed counter.
    let (credit, income) = match menu.count {
        Count::TwoDifferent => {
            let (id, amount) = credit_mode(menu).filter(|&(_, n)| n > 0)?;
            (Some(id), amount)
        }
        Count::One(_) | Count::SecondAtThreat(_) => (None, 0),
        _ => return None,
    };
    Some(PlacementPlay {
        amount,
        income,
        modes: [credit, Some(advance)],
    })
}

/// A two-benefit operation can pay for itself while installing the
/// same ice. The menu supplies both mode identities and the payout.
fn ice_and_income(d: &Definition) -> Option<(ModeId, ModeId, i64)> {
    use trace7_rules::cards::orders::{Filter, InstallPrice};
    let menu = operation_menu(d)?;
    let spec = menu.install?;
    if !matches!(menu.count, Count::TwoDifferent)
        || !matches!(spec.price, InstallPrice::Free)
        || !matches!(spec.filter, Filter::Ice)
        || spec.remote
        || spec.unprotected
    {
        return None;
    }
    let (install, _) = menu
        .rows
        .iter()
        .filter(|(_, b)| matches!(b, Benefit::Install { .. }))
        .max_by_key(|(id, _)| id.name())?;
    let (gain, cash) = credit_mode(menu)?;
    Some((*install, gain, cash))
}

impl Seat<'_> {
    pub(super) fn funded_ice_mode(&self, id: PrintId, mode: &str) -> Option<i64> {
        let (install, gain, _) = ice_and_income(definition(id)?)?;
        if self.practice
            && self.level == ARCHITECT
            && self
                .view
                .servers
                .iter()
                .all(|s| !s.root_contents().any(agenda))
            && self
                .hand
                .iter()
                .filter_map(printed)
                .any(|p| p.kind == Kind::Ice)
        {
            // Take cash first so the installation sees the new reserve.
            return Some(if mode == gain.name() {
                120
            } else if mode == install.name() {
                115
            } else {
                0
            });
        }
        None
    }

    /// Before developing, earn income that refunds its entire action.
    /// A known replacement in HQ cannot earn the same title reward twice.
    /// Re-plan after payment. This may unlock a previously missing play.
    pub(super) fn refunded_income(&self, next: &Offer) -> Option<usize> {
        if self.level != ARCHITECT || rules(next).is_some_and(|d| d.requires_first_action()) {
            return None;
        }
        self.view.offers.iter().position(|a| {
            if a.kind != OfferKind::Play || a.server.is_some() || !legal(a) {
                return false;
            }
            let Some(id) = a.id else { return false };
            let Some(d) = definition(id) else {
                return false;
            };
            matches!(d.play, [Effect::Gain(n)] if i64::from(*n) > cost(a))
                && matches!(effects(id, Event::FirstPlayOfTitle).next(),
                  Some(Effect::GainClicks(n)) if i64::from(n) >= a.click_cost.max(1))
                && !self
                    .memory
                    .title_rewards
                    .iter()
                    .any(|(turn, title)| *turn == self.view.turn && *title == id.card().title)
        })
    }

    /// A transaction available now that cannot be played after the
    /// proposed expense. Keep the usual filters for HQ cover, identity
    /// payouts, triggers and other liabilities of a basic action.
    pub(super) fn closing_transaction(&self, after: i64) -> Option<usize> {
        let credit = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Credit && legal(a))?;
        let i = self.fund_corp_action(credit)?;
        let a = &self.view.offers[i];
        (a.kind == OfferKind::Play
            && legal(a)
            && printed(a).is_some_and(|c| !c.has_subtype("terminal"))
            && rules(a)?.pay_extra.is_empty()
            && cost(a) > after)
            .then_some(i)
    }

    /// Improve a basic credit, or fund a paid layer of ice before its
    /// installation fee would put the transaction out of reach.
    pub(crate) fn fund_corp_action(&self, index: usize) -> Option<usize> {
        let v = self.view;
        let pick = &v.offers[index];
        if self.level != ARCHITECT
            || !self.practice
            || v.phase != "action"
            || pick.prior_actions > 0
        {
            return None;
        }
        // A staged score needs another turn. Spending an advance
        // first can close the only transaction this turn. Preserve
        // the deadline and the current score's follow-up.
        if pick.kind == OfferKind::Advance && self.compare_corp_plans() && agenda(pick) {
            let target = v
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .find(|p| Some(&p.uid) == pick.card.as_ref())?;
            let need = left(target);
            let text = rules(target)?;
            if need <= self.clicks
                || target.cannot_score
                || text.requirement.is_some()
                || v.corp.distinct_actions.is_some()
                || v.corp.deck < 2
                || text.scoring.is_some_and(|s| s.cost_restriction.is_some())
                || schedule::Advances::early(need, 0) >= self.clicks
                || text.advancement_income().is_some()
                || self.advance_for_followup(target).is_some()
            {
                return None;
            }

            let refund = if target.counters.advancement == 0 {
                self.bank().refund
            } else {
                0
            };
            return self
                .closing_transaction(self.credits - cost(pick) + refund)
                .filter(|&i| v.offers[i].prior_actions == 0);
        }
        let ice =
            pick.kind == OfferKind::Play && printed(pick).is_some_and(|p| p.kind == Kind::Ice);
        if !ice && pick.kind != OfferKind::Credit {
            return None;
        }
        // Preserve the refund for a distinct basic action. A first
        // operation followed by a first install still counts as two.
        if !(ice && v.corp.distinct_actions.is_some())
            && v.corp
                .active_identity
                .is_some_and(|id| effects(id, Event::CorpAction).next().is_some())
        {
            return None;
        }
        // Keeping a decoy in HQ can deny a winning access this turn.
        let retain = self.hand.len() as i64 <= v.corp.limit
            && self
                .hand
                .iter()
                .filter_map(printed)
                .any(|p| p.points.is_some_and(|n| near_win(&v.runner, i64::from(n))));
        let reports = self
            .rig()
            .filter_map(|p| p.live_text())
            .any(|d| d.triggers.iter().any(|t| t.on == Event::DiscardedOperation));
        if ice {
            // Keep a two-benefit operation for a live scoring plan.
            if !retain
                && !reports
                && v.servers.iter().all(|s| !s.root_contents().any(agenda))
                && let Some(play) = v.offers.iter().position(|a| {
                    a.kind == OfferKind::Play
                        && a.server.is_none()
                        && a.click_cost == 1
                        && a.prior_actions == 0
                        && legal(a)
                        && printed(a).is_some_and(|p| {
                            p.kind == Kind::Operation && !p.has_subtype("terminal")
                        })
                        && rules(a)
                            .and_then(ice_and_income)
                            .is_some_and(|(_, _, gain)| gain + cost(pick) > cost(a))
                })
            {
                return Some(play);
            }
            if self.clicks <= pick.click_cost.max(1) || cost(pick) == 0 {
                return None;
            }
        }
        v.offers
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, a)| {
                a.click_cost == 1
                    && match a.kind {
                        OfferKind::Play => {
                            !retain
                                && !reports
                                && (!ice
                                    || a.prior_actions == 0 && self.credits - cost(pick) < cost(a))
                                && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                                && rules(*a).is_some_and(|d| {
                                    d.triggers.is_empty() && matches!(d.play, [Effect::Gain(_)])
                                })
                        }
                        OfferKind::Ability if !ice => a.direct_ability().is_some_and(|b| {
                            matches!(b.cost, Cost::Click(1))
                                && matches!(b.effects(), [Effect::Gain(_)])
                        }),
                        _ => false,
                    }
            })
            .map(|(i, a)| (i, self.cash_gain(a)))
            .filter(|&(_, gain)| gain > 1)
            .max_by_key(|&(_, gain)| gain)
            .map(|(i, _)| i)
    }

    /// A reveal pays after the operation has left HQ. Ask the
    /// card's batch continuation to price the cards we can reveal.
    pub(super) fn reveal_gain(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{batches::Outcome, orders::Batch};
        let d = rules(a)?;
        let [Effect::Corp(CorpEffect::Batch(batch @ Batch::RevealHq { max }))] = d.play else {
            return None;
        };
        let n = self
            .hand
            .iter()
            .filter(|p| Some(&p.uid) != a.card.as_ref())
            .count()
            .min(usize::from(*max));
        let plan = (d.batch?)(*batch);
        let outcome = Outcome {
            selected: n,
            moved: n,
            ..Default::default()
        };
        let steps = (plan.after)(outcome, n).ok()?;
        match steps.as_slice() {
            [Effect::Gain(gain)] => Some(i64::from(*gain) - cost(a)),
            _ => None,
        }
    }

    pub(super) fn funds_locked_install(&self) -> bool {
        self.level == ARCHITECT
            && self.view.offers.iter().any(|op| {
                if op.kind != OfferKind::Play || !legal(op) || op.click_cost >= self.clicks {
                    return false;
                }
                let Some(n) = self.locked_counters(op) else {
                    return false;
                };
                let spent = op.card.as_deref().unwrap_or_default();
                let bank = self.credits - cost(op);
                let clicks = self.clicks - op.click_cost;
                self.locked_target(n, bank, clicks, spent).is_none()
                    && self.locked_target(n, bank + 1, clicks - 1, spent).is_some()
            })
    }

    pub(crate) fn support_action(&self, a: &Offer) -> Option<i64> {
        if let Some(rank) = self.free_ice_counter(a) {
            return Some(rank);
        }
        if let Some(rank) = self.salvage(a) {
            return Some(rank);
        }
        if let Some(rank) = self.upgrade_window(a) {
            return Some(rank);
        }
        if let Some(rank) = self.window_asset(a) {
            return Some(rank);
        }
        if let Some(rank) = self
            .archive_response(a)
            .or_else(|| self.clear_one(a))
            .or_else(|| self.purge_ability(a))
        {
            return Some(rank);
        }
        if a.kind == OfferKind::Credit && self.funds_locked_install() {
            return Some(82);
        }
        let d = rules(a)?;
        let name = a.id?.name();
        if a.kind == OfferKind::Play {
            if let Some(n) = self.locked_counters(a) {
                let target = self.locked_target(
                    n,
                    self.credits - cost(a),
                    self.clicks - a.click_cost,
                    a.card.as_deref().unwrap_or_default(),
                );
                return Some(target.map_or(0, |(_, rank)| rank));
            }
            if self.level == ARCHITECT
                && self.opponent.is_some()
                && let Some(value) = self.removal_operation(d)
            {
                return Some(if value > 0 { 90 } else { 0 });
            }
            if self.level == ARCHITECT
                && self.opponent.is_some()
                && let Some(net) = self.reveal_gain(a)
            {
                // The development menu can spend a double. Keep it
                // out of one-click scoring and defense searches.
                return Some(self.net_income_priority(net - (a.click_cost - 1).max(0)));
            }
            if resources::dividend(d).is_some() || d.ai.iter().any(|h| matches!(h, Hint::NetIncome))
            {
                return Some(self.net_income_priority(self.cash_gain(a)));
            }
            return match name {
                "punitive_counterstrike" if self.view.runner.stolen_last_turn == 0 => Some(0),
                _ if research::recycler(d).is_some()
                    && (effects(a.id?, Event::Rezzed).any(|e| matches!(e, Effect::Draw(_)))
                        || self.level == ARCHITECT
                            && self.opponent.is_some()
                            && crate::income::click_draw(d).is_some())
                    && a.server.as_deref() == Some("new")
                    && !self
                        .view
                        .servers
                        .iter()
                        .any(|s| s.root_contents().any(|p| p.id == a.id)) =>
                {
                    Some(
                        if crate::income::click_draw(d).is_some()
                            && (self.view.corp.discard.iter().any(agenda)
                                || self.hand.iter().filter(agenda).count() >= 2)
                        {
                            100
                        } else if self.hand.len() < 4 || self.view.corp.discard.iter().any(agenda) {
                            80
                        } else {
                            40
                        },
                    )
                }
                _ => None,
            };
        }
        if a.kind == OfferKind::Ability
            && self.level == ARCHITECT
            && self.view.corp.active_identity == a.id
            && a.direct_ability()
                .is_some_and(|a| matches!(a.effects(), [Effect::SetFace(1)]))
            && d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::RunTax{hq,remote} if remote>hq))
        {
            // The identity currently taxes HQ. Move the toll to a
            // guarded remote before the Runner can contest a score.
            return Some(
                self.view
                    .servers
                    .iter()
                    .filter(|s| remote(s) && !s.ice.is_empty())
                    .map(|s| {
                        if s.root_contents().any(agenda) {
                            110
                        } else {
                            55
                        }
                    })
                    .max()
                    .unwrap_or_default(),
            );
        }
        if !matches!(a.kind, OfferKind::Ability | OfferKind::Rez) {
            return None;
        }
        let rez = a.kind == OfferKind::Rez;
        // A recycler can also spend a click to draw into a score.
        // Match the actual draw ability so a free shuffle never
        // borrows its priority or vice versa.
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && self.view.active.is_corp()
            && self.clicks > 0
            && research::recycler(d).is_some()
            && let Some((draw, count)) = crate::income::click_draw(d)
            && (rez && cost(a) == 0 || !rez && a.ability_id == Some(draw.id))
        {
            // The same asset can rescue excess agendas after discard.
            // A draw that crosses the limit can improve a full, flooded
            // hand or use a spare slot to find a matching attack.
            let flooded = self.hand.iter().filter(agenda).count() >= 2;
            let room = self.view.corp.limit - self.hand.len() as i64;
            if (room > 0 || room == 0 && flooded)
                && self.view.corp.deck > count + 2
                && !self.exposes_top(count as usize)
            {
                return Some(if flooded { 90 } else { 62 });
            }
            if !rez {
                return Some(0);
            }
        }
        for ability in d.abilities {
            match (ability.cost, ability.effects()) {
                // A counter can finish the Runner before a jack out. Even
                // without a flatline, free damage pressures the next access.
                (Cost::Agenda(_), [Effect::Damage(_, hits)])
                    if !rez && a.ability_id == Some(ability.id) =>
                {
                    return Some(if i64::from(*hits) > self.view.runner.hand_size as i64 {
                        425
                    } else {
                        90
                    });
                }
                (Cost::Click(n), [Effect::Gain(amount)]) if n >= 3 && *amount > i16::from(n) => {
                    return Some(if self.clicks >= i64::from(n) && self.credits < 12 {
                        95
                    } else {
                        0
                    });
                }
                (Cost::RemoveSelf, [Effect::Corp(CorpEffect::Recycle(slots))])
                    if rez || a.ability_mode == ability.mode.and_then(|mode| mode.id) =>
                {
                    return self.recycle_priority(a, *slots as usize);
                }
                (_, [Effect::Corp(CorpEffect::Purge)])
                    if self.hand.iter().any(agenda)
                        && self.rig().any(super::purge::purgeable_lock) =>
                {
                    return Some(180);
                }
                _ => {}
            }
        }
        None
    }

    /// Prepare to score in one turn from HQ. The Runner may force the
    /// rez, but merely installing the ice must leave the line funded.
    pub(super) fn protect_fast_score(&self) -> Option<usize> {
        if self.opponent.is_none()
            || self.clicks < 1
            || self.view.corp.deck <= 1
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return None;
        }
        let hq = self.server("hq");
        let budget = self.credits + self.clicks + self.start_income();
        let target = self
            .hand
            .iter()
            .find(|p| agenda(*p) && left(p) >= 3 && self.fast_from_hand(p, budget))?;
        let wall = self.guard(hq, self.credits);
        if wall.stop {
            // An actual income source is preferable to clicking when it
            // can fund the same turn without touching the scoring package.
            return self
                .view
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| legal(a))
                .filter(|(_, a)| {
                    a.kind == OfferKind::Credit
                        || (a.kind == OfferKind::Ability && self.cash_gain(a) > 1)
                })
                .max_by_key(|(_, a)| self.cash_gain(a))
                .map(|(i, _)| i);
        }
        let needed =
            |a: &Offer| i64::from(printed(a).and_then(|f| f.cost).unwrap_or_default()) + cost(a);
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == OfferKind::Play && a.server.as_deref() == Some("hq") && legal(a)
            })
            .filter(|(_, a)| {
                printed(a).is_some_and(|f| f.kind == Kind::Ice)
                    && self
                        .hand
                        .iter()
                        .find(|p| a.card.as_deref() == Some(&p.uid))
                        .is_some_and(|p| self.strong_stop(p))
                    && self.credits >= needed(a)
                    && self.fast_from_hand(target, budget - 1 - cost(a))
            })
            .min_by_key(|(_, a)| needed(a))
            .map(|(i, _)| i)
    }
}

pub(crate) fn replenishes_at_start(id: PrintId) -> bool {
    effects(id, Event::TurnStarted).any(|effect| {
        matches!(
            effect,
            Effect::Corp(CorpEffect::BottomFromArchives {
                count: 1..,
                optional: true
            })
        )
    })
}

// A mandatory draw can circulate indefinitely. Use the accumulated bank
// to start a contest even if no server is ideal.
impl Seat<'_> {
    pub(super) fn break_stalemate(&self, a: &Offer) -> Option<i64> {
        let c = &self.view.corp;
        let available = || {
            self.hand
                .iter()
                .chain(self.view.servers.iter().flat_map(|s| s.root_contents()))
        };
        let source = self.view.focus.as_ref().and_then(Visible::print);
        if a.kind == OfferKind::Select && source.is_some_and(replenishes_at_start) {
            // Staged cards remain in Archives but disappear from the menu.
            // Commit the first pick instead of exposing another agenda in R&D.
            let choices = self
                .view
                .offers
                .iter()
                .filter(|o| o.kind == OfferKind::Select);
            if choices.count() < c.discard.len() {
                return Some(-10);
            }
            if agenda(a) && (c.deck == 0 || self.view.turn >= 30) {
                return Some(200 + i64::from(printed(a)?.points?));
            }
            // Even a non-agenda can buy the turn to score. Don't perpetually
            // redraw surplus income once all remaining agendas are gone.
            if c.deck == 0 && available().any(agenda) {
                return Some(100 + self.hq_preservation(a.id?).clamp(0, 90));
            }
            return None;
        }
        if self.view.turn < 30 || !agenda(a) {
            return None;
        }
        let campaign =
            c.deck <= 2 && available().any(|p| p.id.map(PrintId::name) == Some("marilyn_campaign"));
        // A recurring return can also come from a run or another effect.
        // Once we've drawn a whole deck and spent a full hand's worth of
        // turns holding multiple agendas without scoring, another credit
        // doesn't improve our prospects. A score or gap resets the count.
        let cycling = self.memory.knowledge.flood_turns() >= 5
            && self.own.is_some_and(|list| {
                let size = list.values().map(|&n| u64::from(n)).sum::<u64>();
                size > 0 && self.view.corp_draws >= size
            });
        if !campaign
            && !cycling
            && !c
                .scored
                .iter()
                .any(|p| !p.suppressed && p.id.is_some_and(replenishes_at_start))
        {
            return None;
        }
        let f = printed(a)?;
        let points = i64::from(f.points?);
        let target = available().find(|p| a.card.as_ref() == Some(&p.uid))?;
        let needed = left(target);
        let hide = campaign && needed <= 3 && target.counters.advancement == 0;
        if a.kind == OfferKind::Advance && !hide && needed > self.clicks && self.credits >= needed {
            return Some(100);
        }
        if a.kind != OfferKind::Play
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
            || self.credits < 20 + needed
            || !(hide || self.clicks == 1 + needed % 3)
        {
            return None;
        }
        let site = self.server(a.server.as_deref()?);
        let cover = self.guard(site, self.credits - needed);
        let asset = site
            .root_slots()
            .iter()
            .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Asset));
        let hit = campaign
            && (self.lethal_score(target)
                || (f.id == "philotic_entanglement"
                    && self.view.runner.scored.len() > self.view.runner.hand_size));
        Some(
            60 + 30 * i64::from(cover.stop) + (2.5 * cover.tax.min(12.)).round() as i64
                - 10 * i64::from(near_win(&self.view.runner, points))
                - 10 * i64::from(asset)
                + 10 * i64::from(hide)
                + 70 * i64::from(hit),
        )
    }
}
