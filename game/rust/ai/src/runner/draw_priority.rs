//! Value a card kept for a breach separately from the price of acquiring
//! it. The same known risk applies to a basic draw and a paid draw.
use super::*;
use trace7_rules::cards::Target;

/// An installation can supply cards without using another click.
/// The live menu additionally checks charges and competing uses.
pub(super) fn stored_draw(b: &trace7_rules::cards::Ability) -> bool {
    matches!(b.cost, Cost::TrashAndPay(0))
        && b.extra.is_none()
        && matches!(b.effects(), [Effect::Draw(2..)])
}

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
    /// An overflowing grip can still turn a draw into a funded
    /// purchase. Count only new cash or wider central pressure, never
    /// a specific top card. A live purchase in hand can go first.
    pub(crate) fn draw_into_purchase(&self, a: &Offer, d: &Definition) -> Option<i64> {
        let [Effect::Draw(n) | Effect::DrawTogether(n)] = d.play else {
            return None;
        };
        let r = &self.view.runner;
        let cards = i64::from(*n).min(r.draw_limit.map_or(r.deck, |n| n as i64));
        let left = self.clicks - a.click_cost.max(1);
        let bank = self.credits - cost(a);
        if self.level != ARCHITECT
            || left < 1
            || bank < 0
            || cards < 3
            || r.deck < cards
            || self.hand.len() as i64 > r.limit
            || cards <= 1 + self.available_draws(1)
            || !d.pay_extra.is_empty()
        {
            return None;
        }
        let wider = |target: Target| match runs::fixed(target) {
            Some("rd") => self.view.corp.deck > self.access_width(true, Access::None, None),
            Some("hq") => {
                self.view.corp.hand_size as i64 > self.access_width(false, Access::None, None)
            }
            _ => false,
        };
        let useful = |id: PrintId, cash: i64| {
            let Some(d) = definition(id) else {
                return false;
            };
            let Some(price) = id.card().cost.map(i64::from) else {
                return false;
            };
            if price > cash
                || d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || i64::from(d.extra_play_clicks) >= left
                || id.card().has_subtype("priority")
            {
                return false;
            }
            match d.play {
                [Effect::Gain(n)] => i64::from(*n) > price + 1,
                [Effect::StartRun(run)] => {
                    matches!(run.extra_access, Access::Extra(1..))
                        && wider(run.target)
                        && runs::fixed(run.target).is_some_and(|name| {
                            self.arrival_succeeds(name)
                                && self
                                    .server(name)
                                    .ice
                                    .iter()
                                    .all(|p| !p.rezzed || self.ice_threat(p) == 0)
                        })
                }
                _ => {
                    id.card().kind == Kind::Hardware
                        && !self.installed(id.name())
                        && d.modifiers.iter().any(|m| {
                            matches!(m,
                        Modifier::ExtraBreach(t, 1..) if wider(*t))
                        })
                }
            }
        };
        if self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .any(|id| useful(id, self.credits))
        {
            return None;
        }
        let hits: i64 = self
            .remaining_stack()?
            .into_iter()
            .filter(|&(id, n)| n > 0 && useful(id, bank))
            .map(|(_, n)| i64::from(n))
            .sum();
        // Require at least one payable target in expectation. Keep the
        // bid below a direct profitable purchase or an urgent run.
        (hits * cards >= r.deck).then_some(70)
    }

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
                if a.kind != OfferKind::Play || a.secondary {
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
        // Paying a breaker from grip can expose an otherwise covered
        // ambush. Ask whether drawing first actually opens a worthwhile
        // guarded central this turn, with a click left to launch it.
        if self.clicks > 1 && self.has_grip_breaker() {
            let draw = self
                .available_draws(self.clicks - 1)
                .min(runner.limit - grip);
            for a in self.view.offers.iter().filter(|a| a.kind == OfferKind::Run) {
                let Some(name @ ("rd" | "hq")) = a.server.as_deref() else {
                    continue;
                };
                let ice = &self.server(name).ice;
                if draw <= 0
                    || ice.is_empty()
                    || ice.iter().any(|p| !p.rezzed)
                    || self.run(name, a.credit_cost) > 0
                {
                    continue;
                }
                for clicks in 1..self.clicks {
                    let setup = preparation::Step {
                        draw: self.available_draws(clicks).min(draw),
                        ..Default::default()
                    };
                    let score = self.route(
                        name,
                        None,
                        a.credit_cost,
                        1 + clicks,
                        None,
                        Launch::Prepared(setup),
                    );
                    if score >= 50 {
                        return Some(score.min(66));
                    }
                }
            }
        }
        let clear = self.clicks_before_tag_reply(runner.tags, self.credits);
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
            OfferKind::Credit
                if self.hand.len() as i64 <= runner.limit && runner.deck > runner.limit.max(6) => {}
            OfferKind::Draw if runner.basic_draw_rewards[0] == 0 && self.basic_cards(1) == 1 => {}
            _ => return None,
        }
        self.view.offers.iter().position(|a| {
            self.paid_draw(a)
                .is_some_and(economy::Income::replaces_basic_click)
        })
    }

    /// Improve a draw requested by either the attack plan or the pilot.
    /// Preserve basic draw rewards and limits. A stored refill saves the
    /// click, while a repeatable filter improves the choice of card.
    pub(crate) fn substitute_draw(&self, basic: usize) -> Option<usize> {
        let v = self.view;
        let a = &v.offers[basic];
        if a.kind != OfferKind::Draw
            || a.early_answer
            || a.secondary
            || self.corp()
            || !self.practice
            || self.level != ARCHITECT
            || v.runner.deck < 2
            || v.runner.draw_limit.is_some_and(|n| n < 2)
            || v.runner.basic_draw_rewards != [0, 0]
            || self.basic_cards(1) != 1
        {
            return None;
        }
        let room = v.runner.limit - self.hand.len() as i64;
        if room >= 1 {
            if room >= 2
                && v.runner.draw_limit.is_none()
                && let Some(i) = v.offers.iter().position(|a| self.stored_refill(a))
            {
                return Some(i);
            }
            // If only one card fits, use a dedicated charge when enough
            // actions remain to put the extra cards to work before discard.
            // Keep the click and cash budget of whichever plan asked to draw.
            if let Some(i) = v.offers.iter().position(|a| {
                a.kind == OfferKind::Ability
                    && a.click_cost == 1
                    && cost(a) == 0
                    && !a.early_answer
                    && !a.secondary
                    && !a.play_warning
                    && a.direct_ability().is_some_and(|b| {
                        b.extra.is_none()
                            && setup::draw_charge(b)
                            && (room >= 2
                                || matches!(b.effects(), [Effect::Draw(n)]
                                if self.clicks >= i64::from(*n)))
                    })
                    && rules(a).is_some_and(|d| d.abilities.len() == 1 && d.modifiers.is_empty())
            }) {
                return Some(i);
            }
        }
        if v.runner.draw_limit.is_some() {
            return None;
        }
        v.offers.iter().position(|a| {
            a.kind == OfferKind::Ability
                && a.click_cost == 1
                && cost(a) == 0
                && !a.early_answer
                && !a.secondary
                && !a.play_warning
                && a.direct_ability().is_some_and(filters_draw)
        })
    }

    fn stored_refill(&self, a: &Offer) -> bool {
        if a.kind != OfferKind::Ability
            || a.click_cost != 0
            || cost(a) != 0
            || a.play_warning
            || a.early_answer
            || a.secondary
            || !a.direct_ability().is_some_and(stored_draw)
        {
            return false;
        }
        let Some(d) = a.id.and_then(definition) else {
            return false;
        };
        // Keep competing uses of the same copy. A pure charge without
        // an eligible target doesn't compete with the draw. Check this
        // menu so the rules determine when the alternative is live.
        let competing = d.abilities.iter().any(|b| {
            Some(b.id) != a.ability_id
                && (!matches!(b.effects(), [Effect::Runner(RunnerEffect::Charge { .. })])
                    || b.extra.is_some()
                    || self
                        .view
                        .offers
                        .iter()
                        .any(|other| other.card == a.card && other.ability_id == Some(b.id)))
        });
        if competing || !d.triggers.is_empty() {
            return false;
        }
        let Some(source) = self
            .rig()
            .find(|p| a.card.as_deref() == Some(&p.uid) && !p.suppressed && p.hosted.is_empty())
        else {
            return false;
        };
        match d.modifiers {
            [] => true,
            [Modifier::Link(n)] => !self.needs_link(source, i64::from(*n)),
            _ => false,
        }
    }

    /// Keep ongoing payouts, waived memory and eligible held installs.
    /// Losing a spare point of link need not strand a useful refill.
    fn needs_link(&self, source: &Seen, lost: i64) -> bool {
        use crate::income::rig_income;
        use trace7_rules::cards::Condition;
        let r = &self.view.runner;
        let after = (r.link - lost).max(0);
        let free = self.projected_memory().unused();
        let remaining = self
            .view
            .allocate_memory(
                self.hand.len() as i16,
                self.rig().filter(|p| p.uid != source.uid),
            )
            .unused();
        let crosses = |n: i16| after < i64::from(n) && r.link >= i64::from(n);
        remaining < free
            || self
                .hand
                .iter()
                .filter_map(|p| p.id)
                .filter(|id| id.card().kind == Kind::Program)
                .any(|id| {
                    let enter = self.grip_install(id);
                    enter.retiring(Some(source)).space() < enter.space()
                })
            || self
                .rig()
                .filter(|p| !p.suppressed)
                .chain(self.hand)
                .filter_map(|p| p.id)
                .any(|id| rig_income(id, r.link, free) > rig_income(id, after, remaining))
            || self.hand.iter().filter_map(rules).any(|d| {
                d.first_unmet(
                    false,
                    |c| !matches!(c, Condition::MinimumLink(n, _) if crosses(n)),
                )
                .is_some()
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
            OfferKind::Credit => (0, 1),
            OfferKind::Draw
                if v.runner.draw_limit != Some(0)
                    && v.runner.basic_draw_rewards == [0, 0]
                    && self.basic_cards(1) == 1 =>
            {
                (1, 0)
            }
            _ => return None,
        };
        let paid = v.offers.iter().position(|a| {
            if a.kind != OfferKind::Ability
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
        self.wage_withdrawal(basic, false)
    }

    /// Once-per-turn and final installments compete with an ordinary
    /// wage after pricing the spent activation or removal of the account.
    pub(super) fn wage_withdrawal(&self, basic: usize, limited: bool) -> Option<usize> {
        let action = &self.view.offers[basic];
        if action.kind != OfferKind::Credit || action.early_answer || action.secondary {
            return None;
        }

        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != OfferKind::Ability
                    || a.click_cost != 1
                    || cost(a) != 0
                    || a.early_answer
                    || a.secondary
                    || a.play_warning
                {
                    return None;
                }
                let ability = a.direct_ability()?;
                if !matches!(ability.cost, Cost::Click(1)) || ability.extra.is_some() {
                    return None;
                }
                let payout = ability.payout?;
                let p = self.rig().find(|p| a.card.as_deref() == Some(&p.uid))?;
                let gain = payout.amount(p.counters.credit);
                let exhausts =
                    matches!(payout, Payout::FromCounters(_)) && gain == p.counters.credit;
                if limited != (ability.once || exhausts) {
                    return None;
                }
                let replaces_wage = match payout {
                    Payout::FromCounters(_) => {
                        matches!(ability.effects(), [Effect::Take(2..)])
                    }
                    Payout::TakeAllPlus(_) => self.withdrawal_pays_wage(p),
                    _ => false,
                };
                // Leave shared credit pools to the plan that budgets them.
                let d = rules(p)?;
                (d.abilities.len() == 1
                    && d.storage.is_none()
                    && gain > 1
                    && replaces_wage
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
            o.kind == OfferKind::Play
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
                .position(|a| a.kind == OfferKind::Run && a.server.as_deref() == Some("rd"))?;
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
