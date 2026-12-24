//! Value a card kept for a breach separately from the price of acquiring
//! it. The same known risk applies to a basic draw and a paid draw.
use super::*;
use trace7_rules::cards::Target;

pub(super) fn filters_draw(a: &trace7_rules::cards::Ability) -> bool {
    matches!(a.cost, Cost::Click(1))
        && a.extra.is_none()
        && !a.once
        && matches!(a.effects(), [Effect::DrawThenBottom(2)])
}

impl economy::Income {
    fn replaces_basic_click(self) -> bool {
        self.clicks == 1 && self.cost == 0 && self.credits == 1 && self.draw == 1
    }
}

impl Seat<'_> {
    pub(in crate::runner) fn draw_for_pressure(&self) -> Option<i64> {
        let list = self.opponent?;
        let runner = &self.view.runner;
        let grip = self.hand.len() as i64;
        if runner.deck <= 0 || grip >= runner.limit {
            return None;
        }
        let bank = self.view.corp.credits;
        if self.clicks <= 3 - grip
            && grip + (grip - bank).max(0) <= 2
            && list.keys().any(|&id| {
                id.card().kind == Kind::Agenda
                    && self.memory.knowledge.copies(Some(list), id) > 0
                    && definition(id)
                        .and_then(|d| d.requirement)
                        .is_some_and(|need| {
                            need(self.agenda_stats(grip as usize + 1))
                                > need(self.agenda_stats(grip as usize))
                        })
            })
        {
            return Some(if grip < 2 { 101 } else { 67 });
        }
        if self.central_danger("rd", grip).is_some()
            || self.view.offers.iter().any(|a| {
                if a.kind != "play" || a.secondary {
                    return false;
                }
                let Some(id) = a.id.filter(|p| p.card().has_subtype("run")) else {
                    return false;
                };
                let refill = runs::run_plan(a).map_or(0, |r| i64::from(r.draw_on_success));
                self.central_danger("rd", grip - 1 - self.install_core(id) + refill)
                    .is_some()
            })
        {
            return Some(if grip < 2 { 101 } else { 66 });
        }
        let clear = self.clicks_to_clear_tags(runner.tags, self.credits);
        if grip <= 3
            && runner.tags > 0
            && self.credits < runner.basic_remove_tag_cost()
            && clear > self.clicks
        {
            let outs = self
                .remaining_stack()?
                .into_iter()
                .filter(|(p, _)| {
                    p.card().kind == Kind::Event
                        && (p.card().has_subtype("run") || definition(*p).is_some_and(income))
                })
                .map(|(_, n)| i64::from(n))
                .sum::<i64>();
            if outs * 4 >= runner.deck {
                return Some(67);
            }
        }
        None
    }

    pub(in crate::runner) fn draw_and_bank(&self, a: &Offer) -> Option<i64> {
        let plan = self.paid_draw(a)?;
        let runner = &self.view.runner;
        if plan.replaces_basic_click() {
            // A spare card is valuable until the grip fills. Beyond that
            // point only the credit competes with an install or a breach.
            return Some(
                if runner.deck > 0 && (self.hand.len() as i64) < runner.limit {
                    70
                } else if self.credits < self.money_goal() {
                    36
                } else {
                    0
                },
            );
        }
        if plan.clicks > self.clicks || runner.deck == 0 {
            return Some(0);
        }
        if plan.clicks == 1 && self.hand.len() as i64 >= runner.limit && runner.deck <= runner.limit
        {
            return Some(0);
        }
        let income = (plan.credits - plan.cost) * 30 / plan.clicks.max(1);
        let draw = 42 * plan.draw.min(runner.deck) / plan.clicks.max(1);
        Some(income + self.draw_for_pressure().unwrap_or(0).max(draw))
    }

    /// A free draw can improve an ordinary credit click, and a free credit
    /// can improve an ordinary draw. Do this after selecting the best basic
    /// action so the extra card cannot displace a higher-ranked run or
    /// change the grip size of a prepared attack.
    pub(super) fn efficient_draw(&self, basic: usize) -> Option<usize> {
        let runner = &self.view.runner;
        if runner.draw_limit == Some(0) {
            return None;
        }
        match self.view.offers[basic].kind {
            "credit"
                if self.hand.len() as i64 <= runner.limit && runner.deck > runner.limit.max(6) => {}
            "draw" if runner.basic_draw_rewards[0] == 0 && self.basic_cards(1) == 1 => {}
            _ => return None,
        }
        self.view.offers.iter().position(|a| {
            self.paid_draw(a)
                .is_some_and(economy::Income::replaces_basic_click)
        })
    }

    /// Drawing two and returning one keeps the same grip size while
    /// letting us choose the better card. Don't consume a draw limit or
    /// forfeit rewards from a basic draw.
    pub(crate) fn filtered_draw(&self, basic: usize) -> Option<usize> {
        let v = self.view;
        let a = &v.offers[basic];
        if a.kind != "draw"
            || a.early_answer
            || a.secondary
            || self.corp()
            || !self.practice
            || self.level != ARCHITECT
            || v.runner.deck < 2
            || v.runner.draw_limit.is_some()
            || v.runner.basic_draw_rewards != [0, 0]
            || self.basic_cards(1) != 1
        {
            return None;
        }
        v.offers.iter().position(|a| {
            a.kind == "ability"
                && a.click_cost == 1
                && cost(a) == 0
                && !a.early_answer
                && !a.secondary
                && !a.play_warning
                && a.direct_ability().is_some_and(filters_draw)
        })
    }

    /// Preserve the draw count of a prepared attack. Avoid spending a
    /// once-per-turn allowance or giving up a basic draw reward.
    pub(crate) fn better_income(&self, basic: usize) -> Option<usize> {
        let v = self.view;
        let action = &v.offers[basic];
        if action.early_answer || action.secondary {
            return None;
        }
        let (draw, cash) = match action.kind {
            "credit" => (0, 1),
            "draw"
                if v.runner.draw_limit != Some(0)
                    && v.runner.basic_draw_rewards == [0, 0]
                    && self.basic_cards(1) == 1 =>
            {
                (1, 0)
            }
            _ => return None,
        };
        let paid = v.offers.iter().position(|a| {
            if a.kind != "ability"
                || a.click_cost != 1
                || cost(a) != 0
                || a.early_answer
                || a.secondary
                || a.play_warning
            {
                return false;
            }
            let Some(ability) = a.direct_ability() else {
                return false;
            };
            if !matches!(ability.cost, Cost::Click(1))
                || ability.extra.is_some()
                || ability.once
                || ability.requirement.is_some()
                || !ability
                    .effects()
                    .iter()
                    .all(|e| matches!(e, Effect::Gain(1..) | Effect::Draw(1)))
            {
                return false;
            }
            let income = ability.economy(0);
            income.direct()
                && income.draw == draw
                && income.credits > cash
                && self.credits + income.credits <= i64::from(i16::MAX)
        });
        paid.or_else(|| (draw == 0).then(|| self.open_assignment()).flatten())
    }

    /// A basic credit can become a larger draw from an installed account.
    /// Keep the last installment when emptying the account removes it:
    /// a plan may still depend on the card being installed.
    pub(crate) fn withdraw_instead(&self, basic: usize) -> Option<usize> {
        let action = &self.view.offers[basic];
        if action.kind != "credit" || action.early_answer || action.secondary {
            return None;
        }

        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != "ability"
                    || a.click_cost != 1
                    || cost(a) != 0
                    || a.early_answer
                    || a.secondary
                    || a.play_warning
                {
                    return None;
                }
                let ability = a.direct_ability()?;
                if !matches!(ability.cost, Cost::Click(1))
                    || ability.extra.is_some()
                    || ability.once
                    || !matches!(ability.effects(), [Effect::Take(2..)])
                {
                    return None;
                }
                let payout @ Payout::FromCounters(_) = ability.payout? else {
                    return None;
                };
                let p = self.rig().find(|p| a.card.as_deref() == Some(&p.uid))?;
                let gain = payout.amount(p.counters.credit);
                // Leave shared credit pools to the plan that budgets them.
                let d = rules(p)?;
                (d.abilities.len() == 1
                    && d.storage.is_none()
                    && gain > 1
                    && gain < p.counters.credit
                    && self.credits + gain <= i64::from(i16::MAX))
                .then_some((gain, std::cmp::Reverse(i)))
            })
            .max()
            .map(|(_, i)| i.0)
    }

    /// Extra accesses pay only if a remaining agenda is affordable. This
    /// also reserves the fee for a mandatory run on the next turn.
    pub(in crate::runner) fn plan_extra_access(&self, menu: &crate::Menu) -> Option<usize> {
        let list = self.opponent?;
        let (install, play) = self.view.offers.iter().enumerate().find(|(_, o)| {
            o.kind == "play"
                && !o.secondary
                && !o.early_answer
                && rules(*o).is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::ExtraBreach(Target::Rd, _)))
                })
        })?;
        let site = self.server("rd");
        if !site.ice.is_empty() || self.view.corp.deck < 2 {
            return None;
        }
        let reserve = list
            .keys()
            .filter(|&&id| self.memory.knowledge.copies(Some(list), id) > 0)
            .filter_map(|&id| self.future_steal(site, id).map(|p| p.0))
            .max()?;
        if reserve <= 0 {
            return None;
        }
        // The last click is the final chance to set up before next turn's
        // run. Earlier, leave a draw or a wider run event in contention.
        if self.credits - cost(play) >= reserve {
            return (self.clicks == 1).then_some(install);
        }
        if self.credits >= reserve {
            // Delaying a purchase only helps if the attack still
            // achieves something. Score it through the ordinary menu
            // so known top cards, independent payouts, restrictions
            // and better uses of this click all survive this override.
            let run = self
                .view
                .offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))?;
            let scores = self.menu_scores(menu);
            return (scores[run] > 0
                && scores
                    .iter()
                    .enumerate()
                    .all(|(i, &bid)| i == install || bid <= scores[run]))
            .then_some(run);
        }
        None
    }
}

/// One conditional draw is useful even without immediate economy. Look at
/// what the Runner receives, not the event that enables the ability.
pub(super) fn engine_value(d: &Definition) -> i64 {
    let yields = || {
        d.abilities.iter().flat_map(|a| a.effects()).chain(
            d.rewards
                .into_iter()
                .flat_map(|r| r.options.iter().filter_map(|r| r.effect.as_ref())),
        )
    };
    let income = yields().any(|e| {
        matches!(e,Effect::Gain(n) if *n > 0)
            || matches!(
                e,
                Effect::Runner(trace7_rules::cards::RunnerEffect::CashInVirus(_))
            )
    }) || d
        .modifiers
        .iter()
        .any(|m| matches!(m, Modifier::CorpLossReward(_)));
    let draw = yields().any(|e| matches!(e,Effect::Draw(n) if *n > 0));
    match (income, draw) {
        (true, true) => 87,
        (false, true) => 68,
        (true, false) => 65,
        (false, false) => 0,
    }
}
