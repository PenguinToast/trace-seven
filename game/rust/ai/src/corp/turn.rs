//! Delay public asset rezzes until the last priority window that
//! earns a payout. Re-evaluate on each offer as earlier rezzes may
//! have committed another mandatory draw.
use super::*;
use trace7_rules::cards::{Event, effects};

use crate::income::{mode_income, start_modes};
use trace7_rules::cards::{orders::modes::Benefit, selection::Destination};

fn sale_payout(d: &Definition) -> Option<i64> {
    let target = d.target()?;
    let Destination::TrashForQuoted(amount) = target.destination else {
        return None;
    };
    target.optional.then_some(i64::from(amount))
}

fn draw_count(id: PrintId, event: Event) -> i64 {
    effects(id, event)
        .map(|e| match e {
            Effect::Draw(n) => i64::from(n),
            _ => 0,
        })
        .sum()
}

fn committed_draws(card: &Seen) -> i64 {
    let Some(id) = card.id else {
        return 0;
    };
    if !card.rezzed || card.suppressed {
        return 0;
    }
    let final_payout = effects(id, Event::TurnStarted)
        .any(|e| matches!(e,Effect::Take(n) if card.counters.credit<=i64::from(n)));
    draw_count(id, Event::TurnStarted)
        + if final_payout {
            draw_count(id, Event::Emptied)
        } else {
            0
        }
}

impl Seat<'_> {
    /// Preserve installations protecting servers and assets still paying
    /// out. A spare asset can be sold for the quoted turn-start credits.
    fn sale_value(&self, p: &Seen, gain: i64) -> i64 {
        let Some(id) = p.id.filter(|id| id.card().kind == Kind::Asset) else {
            return 0;
        };
        if p.has_active_children() {
            return 0;
        }
        if self.level == ARCHITECT
            && let Some(left) = self.remaining_bank_value(p)
        {
            // Sale avoids the clicks needed to empty this balance.
            // Keep the source if its remaining surplus is competitive.
            return if left < gain { 146 - left } else { 0 };
        }
        let hold = self.print_preservation(id);
        let pays = rules(p).is_some_and(|d| {
            self.optional_refill(d).is_some_and(|gain| gain > 0)
                || p.rezzed
                    && (d.first_runner_click_income().is_some_and(|n| n > 0)
                        || start_modes(d).is_some())
        });
        if pays || p.rezzed && (p.counters.credit > 0 || hold > 50) {
            return 0;
        }
        146 - hold / 3
    }
    /// Use the same branch at rez and at resolution. An optional draw
    /// must leave room for the mandatory draw and pending campaigns.
    pub(super) fn optional_refill(&self, d: &Definition) -> Option<i64> {
        let (credit, draw) = d.ai.iter().find_map(|hint| match hint {
            Hint::StartRefill([Effect::TrashSelf, Effect::Gain(credit), Effect::Draw(draw)]) => {
                Some((i64::from(*credit), i64::from(*draw)))
            }
            _ => None,
        })?;
        let pending = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .map(committed_draws)
            .sum::<i64>();
        Some(
            if self.view.corp.deck >= draw + pending + 3 && !self.spends_last_turns(draw + pending)
            {
                credit
            } else {
                0
            },
        )
    }

    fn elective_income(&self, a: &Offer, d: &Definition) -> Option<i64> {
        if self.level == APPRENTICE || !self.practice {
            return None;
        }
        if let Some(payout) = self.optional_refill(d) {
            return Some(payout);
        }
        if let Some(payout) = mode_income(d) {
            return Some(payout);
        }
        let gain = sale_payout(d)?;
        self.view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .any(|p| a.card.as_ref() != Some(&p.uid) && self.sale_value(p, gain) > 96)
            .then_some(gain)
    }
    pub(super) fn elective_reward(&self, a: &Offer) -> Option<i64> {
        if self.level == APPRENTICE || !self.practice {
            return None;
        }
        let d = rules(self.view.focus.as_ref()?)?;
        if self.level == ARCHITECT
            && let Some(yes) = a.answer
            && let Some(bonus) = crate::income::start_bonus(d).filter(|b| b.draw > 0)
        {
            let draws = self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .map(committed_draws)
                .sum::<i64>();
            let take = bonus.available(true, self.view.corp.deck - draws)
                && !self.spends_last_turns(bonus.draw);
            return Some(if yes == take { 125 } else { 0 });
        }
        if let Some(yes) = a.answer
            && let Some(payout) = self.optional_refill(d)
        {
            return Some(if (payout > 0) == yes { 125 } else { 0 });
        }
        if a.pick_purpose == Some(PickPurpose::Trash)
            && let Some(gain) = sale_payout(d)
        {
            let uid = a.card.as_ref()?;
            return self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents().chain(&s.ice))
                .find(|p| p.uid == *uid)
                .map(|p| self.sale_value(p, gain));
        }
        let mode = a.mode.as_deref()?;
        let row = start_modes(d)?
            .rows
            .iter()
            .find(|(key, _)| key.name() == mode)?;
        Some(match row.1 {
            Benefit::Credits(1..) => 125,
            Benefit::Draw(n)
                if self.view.corp.deck > i64::from(n) + 3
                    && !self.spends_last_turns(i64::from(n)) =>
            {
                110
            }
            Benefit::AdvanceIce(_) => 104,
            _ => return None,
        })
    }

    pub(super) fn use_damage_asset(&self, p: &Seen, rez: i64) -> Option<bool> {
        let (kind, amount) = rules(p)?.start_hit(p.counters.advancement)?;
        if self.practice && self.level == ARCHITECT {
            return Some(self.release_start_hit(p, kind, amount, rez));
        }
        Some(usize::from(amount) > self.view.runner.hand_size || amount >= 4)
    }

    /// Reserve the mandatory draw and active campaigns before taking
    /// an operation out of R&D at the beginning of the turn.
    pub(super) fn use_operation_tutor(&self) -> bool {
        let draws = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .map(committed_draws)
            .sum::<i64>();
        self.view.corp.deck > 1 + draws
            && self
                .remaining_corp_deck()
                .is_none_or(|list| list.keys().any(|id| id.card().kind == Kind::Operation))
    }

    pub(super) fn turn_asset(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        let d = definition(id)?;
        let active = self.view.active.is_corp();
        let before = active && self.view.window == Some("start-window");
        let triggered = |event| d.triggers.iter().any(|t| t.on == event);
        if let Some(n) = crate::income::opening_income(id) {
            let last = active
                && (self.view.window == Some("end-window")
                    || self.view.corp.clicks == 0
                        && matches!(self.view.phase, "action" | "response"));
            let cost = a.rez_pool_cost();
            let pays = self.opening_surplus(n) > cost
                && (cost <= n || !self.breaks_reserve(self.credits - cost, None));
            return Some(if last && pays { 70 } else { 0 });
        }
        if !triggered(Event::TurnStarted) && !triggered(Event::TurnEnded) {
            return None;
        }
        let roots = || self.view.servers.iter().flat_map(|s| s.root_contents());
        let installed = roots().find(|p| Some(&p.uid) == a.card.as_ref())?;
        let price = self.funded_root(a).map_or(a.rez_pool_cost(), |(n, _)| n);
        if self.level == ARCHITECT
            && before
            && let Some(turns) = crate::income::countdown(id)
        {
            // The first counter comes off before this mandatory draw.
            return Some(
                if self.clock_pays(id, turns) && !self.breaks_reserve(self.credits - price, None) {
                    72
                } else {
                    0
                },
            );
        }
        if self.level == ARCHITECT
            && assets::public_transfer(d).is_some()
            && d.triggers.iter().any(|t| t.on == Event::TurnStarted)
        {
            // The first start must run before a transfer is available.
            // Keep enough liquid money for the other funded plans.
            return Some(
                if before
                    && self.needs_public_transfer()
                    && !self.breaks_reserve(self.credits - price, None)
                {
                    71
                } else {
                    0
                },
            );
        }
        if self.level == ARCHITECT && assets::recycler(id) {
            let live = before && !self.view.corp.discard.is_empty();
            return Some(
                if live
                    && (self.view.corp.deck == 0
                        || !self.breaks_reserve(self.credits - price, None))
                {
                    70
                } else {
                    0
                },
            );
        }
        if d.triggers.iter().any(|t| {
            matches!(
                t.preview_key(),
                Some(trace7_rules::cards::TurnQuestion::TrashForOperation)
            )
        }) {
            return Some(if before && self.use_operation_tutor() {
                70
            } else {
                0
            });
        }
        if self.level == ARCHITECT && crate::income::start_bonus(d).is_some() {
            let usable = self.live_bonus(installed).is_some_and(|b| {
                b.available(
                    true,
                    self.view.corp.deck - roots().map(committed_draws).sum::<i64>(),
                ) && (b.draw == 0 || !self.spends_last_turns(b.draw))
                    && !self.breaks_reserve(self.credits - price + b.credits, None)
            });
            return Some(if before && usable { 80 } else { 0 });
        }
        if self.level == ARCHITECT && d.draw_after_look(false).is_some() {
            // Even behind ice, arranging two cards can secure the
            // mandatory draw. Never price optional draws as credits.
            return Some(
                if before
                    && self.view.corp.deck >= 2
                    && !self.breaks_reserve(self.credits - price, None)
                {
                    70
                } else {
                    0
                },
            );
        }
        if matches!(
            d.order_rule,
            Some(trace7_rules::cards::orders::Rule::TrashOrReveal { .. })
        ) {
            let c = &self.view.corp;
            let cycle = c.deck > 1 && self.hand.iter().any(|p| !agenda(p));
            let advance = c.discard.iter().any(|p| p.facedown_in_archives)
                && roots().any(|p| agenda(p) || rules(p).is_some_and(|d| d.advanceable));
            return Some(if before && (cycle || advance) { 70 } else { 0 });
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::MaxRunnerHandPerPower(n) if *n<0))
        {
            let r = &self.view.runner;
            if !active
                && self.view.window == Some("response")
                && r.clicks == 0
                && r.hand_size as i64 >= r.limit
            {
                return Some(90);
            }
            return Some(if before { 70 } else { 0 });
        }
        if d.ai.iter().any(|hint| matches!(hint, Hint::ActionPhaseRez)) {
            return Some(
                if active
                    && self.view.corp.clicks == 0
                    && (self.view.window == Some("response") || self.view.phase == "action")
                {
                    70
                } else {
                    0
                },
            );
        }
        if active && self.view.window == Some("end-window") && triggered(Event::TurnEnded) {
            return Some(80);
        }
        if before
            && self.plays_attrition()
            && let Some(hit) = attrition::open_net(d)
        {
            let open = self
                .view
                .servers
                .iter()
                .any(|s| s.ice.is_empty() && s.root_contents().any(|p| p.uid == installed.uid));
            let pays = price == 0
                || self.extra_open_hit(hit) > 0 && !self.breaks_reserve(self.credits - price, None);
            return Some(if open && pays { 70 } else { 0 });
        }
        if before && let Some(useful) = self.use_damage_asset(installed, price) {
            return Some(if useful { 70 } else { 0 });
        }
        // Campaigns, direct income and conditional payouts share the same
        // deadline. The card's own printed steps determine how much reaches
        // the pool now. The remaining hosted balance cannot defend a server.
        if triggered(Event::TurnStarted) {
            if !before {
                return Some(0);
            }
            let optional = self.elective_income(a, d).unwrap_or_default();
            if optional <= 0 && a.rez.reaction != Some(Event::TurnStarted) {
                return Some(0);
            }
            let payout = optional
                + self.next_payment(d, installed.counters.credit + d.credits_loaded_on_rez());
            let draws = draw_count(id, Event::TurnStarted);
            if payout <= 0
                || draws > 0
                    && self.view.corp.deck <= draws + roots().map(committed_draws).sum::<i64>()
                || self.breaks_reserve(self.credits - price + payout, None)
            {
                return Some(0);
            }
            // Spend scarce cash on the best immediate return first. Reprice
            // the rest on the next prompt, including their mandatory draws.
            return Some(80 + 4 * payout - price);
        }
        None
    }
}
