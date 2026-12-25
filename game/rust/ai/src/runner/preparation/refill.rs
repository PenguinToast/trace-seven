//! Compare play-then-refill with the same funded steps reversed.
//! On a miss the play remains available. On a hit the next legal
//! menu can choose a different purchase without assuming stack order.
use super::*;
use race::Wallet;
use trace7_rules::cards::{Event, effects};

#[derive(Clone, Copy)]
struct Refill {
    kept: i64,
    returned: i64,
    credits: i64,
    basic: bool,
}

impl Seat<'_> {
    pub(in crate::runner) fn draw_on_spare_click(
        &self,
        play: usize,
        menu: &crate::Menu,
    ) -> Option<usize> {
        let offers = &self.view.offers;
        let a = &offers[play];
        let r = &self.view.runner;
        let grip = self.hand.len() as i64;
        if self.opponent.is_none()
            || r.tags > 0
            || grip > r.limit
            || a.kind != "play"
            || a.early_answer
            || a.secondary
            || a.play_warning
            || a.click_cost.max(1) >= self.clicks
            || !a.run_targets.is_empty()
        {
            return None;
        }
        let uid = a.card.as_deref()?;
        if !self.hand.iter().any(|p| p.uid == uid) {
            return None;
        }
        let draw = offers.iter().position(|o| {
            o.kind == "draw"
                && !o.early_answer
                && !o.secondary
                && !o.play_warning
                && cost(o) == 0
                && action_clicks(o) == 1
        })?;
        let count = self.available_draws(1);
        // The draw must leave room to pivot even if the better
        // action no longer plays a card from grip.
        let room = r.limit - grip;
        if count == 0 || count > room {
            return None;
        }
        let (after, tool) = self.delayed_play(a)?;
        // Buying a held play first must leave the transaction's
        // buy-in intact, even when either play alone is affordable.
        let before = self.credits - if tool.is_none() { cost(a) } else { 0 };
        // Test each substitute before falling back. A free but
        // incompatible stored refill must not hide a paid draw.
        let basic = Refill {
            kept: count,
            returned: 0,
            credits: r.basic_draw_rewards[0],
            basic: true,
        };
        let eligible = |i: usize| {
            let q = self.refill_yield(&offers[i])?;
            (count <= q.kept
                && q.kept <= room
                && self.spare_refill(menu, after, uid, tool.as_ref(), before, q))
            .then_some(i)
        };
        self.substitute_draw(draw)
            .and_then(eligible)
            .or_else(|| self.better_income(draw).and_then(eligible))
            .or_else(|| self.efficient_draw(draw).and_then(eligible))
            .or_else(|| {
                self.spare_refill(menu, after, uid, tool.as_ref(), before, basic)
                    .then_some(draw)
            })
    }

    /// Do not postpone a protected first click, a draw engine, or a
    /// purchase that changes the value of the first draw this turn.
    fn changes_refill(&self, a: &Offer, id: PrintId, d: &Definition) -> bool {
        let terms = self
            .conditional_refill(d, a)
            .unwrap_or_else(|| d.play_economy());
        terms.draw > 0
            || terms.lose_click
            || id.card().has_subtype("priority")
            || d.has_play_restrictions()
            || !d.pay_extra.is_empty()
            || d.play_runs().next().is_some()
            || d.bonuses.changes.is_some()
            || !self.memory.runs.successful()
                && routes::first_success_reward(id, &self.view.runner).0 > 0
            || d.abilities.iter().any(|b| {
                setup::draw_charge(b)
                    || draw_priority::filters_draw(b)
                    || Self::income_draw(b, 0).is_some()
            })
            || d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::DrawBy(_)
                        | Hint::ExtraDraw
                        | Hint::Setup(Setup::BreakerSearch | Setup::CreditsOrCards)
                )
            })
            || d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::FirstDraw(_)
                        | Modifier::BasicDraw(_)
                        | Modifier::FilterFirstDraw
                        | Modifier::RunnerDrawLimit(_)
                )
            })
            || d.triggers
                .iter()
                .any(|t| matches!(t.on, Event::RunnerCardDrawn | Event::FirstRunnerDraw))
    }

    /// Newly opened routes, withdrawals and searches are absent from
    /// today's menu. Do not count their potential clicks as spare.
    fn enables_immediate_play(&self, id: PrintId, d: &Definition) -> bool {
        d.breaker.is_some_and(|b| {
            self.layers()
                .any(|p| p.rezzed && matches_class(p, b.class) && self.row_price(p).is_none())
        }) || d.run_notes.instead.is_some()
            || central::pays_designated(id)
            || d.program_host.is_some_and(|h| h.search.is_some())
            || economy::loaded_income(id)
            || d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::TrashToAccessTrashDraw(_)))
            || effects(id, Event::Installed)
                .any(|e| matches!(e, Effect::Draw(_) | Effect::DrawTogether(_)))
    }

    fn delayed_play(&self, a: &Offer) -> Option<(Wallet, Option<Seen>)> {
        let id = a.id?;
        let d = rules(a)?;
        if self.installed(&id.card().id) || self.changes_refill(a, id, d) {
            return None;
        }
        let mut after = self.balances();
        after.clicks -= action_clicks(a);
        after.grip -= 1;
        let tool = match id.card().kind {
            Kind::Event => {
                let payout = economy::Income::from_offer(self, a)?;
                if payout.cost > self.credits || payout.draw > 0 {
                    return None;
                }
                after.cash += payout.credits - payout.cost;
                None
            }
            Kind::Program | Kind::Hardware | Kind::Resource => {
                if self.needs_release(a, id.card())
                    || self.install_damage(id) > 0
                    || self.enables_immediate_play(id, d)
                {
                    return None;
                }
                let tool = self.install_into(a, id, &mut after);
                if after.cash < 0 {
                    return None;
                }
                Some(tool)
            }
            _ => return None,
        };
        Some((after, tool))
    }

    fn spare_refill(
        &self,
        menu: &crate::Menu,
        after: Wallet,
        uid: &str,
        tool: Option<&Seen>,
        before: i64,
        refill: Refill,
    ) -> bool {
        let mut both = after;
        both.clicks -= 1;
        both.grip += refill.kept;
        both.cash += refill.credits;
        let Some((refill, mut attack)) = self.with_rig(after, &[uid], tool, |next| {
            let attack = tool.map_or(0, |p| next.new_attack_clicks(p));
            if attack >= after.clicks
                || next.unlocks_last_play(before)
                || !next.safe_development(
                    both,
                    refill.kept + refill.returned,
                    refill.returned,
                    self.exposed_to_response(),
                    refill.basic,
                )
                || !self.preserves_schedule(next, uid, after, both, refill.kept)
            {
                return None;
            }
            if after.grip < 2 {
                return Some((None, attack));
            }
            let refill = next.basic_priority(true);
            (refill > 0 && refill >= next.basic_priority(false)).then_some((Some(refill), attack))
        }) else {
            return false;
        };
        let Some(refill) = refill else { return true };
        let mut left = after.clicks;
        let mut committed = Vec::new();
        for (a, &score) in self.view.offers.iter().zip(self.menu_scores(menu)) {
            let card = a.card.as_deref();
            if a.early_answer
                || a.secondary
                || a.play_warning
                || action_clicks(a) == 0
                || card == Some(uid)
                || score < 10 * refill
            {
                continue;
            }
            if a.kind == "run" || runs::run_plan(a).is_some() {
                attack = attack.max(action_clicks(a));
            } else if matches!(a.kind, "play" | "ability") && !committed.contains(&card) {
                committed.push(card);
                left -= action_clicks(a);
            }
        }
        left > attack
    }

    /// Keep the same budget and installed sources as the basic click.
    /// A stored draw that consumes an installation competes separately.
    fn refill_yield(&self, a: &Offer) -> Option<Refill> {
        let b = a.direct_ability()?;
        if action_clicks(a) != 1 || cost(a) != 0 || b.extra.is_some() {
            return None;
        }
        let (cards, returned, credits) = match b.effects() {
            [Effect::Draw(n)] if setup::draw_charge(b) => (i64::from(*n), 0, 0),
            _ if draw_priority::filters_draw(b) => (2, 1, 0),
            _ => {
                let income = self.paid_draw(a)?;
                (income.draw, 0, income.credits)
            }
        };
        let r = &self.view.runner;
        let drawn = cards
            .min(r.deck)
            .min(r.draw_limit.map_or(i64::MAX, |n| n as i64));
        Some(Refill {
            kept: drawn - returned,
            returned,
            credits,
            basic: false,
        })
    }
}
