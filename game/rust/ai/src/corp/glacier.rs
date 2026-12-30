//! Score on the next turn behind repeatable defenses. The Runner can pay
//! for each passage in credits or clicks, and a scored stop forces another
//! attempt. Count only funds left after the agenda and all surviving ice.
use super::*;
use trace7_rules::cards::{Central, CorpEffect, Event, Target, psi::Stakes};

#[derive(Clone, Copy)]
enum Defense {
    Bid,
    Trace(i64),
}
fn defense(p: &Seen) -> Option<Defense> {
    if p.suppressed || printed(p)?.kind != Kind::Upgrade {
        return None;
    }
    let d = rules(p)?;
    if d.psi.is_some_and(|q| q.stakes == Stakes::EndRun) {
        return Some(Defense::Bid);
    }
    crate::runner::access_trace::restriction(p).map(Defense::Trace)
}

// First-click income discourages running another server, and is
// dispensable once the same remote can protect a score.
fn first_click_income(d: &Definition) -> bool {
    d.first_runner_click_income()
        .is_some_and(|amount| amount > 0)
}

fn ends_run(p: &Seen) -> bool {
    !p.suppressed
        && rules(p).is_some_and(|d| {
            d.abilities.iter().any(|a| {
                a.effects()
                    .iter()
                    .any(|e| matches!(e, Effect::Corp(CorpEffect::EndRun)))
            })
        })
}

impl Seat<'_> {
    fn central_first(&self) -> bool {
        self.view
            .corp
            .active_identity
            .and_then(definition)
            .is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::CentralRunBeforeRemote))
            })
    }

    pub(super) fn archives_into_hq(&self) -> bool {
        self.rig().filter(|p| !p.suppressed).any(|p| {
            rules(p).is_some_and(|d| {
                d.run_abilities().any(|(_, step)| {
                    step.run.target == Target::Archives
                        && step.run.success_server == Some(Central::Hq)
                })
            })
        })
    }

    /// A support asset can wait. A psi defense has to rez before the
    /// innermost layer is passed, including when the run bypasses it.
    pub(super) fn glacier_rez(&self, a: &Offer) -> Option<i64> {
        if self.level == APPRENTICE || !self.central_first() {
            return None;
        }
        let uid = a.card.as_deref()?;
        if let Some(run) = &self.view.run {
            let site = self.server(&run.server);
            let upgrade = site.root.iter().find(|p| p.uid == uid)?;
            if !matches!(defense(upgrade), Some(Defense::Bid)) || run.position != 1 {
                return None;
            }
            let target = site.root.iter().find(|p| agenda(*p) && left(p) <= 3)?;
            let layer = site.ice.first()?;
            let encounter = usize::from(self.view.runner.passage.encounters) + 1;
            if run
                .source
                .is_some_and(|id| self.skips_encounter(site, layer, id, encounter))
            {
                return Some(180);
            }
            let reserve = (2 * left(target) - 3 - self.start_income()).max(0);
            if self.strong_stop(layer)
                && defense::fee(layer) + a.rez_pool_cost() + reserve > self.credits
            {
                return Some(-1);
            }
            return None;
        }
        if printed(a)?.kind != Kind::Asset
            || !rules(a)?
                .triggers
                .iter()
                .any(|t| matches!(t.on, Event::AgendaScored))
        {
            return None;
        }
        let reserved = self.view.servers.iter().any(|s| {
            (s.id == "rd" || s.id == "hq" && self.hand.iter().any(agenda))
                && !s.ice.iter().any(|p| p.rezzed)
                && self.loses_stop(s.ice.iter(), self.credits, self.credits - a.rez_pool_cost())
        });
        Some(if reserved { -1 } else { 105 })
    }

    fn retry_value(
        &self,
        site: &Server,
        target: &Seen,
        bank: i64,
        prep: Option<&Seen>,
        attempts: i64,
    ) -> f64 {
        let ice = prep.filter(|p| printed(*p).is_some_and(|f| f.kind == Kind::Ice));
        let wall = self.coverage_after(site, bank, ice);
        let spare = 4 - i64::from(self.central_first()) - attempts;
        let cash = self.contest_bank(spare.max(0)) + self.run_funding(site);
        let steal = self.lock_fee(site, target);
        let blocked = wall.stop
            || spare < attempts * wall.forced_clicks
            || wall.toll * attempts + steal > cash;
        let mut value = if blocked {
            7.
        } else {
            let cap = if wall.tax + (steal as f64) < cash as f64 / 2. {
                4.
            } else {
                5.
            };
            (wall.tax + (steal as f64 / 2.).min(2.)).min(cap)
        };
        let mut budget = bank - wall.paid;
        // Evaluate in timing order. A psi defense may spend two credits
        // before a successful-run trace.
        for bid in [true, false] {
            let Some((def, source)) = site
                .root
                .iter()
                .chain(prep)
                .filter_map(|p| Some((defense(p)?, p)))
                .find(|(d, _)| matches!(d, Defense::Bid) == bid)
            else {
                continue;
            };
            let price = defense::fee(source);
            if budget < price {
                continue;
            }
            budget -= price;
            match def {
                Defense::Bid if budget > 0 => {
                    value += 2. + f64::from(budget > 1);
                    budget = (budget - 2).max(0);
                }
                Defense::Trace(base)
                    if !blocked
                        && budget
                            >= crate::trace::lock_bid(
                                cash - wall.toll,
                                self.trace_floor(base),
                                steal,
                            ) =>
                {
                    // Losing leaves the source accessible. Only count a
                    // full stop when removing it and returning also fails.
                    let passes = attempts + 1;
                    let clicks = spare - 1 - passes * wall.forced_clicks;
                    let removal = if self.rig().any(|p| p.access_tool_grip.is_some()) {
                        0
                    } else {
                        source
                            .print()
                            .and_then(|id| {
                                self.trash_price(source, id, true)
                                    .map(|fee| (fee - self.trash_credits(id, true)).max(0))
                            })
                            .unwrap_or_default()
                    };
                    let available = self.contest_bank(clicks.max(0))
                        + self.run_funding(site)
                        + (passes - 1) * self.view.corp.bad_pub;
                    if clicks < 0 || passes * wall.toll + removal + steal > available {
                        value = value.max(7.);
                    } else {
                        value += 2.;
                    }
                }
                _ => (),
            }
        }
        value + (attempts - 1).min(2) as f64
    }

    /// If the Runner has exhausted the stack, postponing a contested
    /// finish cannot improve the rig matchup. Keep a late-game reserve.
    fn can_race(&self, target: &Seen) -> bool {
        let c = &self.view.corp;
        if self.view.turn < 30 || self.view.runner.deck != 0 {
            return false;
        }
        let sites = &self.view.servers;
        let available = self
            .hand
            .iter()
            .chain(sites.iter().flat_map(|s| &s.root))
            .filter(agenda)
            .filter_map(|p| printed(p)?.points)
            .map(i64::from)
            .sum();
        let fees: i64 = sites
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .filter(|p| !agenda(*p))
            .map(defense::fee)
            .sum();
        near_win(c, available) && self.credits >= 20 + fees + left(target)
    }

    pub(super) fn glacier(&self) -> Option<usize> {
        let c = &self.view.corp;
        let central = self.central_first();
        let attempts = 1 + c
            .scored
            .iter()
            .filter(|p| ends_run(p))
            .map(|p| p.counters.agenda)
            .sum::<i64>();
        let installed = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| agenda(*p));
        if let Some(target) = installed {
            return (left(target) > 3 && (central || self.can_race(target)))
                .then(|| {
                    self.view.offers.iter().position(|a| {
                        a.kind == OfferKind::Advance
                            && legal(a)
                            && a.card.as_ref() == Some(&target.uid)
                    })
                })
                .flatten();
        }
        if !central
            && attempts == 1
            && !self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| defense(p).is_some())
            && !(self.level == ARCHITECT && self.hand.iter().any(|p| defense(p).is_some()))
            && self.view.turn < 30
        {
            return None;
        }
        let agendas: Vec<_> = self.hand.iter().filter(agenda).collect();
        if agendas.is_empty() && !central {
            return None;
        }
        let mut best = None;
        let mut consider = |score: f64, i: usize| {
            if best.is_none_or(|(value, _)| score > value) {
                best = Some((score, i));
            }
        };
        for (i, a) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a))
        {
            if a.kind == OfferKind::Credit && central && !agendas.is_empty() && self.credits < 9 {
                consider(5., i);
            }
            if a.kind != OfferKind::Play {
                continue;
            }
            let Some(card) = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref()) else {
                continue;
            };
            let Some(face) = printed(card) else {
                continue;
            };
            if central && self.credits < 9 && self.clicks > a.click_cost {
                let full_reveal = self.reveal_gain(a).is_some_and(|gain| gain >= 5);
                if self.cash_gain(a) >= 3 || full_reveal {
                    consider(22., i);
                    continue;
                }
            }
            let Some(name) = a.server.as_deref() else {
                continue;
            };
            let site = self.server(name);
            if !remote(site) {
                if central
                    && face.kind == Kind::Ice
                    && site.ice.is_empty()
                    && (name == "rd"
                        || !agendas.is_empty() && (name == "hq" || self.archives_into_hq()))
                {
                    let guard =
                        self.coverage_after(site, self.credits + self.clicks - 1, Some(card));
                    let exposure = if name == "rd" {
                        self.rd_risk(1).map_or(0., |(hit, win)| 2. * hit + win)
                    } else {
                        let (hit, win) = self.hq_risk(Some(card), 1);
                        hit + win
                    };
                    if guard.stop || guard.tax >= 1. {
                        consider(
                            18. + f64::from(guard.stop) + guard.tax.min(5.) * 0.3
                                - guard.paid as f64 * 0.25
                                + exposure,
                            i,
                        );
                    }
                }
                continue;
            }
            if central
                && face.kind == Kind::Asset
                && site.root.is_empty()
                && rules(card).is_some_and(first_click_income)
                && self.credits >= defense::fee(card)
            {
                let value = if self.credits < 10 { 17. } else { 7. };
                consider(value + f64::from(!site.ice.is_empty()), i);
                continue;
            }
            if face.kind == Kind::Agenda && self.clicks == 1 + left(card) % 3 && self.can_race(card)
            {
                let wall = self.guard(site, self.credits - left(card));
                consider(6. + 3. * f64::from(wall.stop) + wall.tax.min(12.) / 4., i);
            }
            let prep = match face.kind {
                Kind::Agenda if !site.ice.is_empty() => None,
                Kind::Ice if central && site.ice.is_empty() => Some(card),
                Kind::Upgrade
                    if (central || self.level == ARCHITECT)
                        && !site.ice.is_empty()
                        && defense(card).is_some()
                        && !site.root.iter().any(|p| p.id == card.id) =>
                {
                    Some(card)
                }
                _ => continue,
            };
            if site.root.iter().any(|p| {
                printed(p).is_some_and(|f| f.kind == Kind::Asset)
                    && !rules(p).is_some_and(first_click_income)
            }) {
                continue;
            }
            // Improving the remote can still be worth this turn even
            // when there is no safe immediate scoring window.
            if prep.is_some()
                && let Some(&next) = agendas.iter().min_by_key(|t| left(t))
            {
                let bank =
                    self.credits - cost(a) + self.clicks - 1 + self.start_income() - left(next);
                if bank >= 0 {
                    let after = self.retry_value(site, next, bank, prep, attempts);
                    if after >= 3.
                        && after > self.retry_value(site, next, bank + cost(a), None, attempts)
                    {
                        consider(12. + after.min(10.) * 0.4, i);
                    }
                }
            }
            for &target in &agendas {
                if prep.is_none() && target.uid != card.uid {
                    continue;
                }
                let n = left(target);
                let spare = self.clicks - i64::from(prep.is_some()) - 1 - (n - 3);
                if !(3..=5).contains(&n) || spare < 0 {
                    continue;
                }
                let points = printed(target).and_then(|f| f.points).map_or(0, i64::from);
                let win = near_win(c, points);
                if prep.is_some()
                    && !win
                    && (self.server("rd").ice.is_empty()
                        || self.server("hq").ice.is_empty() && agendas.len() > 1)
                {
                    continue;
                }
                let payout = self.start_income();
                let bank = self.credits - cost(a) + spare - n + payout.min(3);
                if bank
                    < if win || c.deck <= 5 {
                        0
                    } else {
                        (4 - payout).max(0)
                    }
                {
                    continue;
                }
                let value = self.retry_value(site, target, bank, prep, attempts);
                if value
                    < if near_win(&self.view.runner, points) || prep.is_some() {
                        7.
                    } else {
                        5.
                    }
                {
                    continue;
                }
                let priority = if win {
                    6
                } else if ends_run(target) {
                    3
                } else {
                    points - 1
                };
                consider(
                    21. + priority as f64 + value.min(10.) * 0.2 - 2. * f64::from(prep.is_some()),
                    i,
                );
            }
        }
        best.map(|(_, i)| i)
    }
}
