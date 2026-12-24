//! Delay public asset rezzes until the last priority window that
//! earns a payout. Re-evaluate on each offer as earlier rezzes may
//! have committed another mandatory draw.
use super::*;
use trace7_rules::cards::{Event, economy::start::Counts, effects};

use trace7_rules::cards::{
    orders::{
        Rule,
        modes::{Benefit, Menu},
    },
    selection::Destination,
};
fn start_modes(d: &Definition) -> Option<&Menu> {
    let Rule::Modes(menu) = d.order_rule? else {
        return None;
    };
    (menu.public_trigger == Some(Event::TurnStarted)).then_some(menu)
}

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
    fn sale_value(&self, p: &Seen) -> i64 {
        let Some(id) = p.id.filter(|id| id.card().kind == Kind::Asset) else {
            return 0;
        };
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
            .flat_map(|s| &s.root)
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
        if let Some(menu) = start_modes(d) {
            return menu.rows.iter().find_map(|(_, b)| match b {
                Benefit::Credits(n) => Some(i64::from(*n)),
                _ => None,
            });
        }
        let gain = sale_payout(d)?;
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| a.card.as_ref() != Some(&p.uid) && self.sale_value(p) > 96)
            .then_some(gain)
    }
    pub(super) fn elective_reward(&self, a: &Offer) -> Option<i64> {
        if self.level == APPRENTICE || !self.practice {
            return None;
        }
        let d = rules(self.view.focus.as_ref()?)?;
        if let Some(yes) = a.answer
            && let Some(payout) = self.optional_refill(d)
        {
            return Some(if (payout > 0) == yes { 125 } else { 0 });
        }
        if a.pick_purpose == Some("trash") && sale_payout(d).is_some() {
            let uid = a.card.as_ref()?;
            return self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
                .find(|p| p.uid == *uid)
                .map(|p| self.sale_value(p));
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

    pub(super) fn turn_asset(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        let d = definition(id)?;
        let active = self.view.active.is_corp();
        let before = active && self.view.window == Some("start-window");
        let triggered = |event| d.triggers.iter().any(|t| t.on == event);
        if !triggered(Event::TurnStarted) && !triggered(Event::TurnEnded) {
            return None;
        }
        let roots = || self.view.servers.iter().flat_map(|s| &s.root);
        let installed = roots().find(|p| Some(&p.uid) == a.card.as_ref())?;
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
        if before && let Some(useful) = self.use_damage_asset(installed, a.rez_pool_cost()) {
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
                + d.start_income(Counts {
                    hq: self.view.corp.hand_size,
                    grip: self.view.runner.hand_size,
                    hosted: installed.counters.credit + d.credits_loaded_on_rez(),
                });
            let draws = draw_count(id, Event::TurnStarted);
            if payout <= 0
                || draws > 0
                    && self.view.corp.deck <= draws + roots().map(committed_draws).sum::<i64>()
                || self.breaks_reserve(self.credits - a.rez_pool_cost() + payout, None)
            {
                return Some(0);
            }
            // Spend scarce cash on the best immediate return first. Reprice
            // the rest on the next prompt, including their mandatory draws.
            return Some(80 + 4 * payout - a.rez_pool_cost());
        }
        None
    }
}
