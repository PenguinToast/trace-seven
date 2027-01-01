//! Price one scoring opportunity before the entire goal is known.
//! Compare buying time against the preparation it affords the Runner.
use super::*;
use std::cmp::Reverse;

#[derive(Clone, Copy, Default)]
pub(super) struct Funding {
    pub receipts: [i64; 4],
    pub can_play: bool,
    pub wages_taken: Option<i64>,
}

struct Lane<'a> {
    room: &'a Server,
    alternative: usize,
    held: Vec<&'a Seen>,
}

impl Seat<'_> {
    /// Alternative prior turns spend the same clicks on funding or
    /// seeing more cards. Take the best credible reply, never their sum.
    pub(super) fn lane_risk(&self, start: Start<'_>, rez: i64, turn: i64, target: &Seen) -> f64 {
        self.lane_reply(
            start,
            rez,
            turn,
            target,
            target.counters.advancement,
            Commitment::default(),
        )
    }

    pub(super) fn lane_reply(
        &self,
        start: Start<'_>,
        rez: i64,
        turn: i64,
        target: &Seen,
        exposed: i64,
        prior: Commitment,
    ) -> f64 {
        let layer = start.layer.map_or(Layer::Current, Layer::Outside);
        let preparation = (self.runner_turn_clicks() * turn - prior.clicks).max(0);
        let limit = preparation.min(self.view.runner.deck.max(0));
        let mut worst = 0_f64;
        for count in [0, limit / 2, limit] {
            let search = Search::Prepared {
                turns: turn,
                drawn: count as usize,
                prior,
                exposed,
            };
            worst = worst.max(self.reply_risk(start.room, layer, rez, target, search));
            if worst == 1. || limit == 0 {
                break;
            }
        }
        worst
    }

    /// Only compare preparations for the same objective. Triggered
    /// placements, forced plays and other investments keep their own
    /// searches. The first step of every challenger must be on the menu.
    fn lane_options(&self, ranks: &[f64], first: usize) -> Option<Lane<'_>> {
        let v = self.view;
        if self.opponent.is_none()
            || self.clicks < 1
            || v.corp.deck == 0
            || v.servers.iter().any(|s| s.root_contents().any(agenda))
        {
            return None;
        }
        let acts = &v.offers;
        let chosen = &acts[first];
        let income = |a: &Offer| a.kind != OfferKind::Ability && self.joint_income(a);
        let prep = |a: &Offer| {
            a.kind == OfferKind::Play
                && printed(a).is_some_and(|p| matches!(p.kind, Kind::Agenda | Kind::Ice))
                && a.server.as_deref().is_some_and(|s| remote(self.server(s)))
        };
        if !prep(chosen) && !income(chosen) {
            return None;
        }
        let held = self.hand.iter().filter(agenda).count();
        let ice = |a: &Offer| printed(a).is_some_and(|p| p.kind == Kind::Ice);
        let walls_only = ice(chosen);
        if !walls_only && held != 1 || self.delayed_advances() > 0 {
            return None;
        }
        let room = if let Some(name) = chosen.server.as_deref() {
            self.server(name)
        } else {
            acts.iter()
                .enumerate()
                .filter(|(_, a)| legal(a) && prep(a))
                .filter_map(|(i, a)| {
                    let room = self.server(a.server.as_deref()?);
                    (!room.ice.is_empty() && install::vacant(room)).then_some((room, i))
                })
                .max_by(|(_, i), (_, j)| ranks[*i].total_cmp(&ranks[*j]).then(j.cmp(i)))?
                .0
        };
        if !install::vacant(room) {
            return None;
        }
        let priority = |i: usize, j: usize| ranks[j].total_cmp(&ranks[i]).then(i.cmp(&j));
        let mut wall = None;
        let mut offered = Vec::new();
        let mut money = None;
        for (i, a) in acts
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a) && a.click_cost <= 1)
        {
            if !walls_only && income(a) {
                let key = (self.cash_gain(a), Reverse(i));
                money = Some(money.map_or(key, |old| key.max(old)));
            } else if prep(a) && std::ptr::eq(self.server(a.server.as_deref()?), room) {
                if ice(a) {
                    if a.id != chosen.id && wall.is_none_or(|j| priority(i, j).is_lt()) {
                        wall = Some(i);
                    }
                } else if cost(a) == 0 {
                    let p = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
                    if comparable(p) {
                        offered.push((i, p));
                    }
                }
            }
        }
        if held > 0 && offered.is_empty() {
            return None;
        }
        offered.sort_by(|a, b| priority(a.0, b.0));
        let alternative = if walls_only {
            wall?
        } else {
            let &(stage, target) = offered.first()?;
            // Buying a layer and earning money are complementary; this
            // quote cannot rank the two orders. Keep a fast score from
            // HQ private rather than offering the Runner a full turn.
            if wall.is_some()
                || room.ice.is_empty()
                || self.fast_from_hand(target, self.credits + self.clicks)
            {
                return None;
            }
            if first == stage { money?.1.0 } else { stage }
        };
        let held = offered
            .iter()
            .enumerate()
            .filter(|(i, (_, p))| *i == 0 || profile(p) != profile(offered[0].1))
            .take(2)
            .map(|(_, (_, p))| *p)
            .collect();
        Some(Lane {
            room,
            alternative,
            held,
        })
    }

    fn funded_lane<'a>(&'a self, index: usize, room: &Server) -> Option<(Start<'a>, i64)> {
        let start = self.starts(index).find(|s| std::ptr::eq(room, s.room))?;
        let change = start.layer.map_or(Layer::Current, Layer::Outside);
        Some((start, self.protection_price(room, change)))
    }

    /// If advancing now cannot make next turn's score, the same late
    /// score can start by banking a credit. Keep the advancement
    /// off the board and the ice funded across the longer attack window.
    pub(in crate::corp) fn earn_before_first_counter(&self, index: usize) -> Option<usize> {
        let v = self.view;
        let a = &v.offers[index];
        if self.opponent.is_none()
            || a.kind != OfferKind::Advance
            || !agenda(a)
            || cost(a) != 1
            || action_clicks(a) != 1
            || v.corp.deck < 2
            || self.bank().refund != 0
            || v.corp.distinct_actions.is_some()
        {
            return None;
        }
        let (site, target) = v.servers.iter().find_map(|s| {
            Some((
                s,
                s.root_contents()
                    .find(|p| Some(&p.uid) == a.card.as_ref())?,
            ))
        })?;
        let text = rules(target)?;
        let need = left(target);
        if target.rezzed
            || target.cannot_score
            || !schedule::regular(target)
            || target.orientation == Some(trace7_rules::observation::Orientation::Faceup)
            || text.advancement_income().is_some()
            || self.steal_taxes(site).advancement != 0
            || self.delayed_advances() > 0
            || self.advance_for_followup(target).is_some()
            || self.hand.iter().filter_map(rules).any(|d| {
                free_placement(d).is_some()
                    || d.ai.iter().any(|h| matches!(h, Hint::Scoring(_)))
                    || self.operation_clicks(d).is_some_and(|n| n > 1)
            })
            || v.servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| score::LocalPlacement::next_turn(p).is_some())
        {
            return None;
        }
        let clicks = self.clicks + 3;
        let bank = self
            .corp_reply_at(self.credits, clicks, 1)
            .bank(clicks - need);
        let delayed = need > clicks || bank < need;
        let earn = |n| self.corp_reply_at(self.credits, self.clicks, 0).bank(n);
        // Banking only preserves progress if the credits survive the
        // Runner's turn. Keep a safe advance when the visible rig can
        // drain even a full turn of wages through successful HQ runs.
        if delayed
            && self.can_drain_savings(earn(self.clicks))
            && self.reveal_risk(site, Layer::Current, earn(self.clicks - 1) - 1, 0, target) == 0.
        {
            return None;
        }
        // Do not assume a probe will consume this reserve. Waiting
        // for it only helps if today's advance would open the score.
        if !delayed {
            let rez = self.protection_price(site, defense::Layer::Current);
            if bank >= need + rez {
                return None;
            }
            let early = (need - 3).max(1);
            let face = earn(self.clicks - early) - early;
            if self.reveal_risk(site, defense::Layer::Current, face.max(0), 0, target)
                <= self.reveal_risk(site, defense::Layer::Current, earn(self.clicks), 0, target)
            {
                return None;
            }
        }
        let wage = v
            .offers
            .iter()
            .position(|b| b.kind == OfferKind::Credit && legal(b))?;
        Some(self.fund_corp_action(wage).unwrap_or(wage))
    }

    pub(super) fn protection_price(&self, room: &Server, change: Layer<'_>) -> i64 {
        let cap = change
            .layers(room)
            .chain(room.root_contents())
            .map(defense::fee)
            .sum();
        let base = self.coverage_with(room, cap, change);
        let guard = if base.stop {
            base
        } else {
            self.scoring_guard(room, base, cap)
        };
        guard.paid
    }

    fn opens_central(&self, cash: i64, removed: Option<&Seen>) -> bool {
        near_win(&self.view.runner, 3)
            && ["hq", "rd"].iter().any(|&name| {
                let site = self.server(name);
                self.central_odds(site, self.guard(site, cash), removed)
                    .zip(self.central_odds(site, self.guard(site, self.credits), None))
                    .is_some_and(|((_, a), (_, b))| a > b)
            })
    }

    /// A dormant campaign need not monopolize the only protected
    /// room. Quote a complete next-turn score without its income.
    /// At game point even an open account can make way for it.
    pub(in crate::corp) fn can_retire_bank(&self, a: &Offer, room: &Server) -> bool {
        if !self.shared_hard_policy() || self.opponent.is_none() {
            return false;
        }
        let Some(asset) = room
            .root_contents()
            .find(|p| printed(*p).is_some_and(|f| f.kind == Kind::Asset))
        else {
            return false;
        };
        if asset.id.and_then(crate::income::AssetBank::read).is_none() {
            return false;
        }
        let Some(target) = self
            .hand
            .iter()
            .find(|p| Some(&p.uid) == a.card.as_ref() && comparable(p))
        else {
            return false;
        };
        let rez = self.protection_price(room, Layer::Current);
        let bank = Bank {
            credits: self.credits - cost(a),
            ..self.bank()
        };
        bank.window(target, rez, 0, 1)
            .is_some_and(|(_, deadline)| !asset.rezzed || bank.goal.wins(deadline.points))
            && self.reveal_risk(room, Layer::Current, rez, 0, target) == 0.
    }

    /// Removing the sole winning prize from HQ can buy exactly
    /// the same relief as closing that central. Use the same loss
    /// budget as a defensive purchase. Charge the new room and its
    /// early advances, leaving only the remainder to defend R&D.
    pub(in crate::corp) fn secure_transfer(
        &self,
        ranks: &[f64],
        exposure: f64,
        stake: f64,
    ) -> Option<(usize, f64)> {
        let mut held = self.hand.iter().filter(agenda);
        let target = held.next()?;
        if held.next().is_some() || !comparable(target) {
            return None;
        }
        let (i, a) = self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|&(i, a)| {
                legal(a)
                    && a.kind == OfferKind::Play
                    && cost(a) == 0
                    && a.card.as_ref() == Some(&target.uid)
                    && ranks[i] > 0.
                    && a.server.as_deref().is_some_and(|name| {
                        let room = self.server(name);
                        remote(room) && install::vacant(room) && !room.ice.is_empty()
                    })
            })
            .max_by(|(i, _), (j, _)| ranks[*i].total_cmp(&ranks[*j]).then(j.cmp(i)))?;
        let room = self.server(a.server.as_deref()?);
        let (start, rez) = self.funded_lane(i, room)?;
        let (_, window) = self.lane_window(start, rez, target, false, Funding::default())?;
        let risk = self.reveal_risk(room, Layer::Current, rez, 0, target);
        if risk >= exposure || self.opens_central(window.at_install - rez, Some(target)) {
            return None;
        }
        let saved = self.staging_relief(room, target, window.exposed, window.at_install);
        let relief = saved.min(exposure) - risk;
        // A fully protected transfer also starts the score. Credit
        // the same delayed progress as an accelerated placement.
        let points = (window.points - self.view.corp.points)
            .min(self.view.corp.goal - self.view.corp.points);
        let progress = if risk == 0. && relief >= exposure {
            points as f64 / (1 + window.score) as f64
        } else {
            0.
        };
        (relief > 0.).then_some((i, stake * relief + progress))
    }

    /// Use the most valuable *one* of two held targets. With none,
    /// condition on mutually exclusive next draws in an exact pool.
    /// Unmodelled draws contribute zero and cannot justify a new room.
    pub(in crate::corp) fn compare_lane(
        &self,
        ranks: &[f64],
        first: usize,
    ) -> Option<(usize, f64)> {
        let lane = self.lane_options(ranks, first)?;
        let draw = lane.held.is_empty();
        let prospects = if draw { self.lane_draws()? } else { Vec::new() };
        let lines = [
            self.funded_lane(first, lane.room)?,
            self.funded_lane(lane.alternative, lane.room)?,
        ];
        let draws = std::cell::OnceCell::new();
        let mut net = [0_f64; 2];
        for (target, chance) in lane
            .held
            .into_iter()
            .map(|p| (p, 1.))
            .chain(prospects.iter().map(|(p, n)| (p, *n)))
        {
            let id = target.id?;
            let (gain, stolen) = self.goal_stakes(
                id,
                i64::from(id.card().points?),
                crate::prizes::prize(id, false)? as i64,
            );
            let mut prior = None;
            for (i, (start, rez)) in lines.into_iter().enumerate() {
                let Some((after, w)) =
                    self.lane_window(start, rez, target, draw, Funding::default())
                else {
                    // An exposed prize can still score if no probe
                    // forces the rez, or after funding one more turn.
                    // An absent quote cannot price that plan at zero.
                    if start.first.is_some() && i == 0 {
                        return None;
                    }
                    continue;
                };
                if !draw && after.goal.wins(after.points) && net[i] >= gain / w.score as f64 {
                    continue;
                }
                let key = (start.layer.and_then(|p| p.id), rez, w.install, w.exposed);
                let risk = match prior {
                    Some((k, r)) if k == key => r,
                    _ => self.lane_reply(
                        start,
                        rez,
                        w.install,
                        target,
                        w.exposed,
                        Commitment::default(),
                    ),
                };
                prior = Some((key, risk));
                let value = (gain * (1. - risk) - stolen * risk) / w.score as f64;
                let removed = (w.install == 0).then_some(target).or(start.layer);
                if value <= 0. || i == 1 && self.opens_central(w.at_install - rez, removed) {
                    continue;
                }
                let mut value = value;
                if !draw
                    && !after.goal.wins(after.points)
                    && start.room.ice.iter().chain(start.layer).all(reusable)
                {
                    let next = self
                        .hand
                        .iter()
                        .filter(|p| p.uid != target.uid && comparable(p))
                        .min_by_key(|p| (p.id == target.id, left(p)));
                    let repeat = reuse::Repeat {
                        bank: after,
                        turn: w.score,
                        unpaid: 0,
                        receipts: [0; 4],
                        risk,
                    };
                    value += self.next_room_value(next, &draws, repeat, |next, turn, exposed| {
                        self.lane_reply(start, rez, turn, next, exposed, Commitment::default())
                    });
                }
                net[i] = if draw {
                    net[i] + chance * value
                } else {
                    net[i].max(value)
                };
            }
        }
        (net[1] > net[0]).then_some((lane.alternative, net[1] - net[0]))
    }

    /// Reinvestment must leave three paid advances and the last draw
    /// after reserving the full price of protection.
    pub(super) fn lane_window(
        &self,
        start: Start<'_>,
        rez: i64,
        target: &Seen,
        draw: bool,
        funding: Funding,
    ) -> Option<(Bank, schedule::Window)> {
        let mut bank = start.bank;
        let saved = if draw {
            bank.deck -= 1;
            bank.clicks = 3;
            start.bank.clicks
        } else {
            0
        };
        let end = if start.first.is_some() { 1 } else { 3 };
        bank.funded_window(target, rez, i64::from(draw), end, |turn, spare| {
            let w = |n| {
                self.corp_window_at(start.bank.credits, start.bank.clicks + 3 * n, n as usize)
                    .bank(spare + saved)
                    + funding.receipts[n as usize]
            };
            let base = w(turn);
            // An unspent transaction may replace one of *next*
            // turn's spare actions. It cannot be paid retroactively
            // with a payout received on the scoring turn.
            let before = if funding.can_play && turn == 1 && start.bank.clicks == 0 {
                self.corp_reply_at(start.bank.credits + funding.receipts[1], 3, 1)
                    .bank(spare)
            } else {
                base
            };
            // Spend these spare clicks on either the transaction
            // or live withdrawals. The prefix was collected during
            // preparation and cannot be taken again.
            let wages = funding.wages_taken.map_or(0, |used| {
                let income = self.live_withdrawals();
                income.available(used + spare) - income.available(used) - spare
            });
            (before.max(base + wages), w(turn + 1) - base)
        })
    }

    pub(in crate::corp) fn lane_draws(&self) -> Option<Vec<(Seen, f64)>> {
        let pool = self.remaining_corp_deck()?;
        let top = self.memory.knowledge.top();
        let mut draws: Vec<_> = pool
            .into_iter()
            .filter(|(id, _)| id.card().kind == Kind::Agenda && top.is_none_or(|t| t == *id))
            .map(|(id, n)| {
                (
                    Seen {
                        id: Some(id),
                        ..Default::default()
                    },
                    n,
                )
            })
            .filter(|(p, _)| comparable(p))
            .collect();
        draws.sort_by_key(|(p, n)| (Reverse(*n), p.id));
        let first = profile(&draws.first()?.0);
        Some(
            draws
                .into_iter()
                .enumerate()
                .filter(|(i, (p, _))| *i == 0 || profile(p) != first)
                .take(2)
                .map(|(_, (p, n))| {
                    (
                        p,
                        if top.is_some() {
                            1.
                        } else {
                            f64::from(n) / self.view.corp.deck as f64
                        },
                    )
                })
                .collect(),
        )
    }
}

fn profile(p: &Seen) -> (i64, i64, i64) {
    (
        left(p),
        printed(p).and_then(|f| f.points).map_or(0, i64::from),
        rules(p).map_or(0, |d| i64::from(d.steal_fee)),
    )
}

// Bank's regular window awards printed points and omits mandatory draws
// for a win. Do not extend that shortcut to changing score values.
pub(super) fn comparable(p: &Seen) -> bool {
    !p.cannot_score
        && regular(p)
        && p.id.is_some_and(|id| {
            crate::prizes::award(id, trace7_rules::Side::Corp, false)
                .is_some_and(|n| n as i64 == i64::from(id.card().points.unwrap_or(0)))
        })
}
