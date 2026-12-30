//! Compare progress toward the two score goals. Terminal searches use
//! their verified outcome. Across a Runner turn the evidence is weaker:
//! grade the legal first action together with the prize and time at stake.
use super::*;
use crate::plans::{Finish, Plans, Value};
mod setups;

fn grade(rank: f64) -> f64 {
    rank.clamp(0., 15.) / 20.
}

#[derive(Clone, Copy)]
pub(super) struct Award {
    action: usize,
    gain: i64,
    denied: i64,
    position: i64,
    continuation: Option<f64>,
    finish: Option<Finish>,
    wins: bool,
}

impl Award {
    pub(super) fn score(action: usize, gain: i64, wins: bool) -> Self {
        Self {
            action,
            gain,
            denied: 0,
            position: 0,
            continuation: None,
            finish: None,
            wins,
        }
    }
    pub(super) fn position(mut self, resources: i64) -> Self {
        self.position = resources;
        self
    }
    pub(super) fn deny(mut self, points: i64) -> Self {
        self.denied = points;
        self
    }
    pub(super) fn contest(mut self, change: f64) -> Self {
        self.continuation = Some(change);
        self
    }
    pub(super) fn follow(mut self, finish: Finish) -> Self {
        self.finish = Some(finish);
        self
    }
    pub(super) fn value(self) -> Value {
        // For equal point swings prefer a score the Corp keeps,
        // then the largest remaining budget on the complete line.
        Value::new(
            self.gain as f64
                + 0.9 * self.denied as f64
                + self.position.clamp(-20, 20) as f64 * 0.004,
        )
        .win(self.wins)
        .contest(self.continuation.unwrap_or(0.))
        .follow(self.finish)
        // Equal projected scores keep the search's original tie-break
        // (including resources consumed and secondary score effects).
        .immediate(if self.continuation.is_some() { -1. } else { 0. })
    }
}

impl Seat<'_> {
    pub(crate) fn compare_corp_plans(&self) -> bool {
        self.corp()
            && self.shared_hard_policy()
            && self.view.active.is_corp()
            && self.view.run.is_none()
            && self.view.phase == "action"
    }

    /// Funding can preserve a plan by replacing a basic credit or
    /// discounting a rez. An additional click before an install must
    /// never inherit a finish that used every available click.
    fn propose(&self, plans: &mut Plans, i: usize, value: Value, can_delay: bool) {
        plans.add(i, value);
        // Additional setup has no priced end position for the chain.
        let value = value.follow(None);
        let a = &self.view.offers[i];
        if (can_delay || a.kind == OfferKind::Credit)
            && let Some(fund) = self.fund_corp_action(i)
        {
            let gain =
                self.cash_gain(&self.view.offers[fund]) - i64::from(a.kind == OfferKind::Credit);
            plans.add(fund, value.contest(0.01 * gain.max(1) as f64));
        }
        if let Some(setup) = self.asset_setup(i) {
            let fee = self.view.offers[setup].rez_pool_cost();
            if can_delay || fee == 0 || self.funded_root(a).is_some() {
                plans.add(setup, value.contest(0.01));
            }
        }
        if let Some(setup) = self.clear_recycler(i) {
            plans.add(setup, value.contest(0.01));
        }
    }

    // An agenda that keeps returning to R&D consumes our next draw. Spend a
    // spare click looking for a way through, retaining the option to stage
    // this same threat and win next turn if the Runner ignores it.
    fn draw_after_withdrawals(&self, a: &Offer) -> Option<usize> {
        let v = self.view;
        if a.kind != OfferKind::Play
            || !agenda(a)
            || !self
                .memory
                .knowledge
                .repeated_withdrawal(v, a.server.as_deref()?)
            || self.opponent.is_none()
            || self.clicks < 2
            || v.corp.distinct_actions.is_some()
            || !self.safe_optional_draw(1, 0)
            || self.spends_last_turns(1)
            || self.exposes_top(1)
        {
            return None;
        }
        let site = self.server(a.server.as_deref()?);
        let card = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
        let id = card.id?;
        let need = left(card);
        let cash = self.credits - cost(a);
        let guard = self.scoring_guard(site, self.guard(site, cash), cash);
        // Price the attack with the defenses we could rez. If the Runner
        // stays out, those credits instead remain available for advances.
        // Use the live requirement, including discounts below three.
        let spare = self.clicks - 1 - action_clicks(a) - schedule::Advances::early(need, 0);
        if !schedule::fixed_cost(card)
            || need == 0
            || spare < 0
            || !near_win(&v.corp, i64::from(id.card().points?))
            || !schedule::advances_fit(id, self.first_advance_income(), cash + spare, 0, need)
            || !site.root.iter().any(|p| {
                p.rezzed && !p.suppressed && crate::runner::access_trace::escape(p).is_some()
            })
            || !self.contest_within(site, id, guard, self.runner_turn_clicks() - 1)
            || !self.remaining_corp_deck()?.keys().any(|&p| race::answer(p))
        {
            return None;
        }
        v.offers
            .iter()
            .position(|o| o.kind == OfferKind::Draw && legal(o))
    }

    pub(super) fn compare_turn(&self, menu: &crate::Menu) -> Option<usize> {
        let c = &self.view.corp;
        let actions = &self.view.offers;
        let goal = (c.goal - c.points).max(1);
        let lines = self.competing_scores();
        let mut awards: Vec<_> = lines.iter().map(|(_, award)| *award).collect();
        let score = lines.into_iter().next().map(|(line, _)| line);
        if let Some(line) = &score {
            let award = awards[0];
            if !line.wins {
                if let Some(action) = self.tag_before_scoring(line) {
                    awards.push(Award {
                        action,
                        finish: None,
                        gain: award.gain + 1,
                        ..award
                    });
                }
                if let Some(action) = self.scoring_window() {
                    awards.push(Award {
                        action,
                        finish: None,
                        position: award.position + 1,
                        ..award
                    });
                }
            }
        }
        for (i, a) in actions.iter().enumerate() {
            if let Some(n) = self.play_points(a) {
                awards.push(
                    Award::score(i, n, near_win(c, n))
                        .position(self.credits - cost(a) + 2 * (self.clicks - action_clicks(a))),
                );
            }
        }
        if let Some(i) = self.exchange_play()
            && let Some(pair) = self.score_exchange()
        {
            awards.push(Award::score(i, pair.gain, pair.wins).deny(pair.denied));
        }
        awards.extend(self.recover_agenda());
        awards.extend(self.retrieved_finish());
        awards.extend(self.trace_for_points());
        awards.extend(self.place_known_agenda(score.as_ref()));
        awards.extend(self.return_stolen());

        let advanced = self.advanced_install();
        let mut delayed = None;
        if let Some(i) = advanced
            && let Some((gain, now, target)) = self.advanced_prize(i)
        {
            if now {
                awards.push(Award::score(i, gain, near_win(c, gain)));
            } else {
                delayed = Some((i, gain, target));
            }
        }
        let mut plans = Plans::default();
        // Do not insert a draw, activation or extra funding action into
        // an already verified finish. Preserve physical target selection.
        let debit = |i: usize| {
            let a = &actions[i];
            -(action_clicks(a) + cost(a)) as f64
        };
        for award in awards.iter().filter(|a| a.wins) {
            plans.add(award.action, award.value().immediate(debit(award.action)));
        }

        for i in [self.damage_plan(), self.replay_for_kill()]
            .into_iter()
            .flatten()
        {
            plans.add(i, Value::new(goal as f64).win(true).immediate(debit(i)));
        }
        if plans.best().is_some() {
            return plans.best();
        }

        // Fetch additional cards only if the available lines cannot
        // finish. Spending a counter for a duplicate cannot improve
        // a win and may shuffle away remembered information.
        if let Some(search) = self.search_finish() {
            return Some(search.first);
        }

        // These defenses avoid an immediate concession in Archives, or
        // move the exposed agenda back into the scoring sequence.
        let shuffle = score.as_ref().and_then(|line| self.protect_recycle(line));
        let archive = self.protect_discard(score.as_ref());
        let exposed = archive.is_some();
        let rescue = if exposed {
            shuffle.map(|(i, _)| i).or(archive)
        } else {
            None
        };
        if let Some((i, risk)) = shuffle
            && risk > 0.
        {
            self.propose(&mut plans, i, Value::new(risk), false);
        }
        if let Some(i) = rescue {
            self.propose(&mut plans, i, Value::new(0.), false);
        }
        if !exposed
            && awards.len() == 1
            && let Some(wage) = score.as_ref().and_then(|s| self.secure_then_score(s))
        {
            // Same protected prize, with the missing defense funded.
            plans.add(wage, awards[0].value().improved(1));
        }
        for award in awards {
            let remains = award.denied <= 0
                || near_win(&self.view.runner, self.archive_points(None) - award.denied);
            let v = award
                .value()
                .loss(exposed && remains && Some(award.action) != rescue);
            self.propose(&mut plans, award.action, v, false);
        }
        if let Some(line) = score.as_ref()
            && let Some(i) = self.income_before_score(line)
        {
            // This offer pays for central defense and preserves the
            // same small score. Compare both results after the payout.
            let v = Award::score(i, line.quality.0, false)
                .position(line.quality.1)
                .value();
            self.propose(
                &mut plans,
                i,
                v.loss(exposed)
                    .contest(0.01 * self.cash_gain(&actions[i]).max(1) as f64),
                false,
            );
        }

        let ranks = menu.corp.get_or_init(|| self.development_scores());
        // Menu values are priorities, not points. Bound their influence
        // below a single confirmed score or returned stolen point.
        let first = self
            .development(menu)
            .or_else(|| actions.iter().position(|a| a.kind == OfferKind::EndTurn));
        if let Some(first) = first {
            self.development_lines(ranks, first, |i, rank| {
                let cost = self.development_exposure(&actions[i]);
                let value = Value::new(grade(rank) - cost)
                    .loss(exposed && rescue != Some(i))
                    .improved(u8::from(i == first))
                    .immediate(grade(ranks[i]));
                self.propose(&mut plans, i, value, true);
            });
        }
        if score.is_none() {
            if let Some(incumbent) = first
                && let Some((i, gain)) = self
                    .compare_joint(ranks, incumbent)
                    .or_else(|| self.fund_central_reply(incumbent))
                    .or_else(|| self.compare_lane(ranks, incumbent))
                    .or_else(|| self.compare_central_walls(ranks, incumbent))
                && i != incumbent
            {
                // Reprice this offer's own development value. A
                // speculative gain must overcome any tactical deficit,
                // and must remain below a confirmed point.
                let initial = grade(ranks[i]);
                let value =
                    Value::new((initial + gain).min(0.95) - self.development_exposure(&actions[i]))
                        .loss(exposed && rescue != Some(i));
                // These quotes have priced the exact installations
                // and the prizes left in HQ. Do not replace a wage
                // with a play that changes the sampled hand.
                plans.add(i, value);
            }
            self.defend_development(ranks, first, delayed, |i, denied| {
                let incumbent = Some(i) == first;
                let rank = if incumbent {
                    ranks.iter().copied().fold(0., f64::max)
                } else {
                    ranks[i]
                };
                let value = Value::new(grade(rank) + denied)
                    .loss(exposed && rescue != Some(i))
                    .improved(u8::from(incumbent))
                    .immediate(grade(ranks[i]));
                self.propose(&mut plans, i, value, false);
            });
        }
        let mut add = |i: usize, utility: f64, delay: bool| {
            self.propose(
                &mut plans,
                i,
                Value::new(utility)
                    .loss(exposed && rescue != Some(i))
                    .immediate(grade(ranks[i])),
                delay,
            )
        };
        if let Some((i, hit, win)) = self.cover_repeated_access() {
            let loss = (self.view.runner.goal - self.view.runner.points).max(1) as f64;
            add(i, grade(ranks[i]) + hit + win * loss, false);
        }
        if let Some((i, net)) = self.use_tags_before_expiry() {
            // The debit includes loss to the Runner and income to the
            // Corp. The tag may disappear before the next turn.
            add(i, grade(ranks[i]) + net.min(16) as f64 / 8., false);
        }
        for (action, chance) in [
            self.corp_dig().map(|d| (d.action, d.probability)),
            self.draw_for_score(),
            self.speculative_hit(),
        ]
        .into_iter()
        .flatten()
        {
            add(action, grade(ranks[action]) + chance * goal as f64, false);
        }

        if let Some((i, points, _)) = delayed {
            add(i, 0.5 * points as f64, false);
        }
        if let Some((i, turn)) = self.finish_horizon() {
            add(i, goal as f64 / turn as f64 + grade(ranks[i]), false);
        }
        if let Some((i, current, gain)) = self.scoring_schedule() {
            add(i, grade(ranks[current]) + gain, false);
        }
        if let Some((i, denied)) = self.purge_plan() {
            add(i, denied * self.view.runner.goal as f64, false);
        }
        if let Some((i, burden)) = self.fund_terminal_tags() {
            add(i, grade(ranks[i]) + burden, false);
        }
        // A setup that needs another turn competes with other uses
        // of the same resources. Credit only the nearest plausible
        // score, not every duplicate agenda in hand.
        let staged = self.view.servers.iter().flat_map(|s| &s.root);
        let progress = |p: &Seen| {
            let points = printed(p).and_then(|f| f.points).unwrap_or_default();
            let turns = 1. + left(p).max(1) as f64 / 3.;
            (i64::from(points).min(goal) as f64 / turns).clamp(0., 1.)
        };
        let prospects = self
            .hand
            .iter()
            .chain(staged)
            .filter(agenda)
            .map(progress)
            .fold(0., f64::max);
        for i in [
            self.bank_for_successive_scores(),
            self.successive_remote(),
            self.repeated_advance(),
            advanced,
            self.glacier(),
            self.scoring_setup(),
            self.prepare_protected_placement(),
            self.protect_fast_score(),
            self.limited_install(),
            self.stage_grid(),
        ]
        .into_iter()
        .flatten()
        {
            let a = &actions[i];
            let target = self
                .hand
                .iter()
                .filter(agenda)
                .find(|p| Some(&p.uid) == a.card.as_ref());
            let mut payout = target.map_or(prospects, progress);
            if a.kind == OfferKind::Play
                && printed(a).is_some_and(|p| p.kind == Kind::Upgrade)
                && self
                    .remaining_corp_deck()
                    .is_some_and(|pool| pool.keys().any(|p| p.card().kind == Kind::Agenda))
            {
                payout = payout.max(0.5);
            }
            if combo::distributed(a)
                || a.kind == OfferKind::Advance && printed(a).is_some_and(|p| p.kind == Kind::Ice)
            {
                payout = payout.max(0.5);
            }
            add(i, (grade(ranks[i]) + payout).min(0.85), false);
        }
        if let Some((i, spare)) = self.develop_before_spending() {
            add(i, (grade(ranks[i]) + spare as f64 / 6.).min(0.9), false);
        }
        if let Some((i, stake)) = self.psi_cover() {
            add(i, grade(ranks[i]) + stake as f64 / 1000., false);
        }
        if let Some(i) = self.stage_start_threat() {
            // Clearing an independent new threat costs at least a run.
            add(i, grade(ranks[i]) + 1. / 4., false);
        }
        for (i, value) in [
            self.identity_line(),
            self.attrition_plan(),
            self.develop_net(),
            self.operation_search(),
        ]
        .into_iter()
        .flatten()
        {
            self.propose(
                &mut plans,
                i,
                value.loss(exposed && rescue != Some(i)),
                false,
            );
        }
        if score.is_none() && !exposed {
            self.price_setups(ranks, &mut plans);
        }
        let first = plans.best()?;
        if score.is_none()
            && !exposed
            && let Some(setup) = self
                .earn_before_first_counter(first)
                .or_else(|| self.draw_after_withdrawals(&actions[first]))
        {
            return Some(setup);
        }
        Some(first)
    }
}
