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
    /// Rank the two possible continuations with new, private menus.
    /// Neither projection can ask for another ordering comparison.
    fn next_click(&self, mut view: crate::Observation) -> Option<Offer> {
        let r = &view.runner;
        view.offers.retain(|a| {
            action_clicks(a) <= r.clicks
                && cost(a) <= r.credits
                && !(a.kind == OfferKind::Play
                    && (printed(a).is_some_and(|p| p.has_subtype("priority"))
                        || rules(a).is_some_and(|d| d.requires_first_action())))
                && (a.kind != OfferKind::Draw || r.deck > 0 && r.draw_limit != Some(0))
        });
        let next = Seat {
            view: &view,
            hand: &view.hand,
            credits: r.credits,
            clicks: r.clicks,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let (choice, _) = next.rank_runner_turn(&crate::Menu::default(), false)?;
        Some(view.offers[choice.index].clone())
    }

    /// Model a miss with cover in grip and no playable new title.
    /// If merely moving the click dislodges the winning play, the
    /// apparent spare click belongs to a different plan.
    fn keeps_play(&self, play: usize, draw: usize) -> Option<bool> {
        let source = &self.view.offers[draw];
        let mut view = self.view.clone();
        let r = &mut view.runner;
        let n = if source.kind == OfferKind::Draw {
            let count = self.available_draws(1);
            r.credits += r.basic_draw_rewards[0];
            r.basic_draw_rewards[0] = r.basic_draw_rewards[1];
            count
        } else {
            let refill = self.refill_yield(source)?;
            r.credits += refill.credits;
            view.offers
                .retain(|a| a.card != source.card || a.ability_id != source.ability_id);
            if refill.returned > 0 {
                // A filter can return a held card. The fallback has
                // to keep the original, so return the unknown card.
                r.draw_limit = r
                    .draw_limit
                    .map(|l| l.saturating_sub(refill.returned as usize));
            }
            refill.kept
        };
        r.clicks -= 1;
        r.deck -= n;
        r.draw_limit = r.draw_limit.map(|l| l.saturating_sub(n as usize));
        r.hand_size += n as usize;
        view.hand.resize_with(r.hand_size, Seen::default);
        let original = &self.view.offers[play];
        let fallback = self.next_click(view)?;
        Some(fallback.kind == original.kind && fallback.id == original.id)
    }

    pub(in crate::runner) fn draw_on_spare_click(&self, play: usize) -> Option<usize> {
        let (draw, after, tool) = self.compatible_draw(play)?;
        // The actual menu can gain a new attack or an immediate
        // stack search. Its absence in a projected menu is not
        // evidence that the planner would draw next.
        if let Some(p) = &tool
            && rules(p)?.abilities.iter().any(|a| {
                a.effects().iter().any(|e| {
                    matches!(
                        e,
                        Effect::StartRun(_) | Effect::Runner(RunnerEffect::ReserveTop { .. })
                    )
                })
            })
        {
            return None;
        }
        // Cover is itself a reason to draw when the play would
        // leave a short grip. While tagged we can instead need
        // every available click to use or protect the rig.
        if after.grip < 2 && !self.view.runner.tagged() {
            return Some(draw);
        }
        let uid = self.view.offers[play].card.as_deref()?;
        let mut view = self.view.clone();
        view.runner.clicks = after.clicks;
        view.runner.credits = after.cash;
        let slot = view.hand.iter().position(|p| p.uid == uid)?;
        let card = view.hand.remove(slot);
        view.runner.hand_size = view.hand.len();
        if let Some(mut tool) = tool {
            let room = view.allocate_memory(view.hand.len() as i16 - 1, self.rig().chain([&tool]));
            if view.hand.iter().filter_map(|p| p.id).any(|id| {
                id.card().kind == Kind::Program
                    && room.accepting(id).free() < 0
                    && self.grip_install(id).space() >= 0
            }) {
                return None;
            }
            tool.uid = card.uid;
            view.rig.push(tool);
        } else {
            view.runner.discard.push(card);
        }
        view.offers.retain(|a| a.card.as_deref() != Some(uid));
        let planned = self.next_click(view)?;
        let source = &self.view.offers[draw];
        let refill = planned.kind == OfferKind::Draw
            || (planned.kind == OfferKind::Ability
                && source.kind == OfferKind::Ability
                && planned.card == source.card
                && planned.ability_id == source.ability_id);
        (refill && self.keeps_play(play, draw)?).then_some(draw)
    }

    pub(in crate::runner) fn compatible_draw(
        &self,
        play: usize,
    ) -> Option<(usize, Wallet, Option<Seen>)> {
        let offers = &self.view.offers;
        let a = &offers[play];
        let r = &self.view.runner;
        let grip = self.hand.len() as i64;
        if self.opponent.is_none()
            || r.tags > 0 && !self.keep_tag(r.tags)
            || grip > r.limit
            || a.kind != OfferKind::Play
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
            o.kind == OfferKind::Draw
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
                && self.spare_refill(after, uid, tool.as_ref(), before, q))
            .then_some(i)
        };
        let chosen = self
            .substitute_draw(draw)
            .and_then(eligible)
            .or_else(|| self.better_income(draw).and_then(eligible))
            .or_else(|| self.efficient_draw(draw).and_then(eligible))
            .or_else(|| {
                self.spare_refill(after, uid, tool.as_ref(), before, basic)
                    .then_some(draw)
            })?;
        Some((chosen, after, tool))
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
                    || draw_priority::stored_draw(b)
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
        }) || crate::intent::ice_bound(id) && self.layers().next().is_some()
            || d.run_notes.instead.is_some()
            || central::pays_designated(id)
            || d.program_host.is_some_and(|h| h.search.is_some())
            || economy::loaded_income(id)
            || development::repeatable(id)
            || d.abilities.iter().any(|a| {
                matches!(a.cost, Cost::Click(_))
                    && matches!(
                        a.payout,
                        Some(Payout::FromCounters(_) | Payout::TakeAllPlus(_))
                    )
            })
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
                let (tool, paid) = self.install_into(a, id, &mut after);
                if paid.total() > 0 || after.cash < 0 {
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
        self.with_payment(&Default::default(), |seat| seat.with_rig(after, &[uid], tool, |next| {
            let attack = tool.map_or(0, |p| next.new_attack_clicks(p));
            attack < after.clicks
                && !next.unlocks_last_play(before)
                && next.safe_development(
                    both,
                    refill.kept + refill.returned,
                    refill.returned,
                    self.exposed_to_response(),
                    refill.basic,
                )
                // The follow-up planner sees one action. A compound
                // return visit can require two even when each individual
                // attack would lose to drawing on its own.
                && (after.clicks < 2 || self.preserves_schedule(next, uid, after, both, refill.kept))
        }))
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
