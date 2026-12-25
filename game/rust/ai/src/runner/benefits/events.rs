//! Card-owned replacement costs and delayed rewards. Recheck the route
//! after a run has actually spent a counter, a click or a credit.
use super::*;
use trace7_rules::cards::selection::RunnerPile;

struct GuardLine<'a> {
    raw: i64,
    ice: &'a Seen,
    arrival: Option<alternatives::Arrival>,
}

impl Seat<'_> {
    /// Select from the same spare programs at launch and while filling
    /// the batch. A selected copy can still appear in the observed grip.
    fn spares(&self, choices: impl Iterator<Item = (usize, PrintId)>) -> Vec<usize> {
        let mut seen = std::collections::BTreeSet::new();
        let mut sales = Vec::new();
        for (i, id) in choices {
            if id.card().kind != Kind::Program {
                continue;
            }
            let spare = !seen.insert(id);
            let value = self.discard_from_grip(&Offer {
                id: Some(id),
                pick_purpose: Some("recover"),
                ..Default::default()
            });
            // Protect the last useful tool, search or access engine.
            if spare || value >= 175 {
                sales.push((spare, value, i));
            }
        }
        sales.sort_unstable_by(|a, b| b.cmp(a));
        sales.into_iter().map(|(_, _, i)| i).collect()
    }

    pub(in crate::runner) fn sale_income(&self, d: &Definition) -> Option<i64> {
        if !d.ai.iter().any(|hint| matches!(hint, Hint::SellPrograms)) {
            return None;
        }
        let [Effect::RunnerPile(RunnerPile::MoveCards { limit, .. })] = d.play else {
            return None;
        };
        let spares = self.spares(
            self.hand
                .iter()
                .enumerate()
                .filter_map(|(i, p)| Some((i, p.id?))),
        );
        let moved = spares.len().min(usize::from(limit.unwrap_or(u8::MAX)));
        let payout = d.after_runner_batch?(trace7_rules::cards::batches::Outcome {
            moved,
            selected: moved,
            ..Default::default()
        })
        .ok()?;
        let Some(Effect::Gain(n)) = payout else {
            return Some(0);
        };
        let remaining = self.hand.len() as i64 - moved as i64 - 1;
        let grip = self.grip_after_draws(remaining, (self.clicks - 1).max(0));
        if self.net_exposed(grip, true) || self.tag_damage_at(self.view.runner.tags, true) > grip {
            return Some(0);
        }
        Some(if n >= 4 {
            88
        } else if n > 1 {
            52
        } else {
            0
        })
    }

    pub(in crate::runner) fn reorder_value(&self, site: &Server, visits: i64) -> i64 {
        let Some(price) = self.return_crossing(site) else {
            return if visits > 1
                && self.clicks >= visits
                && site
                    .ice
                    .iter()
                    .all(|p| p.rezzed && self.row_price(p).is_some())
                && self.can_repeat_layers(site, visits as usize)
            {
                480
            } else {
                -600
            };
        };
        let affordable = self.clicks >= visits * price.clicks
            && self.credits + self.view.corp.bad_pub
                >= visits * (price.credits - self.view.corp.bad_pub).max(0)
            && self.hand.len() as i64 >= visits * price.cards
            && self.can_repeat_layers(site, visits as usize);
        if affordable { 480 } else { -600 }
    }
    pub(super) fn open_attack_layer(&self) -> Option<usize> {
        if self.clicks < 2 {
            return None;
        }
        if let Some(i) = self.hq_opens_finish() {
            return Some(i);
        }
        let i = self.view.offers.iter().position(|a| {
            a.kind == "play"
                && rules(a).is_some_and(|d| {
                    matches!(d.play, [Effect::RunnerPile(RunnerPile::AddPrimarySubtypes)])
                })
        })?;
        if self.winning_run().is_some() {
            return None;
        }
        self.alter_guard(Some(&self.view.offers[i]), RunnerPile::AddPrimarySubtypes)
            .map(|_| i)
    }

    pub(in crate::runner) fn altered_arrival(&self, a: &Offer) -> Option<crate::plans::Value> {
        if !matches!(
            rules(a)?.play,
            [Effect::RunnerPile(RunnerPile::AddPrimarySubtypes)]
        ) {
            return None;
        }
        let line = self.plan_guard(Some(a), RunnerPile::AddPrimarySubtypes, true)?;
        let bid = crate::plans::Value::new((line.raw - preparation::SETUP_CLICK) as f64 / 100.);
        Some(self.arrival_value(a, &line.arrival?, bid, true, 0))
    }

    fn alter_guard(&self, event: Option<&Offer>, change: RunnerPile) -> Option<(i64, &Seen)> {
        self.plan_guard(event, change, false)
            .map(|p| (route_rank(p.raw), p.ice))
    }

    /// Project the turn-long change on one physical layer. Use the ordinary
    /// route planner again when picking the target, after paying the event.
    fn plan_guard(
        &self,
        event: Option<&Offer>,
        change: RunnerPile,
        compare: bool,
    ) -> Option<GuardLine<'_>> {
        let derez = change == RunnerPile::DerezIce;
        if self.clicks <= event.map_or(0, |a| a.click_cost.max(1))
            || !derez
                && !self
                    .rig()
                    .any(|p| rules(p).is_some_and(|d| d.breaker.is_some()))
        {
            return None;
        }
        let mut view = self.view.clone();
        view.phase = "action";
        view.runner.credits = self.credits;
        view.runner.clicks = self.clicks;
        if let Some(a) = event {
            view.runner.credits -= cost(a);
            view.runner.clicks -= a.click_cost.max(1);
            view.hand.retain(|p| Some(&p.uid) != a.card.as_ref());
            view.runner.hand_size = view.hand.len();
        }
        let mut best: Option<GuardLine<'_>> = None;
        for (s, site) in self.view.servers.iter().enumerate() {
            let attack = self
                .view
                .offers
                .iter()
                .find(|a| a.kind == "run" && a.server.as_ref() == Some(&site.id));
            if event.is_some() && attack.is_none() {
                continue;
            }
            let (fee, extra) = runs::entry_fees(&view, site, true, true);
            let fee = attack.map_or(fee, cost);
            let clicks = attack.map_or(1 + extra, |a| a.click_cost.max(1));
            if view.runner.clicks < clicks || view.runner.credits < fee {
                continue;
            }
            let mut plain = None;
            for (i, ice) in site.ice.iter().enumerate() {
                if !ice.rezzed
                    || derez && ice.suppressed
                    || !derez && self.row_price(ice).is_some()
                    || event.is_none()
                        && !self
                            .view
                            .offers
                            .iter()
                            .any(|a| a.kind == "select" && a.card.as_ref() == Some(&ice.uid))
                {
                    continue;
                }
                let layer = &mut view.servers[s].ice[i];
                if derez {
                    layer.rezzed = false;
                    layer.seen_id = ice.print();
                    layer.id = None;
                } else {
                    layer.ice_types = Some(
                        hosting::PRIMARY
                            .into_iter()
                            .filter_map(|c| c.subtype())
                            .collect(),
                    );
                }
                let projected = Seat {
                    view: &view,
                    hand: &view.hand,
                    credits: view.runner.credits,
                    clicks: view.runner.clicks,
                    estimates: Default::default(),
                    new_server: Server::default(),
                    ..*self
                };
                let layer = &view.servers[s].ice[i];
                let funds = projected.runner_funds(&view.servers[s]);
                let useful = if derez {
                    passage::Route::launch(&projected, &view.servers[s], None)
                        .is_some_and(|r| !r.might_rez(layer))
                } else {
                    projected
                        .row_price(layer)
                        .is_some_and(|n| n <= funds.ordinary + funds.program - fee)
                };
                if useful {
                    let plain = *plain.get_or_insert_with(|| {
                        self.route(&site.id, None, fee, clicks, None, Launch::Now)
                    });
                    let mut visit = None;
                    let raw = projected.quote_route(
                        &site.id,
                        None,
                        fee,
                        clicks,
                        None,
                        Launch::Now,
                        compare.then_some(&mut visit),
                    );
                    let score = route_rank(raw);
                    // Even a passable trace can destroy the paid-for rig.
                    let preserve = !derez
                        && plain >= 100
                        && ice.subs.iter().any(|r| r.effect.trash)
                        && score >= plain - 45;
                    if ((derez || score >= 85) && score >= plain.max(0) + 15 || preserve)
                        && best.as_ref().is_none_or(|p| score > route_rank(p.raw))
                    {
                        best = Some(GuardLine {
                            raw,
                            ice,
                            arrival: visit,
                        });
                    }
                }
                view.servers[s].ice[i].clone_from(ice);
            }
        }
        best
    }

    /// Prefer information about a possible score, then a guard we
    /// may have to pass. Compare the same targets again on the legal menu.
    fn hq_exposure(&self, choosing: bool) -> Option<(i64, Option<usize>)> {
        let id = self.view.runner.active_identity?;
        if !effects(id, Event::FirstHqSuccess)
            .any(|e| matches!(e, Effect::RunnerPile(RunnerPile::ExposeOptional)))
        {
            return None;
        }
        let mut risky = [false; 2];
        if let Some(list) = self.opponent {
            for &id in list.keys() {
                if effects(id, Event::Exposed)
                    .any(|e| matches!(e, Effect::Damage(..) | Effect::Psi(_)))
                    && self.memory.knowledge.copies(self.opponent, id) > 0
                {
                    risky[usize::from(id.card().kind == Kind::Ice)] = true;
                }
            }
        }
        let mut best = None;
        for s in &self.view.servers {
            let remote = !matches!(s.id.as_str(), "rd" | "hq" | "archives");
            for (ice, targets) in [(false, s.root.as_slice()), (true, s.ice.as_slice())] {
                if risky[usize::from(ice)] {
                    continue;
                }
                for p in targets {
                    if p.rezzed
                        || p.print().is_some()
                        || self.memory.knowledge.known_root(&p.uid).is_some()
                    {
                        continue;
                    }
                    let index =
                        if choosing {
                            let Some(i) = self.view.offers.iter().position(|a| {
                                a.kind == "select" && a.card.as_ref() == Some(&p.uid)
                            }) else {
                                continue;
                            };
                            Some(i)
                        } else {
                            None
                        };
                    let value = if remote && !ice {
                        160 + 30 * p.counters.advancement.min(2)
                    } else if ice && (!remote || !s.root.is_empty()) {
                        90
                    } else {
                        45
                    };
                    if best.is_none_or(|(v, _)| value > v) {
                        best = Some((value, index));
                    }
                }
            }
        }
        best
    }

    /// Requiring another payment puts pressure on the Corp. This bid
    /// alone promises neither access nor an actual payment.
    fn derez_pressure(&self, picking: bool, again: bool) -> Option<(i64, &Seen)> {
        self.view
            .servers
            .iter()
            .filter(|s| {
                matches!(s.id.as_str(), "hq" | "rd")
                    || s.root.iter().any(|p| {
                        p.print()
                            .or_else(|| self.memory.knowledge.known_root(&p.uid))
                            .is_none_or(|id| id.card().kind == Kind::Agenda)
                    })
            })
            .flat_map(|site| {
                site.ice.iter().filter_map(move |p| {
                    if !p.rezzed
                        || p.suppressed
                        || picking
                            && !self
                                .view
                                .offers
                                .iter()
                                .any(|a| a.kind == "select" && a.card.as_ref() == Some(&p.uid))
                    {
                        return None;
                    }
                    let price = p
                        .rez_cost
                        .or_else(|| p.print()?.card().cost.map(i64::from))?;
                    let corp = &self.view.corp;
                    let sacrifice = match rules(p).and_then(|d| d.rez_cost) {
                        Some(c) if c.requires_forfeit() => true,
                        Some(_) => return None,
                        None => false,
                    };
                    // A real scoring setback only when every substitute
                    // and zero-point payment is unavailable. An unpriced
                    // price reduction is not evidence of a credit drain.
                    let setback = sacrifice
                        && corp.forfeit_substitutes == 0
                        && corp.forfeit_cost_capacity() > 0
                        && corp.forfeitable_agendas().all(|p| {
                            p.score_points
                                .or_else(|| p.id?.card().points)
                                .is_some_and(|n| n > 0)
                        });
                    let bid = if setback { 72 } else { (price * 8).min(72) };
                    // Without a priced follow-up, retain the estimate for
                    // loosening a sole hard stop. This is not a steal.
                    let locked = again
                        && site.ice.len() == 1
                        && price > self.opening_bank()
                        && self.closed_guard(site, p, self.runner_funds(site).ordinary, None);
                    let bid = bid + if locked { 50 } else { 0 };
                    Some((bid, p))
                })
            })
            .max_by_key(|&(bid, _)| bid)
    }

    pub(in crate::runner) fn derez_target(&self, event: Option<&Offer>) -> Option<(i64, &Seen)> {
        // Reserve a click for preparation. Compare real follow-ups against
        // long-term pressure, including the legal targets after payment.
        let opening = self
            .alter_guard(event, RunnerPile::DerezIce)
            .map(|(score, p)| (score - 15, p));
        let left = self.clicks - event.map_or(0, |a| a.click_cost.max(1));
        self.derez_pressure(event.is_none(), opening.is_none() && left > 0)
            .into_iter()
            .chain(opening)
            .max_by_key(|&(bid, _)| bid)
    }

    fn hq_unlock(&self) -> Option<&Seen> {
        if self.memory.runs.reached_server("hq") || self.view.central_runs.iter().any(|s| s == "hq")
        {
            return None;
        }
        self.hand.iter().find(|p| {
            rules(p).is_some_and(|d| {
                matches!(d.play, [Effect::RunnerPile(RunnerPile::DerezIce)])
                    && d.has_play_restrictions()
                    && d.first_unmet(false, |c| c == trace7_rules::cards::Condition::SuccessfulHq)
                        .is_none()
            })
        })
    }

    /// Scout open HQ to unlock a known finish. Charge both actions before
    /// pricing the last run, and check the real event again after access.
    /// A guarded HQ might consume tools the second visit would need.
    fn hq_opens_finish(&self) -> Option<usize> {
        let hq = self.server("hq");
        if self.clicks < 3 || !hq.ice.is_empty() || !hq.root.is_empty() {
            return None;
        }
        let piece = self.hq_unlock()?;
        let id = piece.id?;
        let (i, run) = self.view.offers.iter().enumerate().find(|(_, a)| {
            a.kind == "run" && !a.early_answer && a.server.as_deref() == Some("hq")
        })?;
        if !self
            .view
            .servers
            .iter()
            .any(|s| !s.ice.is_empty() && self.visible_win(s))
            || self.winning_run().is_some()
            || self.offered_route(run, "hq") < 0
        {
            return None;
        }
        let event = Offer {
            id: Some(id),
            card: Some(piece.uid.clone()),
            click_cost: run.click_cost.max(1) + crate::play_clicks(id),
            credit_cost: cost(run) + i64::from(id.card().cost?),
            ..Default::default()
        };
        let (bid, ice) = self.alter_guard(Some(&event), RunnerPile::DerezIce)?;
        (bid >= 100
            && self
                .view
                .servers
                .iter()
                .any(|s| s.ice.iter().any(|p| p.uid == ice.uid) && self.visible_win(s)))
        .then_some(i)
    }

    pub(in crate::runner) fn hq_derez(&self, server: &str, clicks: i64) -> i64 {
        if server != "hq" || clicks <= 0 || self.hq_unlock().is_none() {
            return 0;
        }
        // The event consumes another action. Do not credit a follow-up
        // that would be weaker than an ordinary refill.
        (self
            .derez_pressure(false, clicks > 1)
            .map_or(0, |(bid, _)| bid)
            - 42)
            .clamp(0, 40)
            * 4
    }

    fn hq_heap_pair(&self) -> bool {
        self.view.runner.active_identity.is_some_and(|id| {
            effects(id, Event::FirstHqSuccess)
                .any(|e| matches!(e, Effect::RunnerPile(RunnerPile::OfferHeapPair)))
        })
    }

    pub(in crate::runner) fn first_hq_utility(&self, server: &str) -> i64 {
        if server != "hq"
            || self.memory.runs.reached_server(server)
            || self.view.central_runs.iter().any(|s| s == server)
        {
            return 0;
        }
        let r = &self.view.runner;
        if self.hq_heap_pair() && r.discard.len() >= 2 && !self.heap_locked() {
            // One guaranteed return. Even at hand size, two useful
            // offers can improve the next hand after discarding.
            return if (r.hand_size as i64) < r.limit {
                200
            } else {
                110
            };
        }
        self.hq_exposure(false).map_or(0, |(value, _)| value)
    }

    /// A successful event can search and install after the run.
    /// Temporary run funds cannot pay for this purchase. Reuse the
    /// ordinary installation bid for both the forecast and the live pick.
    pub(in crate::runner) fn install_after_access(
        &self,
        via: PrintId,
        cash: i64,
        discount: i64,
    ) -> i64 {
        let Some(d) = definition(via) else { return 0 };
        if !d.ai.iter().any(|h| matches!(h, Hint::InstallAfterRdAccess)) {
            return 0;
        }
        let Some(accepts) = d.stack_target else {
            return 0;
        };
        self.remaining_stack()
            .into_iter()
            .flatten()
            .filter_map(|(id, n)| {
                if n == 0 || !accepts(id) {
                    return None;
                }
                let price = (i64::from(id.card().cost?) - discount).max(0);
                if price > cash {
                    return None;
                }
                let a = Offer {
                    id: Some(id),
                    credit_cost: price,
                    ..Default::default()
                };
                Some(self.runner_play(&a, id.card(), definition(id)?))
            })
            .max()
            .unwrap_or_default()
            .clamp(0, 80)
            * 8
    }

    pub(super) fn stack_reward(&self) -> Option<usize> {
        use trace7_rules::cards::{TurnQuestion, selection::StackChoice};
        let menu = &self.view.offers;
        let search = menu.iter().find_map(|a| match a.question? {
            TurnQuestion::Instruction(Effect::Runner(RunnerEffect::SearchStack(s))) => Some(s),
            _ => None,
        })?;
        match search {
            StackChoice::Take => menu
                .iter()
                .position(|a| a.answer == Some(self.view.runner.deck > 0))
                .or_else(|| {
                    menu.iter()
                        .enumerate()
                        .filter(|(_, a)| a.card_pick && a.id.is_some())
                        .min_by_key(|(_, a)| {
                            self.discard_from_grip(&Offer {
                                id: a.id,
                                pick_purpose: Some("recover"),
                                ..Default::default()
                            })
                        })
                        .map(|(i, _)| i)
                }),
            StackChoice::InstallMatching { attach: false, .. } => menu
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    if a.pick_purpose != Some("install") || a.unselect {
                        return None;
                    }
                    let id = a.id?;
                    let value = self.runner_play(a, id.card(), definition(id)?);
                    (value > 0).then_some((value, i))
                })
                .max()
                .map(|(_, i)| i)
                .or_else(|| menu.iter().position(crate::choices::closes_selection)),
            _ => None,
        }
    }

    pub(super) fn event_followup(&self, d: &Definition) -> Option<usize> {
        let v = self.view;
        let menu = &v.offers;
        let answer = |yes| menu.iter().position(|a| a.answer == Some(yes));
        let stop = || menu.iter().position(crate::choices::closes_selection);
        if v.focus.as_ref().and_then(|p| p.id) == v.runner.active_identity
            && let Some((_, Some(i))) = self.hq_exposure(true)
        {
            return Some(i);
        }
        let from_stack = matches!(
            d.play,
            [Effect::ToGrip(
                trace7_rules::cards::selection::ToGrip::Top { .. }
            )]
        );
        if from_stack
            || v.focus.as_ref().and_then(|p| p.id) == v.runner.active_identity
                && self.hq_heap_pair()
        {
            // The offers are alternatives outside grip. Use the same
            // retention values for a stack search and for a heap pair
            // from which the Corp can remove one copy.
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == "select" && !a.unselect && a.id.is_some())
                .min_by_key(|(_, a)| {
                    let duplicate = from_stack
                        && a.id.is_some_and(|id| id.card().kind != Kind::Event)
                        && (self.hand.iter().any(|p| p.id == a.id)
                            || menu.iter().any(|p| p.unselect && p.id == a.id));
                    (
                        duplicate,
                        self.discard_from_grip(&Offer {
                            id: a.id,
                            pick_purpose: Some("recover"),
                            ..Default::default()
                        }),
                    )
                })
                .map(|(i, _)| i)
                .or_else(stop);
        }
        if matches!(d.play, [Effect::RunnerPile(RunnerPile::ForceRez)]) {
            let (uid, _) = self.force_guard(None)?;
            return menu.iter().position(|a| a.card.as_deref() == Some(uid));
        }
        if matches!(d.play, [Effect::RunnerPile(RunnerPile::DerezIce)]) {
            let (_, ice) = self.derez_target(None)?;
            return menu
                .iter()
                .position(|a| a.kind == "select" && a.card.as_ref() == Some(&ice.uid));
        }
        if let Some(hit) = d.tag_or_damage_on_steal() {
            return answer(
                v.runner.hand_size < usize::from(hit)
                    || self.clicks > 0 && self.credits >= v.runner.basic_remove_tag_cost()
                    || !self.memory.knowledge.tag_plan(self.opponent),
            );
        }
        for h in d.ai {
            match *h {
                Hint::ReturnToClearTags => return answer(v.runner.tags > 0),
                Hint::PayForRevealedPrograms => {
                    let best = menu
                        .iter()
                        .enumerate()
                        .filter_map(|(i, a)| {
                            let id = a.id?;
                            if a.kind != "select"
                                || self.installed(id.name())
                                || self.hand.iter().any(|p| p.id == Some(id))
                            {
                                return None;
                            }
                            let b = definition(id)?.breaker?;
                            let missing = self.layers().any(|ice| {
                                ice.rezzed
                                    && matches_class(ice, b.class)
                                    && self.row_price(ice).is_none()
                            });
                            missing.then_some((self.breaker_install(a, b), i))
                        })
                        .max();
                    return best.map(|(_, i)| i).or_else(stop);
                }
                _ => {}
            }
        }
        if d.ai.iter().any(|hint| matches!(hint, Hint::SellPrograms)) {
            let choices = menu
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == "select" && !a.unselect)
                .filter_map(|(i, a)| Some((i, a.id?)));
            return self.spares(choices).first().copied().or_else(stop);
        }
        if matches!(d.play, [Effect::RunnerPile(RunnerPile::AddPrimarySubtypes)]) {
            let (_, ice) = self.alter_guard(None, RunnerPile::AddPrimarySubtypes)?;
            return menu
                .iter()
                .position(|a| a.kind == "select" && a.card.as_ref() == Some(&ice.uid));
        }
        if matches!(d.run_notes.instead, Some(Instead::OrderRd(_))) {
            return answer(self.reorder_value(self.server("rd"), 1) > 0)
                .or_else(|| menu.iter().position(|a| a.kind == "select" && agenda(a)));
        }
        None
    }
}
