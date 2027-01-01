//! Compare setup clicks with running immediately. Only the
//! first action must be in the current menu. Replan after seeing its
//! actual outcome, including the identity of any card drawn.
mod activation;
mod discovery;
mod refill;

/// Ordinary cost of preparing a run, in hundredths of the action bid.
pub(super) const SETUP_CLICK: i64 = 95;

use super::*;
use crate::intent::Parameter;
use trace7_rules::{
    cards::{Run, Target, ai::Setup},
    observation::Interaction,
};

#[derive(Clone, Copy, Default)]
pub(super) struct Step<'a> {
    pub income: i64,
    pub draw: i64,
    pub used: Option<&'a Seen>,
    pub install: Option<&'a Seen>,
    pub charge: Option<crate::accounts::InstallCharge>,
    pub drains_source: bool,
}

impl Step<'_> {
    pub(super) fn consumes(self, card: &Seen) -> bool {
        self.used
            .into_iter()
            .chain(self.install)
            .any(|p| std::ptr::eq(p, card) || !p.uid.is_empty() && p.uid == card.uid)
    }

    fn inert(self) -> Self {
        // Spend the same click and event. Remove the benefit being
        // tested: the new breaker, or the funds from a withdrawal.
        Self {
            income: if self.install.is_some() {
                self.income
            } else {
                0
            },
            install: None,
            ..self
        }
    }

    fn same_setup(&self, other: &Self) -> bool {
        self.income == other.income
            && self.charge == other.charge
            && self.draw == other.draw
            && self.drains_source == other.drains_source
            && self.used.map(std::ptr::from_ref) == other.used.map(std::ptr::from_ref)
            && self.install.map(std::ptr::from_ref) == other.install.map(std::ptr::from_ref)
    }
}

fn passage_tool(d: &Definition) -> bool {
    d.breaker.is_some()
        || d.bypass.is_some()
        || allocation::grant_fee(d).is_some()
        || disrupt::removes_ice(d)
        || reduction(d).is_some()
        || directives::sacrifice(d)
}

/// A repeatable bypass pays on one specific ice.
fn markable(d: &Definition) -> bool {
    use trace7_rules::cards::ice::{BypassCost, BypassTarget};
    d.bypass.is_some_and(|b| {
        matches!(
            b.target,
            BypassTarget::ChosenIce | BypassTarget::HostExcept(_)
        ) && matches!(b.cost, BypassCost::PerSubroutine(_))
    })
}

fn enhanced_attack(plan: &Run) -> bool {
    plan.extra_access != Access::None || plan.credits > 0 || plan.gain_after_success > 0
}

/// Events worth spending after a setup click. A location the card
/// cannot attack or a priority event needing the first click cannot
/// pay for a forecasted purchase.
fn followup(id: PrintId, site: &Server) -> Option<&'static Run> {
    let d = definition(id)?;
    let plan = d.play_runs().standalone()?;
    if d.has_play_restrictions()
        || !d.pay_extra.is_empty()
        || d.extra_play_clicks > 0
        || id.card().has_subtype("priority")
    {
        return None;
    }
    let legal = match plan.target {
        Target::Any => true,
        Target::Remote => site.id.starts_with("remote"),
        Target::Protected => !site.ice.is_empty(),
        Target::WithUnrezzedIce => site.ice.iter().any(|p| !p.rezzed),
        t => crate::runs::attacks(t, &site.id),
    };
    legal.then_some(plan)
}

/// Retain the best complete continuation per legal first step. The
/// canonical menu index breaks a tie regardless of search order.
#[derive(Default)]
pub(super) struct Proposals(pub Vec<Proposal>);

pub(super) struct Proposal {
    pub first: usize,
    pub value: crate::plans::Value,
    /// Only the nested choice on the installed copy is committed.
    pub parameter: Option<Parameter>,
}

impl Proposals {
    pub(super) fn retain(&mut self, proposal: Proposal) {
        if let Some(prior) = self.0.iter_mut().find(|p| p.first == proposal.first) {
            if (proposal.value, &proposal.parameter) > (prior.value, &prior.parameter) {
                *prior = proposal;
            }
            return;
        }
        self.0.push(proposal);
        if self.0.len() > 8 {
            let (ix, _) = self
                .0
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| (p.value, std::cmp::Reverse(p.first)))
                .unwrap();
            self.0.swap_remove(ix);
        }
    }
}

struct SetupLine<'a> {
    payout: Option<(usize, i64)>,
    first: usize,
    clicks: i64,
    tax: i64,
    step: Step<'a>,
}

impl Seat<'_> {
    /// If the next two bids are income and a basic draw, drawing first
    /// retains the payout on a miss. On a hit the saved click can pay
    /// for a contest this turn. The stack supplies possibilities only.
    fn draw_before_income(&self, menu: &crate::Menu) -> Option<usize> {
        let r = &self.view.runner;
        if self.opponent.is_none()
            || self.clicks < 3
            || r.deck == 0
            || self.hand.len() as i64 >= r.limit
        {
            return None;
        }
        let offers = &self.view.offers;
        let flexible = |a: &Offer| {
            a.kind == OfferKind::Ability
                && a.direct_ability().is_some_and(|b| {
                    b.cost == Cost::Click(1)
                        && b.requirement.is_none()
                        && matches!(
                            b.effects(),
                            [Effect::Gain(_) | Effect::Runner(RunnerEffect::CashInVirus(_))]
                        )
                })
        };
        if !offers.iter().any(flexible) {
            return None;
        }
        let scores = self.menu_scores(menu);
        let draw = offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.early_answer)?;
        let floor = *scores.iter().max()?;
        if floor <= scores[draw]
            || offers
                .iter()
                .zip(scores)
                .any(|(a, &bid)| bid > scores[draw] && !flexible(a))
        {
            return None;
        }
        let stack = self.remaining_stack()?;
        for a in offers
            .iter()
            .filter(|a| a.kind == OfferKind::Run && !a.early_answer)
        {
            let Some(site) = a.server.as_deref().map(|s| self.server(s)) else {
                continue;
            };
            if !site.root_contents().any(|p| p.counters.advancement > 0)
                || !self.has_setup_target(site)
                || !site.ice.iter().any(|p| p.rezzed)
            {
                continue;
            }
            let step = Step {
                draw: self.basic_cards(1),
                ..Step::default()
            };
            if self.prepared_route(site, cost(a), 2, step) >= floor {
                continue;
            }
            for (&id, &n) in &stack {
                let Some((price, spent)) =
                    self.install_price(id, InstallFrom::Standard(0), None, None)
                else {
                    continue;
                };
                if n == 0
                    || self.installed(id.name())
                    || price > self.credits
                    || self.new_install(id).space() < 0
                    || !definition(id).is_some_and(|d| {
                        passage_tool(d) && d.pay_extra.is_empty() && !d.has_play_restrictions()
                    })
                {
                    continue;
                }
                let tool = Seen {
                    id: Some(id),
                    ..Default::default()
                };
                let line = Step {
                    install: Some(&tool),
                    charge: Some(crate::accounts::InstallCharge {
                        print: id,
                        due: price + spent.total(),
                    }),
                    income: -price,
                    ..step
                };
                if self.prepared_route(site, cost(a), 3, line) > floor {
                    return Some(draw);
                }
            }
        }
        None
    }

    /// Specialized cover or discovery before a run. Flexible ordinary
    /// plays are paired with their own refill after pricing the play.
    pub(super) fn draw_before_attack(&self, menu: &crate::Menu) -> Option<usize> {
        if let Some(draw) = self.draw_before_income(menu) {
            return Some(draw);
        }
        let r = &self.view.runner;
        // A paid entry or unbroken row may consume a cover card before
        // the breach. Budget for the combined hit even without a list.
        if self.opponent.is_none()
            && r.deck > 0
            && r.tags == 0
            && self.clicks > 1
            && (self.hand.len() as i64) < r.limit
            && self.view.servers.iter().any(|site| {
                let need = self.ambush_buffer(site);
                if need == 0
                    || need > r.limit
                    || !site.root_contents().any(|p| p.counters.advancement > 0)
                {
                    return false;
                }
                let spent: i64 = site
                    .ice
                    .iter()
                    .filter(|guard| guard.rezzed && self.row_price(guard).is_none())
                    .map(|guard| self.unbroken_damage(guard))
                    .sum();
                spent > 0 && (self.hand.len() as i64) < need + spent
            })
        {
            return self
                .view
                .offers
                .iter()
                .position(|a| a.kind == OfferKind::Draw && !a.early_answer);
        }
        if self.opponent.is_none()
            || self.clicks < 2
            || self.hand.len() > 2
            || self.hand.len() as i64 >= r.limit
            || r.deck <= 0
            || r.tags > 0
        {
            return None;
        }
        let offers = &self.view.offers;
        let draw = offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.early_answer)?;
        // Sequence the action that would win the menu. The generic rank
        // of a run ability need not include its actual breach value.
        let scores = self.menu_scores(menu);
        let best = (0..scores.len()).rev().max_by_key(|&i| scores[i])?;
        let score = scores[best] / 10;
        let best = &offers[best];
        if best.kind == OfferKind::Run {
            // One run, even with several destinations, still leaves the
            // remaining clicks free. Draw now when the attack can wait.
            return self
                .can_draw_before_run(best, score, self.menu_ranks(menu))
                .then_some(draw);
        }
        None
    }

    fn can_draw_before_run(&self, best: &Offer, score: i64, ranks: &[i64]) -> bool {
        let Some(list) = self.opponent else {
            return false;
        };
        let Some(site) = best.server.as_deref() else {
            return false;
        };
        let runner = &self.view.runner;
        let remote = !matches!(site, "rd" | "hq" | "archives");
        if score >= 70
            // Drawing may consume two clicks if the new card is played.
            // Preserve both legs of a charge-and-breach sequence.
            || site == "hq" && self.loads_rd()
            || matches!(site, "rd" | "hq") && self.stored_access(site == "rd") > 0
            || (remote && self.clicks < 3)
            || !self.memory.runs.successful()
                && self
                    .runner_texts()
                    .any(|id| {
                        use trace7_rules::cards::{Event, effects};
                        effects(id, Event::FirstSuccessfulRun)
                            .any(|e| matches!(e, Effect::Draw(n) if n > 0))
                    })
            || self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.counters.advancement > 0 && p.id.is_none() && self.may_hold_agenda(p))
            || list.keys().any(|&id| {
                id.card().kind == Kind::Agenda
                    && definition(id).is_some_and(|d| i64::from(d.steal_clicks) >= self.clicks - 1)
                    && self.memory.knowledge.copies(self.opponent, id) > 0
                    && crate::prizes::prize(id, false).is_some_and(|n| near_win(runner, n as i64))
            })
        {
            return false;
        }
        // Count each affordable, independent commitment only once. A
        // second run or an event that draws new options is not one.
        let mut slots = best.click_cost.max(1);
        let mut cash = self.credits - cost(best);
        let mut seen = Vec::new();
        for (a, &rank) in self.view.offers.iter().zip(ranks) {
            if !matches!(a.kind, OfferKind::Play | OfferKind::Ability)
                || action_clicks(a) == 0
                || !a.run_targets.is_empty()
                || cost(a) > cash
                || rank < 43
            {
                continue;
            }
            let Some(id) = a.id else {
                continue;
            };
            if seen.contains(&id) || id.card().has_subtype("priority") {
                continue;
            }
            let payout = economy::Income::from_offer(self, a);
            if payout.as_ref().is_some_and(|e| e.draw > 0) {
                continue;
            }
            seen.push(id);
            slots += action_clicks(a);
            if slots >= self.clicks {
                return false;
            }
            cash += payout.map_or(0, |e| e.credits) - cost(a);
        }
        true
    }

    /// Damage that an unseen asset could deal. Never inspect the print of
    /// an unknown card. Use the authorized list or observed deck evidence.
    pub(crate) fn ambush_buffer(&self, site: &Server) -> i64 {
        self.ambush_buffer_at(site, self.view.corp.credits)
    }

    pub(super) fn ambush_buffer_at(&self, site: &Server, bank: i64) -> i64 {
        if matches!(site.id.as_str(), "hq" | "rd" | "archives") {
            return 0;
        }
        let knowledge = &self.memory.knowledge;
        let v = self.view;
        let Some(placed) = self.hidden_prize_counters(site) else {
            return 0;
        };
        // Waiting for a draw is not an option on an empty stack with an
        // immediate scoring threat. Explicitly seen assets are priced apart.
        if v.runner.deck == 0 && placed > 0 && v.corp.points + 2 >= v.corp.goal {
            return 0;
        }
        if let Some(list) = self.opponent {
            let identity_damage = crate::tolls::retaliation(v.corp.active_identity, 0);
            let taxes = self.steal_taxes(site);
            // A remote has only one asset/agenda slot. Treat advancement
            // as evidence about that slot unless an upgrade could hold
            // the counters instead, or a visible operation could have
            // installed a nonadvanceable trap with those counters.
            let advanced_content = placed > 0
                && !v
                    .corp
                    .discard
                    .iter()
                    .any(|p| self.locked_counters(p) == Some(placed))
                && !(site
                    .root_contents()
                    .any(|p| p.counters.advancement == 0 && self.unknown_prize(p))
                    && list.keys().any(|&id| {
                        id.card().kind == Kind::Upgrade
                            && definition(id).is_some_and(|d| d.advanceable)
                            && knowledge.copies(Some(list), id) > 0
                    }));
            return list
                .keys()
                .copied()
                .filter(|id| matches!(id.card().kind, Kind::Asset | Kind::Agenda))
                .filter(|id| knowledge.copies(Some(list), *id) > 0)
                .filter_map(|id| {
                    if id.card().kind == Kind::Agenda
                        && !near_win(
                            &v.runner,
                            taxes.steal_points(id, AccessSite::Installed, false),
                        )
                    {
                        let copies = v.corp.scored.iter().filter(|p| p.id == Some(id)).count();
                        return Some(
                            (crate::tolls::retaliation(Some(id), copies) + identity_damage) as i64,
                        );
                    }
                    if id.card().kind != Kind::Asset {
                        return None;
                    }
                    let d = definition(id)?;
                    if advanced_content && !d.advanceable {
                        return None;
                    }
                    d.ambush(AccessSite::Installed)?
                        .affordable_damage(bank, placed)
                })
                .max()
                .unwrap_or(0);
        }
        // Without an open registration the fallback is a strategic prior.
        // The damage still comes from the actual printed access instruction.
        let Ok(trap) = trace7_rules::id("urtica_cipher") else {
            return 0;
        };
        let supported = v
            .corp
            .identity
            .is_none_or(|id| id.card().faction == trap.card().faction)
            || knowledge.threat(None, trap.name(), false)
            || v.corp.discard.iter().any(|p| p.id == Some(trap));
        if supported {
            self.single_access_damage(trap, AccessSite::Installed, placed)
        } else {
            0
        }
    }

    pub(crate) fn ambush_shortfall(&self, site: &Server, grip: i64) -> bool {
        // Discard limits matter when planning draws. At access it is the
        // actual cover that counts, even for a hit too big to prepare for.
        grip < self.ambush_buffer(site)
    }

    pub(crate) fn avoid_unlisted_ambush(&self, site: &Server, grip: i64) -> bool {
        // With an empty stack the draw incentive no longer applies. Keep
        // respecting advanced threats supported by faction or sightings.
        let v = self.view;
        self.opponent.is_none()
            && self.level == ARCHITECT
            && (self.practice
                || (v.runner.deck == 0
                    && v.mission.is_none()
                    && v.heist.is_none()
                    && self.hidden_prize_counters(site).is_some_and(|n| n > 0)))
            && self.ambush_shortfall(site, grip)
    }

    // Immediate scoring threats can beat a longer-term plan, but not
    // the winning run selected before this pass. Only compare real moves.
    #[cfg(test)]
    pub(super) fn contest_server(&self, planned: Option<i64>, menu: &crate::Menu) -> Option<usize> {
        self.contest_line(planned, menu, None).map(|(i, _)| i)
    }

    pub(super) fn contest_line(
        &self,
        planned: Option<i64>,
        menu: &crate::Menu,
        proposals: Option<&mut Proposals>,
    ) -> Option<(usize, i64)> {
        // A visible guard and a possible subtype grant need no deck read.
        if self.opponent.is_none()
            && !self
                .hand
                .iter()
                .filter_map(rules)
                .any(|d| allocation::grant_fee(d).is_some())
            || !self.can_prepare_attack()
            || !self.view.servers.iter().any(|s| self.has_setup_target(s))
                && !self.hand.iter().filter_map(rules).any(|d| {
                    d.play_runs()
                        .standalone()
                        .is_some_and(|p| matches!(p.extra_access, Access::Extra(1..)))
                })
        {
            return None;
        }
        let score = planned.unwrap_or_else(|| {
            self.menu_ranks(menu)
                .iter()
                .max()
                .copied()
                .unwrap_or_default()
                * 10
        });
        self.prepare_route(score, proposals)
    }

    /// The live price already includes all discounts and opposing
    /// surcharges. Only dedicated install money reduces its pool
    /// debit without also promising those credits to the approach.
    pub(super) fn install_debit(&self, a: &Offer, id: PrintId) -> i64 {
        self.install_payment(id, cost(a), None).0
    }

    /// A grip install already quotes the exact memory requirement,
    /// including waivers and restricted pools. A hypothetical program
    /// uses the same allocation over the surviving rig.
    pub(super) fn needs_release(&self, a: &Offer, print: &Card) -> bool {
        if a.kind == OfferKind::Play && a.card.is_some() {
            return matches!(a.interaction, Some(Interaction::ReleaseProgram(_)));
        }
        a.id.or_else(|| trace7_rules::id(&print.id).ok())
            .is_none_or(|id| self.visible_install(id, a.card.as_deref()).space() < 0)
    }

    pub(super) fn step(&self, a: &Offer) -> Option<Step<'_>> {
        self.setup_step(a, false)
    }

    // A cheap installation can enable a known steal without helping
    // against ice. Never infer the target from a hidden root.
    fn pays_known_sacrifice(&self, payment: &Seen, kind: Kind) -> bool {
        matches!(kind, Kind::Program | Kind::Hardware | Kind::Resource)
            && self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| {
                    !p.suppressed
                        && p.print()
                            .or_else(|| self.memory.knowledge.known_root(&p.uid))
                            .and_then(definition)
                            .is_some_and(|d| {
                                self.steal_accepts(d, payment) && self.steal_rig_shortfall(d) == 1
                            })
                })
    }

    fn setup_step(&self, a: &Offer, allow_swap: bool) -> Option<Step<'_>> {
        if a.early_answer || a.secondary || a.play_warning || a.click_cost > 1 {
            return None;
        }
        let mut step = Step::default();
        match a.kind {
            OfferKind::Credit => step.income = 1,
            OfferKind::Draw if self.view.runner.deck > 0 => step.draw = 1,
            OfferKind::Ability => {
                let p = self.rig().find(|p| a.card.as_deref() == Some(&p.uid))?;
                // This short setup quotes only cash. The full first
                // action forecast handles a voluntary tag and purchase.
                if tags::change(a).is_some_and(|q| q.tags < 0) {
                    return None;
                }
                let ability = a.direct_ability()?;
                if let Some(rate) = crate::income::virus_sale_rate(ability) {
                    // Use only this program’s own counters.
                    step.income = rate * p.counters.virus - cost(a);
                    step.drains_source = true;
                    return (step.income > 0).then_some(step);
                }
                let payout = ability.payout?;
                let gain = payout.amount(p.counters.credit);
                step.drains_source =
                    matches!(payout, Payout::FromCounters(_)) && gain == p.counters.credit;
                step.income = gain - cost(a);
            }
            OfferKind::Play => {
                let p = self
                    .hand
                    .iter()
                    .find(|p| a.card.as_deref() == Some(&p.uid))?;
                let d = rules(p)?;
                let print = printed(p)?;
                // A route cannot depend on both a new breaker and a
                // sacrificed program, or a card lost to a damage cost.
                if !d.pay_extra.is_empty() {
                    return None;
                }
                step.income = -cost(a);
                if d.breaker.is_some()
                    || directives::sacrifice(d)
                    || self.level == ARCHITECT
                        && (disrupt::removes_ice(d)
                            || reduction(d).is_some()
                            || allocation::grant_fee(d).is_some())
                    || d.bypass.is_some_and(|b| {
                        matches!(
                            b.cost,
                            trace7_rules::cards::ice::BypassCost::Alternatives(_)
                        )
                    })
                    || self.opponent.is_some() && markable(d)
                    || self.opponent.is_some() && d.program_search_fee().is_some()
                    || p.id.and_then(|id| self.declaration(id)).is_some()
                    || self.level == ARCHITECT && self.pays_known_sacrifice(p, print.kind)
                {
                    // A fresh copy may restore counters spent on an
                    // earlier attack. Admit it to the route comparison,
                    // without assigning value to a redundant install.
                    if self.installed(&print.id)
                        && !(self.level == ARCHITECT
                            && !print.unique
                            && allocation::grant_fee(d).is_some())
                        && !p.id.is_some_and(|id| self.refills_breaker(id, d))
                        || !allow_swap && self.needs_release(a, print)
                    {
                        return None;
                    }
                    let print = p.print()?;
                    step.income = -self.install_debit(a, print);
                    step.charge = Some(crate::accounts::InstallCharge {
                        print,
                        due: cost(a),
                    });
                    step.install = Some(p);
                } else if let [Effect::Gain(n)] = d.play {
                    step.used = Some(p);
                    step.income += i64::from(*n);
                } else {
                    return None;
                }
            }
            _ => return None,
        }
        Some(step)
    }

    // Price each setup once for every destination. Taking a credit and
    // drawing, for example, reach the same setup in either order. Preserve
    // the first move on ties and keep distinct physical cards separate.
    fn run_setups(&self) -> Vec<SetupLine<'_>> {
        let offers = &self.view.offers;
        let two = self.level == ARCHITECT && self.clicks > 2;
        let draw = offers
            .iter()
            .position(|p| p.kind == OfferKind::Draw && !p.early_answer);
        let can_bank = offers
            .iter()
            .any(|p| p.kind == OfferKind::Credit && !p.early_answer);
        let one_draw = self.available_draws(1);
        let two_draws = if two && draw.is_some() {
            self.available_draws(2)
        } else {
            0
        };
        let mut lines = Vec::<SetupLine>::new();
        for (i, action) in offers.iter().enumerate() {
            let Some(step) = self.step(action) else {
                continue;
            };
            // Funds available before launch preserve the last click. Keep
            // one withdrawal and the complete balance as separate attacks.
            if let Some(payout) = self.power_income_terms(action) {
                let uses = payout.uses;
                for count in [Some(1), (uses > 1).then_some(uses)].into_iter().flatten() {
                    for bank in 0..=i64::from(can_bank && self.clicks > 1) {
                        lines.push(SetupLine {
                            first: i,
                            payout: Some((i, count)),
                            clicks: 1 + bank,
                            tax: SETUP_CLICK * bank,
                            step: Step {
                                income: payout.gain * count + bank,
                                ..step
                            },
                        });
                    }
                }
                continue;
            }
            if action_clicks(action) != 1 {
                continue;
            }
            let payout = investment::limited_payout(action).then_some((i, 1));
            let tax = if step.income > 1 { 55 } else { SETUP_CLICK };
            let mut add = |first, extra: bool, income, draw| {
                let step = Step {
                    income,
                    draw,
                    ..step
                };
                let clicks = 2 + i64::from(extra);
                let tax = tax + if extra { 100 } else { 0 };
                if !lines.iter().any(|prior| {
                    prior.clicks == clicks
                        && prior.payout == payout
                        && prior.tax <= tax
                        && prior.step.same_setup(&step)
                }) {
                    lines.push(SetupLine {
                        payout,
                        first,
                        clicks,
                        tax,
                        step,
                    });
                }
            };
            // step() quotes a single action. Only a basic draw adds cards.
            let (drawn, after_draw) = if step.draw > 0 {
                (one_draw, two_draws)
            } else {
                (0, one_draw)
            };
            add(i, false, step.income, drawn);
            if two {
                // A second setup click cannot fund the preceding install.
                if can_bank {
                    add(i, true, step.income + 1, drawn);
                }
                // A second click can repeat an unrestricted income ability.
                // Do not count a different mode, a one-shot or a limited use twice.
                if step.income > 1
                    && cost(action) == 0
                    && action.kind == OfferKind::Ability
                    && action
                        .direct_ability()
                        .and_then(crate::income::repeatable_gain)
                        == Some(step.income)
                    && self.credits + 2 * step.income <= i64::from(i16::MAX)
                {
                    add(i, true, 2 * step.income, drawn);
                }
                if let Some(first) = draw
                    && after_draw != drawn
                {
                    add(first, true, step.income, after_draw);
                }
            }
        }
        // An unaffordable breaker has no live install offer. Look one
        // install beyond the income lines, then recheck the live menu
        // after earning the credits.
        if two && self.opponent.is_some() {
            let incomes = lines.len();
            for tool in self.tools_with(List::new()) {
                let Some(index) = tool.held.filter(|_| tool.price > self.credits) else {
                    continue;
                };
                for j in 0..incomes {
                    let prior = &lines[j];
                    if prior.clicks >= self.clicks
                        || prior.step.install.is_some()
                        || self.credits + prior.step.income < tool.price
                    {
                        continue;
                    }
                    lines.push(SetupLine {
                        payout: prior.payout,
                        first: prior.first,
                        clicks: prior.clicks + 1,
                        tax: prior.tax + SETUP_CLICK,
                        step: Step {
                            income: prior.step.income - tool.price,
                            charge: Some(crate::accounts::InstallCharge {
                                print: tool.id,
                                due: tool.price + tool.committed.total(),
                            }),
                            install: Some(&self.hand[index]),
                            ..prior.step
                        },
                    });
                }
            }
        }
        lines
    }

    fn can_prepare_attack(&self) -> bool {
        self.clicks >= 2
            || self.clicks == 1
                && self
                    .view
                    .offers
                    .iter()
                    .any(|a| self.power_income_terms(a).is_some())
    }

    fn has_setup_target(&self, site: &Server) -> bool {
        match site.id.as_str() {
            "hq" | "rd" => {
                self.opponent.is_some()
                    && self.hand.iter().filter_map(rules).any(passage_tool)
                    && (site
                        .ice
                        .iter()
                        .any(|p| p.print().is_some() && self.ice_threat(p) > 0)
                        || self.level == ARCHITECT
                            && site.ice.len() == 1
                            && site.ice[0].print().is_none()
                            && self.hand.iter().filter_map(Visible::print).any(|id| {
                                followup(id, site).is_some_and(|plan| {
                                    enhanced_attack(plan)
                                        || self.opening_run_funding(id)
                                            && self.hand.iter().filter_map(rules).any(markable)
                                })
                            }))
            }
            "archives" => false,
            _ => site.root_contents().any(|p| self.may_hold_agenda(p)),
        }
    }

    /// A launch can be legal even while the last break is still
    /// unaffordable. Nominate a withdrawal only for a priced, wider
    /// central attack. The actual prepared route verifies its value.
    fn funding_gap(&self, site: &Server, fee: i64) -> Option<i64> {
        let mut prices = self
            .hand
            .iter()
            .filter_map(Visible::print)
            .filter_map(|id| {
                let plan = followup(id, site)?;
                let fee = i64::from(id.card().cost.unwrap_or_default());
                matches!(plan.extra_access, Access::Extra(1..))
                    .then_some((self.event_payment(id, fee).pool, i64::from(plan.credits)))
            })
            .peekable();
        prices.peek()?;
        let reserve = self.return_crossing(site)?.credits - self.view.corp.bad_pub;
        prices
            .map(|(launch, grant)| fee + launch + (reserve - grant).max(0) - self.credits)
            .filter(|&gap| gap > 0)
            .min()
    }

    pub(super) fn prepare_run(&self, score: i64) -> Option<usize> {
        self.prepare_route(score, None).map(|(i, _)| i)
    }

    fn prepare_route(
        &self,
        mut score: i64,
        mut proposals: Option<&mut Proposals>,
    ) -> Option<(usize, i64)> {
        if self.level == APPRENTICE || !self.can_prepare_attack() || self.view.phase != "action" {
            return None;
        }
        let mut best = None;
        let mut threats = Vec::new();
        let mut setups = None;
        for a in &self.view.offers {
            let Some(name) = a
                .server
                .as_deref()
                .filter(|_| a.kind == OfferKind::Run && !a.early_answer)
            else {
                continue;
            };
            let site = self.server(name);
            let central = matches!(name, "hq" | "rd");
            let gap = (central && self.opponent.is_some())
                .then(|| self.funding_gap(site, cost(a)))
                .flatten();
            if gap.is_none() && !self.has_setup_target(site) {
                continue;
            }
            if !central
                && self.clicks >= 3
                && self.opponent.is_some()
                && self.remote_forecast(site).is_some_and(|f| f.urgent)
            {
                threats.push((site, cost(a)));
            }
            let fee = cost(a);
            let lines = setups.get_or_insert_with(|| self.run_setups());
            for line in lines.iter() {
                // A central setup must add coverage or fund a wider
                // attack through known ice. Preserve its actual budget.
                let funded = line.step.install.is_none()
                    && line.step.draw == 0
                    && gap.is_some_and(|need| line.step.income >= need);
                if central
                    && !funded
                    && !line.step.install.and_then(rules).is_some_and(passage_tool)
                {
                    continue;
                }
                // With one unknown guard, compare immediate passage
                // installs before risking a valuable event. The event
                // forecast prices breaks and bypasses against the listed ice.
                // Keep longer searches for concrete, observed threats.
                if central
                    && !funded
                    && site.ice.iter().all(|p| p.print().is_none())
                    && (line.clicks != 2
                        || line
                            .step
                            .install
                            .and_then(rules)
                            .is_none_or(|d| d.breaker.is_none() && !markable(d)))
                {
                    continue;
                }
                // The quoted basic action and a held event can face
                // different initiation costs after the same setup.
                let clicks = line.clicks;
                if clicks > self.clicks {
                    continue;
                }
                if let Some(candidates) = proposals.as_deref_mut() {
                    self.price_prepared(site, fee, clicks, line.step, Some((candidates, line, a)));
                    continue;
                }
                let value = self.prepared_route(site, fee, clicks, line.step) - line.tax;
                if value > score {
                    if central {
                        // Charge the same clicks and credits in both forecasts.
                        // The purchase itself must improve this attack.
                        let inert = line.step.inert();
                        if value + line.tax <= self.prepared_route(site, fee, clicks, inert) {
                            continue;
                        }
                    }
                    score = value;
                    best = Some(line.first);
                }
            }
        }
        for (i, a) in self.view.offers.iter().enumerate() {
            if let Some((value, _)) = self.attack_replacement(a)
                && value > score
            {
                best = Some(i);
                score = value;
            }
        }
        self.discover_remote(&threats, score)
            .or(best.map(|i| (i, score)))
    }

    // Price the *remaining* rig on each legal single-program release. A
    // winning steal or a possible winning score warrants spending a tool
    // we might still need later. The costed path must improve on keeping it.
    pub(crate) fn attack_replacement<'a>(&self, a: &'a Offer) -> Option<(i64, &'a str)> {
        let Interaction::ReleaseProgram(choices) = a.interaction.as_ref()? else {
            return None;
        };
        if a.kind != OfferKind::Play
            || self.clicks < 2
            || self.level == APPRENTICE
            || self.view.phase != "action"
        {
            return None;
        }
        let step = self.setup_step(a, true)?;
        let incoming = rules(step.install?)?;
        if incoming.breaker.is_none() && incoming.bypass.is_none() {
            return None;
        }
        let inert = Step {
            install: None,
            ..step
        };
        let mut best = None;
        for run in self
            .view
            .offers
            .iter()
            .filter(|o| o.kind == OfferKind::Run && !o.early_answer)
        {
            let Some(name) = run.server.as_deref() else {
                continue;
            };
            let site = self.server(name);
            let central = matches!(name, "hq" | "rd");
            if central {
                let Some(b) = incoming.breaker else { continue };
                if self.level != ARCHITECT
                    || self.opponent.is_none()
                    || b.trash_after_run()
                    || !site.ice.iter().any(|p| {
                        p.rezzed && matches_class(p, b.class) && self.row_price(p).is_none()
                    })
                {
                    continue;
                }
            } else if name == "archives"
                || site.ice.is_empty()
                || !site.ice.iter().all(|p| p.rezzed)
                || !self.visible_win(site)
                    && self
                        .remote_forecast(site)
                        .is_none_or(|f| f.window.wins <= 0.)
            {
                continue;
            }
            let fee = cost(run);
            let baseline = self.prepared_route(site, fee, 2, inert);
            for uid in choices {
                let Some(old) = self.rig().find(|p| p.uid == *uid) else {
                    continue;
                };
                let retired = Seat {
                    retired: Some(old),
                    estimates: Default::default(),
                    new_server: Server::default(),
                    ..*self
                };
                // Release precedes payment. A departed sponsor cannot
                // cover any part of the new program's installation.
                let charge = retired.grip_install(a.id?).charge(0, false)?;
                let (pool, paid) = retired.install_payment(charge.print, charge.due, None);
                let step = Step {
                    income: -pool,
                    charge: Some(charge),
                    ..step
                };
                if pool > self.credits {
                    continue;
                }
                // A blind central alone cannot justify sacrificing useful
                // coverage. Allow exhausted tools and redundant breakers.
                // With an empty stack and two funded crossings, a
                // repeatable income source can also yield its memory.
                let funded = central
                    && self.view.runner.deck == 0
                    && old.hosted.is_empty()
                    && old.stored_count == 0
                    && old.id.is_some_and(development::repeatable)
                    && retired
                        .funded_coverage(
                            retired.grip_install(a.id?).retiring(Some(old)),
                            self.credits + step.income - fee * 2,
                            Some(name),
                            &paid,
                        )
                        .is_some();
                if central
                    && !funded
                    && !self.replaceable_program(uid)
                    && !(old.hosted.is_empty()
                        && old.stored_count == 0
                        && rules(old).and_then(|d| d.breaker).is_some_and(|b| {
                            retired
                                .rig()
                                .filter_map(|p| p.live_text())
                                .any(|d| d.breaker.is_some_and(|other| other.class == b.class))
                        }))
                {
                    continue;
                }
                if central
                    && self.layers().any(|p| {
                        p.print().is_some()
                            && self.row_price(p).is_some()
                            && retired.row_price(p).is_none()
                    })
                {
                    continue;
                }
                let value = retired.prepared_route(site, fee, 2, step);
                if value <= baseline || value <= 95 {
                    continue;
                }
                // The installation also improves later breaches. Use the
                // ordinary setup bid once a productive approach is verified.
                let score = if central {
                    (value - 95).max(10 * retired.breaker_install(a, incoming.breaker?))
                } else {
                    value - 95
                };
                // Prefer exhausted and duplicate programs on equal paths,
                // then the cheaper tool. Leave equal physical copies stable.
                let rank = (
                    score,
                    self.replaceable_program(uid),
                    retired.rig().any(|p| p.id == old.id),
                    -i64::from(printed(old).and_then(|p| p.cost).unwrap_or_default()),
                );
                if best.is_none_or(|(prior, _)| rank > prior) {
                    best = Some((rank, uid.as_str()));
                }
            }
        }
        best.map(|(rank, uid)| (rank.0, uid))
    }

    /// Bind a repeatable bypass to one physical guard. Compare the entire
    /// attack with and without the mark, after paying for the same install.
    /// The install intent uses this same comparison at the chosen click.
    pub(crate) fn bypass_mark(&self, id: PrintId, bank: i64, clicks: i64) -> Option<&Seen> {
        use trace7_rules::cards::ice::BypassTarget;
        if self.opponent.is_none()
            || !matches!(definition(id)?.bypass?.target, BypassTarget::ChosenIce)
            || bank < 0
            || self.clicks < clicks
        {
            return None;
        }
        let mut best = None;
        for site in &self.view.servers {
            let Some(run) = self.view.offers.iter().find(|a| {
                a.kind == OfferKind::Run && !a.early_answer && a.server.as_ref() == Some(&site.id)
            }) else {
                continue;
            };
            let quote = |tool: &Seen| {
                let setup = Step {
                    income: bank - self.credits,
                    install: Some(tool),
                    ..Default::default()
                };
                self.route_cents(
                    &site.id,
                    None,
                    cost(run),
                    clicks,
                    None,
                    Launch::Prepared(setup),
                )
            };
            let mut tool = self.new_install(id).retiring(self.retired).program(site);
            let mut baseline = None;
            for ice in site.ice.iter().filter(|p| p.rezzed) {
                let plain = *baseline.get_or_insert_with(|| quote(&tool));
                tool.marked_ice = Some(ice.uid.clone());
                if paid_bypass(ice, site, ice.subs.len(), std::iter::once(&tool), false).is_none() {
                    continue;
                }
                let value = quote(&tool);
                if value > plain && best.is_none_or(|(prior, _)| value > prior) {
                    best = Some((value, ice));
                }
            }
        }
        best.map(|(_, ice)| ice)
    }

    fn prepared_route(&self, site: &Server, fee: i64, clicks: i64, step: Step<'_>) -> i64 {
        self.price_prepared(site, fee, clicks, step, None)
    }

    fn price_prepared(
        &self,
        site: &Server,
        fee: i64,
        clicks: i64,
        step: Step<'_>,
        mut report: Option<(&mut Proposals, &SetupLine<'_>, &Offer)>,
    ) -> i64 {
        let name = &site.id;
        let mut step = step;
        let projected = step.install.and_then(|p| {
            let id = p.id?;
            if self.opponent.is_some() || definition(id).and_then(allocation::grant_fee).is_some() {
                let mut ready = self
                    .visible_install(id, Some(&p.uid))
                    .retiring(self.retired)
                    .program(site);
                ready.uid.clone_from(&p.uid);
                ready.declared = self.declaration(id);
                if crate::intent::site_bound(id) {
                    ready.marked_server = Some(site.id.clone());
                }
                // Use the same physical target as the subsequent host prompt.
                let bank = self.credits + step.income;
                ready.marked_ice = match definition(id).and_then(|d| d.bypass).map(|b| b.target) {
                    Some(trace7_rules::cards::ice::BypassTarget::HostExcept(_)) => {
                        self.host_investment(id, bank).map(|(_, p)| p.uid.clone())
                    }
                    _ => self
                        .bypass_mark(id, bank, clicks)
                        .map(|ice| ice.uid.clone()),
                };
                return Some(ready);
            }
            Some(Seen {
                id: p.id,
                uid: p.uid.clone(),
                strength: p.strength,
                declared: Some(self.declaration(id)?),
                ..Default::default()
            })
        });
        if let Some(p) = projected.as_ref() {
            step.install = Some(p);
        }
        let marked = step.install.is_some_and(|p| {
            rules(p).is_some_and(markable)
                && site
                    .ice
                    .iter()
                    .any(|ice| p.marked_ice.as_ref() == Some(&ice.uid))
        });
        if !marked
            && step
                .install
                .and_then(rules)
                .is_some_and(|d| d.breaker.is_none() && markable(d))
        {
            return -1000;
        }
        let next = Launch::Prepared(step);
        let mut inert = None;
        let mut quote = |event: Option<&Seen>, price: i64, plan: Option<&Run>| {
            let via = event.and_then(|p| p.id);
            let spent = if via.is_some() {
                clicks
            } else {
                clicks + runs::entry_fees(self.view, site, true, true).1
            };
            if spent > self.clicks {
                return -1000;
            }
            let mut result = None;
            let raw = self.quote_route(
                name,
                via,
                price,
                spent,
                plan,
                next,
                report.as_ref().map(|_| &mut result),
            );
            // Keep the event and its payment fixed when comparing
            // a mark with no mark. Unrelated income cannot justify it.
            if marked
                && via.is_some()
                && raw
                    <= self.route_cents(
                        name,
                        via,
                        price,
                        spent,
                        plan,
                        Launch::Prepared(step.inert()),
                    )
            {
                return -1000;
            }
            let Some((choices, line, basic)) = report.as_mut() else {
                return raw;
            };
            let Some(mut visit) = result else { return raw };
            // Rebate the coarse contest charge before any pruning. A
            // lower positive bid can preserve the only surviving reply.
            if raw + visit.contest_cost <= line.tax {
                return raw;
            }
            if matches!(name.as_str(), "hq" | "rd")
                && raw
                    <= *inert.get_or_insert_with(|| {
                        self.prepared_route(site, fee, clicks, line.step.inert())
                    })
            {
                return raw;
            }
            visit.drawn += step.draw;
            if let Some(tool) = step.install {
                // A one-use answer can disappear during this attack.
                if visit.installed.is_none() && !visit.spent.contains(&tool.uid) {
                    visit.installed = Some(Box::new(tool.clone()));
                }
                visit.spent.push(tool.uid.clone());
            }
            if let Some(p) = step.used {
                visit.spent.push(p.uid.clone());
            }
            if let Some((i, count)) = line.payout
                && let Some(uid) = &self.view.offers[i].card
            {
                // Conservatively omit the whole balance in a line that
                // already has a new tool to project.
                visit.spent.push(uid.clone());
                if visit.installed.is_none() {
                    visit.installed = self
                        .withdrawal_remnant(&self.view.offers[i], count)
                        .map(Box::new);
                }
            }
            let attack = event.map(|p| Offer {
                kind: OfferKind::Play,
                id: via,
                card: Some(p.uid.clone()),
                ..Default::default()
            });
            let value = self.arrival_value(
                attack.as_ref().unwrap_or(basic),
                &visit,
                crate::plans::Value::new((raw - line.tax) as f64 / 100.),
                true,
                step.draw,
            );
            let first = &self.view.offers[line.first];
            let parameter = step
                .install
                .filter(|tool| {
                    first.kind == OfferKind::Play && first.card.as_ref() == Some(&tool.uid)
                })
                .and_then(|tool| {
                    tool.marked_ice
                        .clone()
                        .map(Parameter::Ice)
                        .or_else(|| tool.marked_server.clone().map(Parameter::Server))
                });
            choices.retain(Proposal {
                first: line.first,
                value,
                parameter,
            });
            raw
        };
        let mut line = quote(None, fee, None);
        for (i, face) in self.hand.iter().enumerate() {
            let Some(id) = face.id else { continue };
            let Some(plan) = followup(id, site) else {
                continue;
            };
            let price = i64::from(id.card().cost.unwrap_or_default());
            if self.event_payment(id, price).pool > self.credits + step.income
                || step.consumes(face)
                // A marked tool may open an earning run whose payout
                // comes from triggers rather than the run itself.
                || !enhanced_attack(plan)
                    && !(marked && self.opening_run_funding(id))
                    && plan.rez_tax <= 0
                    && plan.gain_after == 0
                    && self.automatic_bypass(Some(id)).is_none()
            {
                continue;
            }
            // A second unspent copy launches the same event at the same price.
            if self.hand[..i]
                .iter()
                .any(|p| p.id == Some(id) && !step.consumes(p))
            {
                continue;
            }
            line = line.max(quote(Some(face), price, Some(plan)));
        }
        line
    }
}
