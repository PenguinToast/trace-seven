//! Carry the committed costs of an action to the next Corp turn.
//! The bid already prices the chosen objective. Compare what remains
//! possible in the other rooms and whether there is a surviving reply.
mod continuation;
mod financing;
mod strategy;
use super::*;
use crate::plans::Value;
use race::Wallet;
pub(crate) use strategy::Pressure;
use trace7_rules::cards::{Event, effects};

#[derive(Default)]
pub(super) struct Traversal {
    pub spent: Vec<String>,
    pub counters: position::Balances,
    pub installed: Option<Box<Seen>>,
    pub tags: i64,
    /// Number of outer layers already crossed before a forced redirect.
    pub outside_archives: Option<usize>,
    pub access_penalty: i64,
    /// Cards the Corp can move out of HQ before the breach.
    pub hq_returns: usize,
}

pub(super) struct Arrival {
    pub replacement: Option<receipts::Change>,
    pub spent: Vec<String>,
    pub counters: position::Balances,
    pub installed: Option<Box<Seen>>,
    pub wallet: Wallet,
    pub stopped: Option<(f64, Wallet)>,
    /// Accounts used for the approach may differ from the breach site.
    pub funding_site: String,
    pub site: String,
    pub source: Option<PrintId>,
    pub succeeds: bool,
    pub access: Option<ProjectedAccess>,
    pub displaces_score: bool,
    pub temporary: i64,
    // A required Stealth pump can consume a run-wide credit even
    // when non-Stealth temporary money survives the approach.
    pub run_stealth: i64,
    pub income: i64,
    pub refund: i64,
    pub drawn: i64,
    pub certain: bool,
    pub contest_cost: i64,
}

impl Seat<'_> {
    /// Apply the same installation to a direct play, financed setup,
    /// or the alternative order of a play and its refill. The caller
    /// has already spent the play action and removed the copy from grip.
    pub(super) fn install_into(
        &self,
        a: &Offer,
        id: PrintId,
        after: &mut Wallet,
    ) -> (Seen, crate::accounts::InstallSpend) {
        let (price, paid) = self.install_payment(id, cost(a), None);
        after.cash -= price;
        after.grip -= self.install_damage(id);
        let mut tool = self
            .visible_install(id, a.card.as_deref())
            .program(self.server("rd"));
        if crate::intent::site_bound(id) {
            tool.marked_server = self.best_designation(id, None);
        }
        (tool, paid)
    }

    pub(crate) fn runner_forecast(
        &self,
        index: usize,
        baseline: f64,
        site: Option<&str>,
        uses_bid: bool,
    ) -> Value {
        self.after_prefix(index, baseline, site, uses_bid, None)
    }

    fn after_prefix(
        &self,
        index: usize,
        baseline: f64,
        site: Option<&str>,
        uses_bid: bool,
        payment: Option<(&str, &crate::plans::budget::Budget)>,
    ) -> Value {
        let a = &self.view.offers[index];
        let value = Value::new(baseline);
        if a.early_answer || a.secondary || a.play_warning {
            return value;
        }
        if a.kind == OfferKind::Play
            && let Some(value) = self.altered_arrival(a)
        {
            return value;
        }
        let mut after = self.balances();
        let r = &self.view.runner;
        let mut consumed = Vec::new();
        let mut installed = None;
        let mut payment_history = None;
        let exposed = self.exposed_to_response();
        let filtered = a.kind == OfferKind::Ability
            && a.direct_ability().is_some_and(draw_priority::filters_draw);
        let mut draw_charge = false;
        let mut drawn = 0;
        if let Some((card, bank)) = payment {
            consumed.push(card);
            after.cash = bank.cash;
            after.clicks = bank.clicks;
            after.grip -= 1;
        }
        after.clicks -= action_clicks(a);
        if a.kind == OfferKind::Play {
            consumed.extend(a.card.as_deref());
            // The legal play can originate in the heap or on a host.
            after.grip -= i64::from(self.hand.iter().any(|p| a.card.as_ref() == Some(&p.uid)));
        }
        if a.kind == OfferKind::Run || runs::run_plan(a).is_some() {
            // Use the same best destination and payments as the live bid.
            // Replacements and unsupported lines retain their own estimates.
            let Some((score, visit)) = self.forecast_arrival(a, site) else {
                return value;
            };
            let Some(visit) = visit else {
                // A proposed continuation cannot erase a rejection by
                // the very same route's survival and access checks.
                return value.loss(score == -1000);
            };
            return self.arrival_value(a, &visit, value, uses_bid, 0);
        } else {
            if let Some(q) = tags::change(a) {
                after.tags = (after.tags - q.tags).max(0);
                after.cash += q.cash;
                drawn = q.cards;
                if q.spent {
                    consumed.extend(a.card.as_deref());
                    if q.power > 0
                        && let Some(p) = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())
                    {
                        installed = Self::power_remnant(p, q.power);
                    }
                }
                // An income that takes the first tag can buy one
                // connection out of its proceeds. Keep the resulting grip.
                if q.tags == -1 && r.tags == 0 && installed.is_none() {
                    let purchase = self.with_rig(after, &consumed, None, |next| {
                        next.first_tag_purchase(after.cash, after.clicks, after.grip)
                            .filter(|(_, q, _)| q.value > 0)
                            .map(|(p, q, grip)| (p.clone(), q, grip))
                    });
                    if let Some((tool, quote, grip)) = purchase {
                        after.grip = grip;
                        after.cash -= quote.price;
                        payment_history = Some(quote.paid);
                        installed = Some(tool);
                    }
                }
            } else if let Some(e) =
                economy::Income::from_offer(self, a).or_else(|| self.paid_draw(a))
            {
                after.clicks = self.clicks - e.clicks;
                after.cash += e.credits - e.cost;
                drawn = e.draw;
            } else if a.kind == OfferKind::Ability
                && let Some((gain, clear)) = a.direct_ability().and_then(tags::click_refund)
            {
                after.clicks = self.clicks - a.click_cost.max(1) + gain;
                after.tags = (after.tags - clear).max(0);
                consumed.extend(a.card.as_deref());
            } else if a.kind == OfferKind::RemoveTag || a.ability_mode == Some("remove-tag") {
                after.cash -= cost(a);
                after.tags = (after.tags - 1).max(0);
            } else if a.kind == OfferKind::Ability
                && let Some(b) = a
                    .direct_ability()
                    .filter(|b| setup::draw_charge(b) && b.extra.is_none())
                && let (Cost::ClickPower(n), [Effect::Draw(cards)]) = (b.cost, b.effects())
                && let Some(source) = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())
            {
                drawn = i64::from(*cards);
                after.cash -= cost(a);
                installed = Self::power_remnant(source, i64::from(n));
                consumed.extend(a.card.as_deref());
                draw_charge = true;
            } else if filtered {
                drawn = 2;
            } else if a.kind == OfferKind::Draw {
                drawn = self.basic_cards(1);
                after.cash += r.basic_draw_rewards[0];
            } else if a.kind == OfferKind::Play
                && let Some((n, _)) = rules(a).and_then(Definition::clear_or_draw)
                && self.event_clears_threat(n)
            {
                after.cash -= cost(a);
                after.tags = (after.tags - n).max(0);
            } else if a.kind == OfferKind::Play
                && let Some(id) = a.id.filter(|id| {
                    matches!(
                        id.card().kind,
                        Kind::Program | Kind::Resource | Kind::Hardware
                    )
                })
                && !self.needs_release(a, id.card())
            {
                let (tool, paid) = self.install_into(a, id, &mut after);
                installed = Some(tool);
                payment_history = Some(paid);
            } else if a.kind == OfferKind::Ability && self.mill_action(a).is_some() {
                after.cash -= cost(a);
            } else if let Some(step) = self.step(a) {
                after.cash += step.income;
                drawn = step.draw;
                if self.power_income_terms(a).is_some() || investment::limited_payout(a) {
                    consumed.extend(a.card.as_deref());
                    installed = self.withdrawal_remnant(a, 1);
                }
            } else {
                return value;
            }
            drawn = drawn
                .min(r.deck)
                .min(r.draw_limit.map_or(i64::MAX, |n| n as i64));
        }
        // A filtered draw inspects both cards but puts one back.
        // Only the net gain is available against retaliation.
        let returned = i64::from(filtered && drawn > 0);
        after.grip += drawn - returned;
        if a.kind == OfferKind::Draw
            && after.grip > r.limit
            && let Some(i) = self.discard_purchase()
        {
            let play = &self.view.offers[i];
            consumed.extend(play.card.as_deref());
            if let Some(id) = play.id {
                let (tool, paid) = self.install_into(play, id, &mut after);
                installed = Some(tool);
                payment_history = Some(paid);
            }
            after.grip = r.limit;
        }
        self.price_projection(
            after,
            None,
            &consumed,
            installed.as_ref(),
            payment_history.as_ref(),
            |next, race| {
                let loss = !next.safe_development(
                    after,
                    drawn,
                    returned,
                    exposed,
                    a.kind == OfferKind::Draw,
                );
                value
                    .loss(loss)
                    .contest(self.portfolio_delta(next, after, drawn, None, race, false))
                    // A triggered install, event or ability can move a card
                    // between Corp piles. Re-observe before claiming that card.
                    .follow(next.known_finish(
                        after,
                        r.points,
                        None,
                        filtered
                            || draw_charge
                            || matches!(
                                a.kind,
                                OfferKind::Credit | OfferKind::Draw | OfferKind::RemoveTag
                            ),
                    ))
                    .contest(self.draw_value(next, after, drawn, Some(baseline)))
            },
        )
    }

    /// Project a partially emptied source. A separate handle keeps
    /// the real copy excluded at its pre-withdrawal balance.
    pub(super) fn withdrawal_remnant(&self, a: &Offer, count: i64) -> Option<Seen> {
        let ability = a.direct_ability()?;
        if matches!(ability.cost, Cost::ClickAndTrash(_)) {
            return None;
        }
        let payout = ability.payout?;
        let source = self.rig().find(|p| a.card.as_ref() == Some(&p.uid))?;
        if let Some(terms) = self.power_income_terms(a) {
            debug_assert!((1..=terms.uses).contains(&count));
            return Self::power_remnant(source, count * terms.cost);
        }
        let credit = source.counters.credit;
        let left = (credit - payout.repeated(count, Some(credit))).max(0);
        if left == 0 && effects(source.id?, Event::Emptied).any(|e| matches!(e, Effect::TrashSelf))
        {
            return None;
        }
        let mut remnant = source.clone();
        remnant.uid.clear();
        remnant.counters.credit = left;
        if a.direct_ability()?.once {
            let slot = a.ability_id?;
            remnant.used.resize(remnant.used.len().max(slot + 1), false);
            remnant.used[slot] = true;
        }
        Some(remnant)
    }

    fn power_remnant(source: &Seen, cost: i64) -> Option<Seen> {
        let left = source.counters.power - cost;
        if left <= 0
            && source.print().is_some_and(|id| {
                effects(id, Event::Emptied).any(|e| matches!(e, Effect::TrashSelf))
            })
        {
            return None;
        }
        let mut remnant = source.clone();
        remnant.uid.clear();
        remnant.counters.power = left;
        Some(remnant)
    }

    /// Price the arrival once, regardless of which earlier click
    /// brought the Runner here. Access and the following contest
    /// share the tools which survived passage.
    pub(super) fn arrival_value(
        &self,
        a: &Offer,
        visit: &Arrival,
        mut value: Value,
        uses_bid: bool,
        setup_draw: i64,
    ) -> Value {
        let mut consumed: Vec<_> = visit.spent.iter().map(String::as_str).collect();
        if a.kind == OfferKind::Play {
            consumed.extend(a.card.as_deref());
        }
        let prior_count = consumed.len();
        if visit.succeeds
            && a.kind == OfferKind::Ability
            && let Some(run) = runs::run_plan(a).filter(|p| p.take_on_success > 0)
            && let Some(source) = self.rig().find(|p| a.card.as_ref() == Some(&p.uid))
            && source.counters.credit <= i64::from(run.take_on_success)
            && source.id.is_some_and(|id| {
                effects(id, Event::Emptied).any(|e| matches!(e, Effect::TrashSelf))
            })
        {
            consumed.extend(a.card.as_deref());
        }
        let mut installed = visit.installed.as_deref();
        match &visit.replacement {
            Some(receipts::Change::Spent(copy)) => consumed.push(copy),
            Some(receipts::Change::Installed(tool)) if installed.is_none() => {
                installed = Some(tool)
            }
            _ => {}
        }
        let arrive = |next: &Seat<'_>| {
            let r = &self.view.runner;
            let mut win = false;
            let mut claimed = None;
            let mut threat = r.points.max(self.view.corp.points);
            let exposed = self.exposed_to_response() || visit.succeeds;
            let mut after = visit.wallet;
            let entry_tags = i64::from(a.run_start().is_some_and(|s| s.takes_tag()));
            after.tags += entry_tags;
            let drawn = visit.drawn;
            // The same attack can still win this turn after a draw.
            // Without one it exposes a lethal card before the steal.
            // Only compare when the alternative removes the danger.
            let cover = self.draws_after(after.clicks, drawn);
            if visit.access.is_some()
                && after.clicks > 0
                && !self.flatline_blocked()
                && cover > 0
                && self.central_loss(&visit.site, after.grip, after.corp, false)
                    == Some(danger::Danger::Access)
                && self
                    .central_loss(&visit.site, after.grip + cover, after.corp, false)
                    .is_none()
            {
                value = value.loss(true);
            }
            // The first unknown central card may injure the Runner
            // before a theft or make the following reply lethal.
            value = value.contest(-next.blind_exposure(visit).unwrap_or_default());
            let reachable = self.installation_finish(self.server(&visit.site), a.id) != Some(false);
            let mut removes_objective =
                reachable && (visit.access.is_some() || visit.displaces_score);
            if reachable && let Some((breach, tags)) = next.public_steals(a, visit) {
                after.cash = breach.funds.cash;
                after.clicks = breach.clicks;
                after.grip = breach.funds.cards;
                // Access penalties fire even when the agenda is left.
                // The breach already paid the faceup damage in cards.
                let added = tags + self.faceup_tags(self.server(&visit.site));
                after.tags += added;
                // Exposure has an economic price even without a
                // registered finisher. Don't invent a lethal operation.
                if added > 0 && after.clicks + visit.refund == 0 {
                    value = value.contest(-self.tag_price(
                        after.cash + visit.income,
                        0,
                        after.grip,
                        added,
                    ));
                }
                claimed = Some(breach);
                threat = threat.max(breach.points);
                removes_objective = breach.claims.count > 0;
                win = visit.certain && breach.points >= r.goal;
            }
            after.cash += visit.income;
            after.clicks += visit.refund;
            after.grip -= routes::exit_damage(a.id).against(self, after.grip).cards;
            let except = removes_objective.then_some(visit.site.as_str());
            let prior = if uses_bid {
                visit.contest_cost as f64 / 100.
            } else {
                0.
            };
            let race = self.contest_delta(next, after, except);
            let loss = after.grip < 0
                || next.concedes_known_score(after, except)
                || !next.reply_reachable(after, drawn, 0, exposed, threat, setup_draw > 0);
            let finish = claimed.and_then(|breach| {
                let intact = a.kind == OfferKind::Run
                    && visit.site.starts_with("remote")
                    && visit.installed.is_none()
                    && visit.counters.is_empty()
                    && visit.spent.is_empty();
                next.known_finish(
                    after,
                    breach.points,
                    Some((a, &visit.site, breach.claims)),
                    intact,
                )
            });
            let mut options = self.portfolio_delta(
                next,
                after,
                drawn,
                Some((visit, claimed.as_ref())),
                race,
                uses_bid,
            );
            if drawn > 0
                && visit.certain
                && setup_draw == 0
                && after.grip >= visit.wallet.grip
                && !next.response_risk(0, 0, threat)
            {
                options += self.draw_value(next, after, drawn, None);
            }
            // A contingent receipt only replenishes the bank on
            // success. Price each wallet separately: average cash
            // could buy a theft that neither real branch can make.
            if let Some((chance, mut stopped)) = visit.stopped {
                stopped.tags += entry_tags;
                let remaining = |rig: &Seat<'_>| {
                    let missed = self.contest_delta(rig, stopped, None);
                    self.portfolio_delta(rig, stopped, setup_draw, None, missed, false)
                };
                let backup = if visit.replacement.is_some() || consumed.len() > prior_count {
                    self.with_rig(
                        stopped,
                        &consumed[..prior_count],
                        visit.installed.as_deref(),
                        |rig| rig.with_counters(&visit.counters, &visit.site, remaining),
                    )
                } else {
                    remaining(next)
                };
                options += chance * (backup - options);
            }
            value
                .win(win)
                .loss(loss)
                .contest(prior + options)
                .follow(finish)
        };
        self.with_rig(visit.wallet, &consumed, installed, |rig| {
            rig.with_counters(&visit.counters, &visit.site, arrive)
        })
    }

    /// Use the wallet after *all* committed actions when testing a
    /// development sequence against scoring and damage replies.
    pub(super) fn safe_development(
        &self,
        after: Wallet,
        drawn: i64,
        returned: i64,
        exposed: bool,
        basic: bool,
    ) -> bool {
        let threat = self.view.runner.points.max(self.view.corp.points);
        after.grip >= 0
            && !self.concedes_known_score(after, None)
            && self.reply_reachable(after, drawn, returned, exposed, threat, basic)
    }

    /// Saving for damage is not a defense against a winning score.
    /// Require a known installed prize, a funded score next turn and
    /// no click left for a contest. Hidden agendas stay in the race bid.
    fn concedes_known_score(&self, after: Wallet, taken: Option<&str>) -> bool {
        after.clicks == 0
            && self.view.corp.deck > 0
            && self.view.servers.iter().any(|site| {
                Some(site.id.as_str()) != taken
                    && site.root_contents().any(|p| {
                        p.print()
                            .or_else(|| self.memory.knowledge.known_root(&p.uid))
                            .is_some_and(|id| {
                                id.card().kind == Kind::Agenda
                                    && near_win(
                                        &self.view.corp,
                                        i64::from(id.card().points.unwrap_or_default()),
                                    )
                                    && self.score_time(site, p, id, after) == Some(1)
                            })
                    })
            })
    }

    /// An installed run payout can fund the same next play as a wage.
    /// Require a clear approach and price the entire known breach before
    /// comparing the ordinary defenses against the Corp's next turn.
    pub(super) fn earning_run(&self) -> Option<(usize, usize)> {
        let offers = &self.view.offers;
        let mut best = None;
        for (first, a) in offers.iter().enumerate() {
            if a.kind != OfferKind::Ability || a.early_answer || a.secondary || a.play_warning {
                continue;
            }
            let Some(run) = runs::run_plan(a).filter(|r| r.take_on_success > 1) else {
                continue;
            };
            if !self.rig().any(|p| {
                a.card.as_ref() == Some(&p.uid)
                    && p.counters.credit >= i64::from(run.take_on_success)
            }) {
                continue;
            }
            for room in runs::destinations(a, run.target) {
                let site = self.server(room);
                if !site.ice.is_empty() || !site.root_slots().is_empty() {
                    continue;
                }
                let Some(target) = offers
                    .iter()
                    .position(|o| o.kind == OfferKind::Run && o.server.as_deref() == Some(room))
                else {
                    continue;
                };
                let Some((score, Some(visit))) = self.forecast_arrival(a, Some(room)) else {
                    continue;
                };
                if score <= 0 || !visit.succeeds || !visit.certain || visit.stopped.is_some() {
                    continue;
                }
                let Some((breach, tags)) = self.public_steals(a, &visit) else {
                    continue;
                };
                if breach.funds.cash > self.credits + 1
                    && breach.funds.cards >= self.hand.len() as i64
                    && breach.clicks >= self.clicks - 1
                    && visit.wallet.tags + tags + self.faceup_tags(site) <= self.view.runner.tags
                {
                    best = best.max(Some((score, std::cmp::Reverse((first, target)))));
                }
            }
        }
        best.map(|(_, p)| p.0)
    }

    fn forecast_arrival(
        &self,
        a: &Offer,
        destination: Option<&str>,
    ) -> Option<(i64, Option<Arrival>)> {
        let quote = |site: &str| {
            let mut result = None;
            let score = self.quote_offer(a, site, 0, Launch::Now, Some(&mut result));
            (score, result)
        };
        if a.kind == OfferKind::Run {
            return Some(quote(a.server.as_deref()?));
        }
        runs::destinations(a, runs::run_plan(a)?.target)
            .filter(|site| destination.is_none_or(|dest| *site == dest))
            .map(quote)
            .max_by_key(|(score, _)| *score)
    }

    // Only inspect cards observed by this seat. Optional trash cannot
    // be required to turn a speculative access into a promised win.
    fn public_steals(&self, a: &Offer, visit: &Arrival) -> Option<(access::Breach, i64)> {
        let site = self.server(&visit.site);
        let quota = visit.access?;
        let w = visit.wallet;
        let funds = access::Funding {
            cash: w.cash,
            cards: w.grip,
            temporary: visit.temporary,
            ..Default::default()
        };
        let mut b = access::Breach::start(self, funds, w.clicks);
        let mut tags = 0;
        let mut see = |p: &Seen, installed: bool| {
            if !installed && self.pile_steal_bid(p.print()?) > 0 {
                return None;
            }
            let taken = if installed || site.id == "archives" {
                b.visit(self, site, p, installed)
            } else {
                b.inspect_rd(self, p)
            }?;
            if taken == access::Outcome::Steal && !p.suppressed {
                for effect in effects(p.print()?, Event::Stolen) {
                    if let Effect::Tag(n) = effect {
                        tags += i64::from(n);
                    }
                }
            }
            Some(b.points >= self.view.runner.goal)
        };
        if site.id == "rd" {
            let width = self.known_rd_width(quota, a.id)?;
            for id in self.memory.knowledge.prefix().take(width) {
                if see(
                    &Seen {
                        id: Some(id),
                        ..Default::default()
                    },
                    false,
                )? {
                    break;
                }
            }
        } else if site.id == "archives" {
            // A winning steal settles before exit damage. Require a
            // completely known, unguarded pile to certify the outcome.
            if !site.root_slots().is_empty()
                || self.view.corp.discard.iter().any(|p| p.print().is_none())
            {
                return None;
            }
            for p in &self.view.corp.discard {
                if see(p, false)? {
                    break;
                }
            }
        } else if site.id != "hq" {
            let [p] = site.root_slots() else {
                return None;
            };
            let id = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid))?;
            if id.card().kind != Kind::Agenda {
                return None;
            }
            see(
                &Seen {
                    id: Some(id),
                    ..p.clone()
                },
                true,
            )?;
        } else {
            return None;
        }
        Some((b, tags))
    }

    /// A click allocated to removing a tag is unavailable for either
    /// drawing or paying for a defense. Partial clears can lower scaled
    /// damage, even when there is no way to clear every tag.
    pub(super) fn reply_reachable(
        &self,
        w: Wallet,
        drawn: i64,
        returned: i64,
        exposed: bool,
        threat: i64,
        basic: bool,
    ) -> bool {
        let r = &self.view.runner;
        if self.flatline_blocked() || self.view.corp.deck == 0 && self.turn_end_hit() == 0 {
            return true;
        }
        // The projected rig contains newly installed resources and omits
        // spent copies. A trash-for-clicks action needs one live click.
        let mut w = w;
        if w.clicks > 0 && w.tags > 0 {
            for source in self.rig().filter(|p| !p.suppressed) {
                let Some(d) = rules(source) else { continue };
                let refund = d
                    .abilities
                    .iter()
                    .enumerate()
                    .filter(|(i, a)| !a.once || source.used.get(*i) != Some(&true))
                    .find_map(|(_, a)| tags::click_refund(a));
                if let Some((gain, clear)) = refund {
                    w.clicks += gain - 1;
                    w.tags = (w.tags - clear).max(0);
                }
            }
        }
        let left = w.clicks.clamp(0, 16);
        // Returned cards refill the stack but still consumed a draw
        // allowance when they were inspected.
        let deck = (r.deck - drawn + returned).max(0);
        let capacity = self.grip_after_draws(r.hand_size as i64, r.clicks);
        let reserve = self.root_reply_reserve(capacity);
        for clear in 0..=w.tags.min(left) {
            let clicks = left - clear;
            let due = clear * r.basic_remove_tag_cost();
            let tags = w.tags - clear;
            if self.fatal_tag_swap(tags) {
                continue;
            }
            let hit = if r.tagged_with(tags) {
                self.tag_reply(tags, false, Some(w.corp))
            } else {
                0
            };
            let prior = i64::from(basic);
            let draw_limit = r
                .draw_limit
                .map_or(deck, |n| (n as i64 - drawn).max(0).min(deck));
            for draw in 0..=clicks {
                let extra =
                    (self.basic_cards(prior + draw) - self.basic_cards(prior)).min(draw_limit);
                let grip = (w.grip + extra).min(r.limit);
                // Test the hand and shield against the same bank left
                // after the clear. A paid answer may need a spare wage.
                let can_cover = |cash| {
                    self.with_defense_bank(cash, |s| {
                        let needed = if cash > self.credits && grip < reserve {
                            s.root_reply_reserve(capacity)
                        } else {
                            reserve
                        };
                        grip >= needed
                            && !s.net_exposed_at(grip, exposed || r.ran_this_turn, w.corp)
                    })
                };
                let grip = grip - self.turn_end_hit();
                if grip < hit {
                    continue;
                }
                let spare = clicks - draw;
                let covered = w.cash >= due && can_cover(w.cash - due);
                if covered
                    && (!exposed
                        || self.can_recover(grip, w.cash - due, spare, deck - extra, threat, false))
                {
                    return true;
                }
                // One quote for all spare clicks shares every finite
                // withdrawal between tag removal and damage buyouts.
                let cash = self.rebuild_cash(w.cash, spare, 0) - due;
                if cash >= 0
                    && (covered || (cash > w.cash - due && can_cover(cash)))
                    && (!exposed || !self.response_risk(grip, cash, threat))
                {
                    return true;
                }
            }
        }
        false
    }
}
