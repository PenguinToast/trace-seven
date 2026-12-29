//! Value permanent resources by the plays that remain available.
//! Exact rules quotes and lethal replies take precedence over these prices.
pub(crate) use super::alternatives::Pressure;
use super::*;

struct Purchase {
    cash: i64,
    clicks: i64,
    gain: i64,
}

impl Purchase {
    fn credit_bid(&self, bank: i64, time: i64) -> i64 {
        let deficit = self.cash - bank;
        if deficit > 0 && deficit + self.clicks <= 4 && self.gain >= 4 {
            71
        } else if deficit == 1 && time > self.clicks {
            56
        } else {
            0
        }
    }
}

/// One entry per card in grip. The horizon is the remaining actions plus
/// one ordinary Runner turn. Hidden ice, future draws and conditional
/// income are deliberately excluded from positive funding thresholds.
pub(crate) struct Options {
    purchases: Vec<Purchase>,
    reserve: i64,
    target: i64,
    repeatable: bool,
    debits: Vec<(trace7_rules::cards::economy::Debit, f64)>,
}

impl Seat<'_> {
    fn options(&self) -> &Options {
        self.estimates.runner_options.get_or_init(|| {
            let mut purchases = Vec::new();
            let repeatable = self
                .rig()
                .any(|p| !p.suppressed && p.id.is_some_and(development::repeatable));
            let v = self.view;
            let r = &v.runner;
            for p in self.hand.iter().filter(|_| !self.corp()) {
                let Some(id) = p.id else { continue };
                let offer = v
                    .offers
                    .iter()
                    .find(|a| a.kind == "play" && !a.secondary && a.card.as_ref() == Some(&p.uid));
                if let Some(e) = economy::Income::from_print(id, offer)
                    && e.credits - e.cost > e.clicks * if repeatable { 2 } else { 1 }
                    && e.cost > 0
                    && (1..=4).contains(&e.clicks)
                {
                    purchases.push(Purchase {
                        cash: e.cost,
                        clicks: e.clicks,
                        gain: e.credits - e.cost,
                    });
                    continue;
                }
                // A newly covered central is a concrete use of this
                // credit. Keep the next-run estimate conservative and
                // leave multi-layer, charge, host and unknown routes to
                // the dedicated preparation planner.
                if definition(id).is_none_or(|d| d.breaker.is_none())
                    || r.memory + i64::from(id.card().memory.unwrap_or_default()) > r.max_memory
                    || !BreakGoal::Access.allows(p)
                {
                    continue;
                }
                let Some(install) = self.uncommitted_install(id, InstallWindow::Current, offer)
                else {
                    continue;
                };
                let best = v
                    .servers
                    .iter()
                    .filter_map(|site| {
                        let [ice] = site.ice.as_slice() else {
                            return None;
                        };
                        if !matches!(site.id.as_str(), "rd" | "hq")
                            || !ice.rezzed
                            || !site.root.is_empty()
                            || !ice.subs.iter().any(|row| row.effect.end == Some("run"))
                            || self
                                .row_price_with_grip(ice, r.hand_size as i64, BreakGoal::Access)
                                .is_some()
                        {
                            return None;
                        }
                        let q = self.breaker_quote_at(
                            p,
                            ice,
                            self.encounter_strength(ice),
                            ice.subs.len(),
                        )?;
                        if q.grip > 0 || q.virus > 0 || q.power > 0 {
                            return None;
                        }
                        let (fee, extra) = runs::entry_fees(v, site, true, true);
                        let lane = LayerCost::enter(ice).with_break(q.credits).ordinary(0);
                        let cash =
                            install + fee + crate::accounts::run_charge(lane, v.corp.bad_pub).pool;
                        (extra <= 2 && cash > 0).then_some(Purchase {
                            cash,
                            clicks: 2 + extra,
                            gain: 0,
                        })
                    })
                    .min_by_key(|p| (p.cash, p.clicks));
                purchases.extend(best);
            }
            // A working rig and repeatable income can rebuild its
            // balance faster. A held opening or required clear may
            // instead require saving more than the ordinary cushion.
            let base = if repeatable && self.breaker_count() >= 2 {
                4
            } else {
                6
            };
            let key = purchases.iter().map(|p| p.cash).max().unwrap_or_default();
            let clear = if r.tags > 0 && !self.minor_tag(r.tags) {
                r.basic_remove_tag_cost() * self.tags_at_corp_action(r.tags)
            } else {
                0
            };
            // On the last click, spending now can put credits to work
            // which otherwise remain eligible for a Corp debit. Only
            // charge for a live prerequisite and an affordable copy.
            // HQ plus the mandatory draw is an estimate, not known HQ.
            let mut debits = Vec::new();
            if !self.corp()
                && !v.active.is_corp()
                && self.clicks == 0
                && (r.tagged() || r.successful_run)
                && v.corp.deck > 0
                && let Some(list) = self.opponent
            {
                for &id in list.keys() {
                    let Some(d) = definition(id) else { continue };
                    let Some(debit) = crate::income::debit(d) else {
                        continue;
                    };
                    if d.requires_previous_success() && !r.successful_run
                        || d.requires_tagged() && !r.tagged()
                        || i64::from(id.card().cost.unwrap_or_default()) > v.corp.credits
                    {
                        continue;
                    }
                    let copies = self.memory.knowledge.copies(Some(list), id);
                    let sample = (v.corp.hand_size as f64 + 1.)
                        / (v.corp.hand_size as f64 + v.corp.deck as f64);
                    debits.push((debit, 1. - (1. - sample).powi(i32::from(copies))));
                }
            }
            let (opening, second) = self.working_capital().unwrap_or((base, 8));
            let reserve = opening.max(key + clear).clamp(2, 14);
            Options {
                purchases,
                reserve,
                target: (reserve + second).clamp(4, 22),
                repeatable,
                debits,
            }
        })
    }

    pub(crate) fn minor_tag(&self, tags: i64) -> bool {
        self.open_tag_priority(tags) == Some(10) && self.tag_damage_at(tags, true) == 0
    }

    /// Price keeping a purchase and an attack available. This is a
    /// liquidity estimate for uncommitted cash. Actual attacks and
    /// purchases still use their own ordered, executable payments.
    /// Do not assume the drawn card or a second payment is guaranteed.
    fn working_capital(&self) -> Option<(i64, i64)> {
        if self.level != ARCHITECT || self.corp() {
            return None;
        }
        let corp = self.opponent?;
        // A fragment cannot put an upper bound on what a breach costs.
        let minimum = usize::from(self.view.corp.identity?.card().min_size);
        if corp.values().map(|&n| usize::from(n)).sum::<usize>() < minimum {
            return None;
        }
        let stack = self.remaining_stack()?;
        let held = self
            .hand
            .iter()
            .filter_map(Visible::print)
            .any(|id| self.upfront_cost(id) > 0);
        // Price each central separately. Avoid saving an uncapped
        // amount for a stop with no visible answer. This estimate
        // omits unrevealed ice, expiring aids and conditional income.
        let mut visit = 0;
        let mut repeat: Option<i64> = None;
        let mut downtime = 0;
        let hit = self.start_damage();
        let unavoidable = (hit - self.net_guard(hit)).max(0);
        let recovery = [self.basic_cards(2), self.basic_cards(3)];
        for site in self
            .view
            .servers
            .iter()
            .filter(|s| matches!(s.id.as_str(), "hq" | "rd"))
        {
            let Some(price) = self.passage_reserve(site) else {
                continue;
            };
            let (fee, delay) = runs::entry_fees(self.view, site, true, true);
            let k = &self.memory.knowledge;
            let stakes = corp
                .keys()
                .filter(|id| id.card().kind == Kind::Agenda)
                .filter(|&&id| {
                    k.unlocated(corp, id).is_some_and(|n| n > 0)
                        || if site.id == "rd" {
                            k.rd_sample(usize::MAX).any(|p| p == id)
                        } else {
                            k.known_after_draw().any(|p| p == id)
                        }
                })
                .filter_map(|&id| self.future_steal(site, id));
            let mut steal = 0;
            for (credits, clicks, cards) in stakes {
                // Two draws between visits can both replace grip
                // and reveal a purchase. Any further recovery
                // competes with earning, as do paid access clicks.
                let losses = cards + unavoidable + i64::from(held);
                let draws = recovery.iter().position(|&n| n >= losses).unwrap_or(2) as i64;
                downtime = downtime.max(delay + clicks + draws);
                steal = steal.max(credits);
            }
            let cost =
                fee + crate::accounts::run_charge(price + steal, self.view.corp.bad_pub).pool;
            visit = visit.max(cost);
            repeat = Some(repeat.map_or(cost, |n| n.min(cost)));
        }
        // Before the second attack the Runner can choose a cheaper
        // central and replace two wages with installed income. The
        // same account cannot pay two withdrawals beyond its stock.
        let refill = (self.contest_bank((2 - downtime).max(0)) - self.view.runner.credits).max(0);
        let (first_buy, later_buy) = self.purchase_budget(&stack, visit);
        let later = (later_buy + repeat.unwrap_or_default() - refill).max(0);
        Some((first_buy + visit, later))
    }

    fn upfront_cost(&self, id: PrintId) -> usize {
        let c = id.card();
        if c.unique && self.installed(id.name()) {
            return 0;
        }
        c.cost.unwrap_or_default().clamp(0, 20) as usize
    }

    /// Cash to keep in addition to the price of the breach. A
    /// held event can pay first. A future purchase may not be drawn
    /// until after the attack, so reserve its full printed price.
    fn purchase_budget(&self, stack: &List, visit: i64) -> (i64, i64) {
        let held = self
            .hand
            .iter()
            .filter_map(Visible::print)
            .map(|id| {
                let payout = economy::Income::from_print(id, None)
                    .filter(|e| e.clicks == 1)
                    .map_or(0, |e| e.credits.max(0));
                let cost = if matches!(
                    id.card().kind,
                    Kind::Program | Kind::Resource | Kind::Hardware
                ) {
                    if id.card().unique && self.installed(id.name()) {
                        return 0;
                    }
                    self.uncommitted_install(id, InstallWindow::Current, None)
                        .unwrap_or(0) as usize
                } else {
                    self.upfront_cost(id)
                };
                cost.saturating_sub(visit.min(payout) as usize)
            })
            .max()
            .unwrap_or_default();
        let mut prices = [0; 21];
        for (&id, &n) in stack {
            prices[self.upfront_cost(id)] += n as usize;
        }
        let deck = self.view.runner.deck.max(0) as usize;
        let draws = deck.min(self.basic_cards(2).max(0) as usize);
        let mut expected = 0.;
        let mut highest = held as f64;
        let mut cheap = 0usize;
        // The expected highest purchase cost is the sum, over
        // thresholds, of the chance of drawing above each threshold.
        // Draw without replacement. Held cards already satisfy every
        // cheaper threshold and cannot be drawn a second time.
        for (i, &n) in prices.iter().enumerate().take(20) {
            cheap += n;
            let chance = 1. - crate::prizes::all_miss(deck, cheap, draws);
            expected += chance;
            if i >= held {
                highest += chance;
            }
        }
        (highest.ceil() as i64, expected.ceil() as i64)
    }

    /// Ignore unanswerable stops when pricing liquidity. A legal
    /// route can still differ through expiring aids or grip payments.
    fn passage_reserve(&self, site: &Server) -> Option<i64> {
        let mut price = 0;
        for ice in site.ice.iter().filter(|ice| ice.rezzed) {
            let layer = self.quoted_layer(ice, BreakGoal::Access);
            if layer.is_none() && ice.subs.iter().any(|row| row.effect.end == Some("run")) {
                return None;
            }
            price += layer
                .unwrap_or_else(|| LayerCost::enter(ice))
                .with_pool(crate::tolls::passing(site))
                .ordinary(0);
        }
        Some(price)
    }

    pub(super) fn cash_goal(&self) -> i64 {
        if self.corp() {
            return 14;
        }
        self.options().target
    }

    pub(crate) fn cash_reserve(&self) -> i64 {
        if self.level == ARCHITECT && !self.corp() {
            self.options().reserve
        } else {
            6
        }
    }

    /// The original menu can omit a held purchase until a transaction
    /// funds it. Keep time for the purchase and its quoted payoff.
    pub(super) fn unlocks_last_play(&self, before: i64) -> bool {
        self.credits > before
            && self
                .options()
                .purchases
                .iter()
                .any(|p| before < p.cash && p.cash <= self.credits && p.clicks == self.clicks)
    }

    pub(super) fn credit_for_play(&self) -> i64 {
        if self.level != ARCHITECT || self.corp() {
            return 0;
        }
        let increments = self
            .options()
            .purchases
            .iter()
            .map(|p| p.credit_bid(self.credits, self.clicks));
        increments.max().unwrap_or_default()
    }

    /// A solvent transaction needs its *opening* balance as well as a
    /// spare click. Compare a receipt with the other visible ways to
    /// reach that balance, including faster installed withdrawals.
    pub(super) fn funding_premium(&self, cash: i64, clicks: i64) -> i64 {
        if self.level != ARCHITECT || cash <= self.credits + 1 || clicks <= 0 {
            return 0;
        }
        let used = (self.clicks - clicks).max(1);
        self.options()
            .purchases
            .iter()
            .filter(|p| p.gain > 0 && clicks >= p.clicks && cash >= p.cash)
            .map(|p| {
                let saved = (used..(p.cash - self.credits).min(4))
                    .take_while(|&n| self.contest_bank(n) < p.cash)
                    .count() as i64;
                if saved == 0 {
                    return 0;
                }
                // The held play that raises the wage bid also raises
                // the bid on a faster way to pay for that same play.
                100 * saved
                    + 10 * (p.credit_bid(self.credits, self.clicks) - economy::BASIC_CREDIT).max(0)
            })
            .max()
            .unwrap_or(0)
    }

    /// Compare the earliest funded play with and without this payment.
    /// Allow spare clicks to earn credits, but reserve the play's own
    /// clicks together, including the attack after a breaker install.
    pub(crate) fn funded_followup(&self, cash: i64, saved: i64, grip: i64, clicks: i64) -> f64 {
        if self.level != ARCHITECT || self.corp() || saved <= 0 || grip <= 0 {
            return 0.;
        }
        let paid = (cash - saved).max(0);
        let now = clicks.max(0);
        let mut delayed = 0;
        let mut misses_turn = 0;
        for p in &self.options().purchases {
            if paid >= p.cash {
                continue;
            }
            for (turn, start, budget) in [(0, 0, now), (1, now, 4)] {
                let last = start + budget - p.clicks;
                let Some(first) =
                    (start..=last).find(|&spare| self.rebuild_cash(cash, spare, turn) >= p.cash)
                else {
                    continue;
                };
                if self.rebuild_cash(paid, first, turn) < p.cash {
                    delayed += 1;
                    if first == last || self.rebuild_cash(paid, last, turn) < p.cash {
                        misses_turn += 1;
                    }
                }
                break;
            }
        }
        // Charge at most once per level of delay. Extra copies only
        // increase the chance of retaining a play after random damage.
        let n = self.hand.len();
        let retained = n.min(grip as usize);
        let survives = |eligible: usize| 1. - crate::prizes::all_miss(n, n - retained, eligible);
        0.75 * (survives(delayed) + survives(misses_turn))
    }

    /// Marginal value of permanent credits, in basic credits. Refill
    /// becomes cheaper with an installed repeatable income source.
    pub(crate) fn cash_price(&self, cash: i64, spent: i64) -> f64 {
        if self.level != ARCHITECT || self.corp() || spent <= 0 {
            return spent as f64;
        }
        let goal = self.money_goal();
        let surplus = (cash - goal).clamp(0, spent);
        let mut price = (spent - surplus) as f64
            + surplus as f64 * economy::SURPLUS_CREDIT as f64 / economy::BASIC_CREDIT as f64;
        if self.options().repeatable {
            for c in (cash - spent).max(goal / 2)..cash.min(goal) {
                price -=
                    1. - self.repeatable_income_bid(c) as f64 / (2 * economy::BASIC_CREDIT) as f64;
            }
        }
        let tags = self.view.runner.effective_tags();
        let avoided = self
            .options()
            .debits
            .iter()
            .map(|(rule, chance)| {
                let before = rule.quote(cash, tags).0;
                let after = rule.quote(cash - spent, tags).0;
                chance * (before - after) as f64
            })
            .fold(0., f64::max);
        (price - avoided).max(0.)
    }

    /// Price time spent on a break in the same units as the basic
    /// actions it displaces. Without a productive draw, held play or
    /// click ability, additional preparation is just banking credits.
    /// Other attacks still compete on their own merits.
    pub(super) fn break_click_price(&self, cash: i64, clicks: i64) -> f64 {
        let r = &self.view.runner;
        if clicks <= 0
            || self.level != ARCHITECT
            || self.corp()
            || r.deck > 0 && r.draw_limit != Some(0)
            || r.hand_size > 0
            || self.click_repayment(1) > 0
            || !self.view.offers.iter().any(|a| a.kind == "credit")
            || self
                .view
                .offers
                .iter()
                .any(|a| a.click_cost > 0 && !matches!(a.kind, "credit" | "run"))
        {
            return clicks as f64;
        }
        self.cash_price(cash + clicks, clicks)
    }

    /// The regular money paid to clear a tag competes for the same
    /// purchases as a break or bid. Price just the incremental tags.
    pub(crate) fn tag_price(&self, cash: i64, clicks: i64, grip: i64, tags: i64) -> f64 {
        if self.minor_tag(self.view.runner.tags + tags) {
            return 0.25 * tags as f64;
        }
        let due = self.tags_at_corp_action(self.view.runner.tags + tags)
            - self.tags_at_corp_action(self.view.runner.tags);
        let fee = self.view.runner.basic_remove_tag_cost() * due;
        let clear =
            due as f64 + self.cash_price(cash, fee) + self.funded_followup(cash, fee, grip, clicks);
        let runner = &self.view.runner;
        if runner.always_tagged
            || self.clicks_before_tag_reply(runner.tags, cash) > clicks
            || self.clicks_before_tag_reply(runner.tags + tags, cash) <= clicks
        {
            return clear;
        }
        // Only a newly unavoidable exposure is incremental. Charge
        // the strongest profitable reply once, without also charging
        // for a removal that no longer fits this turn.
        let trash_fee = self.forecast_trash_fee();
        let loss = self
            .view
            .rig
            .iter()
            .filter_map(|p| self.resource_denial(p, trash_fee))
            .max()
            .unwrap_or(0);
        clear.max(loss as f64)
    }

    pub(crate) fn grip_price(&self, grip: i64, lost: i64) -> f64 {
        if lost <= 0 {
            return lost as f64;
        }
        let r = &self.view.runner;
        let thin = (r.limit - grip).clamp(0, lost);
        let per = if grip <= 1 || r.deck == 0 || r.draw_limit == Some(0) {
            1.5
        } else {
            1. / self.basic_cards(1).clamp(1, 2) as f64
        };
        thin as f64 * per + (lost - thin) as f64 * 0.35
    }

    /// Compare the continuation after each break through the rest of the
    /// run, including any known steal. None means the full break cannot
    /// reach that outcome. Never count the same click as both a clear and
    /// a defense against damage on the Corp turn.
    pub(super) fn trade_price(
        &self,
        site: &Server,
        after: BreakWallet,
        tags: i64,
        damage: i64,
        savings: Option<i64>,
    ) -> Option<i64> {
        let BreakWallet {
            cash, clicks, grip, ..
        } = after;
        let v = self.view;
        let r = &v.runner;
        let tagged = r.tags + tags;
        let retaliation = (self.after_success_tagged_hit(tagged) - self.meat_shield()).max(0);
        if retaliation > grip || savings.is_some_and(|n| n <= 0) {
            return None;
        }
        if damage > 0
            && (self.central_danger(&site.id, grip).is_some()
                || self.ambush_shortfall(site, grip)
                    && site.root.iter().any(|p| {
                        p.print().is_none() && self.memory.knowledge.known_root(&p.uid).is_none()
                    }))
        {
            return None;
        }
        let extra_hit = retaliation
            .saturating_sub((self.after_success_tagged_hit(r.tags) - self.meat_shield()).max(0));
        let grip = grip - retaliation;
        let mut budget = cash;
        let mut left = clicks.max(0);
        let mut harm = 0_f64;
        if tags > 0 {
            // Reuse the tag policy's list, threatened resources and
            // untagged plays. Unknown opponents merit a clear reserve.
            let minor = self.minor_tag(tagged);
            harm += self.tag_price(cash, clicks, grip, tags);
            if !minor {
                let clear = self.clicks_before_tag_reply(tagged, cash);
                let fee = r.basic_remove_tag_cost();
                if clear <= left {
                    budget = (cash - fee * self.tags_at_corp_action(tagged)).max(0);
                    left -= clear;
                } else if self.fatal_tag_swap(tagged)
                    || self.tag_damage_at(tagged, true) > grip.min(r.limit)
                    || self.lethal_tag_follow_up(
                        grip,
                        v.corp.credits + self.start_income() + 2,
                        tagged,
                    )
                {
                    return None;
                }
            }
        } else if damage > 0 && self.tag_damage_at(tagged, true) > grip.min(r.limit) {
            return None;
        }
        let draws = r.draw_limit.map_or(r.deck, |n| r.deck.min(n as i64)).max(0);
        if !self.can_recover(grip, budget, left, draws, self.steal_threat(), false)
            || self.net_exposed(self.grip_after_draws(grip, left), true)
        {
            return None;
        }
        harm += self.grip_price(grip, damage + extra_hit);
        // Route comparisons already charge the funding threshold in
        // their cash price. Do not discount the harm a second time.
        if let Some(saved) = savings {
            let float = race::Wallet {
                cash,
                clicks,
                grip,
                tags: tagged,
                ..self.balances()
            };
            let paid = race::Wallet {
                cash: cash - saved,
                grip: grip + damage + extra_hit,
                tags: r.tags,
                ..float
            };
            let closed = self.lost_contest(Some(&site.id), paid, float);
            if self.cash_price(cash, saved) + self.funded_followup(cash, saved, grip, clicks)
                <= harm + closed * 2.
            {
                return None;
            }
        }
        Some((harm * 58.).round() as i64)
    }
}
