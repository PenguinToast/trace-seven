//! Price an access and the following trip from the same cash and grip.
//! A run first unlocks the remote, then success income arrives, then cards
//! are accessed. Which second steal works can depend on the first result.
use super::access::Row;
use super::*;
use crate::runner::access::{Breach, Funding};

#[derive(Clone, Copy)]
struct Budget {
    cash: i64,
    cards: i64,
    clicks: i64,
    need: i64,
    claims: prize::Steals,
}

impl Seat<'_> {
    fn finish_budget(&self) -> Budget {
        Budget {
            cash: self.credits,
            cards: self.hand.len() as i64,
            clicks: self.clicks,
            need: self.view.runner.goal - self.view.runner.points,
            claims: prize::Steals::default(),
        }
    }

    fn can_finish_remote(&self, b: Budget) -> bool {
        if b.need <= 0 {
            return true;
        }
        self.view.servers.iter().any(|site| {
            if matches!(site.id.as_str(), "rd" | "hq" | "archives")
                || !site.ice.is_empty()
                || site.root.iter().any(|p| p.print().is_none())
                || site_tolls(site).next().is_some()
            {
                return false;
            }
            let prize = self.prize(site);
            let fee = prize.spend;
            prize.points >= b.need
                && b.claims.combine(prize.claims).is_some()
                && b.cards >= fee.cards
                && b.clicks > fee.clicks
                && b.cash + self.successful_run_income(&site.id) + self.view.corp.bad_pub
                    >= fee.credits
        })
    }

    fn forced_trash(&self, site: &Server, cash: i64) -> i64 {
        let mut funds = super::super::access::Funding {
            cash,
            cards: self.hand.len() as i64,
            ..Default::default()
        };
        for p in site.root.iter().filter(|p| !p.suppressed) {
            if rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::TrashRequired))
                && let Some(purchase) = self.purchase(p, true, true, funds)
            {
                funds = purchase;
            }
        }
        funds.cash
    }

    /// The sampled central pile retains its order. Offer it before known
    /// upgrades so a forced trash cannot consume a payable steal fee.
    fn resolve_access(&self, site: &Server, row: &Row, b: Budget) -> Option<Budget> {
        let receipt = goals::settle(
            self,
            site,
            row,
            Funding {
                cash: b.cash,
                cards: b.cards,
                ..Default::default()
            },
            b.clicks,
            0,
        )?;
        if receipt.unresolved {
            return None;
        }
        let breach = receipt.breach;
        Some(Budget {
            cash: breach.funds.cash,
            cards: breach.funds.cards,
            clicks: breach.clicks,
            need: self.view.runner.goal - breach.points,
            claims: breach.claims,
        })
    }

    pub(in crate::runner) fn win_on_this_breach(&self, site: &Server, funds: Funding) -> bool {
        let via = self.view.run.as_ref().and_then(|r| r.source);
        let succeeds = self.projected_success().is_some();
        let alternate = via.filter(|_| succeeds).and_then(|id| self.alternate(id));
        let site = alternate.map_or(site, |a| self.server(a.breach.id()));
        let added = alternate
            .map(|a| Access::Extra(a.bonus))
            .or_else(|| {
                self.view
                    .run
                    .as_ref()?
                    .instruction
                    .map(|plan| plan.extra_access)
            })
            .unwrap_or(Access::None)
            .on_arrival(succeeds);
        let width = self.access_width(site.id == "rd", added, via).max(1) as usize;
        self.can_win_breach(site, width, funds, self.clicks)
    }

    /// Once a reply is active, a tiny chance of winning a second
    /// central breach need not justify giving up a funded defense.
    pub(in crate::runner) fn win_before_reply(
        &self,
        site: &Server,
        width: usize,
        funds: Funding,
        bank: i64,
        clicks: i64,
        sample: Option<Sample>,
    ) -> bool {
        let Some(sample) = sample.filter(|_| self.exposed_to_response() && clicks == 0) else {
            return self.can_win_breach(site, width, funds, clicks);
        };
        let win = if let Some(goal) = self.breach_goal(site, width) {
            goal.evaluate(self, funds, clicks, 0).win
        } else if self.can_win_breach(site, width, funds, clicks) {
            // Exact enumeration has a limit. Treat any payable steal
            // as a potential win rather than undersell a wide access.
            sample.hit
        } else {
            0.
        };
        win > 0.
            && (win >= 1.
                || self
                    .view
                    .servers
                    .iter()
                    .any(|s| self.score_window(s).wins >= 0.5)
                || !self.success_reply(
                    funds.cards.min(self.view.runner.limit),
                    bank,
                    self.view.runner.points.max(self.view.corp.points),
                    false,
                    Some((sample.pool.slots, win)),
                ))
    }

    pub(in crate::runner) fn can_win_breach(
        &self,
        site: &Server,
        width: usize,
        funds: Funding,
        clicks: i64,
    ) -> bool {
        if let Some(goal) = self.breach_goal(site, width) {
            return goal.evaluate(self, funds, clicks, 0).win > 0.;
        }

        // A partial registration cannot give calibrated probabilities.
        // It can still prove that a payable agenda is possible. Do not
        // count a copy already located elsewhere or past our last access.
        let knowledge = &self.memory.knowledge;
        let wins = |p: &Seen, installed| {
            let mut b = Breach::start(self, funds, clicks);
            b.visit(self, site, p, installed).is_some() && b.points >= self.view.runner.goal
        };
        let available = match site.id.as_str() {
            "rd" => {
                let n = width.min(self.view.corp.deck.max(0) as usize);
                let mut free = n;
                for id in knowledge.depths().iter().take(n).flatten() {
                    free -= 1;
                    if wins(
                        &Seen {
                            id: Some(*id),
                            ..Default::default()
                        },
                        false,
                    ) {
                        return true;
                    }
                }
                free > 0
            }
            "hq" => {
                if knowledge.known_hq().any(|id| {
                    wins(
                        &Seen {
                            id: Some(id),
                            ..Default::default()
                        },
                        false,
                    )
                }) {
                    return true;
                }
                self.view.corp.hand_size > knowledge.known_hq().count()
            }
            "archives" => return self.view.corp.discard.iter().any(|p| wins(p, false)),
            _ => {
                if site.root.iter().any(|p| wins(p, true)) {
                    return true;
                }
                self.hidden_prize_slot(site)
            }
        };
        available
            && self.opponent.is_some_and(|list| {
                list.keys().copied().any(|id| {
                    id.card().kind == Kind::Agenda
                        && usize::from(knowledge.copies(Some(list), id))
                            > knowledge
                                .known_hq()
                                .chain(knowledge.depths().iter().flatten().copied())
                                .filter(|p| *p == id)
                                .count()
                        && wins(
                            &Seen {
                                id: Some(id),
                                ..Default::default()
                            },
                            false,
                        )
                })
            })
    }

    /// A free run that reveals the top can separate two otherwise blind
    /// paid centrals. It must leave a funded attack on either observation.
    fn information_run(&self) -> Option<usize> {
        let v = self.view;
        if self.clicks < 2
            || v.runner.successful_run
            || !v.central_runs.is_empty()
            || self.memory.knowledge.top().is_some()
            || !self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(|d| d.first_success_look())
        {
            return None;
        }
        let launch = |s: &str| {
            v.offers.iter().position(|a| {
                a.kind == OfferKind::Run && a.server.as_deref() == Some(s) && !a.early_answer
            })
        };
        let b = self.finish_budget();
        for s in ["rd", "hq"] {
            let site = self.server(s);
            let trip = self.repeat_cost(site, launch(s)?)?;
            if trip.credits <= 0 || trip.credits > b.cash || trip.clicks >= b.clicks {
                return None;
            }
            let rows = self.possible_accesses(s)?;
            let hits = rows
                .iter()
                .filter(|row| {
                    self.resolve_access(
                        site,
                        row,
                        Budget {
                            cash: b.cash - trip.credits,
                            clicks: b.clicks - 1 - trip.clicks,
                            ..b
                        },
                    )
                    .is_some_and(|after| after.need <= 0)
                })
                .count();
            if hits == 0 || hits == rows.len() {
                return None;
            }
        }
        let archives = self.server("archives");
        (archives.ice.is_empty() && archives.root.is_empty() && v.corp.discard.is_empty())
            .then(|| launch("archives"))
            .flatten()
    }

    /// Quote blind central accesses followed by the now-unlocked steal. A
    /// credit click belongs before the first run only if that improves the
    /// chance of finishing, not just the size of the ending bank.
    pub(in crate::runner) fn access_pair(&self) -> Option<usize> {
        self.opponent?;
        let v = self.view;
        if let Some(i) = self.information_run() {
            return Some(i);
        }
        let b = self.finish_budget();
        if b.clicks < 2
            || b.need <= 0
            || !v
                .corp
                .active_identity
                .and_then(definition)
                .is_some_and(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::CentralRunBeforeRemote))
                })
            || v.offers.iter().any(|a| {
                a.kind == OfferKind::Run
                    && a.server
                        .as_deref()
                        .is_some_and(|s| !matches!(s, "rd" | "hq" | "archives"))
            })
            || !v.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        let mut best = None;
        let mut chance = 0.;
        for extra in 0..=(b.clicks - 2).min(2) {
            for (i, a) in v
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == OfferKind::Run && !a.early_answer)
            {
                let Some(server @ ("rd" | "hq")) = a.server.as_deref() else {
                    continue;
                };
                let site = self.server(server);
                let Some(fee) = self.repeat_cost(site, i) else {
                    continue;
                };
                if fee.credits > b.cash + extra || fee.clicks + extra >= b.clicks {
                    continue;
                }
                let Some(rows) = self.possible_accesses(server) else {
                    continue;
                };
                let before = Budget {
                    cash: b.cash + extra + self.successful_run_income(server) - fee.credits,
                    clicks: b.clicks - extra - fee.clicks,
                    cards: b.cards - fee.cards,
                    ..b
                };
                let p = rows
                    .iter()
                    .filter(|r| {
                        self.resolve_access(site, r, before)
                            .is_some_and(|after| self.can_finish_remote(after))
                    })
                    .map(|r| r.probability)
                    .sum::<f64>();
                if p > chance {
                    chance = p;
                    best = if extra > 0 {
                        v.offers.iter().position(|a| a.kind == OfferKind::Credit)
                    } else {
                        Some(i)
                    };
                }
            }
        }
        best
    }

    /// Cleanup and preparation only matter after the trip. If the legal
    /// offer reaches known points now, price the whole breach instead.
    /// Recheck at the destination prompt after the event has been paid.
    pub(in crate::runner) fn central_finish(&self) -> Option<usize> {
        let v = self.view;
        if v.active.is_corp()
            || v.run.is_some()
            || v.mission.is_some()
            || v.heist.is_some()
            || !(v.phase == "action" || v.pending_run.is_some())
        {
            return None;
        }
        let m = &self.memory.knowledge;
        let need = v.runner.goal - v.runner.points;
        let points = |id| prize(id, false).unwrap_or(0) as i64;
        let mut preparation = None;
        for (name, known) in [
            ("rd", m.prefix().map(points).sum::<i64>()),
            ("hq", m.known_hq().map(points).sum::<i64>()),
        ] {
            if known < need || need <= 0 || self.breach_reward(name).is_some() {
                continue;
            }
            let site = self.server(name);
            if !site.root.is_empty() || site.ice.iter().any(|p| !p.rezzed) {
                continue;
            }
            for (i, a) in v.offers.iter().enumerate() {
                let Some(first) = self.finish_via(site, i, a, preparation.is_none()) else {
                    continue;
                };
                if first == i {
                    return Some(i);
                }
                preparation = Some(first);
            }
        }
        preparation
    }

    fn finish_via(&self, site: &Server, i: usize, a: &Offer, prepare: bool) -> Option<usize> {
        use crate::runs;
        let name = site.id.as_str();
        let v = self.view;
        let need = v.runner.goal - v.runner.points;
        if a.early_answer || a.secondary || a.play_warning {
            return None;
        }
        let pending = a.pick_purpose == Some(PickPurpose::Run) && a.mode.as_deref() == Some(name);
        let (plan, via) = if pending {
            (v.pending_run.as_ref(), self.memory.runs.pending_source(v))
        } else if a.kind == OfferKind::Run && a.server.as_deref() == Some(name) {
            (None, None)
        } else {
            let plan = runs::run_plan(a)?;
            if !runs::destinations(a, plan.target).any(|s| s == name) {
                return None;
            }
            (Some(plan), a.id)
        };
        let succeeds = self.arrival_succeeds(name);
        let access = plan.map_or(Access::None, |p| p.extra_access.on_arrival(succeeds));
        if plan.is_some_and(|p| p.success_server.is_some() || access == Access::None)
            || access == Access::Bottom
            || via
                .and_then(definition)
                .is_some_and(|d| !d.pay_extra.is_empty() || d.run_notes.instead.is_some())
        {
            return None;
        }
        let rd = name == "rd";
        let quota = self.central_quota(rd, false);
        let source = if access == Access::Virus {
            self.rig()
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map_or(0, |p| self.counted_viruses(p, false))
        } else {
            self.source_access(access, via)
        };
        let width = quota.width(source);
        if (width < 2 || !rd && width < v.corp.hand_size as i64)
            && !v.rig.iter().any(|p| !p.access_funding.is_empty())
        {
            return None;
        }
        let mut fee = self.repeat_cost(site, i)?;
        fee.cards += i64::from(a.kind == OfferKind::Play);
        fee.clicks -= i64::from(pending);
        let returns = self.hq_returns_on_path(site, via);
        let rows = if rd {
            if returns > 0 {
                return None;
            }
            Vec::new()
        } else {
            // The Corp chooses which cards leave HQ. Require a win for
            // every surviving subset, still funding a full-width breach
            // in case the Corp takes the optional draws.
            let retained = v.corp.hand_size.saturating_sub(returns);
            if retained == 0 {
                return None;
            }
            self.access_samples(name, retained)?
        };
        let income = self.successful_run_income(name);
        let approach = if site.ice.is_empty() {
            0
        } else {
            fee.credits - cost(a) + v.corp.bad_pub
        };
        let draw = plan
            .filter(|_| succeeds)
            .map_or(0, |p| i64::from(p.draw_on_success));
        self.prepare_access(i, fee, !pending && prepare, |mut funds, clicks| {
            if clicks == self.clicks - fee.clicks {
                funds.cards += draw.min(v.runner.deck);
            }
            funds.cash += income;
            // An optional purchase uses the same bank as the steal.
            // Re-price it after real setup receipts and reserve balances
            // the approach could have spent on breaks.
            let wins = |width: i64, cost: i64| {
                if width < 2 || funds.cash < cost {
                    return false;
                }
                let funds = Funding {
                    cash: funds.cash - cost,
                    ..funds
                };
                if rd {
                    let width = width.min(v.corp.deck).max(0) as usize;
                    let prefix = self.memory.knowledge.prefix().take(width);
                    self.rd_line(prefix, funds, clicks, width) >= need
                } else {
                    // A known HQ winner may be accessed last.
                    let b = Budget {
                        cash: funds.cash,
                        cards: funds.cards,
                        clicks,
                        need,
                        claims: prize::Steals::default(),
                    };
                    width >= v.corp.hand_size as i64
                        && !rows.is_empty()
                        && rows.iter().all(|row| {
                            self.resolve_access(site, row, b)
                                .is_some_and(|left| left.need <= 0)
                        })
                }
            };
            wins(width, 0)
                || self
                    .paid_access_bonus(site, width, via, funds.cash, approach)
                    .is_some_and(|bonus| wins(quota.width(source + bonus.extra), bonus.pool))
        })
    }

    /// When the strategic pilot already wants an open central on the
    /// last click, compare its paid outcomes to a wider breach. Do not
    /// substitute a speculative run for a draw, install or remote contest.
    pub(in crate::runner) fn wider_breach(&self, pilot: usize) -> Option<usize> {
        self.opponent?;
        let fixed = self.view.offers.get(pilot)?;
        if self.clicks != 1 || fixed.kind != OfferKind::Run {
            return None;
        }
        let quote = |index: usize| {
            let offer = &self.view.offers[index];
            let server = offer.server.as_deref()?;
            if !matches!(server, "rd" | "hq") {
                return None;
            }
            let site = self.server(server);
            if !site.ice.is_empty() || !site.root.is_empty() || cost(offer) != 0 {
                return None;
            }
            let budget = Budget {
                cash: self.credits + self.successful_run_income(server),
                clicks: 0,
                ..self.finish_budget()
            };
            let mut payoff = 0.;
            for row in self.possible_accesses(server)? {
                let after = self.resolve_access(site, &row, budget)?;
                payoff += row.probability * (budget.need - after.need).min(budget.need) as f64;
            }
            Some(payoff)
        };
        let opposite = match fixed.server.as_deref()? {
            "rd" => "hq",
            "hq" => "rd",
            _ => return None,
        };
        let other = self.view.offers.iter().position(|a| {
            a.kind == OfferKind::Run && !a.early_answer && a.server.as_deref() == Some(opposite)
        })?;
        if self.access_width(opposite == "rd", Access::None, None)
            <= self.access_width(opposite == "hq", Access::None, None)
        {
            return None;
        }
        let gain = quote(other)?;
        let baseline = quote(pilot)?;
        (gain > baseline).then_some(other)
    }

    /// A new rez or a costly outer encounter can change the price
    /// of continuing. Compare just the remaining trip from this paid
    /// movement window against contesting another scoring room.
    pub(crate) fn preserve_contest(&self, site: &Server, ahead: usize) -> bool {
        use crate::runner::race::Wallet;

        let v = self.view;
        let Some(run) = &v.run else { return false };
        if self.level != ARCHITECT
            || self.clicks <= 0
            || !matches!(v.phase, "movement" | "encounter-ice")
            || ahead == 0
            || ahead > site.ice.len()
            || !matches!(site.id.as_str(), "hq" | "rd")
            || !site.root.is_empty()
            || run.source.is_some()
            || run.temporary
            || self.memory.runs.goal.is_some()
            || near_win(&v.runner, 3)
            || !v
                .servers
                .iter()
                .any(|s| !matches!(s.id.as_str(), "hq" | "rd" | "archives") && !s.root.is_empty())
        {
            return false;
        }
        // A hidden layer, alternative payment or selective break might
        // preserve both runs. Require a known stop, no optional trade,
        // and an ordinary single access without another success reward.
        let inner = &site.ice[..ahead];
        let grip = self.hand.len() as i64;
        if inner.iter().any(|p| {
            !p.rezzed
                || !p.hosted.is_empty()
                || self.native_break(p, self.breaks_needed(p)).is_some()
                || !p
                    .subs
                    .iter()
                    .any(|row| row.unresolved() && row.effect.end == Some("run"))
                || !self.float_candidates(p).is_empty()
        }) || self.access_width(site.id == "rd", Access::None, None) > 1
            || self.known_steal_cost(site).is_some()
            || self.success_payoff(&site.id)
            || self.breach_reward(&site.id).is_some()
            || self
                .success_budget(grip)
                .is_some_and(|p| p.drawn > 0 || p.bank > self.credits)
            || self.jack_effects().1 > 0
        {
            return false;
        }
        let before = self.balances();
        let Some(left) =
            self.float_finish(site, inner, self.encounter_wallet(site), Default::default())
        else {
            return false;
        };
        if left.cash >= before.cash && left.grip >= before.grip && left.clicks >= before.clicks {
            return false;
        }
        let after = Wallet {
            cash: left.cash,
            clicks: left.clicks,
            grip: left.grip,
            ..before
        };
        let lost = self.lost_contest(Some(&site.id), before, after);
        if lost <= 0. {
            return false;
        }
        let Some(rows) = self.possible_accesses(&site.id) else {
            return false;
        };
        let mut expected = 0.;
        for row in rows {
            if let Some(points) = row.cards.first().and_then(|c| prize(c.print, false)) {
                if near_win(&v.runner, points as i64) {
                    return false;
                }
                expected += points as f64 * row.probability;
            }
        }
        // Even denying those points to the Corp is worth less than
        // the other room. The usual failed-run memory guards retries.
        lost > expected * 2.
    }

    /// The launch has already happened. Jacking out does not refund its
    /// click, but can preserve the only viable second attack.
    pub(crate) fn protect_follow_up(&self, site: &Server) -> bool {
        if self.clicks < 1 || !matches!(site.id.as_str(), "rd" | "hq" | "archives") {
            return false;
        }
        let leave = self.finish_budget();
        let enter = Budget {
            cash: leave.cash + self.successful_run_income(&site.id),
            ..leave
        };
        if self.can_finish_remote(leave) {
            if let Some(rows) = self.possible_accesses(&site.id) {
                return rows.iter().any(|r| {
                    r.probability > 0.
                        && !self
                            .resolve_access(site, r, enter)
                            .is_some_and(|after| self.can_finish_remote(after))
                });
            }
            return !self.can_finish_remote(Budget {
                cash: self.forced_trash(site, enter.cash),
                ..enter
            });
        }
        let cash = self.forced_trash(site, enter.cash);
        if cash >= leave.cash || site.id == "hq" {
            return false;
        }
        let hq = self.server("hq");
        hq.ice.is_empty()
            && self.possible_accesses("hq").is_some_and(|rows| {
                rows.iter().any(|r| {
                    let before = self.resolve_access(hq, r, enter);
                    let after = self.resolve_access(
                        hq,
                        r,
                        Budget {
                            cash: cash + self.successful_run_income("hq"),
                            ..enter
                        },
                    );
                    before
                        .zip(after)
                        .is_some_and(|(before, after)| before.need < after.need)
                })
            })
    }
}
