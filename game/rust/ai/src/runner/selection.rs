//! Turn searches nominate first steps. None may mutate the selected
//! intention or replace a choice after exposure and deadlines are priced.
use super::*;
use crate::{plans::Plans, runs::VisitGoal};

#[derive(Clone, Copy, Debug)]
pub(crate) struct RunnerChoice {
    pub index: usize,
    pub goal: Option<VisitGoal>,
    /// Index of a funded installation displaced by a spare draw.
    pub deferred: Option<usize>,
    /// Index into visible servers for an activation with a chosen destination.
    pub destination: Option<usize>,
}

#[derive(Clone, Copy)]
struct Line {
    choice: RunnerChoice,
    payoff: f64,
    finish: bool,
    improvements: u8,
    uses_bid: bool,
}

impl Line {
    fn start(index: usize, payoff: f64) -> Self {
        Self {
            choice: RunnerChoice {
                index,
                goal: None,
                deferred: None,
                destination: None,
            },
            payoff,
            finish: false,
            improvements: 0,
            uses_bid: true,
        }
    }

    fn with_step(mut self, index: usize) -> Self {
        self.choice.index = index;
        self
    }
}

#[derive(Clone, Copy)]
enum Objective {
    Remote,
    Central,
    Hq,
    Rd,
    RunAbility,
    Install,
    Cards,
    Income,
    Clear,
}

impl Seat<'_> {
    fn routine_install(&self, a: &Offer) -> bool {
        a.kind == OfferKind::Play
            && printed(a).is_some_and(|p| {
                matches!(p.kind, Kind::Program | Kind::Hardware | Kind::Resource)
                    && !self.needs_release(a, p)
            })
    }

    fn rebuild_objective(&self, a: &Offer) -> Option<Objective> {
        use Objective::{Cards, Clear, Income};
        match a.kind {
            OfferKind::RemoveTag => Some(Clear),
            OfferKind::Draw if self.available_draws(1) > 0 => Some(Cards),
            OfferKind::Credit => Some(Income),
            OfferKind::Ability if self.view.runner.tags > 0 && tags::relief(a).is_some() => {
                Some(Clear)
            }
            OfferKind::Ability if tags::change(a).is_some_and(|q| q.tags < 0 && q.cash > 0) => {
                Some(Income)
            }
            OfferKind::Play | OfferKind::Ability if a.ability_mode == Some("remove-tag") => {
                Some(Clear)
            }
            OfferKind::Play | OfferKind::Ability => {
                if let Some(e) = economy::Income::from_offer(self, a).or_else(|| self.paid_draw(a))
                {
                    if e.draw > 0 && self.view.runner.deck > 0 {
                        return Some(Cards);
                    }
                    return (e.credits > e.cost).then_some(Income);
                }
                self.step(a).filter(|s| s.income > 0).map(|_| Income)
            }
            _ => None,
        }
    }

    /// Keep different ways of improving the position until the *after*
    /// states have been priced. Two copies of the highest-ranked attack
    /// should not crowd out the income or installation it would preclude.
    fn ordinary_lines(&self, lines: &mut Vec<Line>, turns: &Precise, ordinary: usize) {
        let scores = &turns.cents;
        // Only completed route quotes enter here. A rejected quote has no
        // arrival; do not turn a refusal or an empty repeat into a cheap run.
        // Include distinct activations as well as their legal targets. The
        // most rewarding first breach may spend the only way past the next.
        for run in &turns.visits {
            let mut line = Line::start(run.action, run.cents as f64 / 100.);
            if self.view.offers[run.action].run_targets.len() > 1 {
                line.choice.destination = Some(run.destination);
            }
            lines.push(line);
        }
        use std::cmp::Reverse;
        let mut best = [None; Objective::Clear as usize + 1];
        for (i, a) in self.view.offers.iter().enumerate() {
            if scores[i] <= 0 || a.secondary || a.early_answer || a.play_warning {
                continue;
            }
            let group = match a.kind {
                OfferKind::Run if a.server.as_deref().is_some_and(|s| s.starts_with("remote")) => {
                    Objective::Remote
                }
                OfferKind::Run if self.opponent.is_some() && a.server.as_deref() == Some("hq") => {
                    Objective::Hq
                }
                OfferKind::Run if self.opponent.is_some() && a.server.as_deref() == Some("rd") => {
                    Objective::Rd
                }
                OfferKind::Run => Objective::Central,
                OfferKind::Play | OfferKind::Ability if runs::run_plan(a).is_some() => {
                    Objective::RunAbility
                }
                OfferKind::Play if self.routine_install(a) => {
                    // A coverage or width upgrade can have a weaker
                    // immediate bid than a one-shot payout. Reprice
                    // one physical copy of each quoted tool alongside it.
                    if a.id.is_some_and(|id| self.durable_option(id))
                        && !lines.iter().any(|line| {
                            let prior = &self.view.offers[line.choice.index];
                            prior.kind == OfferKind::Play && prior.id == a.id
                        })
                    {
                        lines.push(Line::start(i, scores[i] as f64 / 100.));
                    }
                    Objective::Install
                }
                OfferKind::Credit
                    if self.credits >= self.cash_reserve() && !self.exposed_to_response() =>
                {
                    continue;
                }
                _ => match self.rebuild_objective(a) {
                    Some(o) => o,
                    None => continue,
                },
            } as usize;
            // Preserve the seeded closed-list choice among tied targets.
            let key = (scores[i], i == ordinary, Reverse(i));
            best[group] = Some(best[group].map_or(key, |old| key.max(old)));
        }
        for (score, _, Reverse(i)) in best.into_iter().flatten() {
            if !lines.iter().any(|l| l.choice.index == i) {
                lines.push(Line::start(i, score as f64 / 100.));
            }
        }
    }

    pub(super) fn compare_runner_plans(
        &self,
        menu: &crate::Menu,
    ) -> Option<(RunnerChoice, Option<crate::intent::Parameter>)> {
        self.rank_runner_turn(menu, true)
    }

    pub(in crate::runner) fn rank_runner_turn(
        &self,
        menu: &crate::Menu,
        reorder: bool,
    ) -> Option<(RunnerChoice, Option<crate::intent::Parameter>)> {
        let ordinary = self.route_menu(menu)?;
        let scores = self.menu_scores(menu);
        let bid = |i: usize| scores[i] as f64 / 100.;
        let turns = menu.runner.precise.get()?;
        let mut lines = vec![Line::start(ordinary, bid(ordinary))];
        // A gated search which exposes only a first action has established
        // a preference over the ordinary bid, not over other searches.
        // Give those proposals the same starting value. Keep exact sequence
        // values when available, and distinguish known from contested wins.
        let floor = bid(ordinary);
        let mut nominate = |action: Option<usize>, estimate: f64, finish: bool| {
            if let Some(i) = action {
                let mut line = Line::start(i, bid(i).max(estimate));
                line.finish = finish;
                line.uses_bid = bid(i) >= estimate;
                line.improvements = 1;
                lines.push(line);
            }
        };
        // Revalidate the delayed purchase on the new menu. It can
        // compete with other installations or a basic refill as an
        // already funded plan. An event, activation or attack has
        // its own immediate payoff. Never lend it to the installation.
        let pending = self
            .memory
            .runs
            .deferred
            .as_deref()
            .filter(|uid| reorder && self.hand.iter().any(|p| p.uid == *uid))
            .and_then(|uid| {
                self.view.offers.iter().position(|a| {
                    a.card.as_deref() == Some(uid)
                        && !a.early_answer
                        && !a.secondary
                        && !a.play_warning
                        && self.routine_install(a)
                })
            })
            .filter(|&i| bid(i) > 0.);
        if let Some(i) = pending {
            let next = &self.view.offers[ordinary];
            let development = matches!(next.kind, OfferKind::Credit | OfferKind::Draw)
                || (self.routine_install(next)
                    && runs::run_plan(next).is_none()
                    && next.run_targets.is_empty());
            nominate(Some(i), if development { floor } else { bid(i) }, false);
        }
        for i in [
            self.exhaust_rd(),
            self.central_finish(),
            self.known_rd_finish(),
            self.install_pair().map(|p| p.action),
            self.program_for_steal().map(|p| p.0),
            self.finish_hand().map(|p| p.0),
        ] {
            nominate(i, floor, true);
        }
        if let Some((i, certain)) = self.finishing_run() {
            nominate(Some(i), floor, certain);
        }
        if let Some(d) = self.winning_dig() {
            nominate(Some(d.action), floor.max(48. * d.probability), false);
        }
        let prepared = self.prepare_breakers(menu);
        let mut attacks = preparation::Proposals::default();
        self.charge_passage(&mut attacks);
        if let Some((i, score)) =
            self.contest_line(prepared.as_ref().map(|p| p.score), menu, Some(&mut attacks))
        {
            nominate(Some(i), score as f64 / 100., false);
        }
        if let Some(p) = prepared {
            nominate(Some(p.action), p.score as f64 / 100., false);
        }
        // The probe already compares decline with the funded follow-up
        // after a rez. Preserve that quote when other plans compete.
        for p in self.rez_probes(menu) {
            nominate(Some(p.action), p.value / 100., false);
        }
        for i in [
            self.refill_for_turn_end(),
            self.refill_for_retry(),
            self.defend_net_reply(),
            self.clear_tags(),
            self.protect_against_score(),
            self.reply_income().map(|p| p.0),
            self.reserve_clicks(),
            self.rig_decision(),
            self.prepare_faceup_access(),
            self.agenda_host(),
            self.heap_preparation().map(|p| p.0.action),
            self.required_attack(menu),
            self.collect_income(),
            self.returning_upgrade(),
            self.inspect_before_run(),
            self.opening_trip(),
            self.sweep(),
            self.recover_stack().map(|p| p.action),
            self.develop_engine(),
            self.disrupt_grid(),
            self.plan_extra_access(menu),
            self.access_pair(),
            self.central_pressure(),
            self.denial_target(),
            self.restricted_remote(),
            self.bound_install().map(|p| p.action),
            self.triggered_benefit(),
            self.move_program(),
            self.central_pick(),
            self.drain_choice(),
            self.facedown_offer(),
            self.replay_pick(),
            self.economy_search(),
            self.draw_before_attack(menu),
            self.efficient_draw(ordinary),
            self.wider_breach(ordinary),
            self.fund_trash_run(&self.view.offers[ordinary]),
        ] {
            nominate(i, floor, false);
        }
        if self.opponent.is_some() && !lines.iter().any(|l| l.finish) {
            // Evaluate visits against the ordinary plan. An expiring
            // defense, preparation or other candidate still competes.
            if let Some(p) = self.visit_plan(ordinary) {
                let mut line = Line::start(p.index, floor.max(p.value));
                line.choice.goal = Some(p.goal);
                line.improvements = 1;
                line.uses_bid = p.index == ordinary && floor >= p.value;
                lines.push(line);
            }
            let len = lines.len();
            for n in 0..len {
                let parent = lines[n];
                let i = parent.choice.index;
                for first in [
                    self.breach_before_clear(i, scores),
                    self.contest_before_income(i),
                    self.prepare_known_steal(i),
                    self.draw_against_rez(i),
                    self.prepare_blind_steal(i),
                ]
                .into_iter()
                .flatten()
                {
                    // These quotes found a payoff the unprepared action
                    // would miss. The parent remains an alternative.
                    let mut line = Line::start(first, parent.payoff.max(bid(first)));
                    line.improvements = parent.improvements + 1;
                    line.uses_bid = bid(first) >= parent.payoff;
                    lines.push(line);
                }
            }
        }
        if !lines.iter().any(|l| l.finish) {
            self.ordinary_lines(&mut lines, turns, ordinary);
        }
        let discard = self.discard_purchase().and_then(|install| {
            self.view
                .offers
                .iter()
                .position(|a| a.kind == OfferKind::Draw && !a.early_answer)
                .map(|draw| (install, draw))
        });
        // Expand only equivalent ways of paying the first step. A
        // refund is tied to the original destination, never the menu's
        // highest-ranked destination on a different server.
        let destination = |i: usize| {
            let site = self.view.offers[i].server.as_deref()?;
            self.view.servers.iter().position(|s| s.id == site)
        };
        let earning_run = std::cell::OnceCell::new();
        for n in 0..lines.len() {
            let parent = lines[n];
            let i = parent.choice.index;
            let paid = self.opponent.is_some();
            let wage = paid && !parent.finish && self.view.offers[i].kind == OfferKind::Credit;
            if wage && let Some((first, target)) = *earning_run.get_or_init(|| self.earning_run()) {
                let mut line = parent.with_step(first);
                line.improvements += 1;
                line.uses_bid = false;
                line.choice.destination = destination(target);
                lines.push(line);
            }
            for first in [
                paid.then(|| self.refunded_run(i)).flatten(),
                paid.then(|| self.better_income(i)).flatten(),
                paid.then(|| self.withdraw_instead(i)).flatten(),
                wage.then(|| self.wage_withdrawal(i, true)).flatten(),
                self.substitute_draw(i),
                discard
                    .filter(|&(install, _)| install == i && !parent.finish)
                    .map(|(_, draw)| draw),
                (self.view.offers[i].kind == OfferKind::RemoveTag)
                    .then(|| self.refunded_clear())
                    .flatten(),
            ]
            .into_iter()
            .flatten()
            {
                let mut line = parent.with_step(first);
                line.improvements += 1;
                if self.view.offers[i].kind == OfferKind::Run {
                    line.choice.destination = destination(i);
                }
                lines.push(line);
            }
        }

        // Reprice only once per action and target. For identical first
        // steps retain the most valuable *voluntary* continuation.
        lines.sort_by(|a, b| {
            (a.choice.index, a.choice.destination)
                .cmp(&(b.choice.index, b.choice.destination))
                .then(b.finish.cmp(&a.finish))
                .then(b.payoff.total_cmp(&a.payoff))
                .then(b.improvements.cmp(&a.improvements))
                .then(b.choice.goal.is_some().cmp(&a.choice.goal.is_some()))
                .then(b.uses_bid.cmp(&a.uses_bid))
        });
        lines.dedup_by_key(|l| (l.choice.index, l.choice.destination));
        let mut plans = Plans::default();
        // Include each financed attack in the same comparison.
        for l in &lines {
            if !l.finish && l.uses_bid && l.choice.destination.is_none() {
                self.finance_install(l.choice.index, l.payoff, &mut attacks);
            }
        }
        for (slot, l) in lines.iter().enumerate() {
            let action = l.choice.index;
            let site = l
                .choice
                .destination
                .map(|i| self.view.servers[i].id.as_str());
            let visit = turns.visits.iter().find(|r| {
                r.action == action
                    && l.choice
                        .destination
                        .map_or(r.cents == scores[action], |d| d == r.destination)
            });
            let value = if let Some(r) = visit {
                self.arrival_value(
                    &self.view.offers[action],
                    &r.arrival,
                    crate::plans::Value::new(l.payoff),
                    l.uses_bid,
                    0,
                )
            } else {
                self.runner_forecast(action, l.payoff, site, l.uses_bid)
            }
            .improved(l.improvements)
            .win(
                l.finish
                    && site
                        .or(self.view.offers[l.choice.index].server.as_deref())
                        .is_none_or(|name| {
                            self.installation_finish(
                                self.server(name),
                                self.view.offers[l.choice.index].id,
                            ) != Some(false)
                        }),
            );
            let immediate = visit.map_or_else(|| bid(action), |r| r.cents as f64 / 100.);
            plans.add(slot, value.immediate(immediate));
        }
        // Setup lines are already priced at arrival, including the
        // resources committed to the attack and the surviving tools.
        for p in &attacks.0 {
            plans.add(
                lines.len() + p.first,
                p.value.improved(1).immediate(bid(p.first)),
            );
        }
        // The ordinary ranking can nominate an attack even when its
        // last payment gives up the only defense against a live reply.
        // Widen an exposed shortlist, including a sole nomination.
        // Repeating a cash click with an empty stack and ample funds
        // would just postpone the same risk every turn.
        if plans.all_exposed() {
            let bank = self.exposed_to_response()
                || self.credits < self.cash_reserve()
                || self.credit_for_play() > 0
                || self.defense_click(false).is_some();
            for (i, a) in self.view.offers.iter().enumerate() {
                if a.secondary
                    || a.early_answer
                    || a.play_warning
                    || lines.iter().any(|l| l.choice.index == i)
                {
                    continue;
                }
                let recovery = match self.rebuild_objective(a) {
                    Some(Objective::Income) => bank,
                    Some(Objective::Cards | Objective::Clear) => true,
                    _ => false,
                };
                if recovery {
                    let v = self.runner_forecast(i, bid(i), None, true);
                    plans.add(lines.len() + i, v.immediate(bid(i)));
                }
            }
        }
        let best = plans.best()?;
        if let Some(line) = lines.get(best) {
            // Only transpose the winning line, never a competing
            // nomination that happens to start with the same play.
            if reorder
                && pending != Some(line.choice.index)
                && line.uses_bid
                && !line.finish
                && line.choice.destination.is_none()
                && line.choice.goal.is_none()
                && let Some(draw) = self.draw_on_spare_click(line.choice.index)
            {
                let mut choice = Line::start(draw, bid(draw)).choice;
                let play = line.choice.index;
                if self.routine_install(&self.view.offers[play]) {
                    choice.deferred = Some(play);
                }
                return Some((choice, None));
            }
            return Some((line.choice, None));
        }
        let index = best - lines.len();
        let parameter = attacks
            .0
            .into_iter()
            .find(|p| p.first == index)
            .and_then(|p| p.parameter);
        Some((
            RunnerChoice {
                index,
                goal: None,
                deferred: None,
                destination: None,
            },
            parameter,
        ))
    }
}
