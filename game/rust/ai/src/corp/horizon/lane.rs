//! Price one scoring opportunity before the entire goal is known.
//! Compare buying time against the preparation it affords the Runner.
use super::*;
use std::cmp::Reverse;

struct Lane<'a> {
    room: &'a Server,
    alternative: usize,
    held: Vec<&'a Seen>,
}

impl Seat<'_> {
    /// Alternative prior turns spend the same clicks on funding or
    /// seeing more cards. Take the best credible reply, never their sum.
    pub(super) fn lane_risk(&self, start: Start<'_>, rez: i64, turn: i64, target: &Seen) -> f64 {
        let layer = start.layer.map_or(Layer::Current, Layer::Outside);
        if turn == 0 {
            return self.reveal_risk(start.room, layer, rez, 0, target);
        }
        let preparation = self.runner_turn_clicks() * turn;
        let limit = preparation.min(self.view.runner.deck.max(0));
        let mut worst = 0_f64;
        for count in [0, limit / 2, limit] {
            let search = Search::Prepared {
                turns: turn,
                drawn: count as usize,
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
            || v.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        let acts = &v.offers;
        let chosen = &acts[first];
        let income = |a: &Offer| {
            a.kind == "credit"
                || (a.kind == "play"
                    && self.cash_gain(a) > 0
                    && rules(a).is_some_and(|d| {
                        matches!(d.play, [Effect::Gain(_)]) && d.pay_extra.is_empty()
                    }))
        };
        let prep = |a: &Offer| {
            a.kind == "play"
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
        let cap = change
            .layers(room)
            .chain(room.root.iter())
            .map(defense::fee)
            .sum();
        let base = self.coverage_with(room, cap, change);
        let guard = if base.stop {
            base
        } else {
            self.scoring_guard(room, base, cap)
        };
        Some((start, guard.paid))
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
                let Some(w) = self.lane_window(start, rez, target, draw) else {
                    // An exposed prize can still score if no probe
                    // forces the rez, or after funding one more turn.
                    // An absent quote cannot price that plan at zero.
                    if start.first.is_some() && i == 0 {
                        return None;
                    }
                    continue;
                };
                if !draw && net[i] >= gain / w.score as f64 {
                    continue;
                }
                let key = (start.layer.and_then(|p| p.id), rez, w.install);
                let risk = match prior {
                    Some((k, r)) if k == key => r,
                    _ => self.lane_risk(start, rez, w.install, target),
                };
                prior = Some((key, risk));
                let value = (gain * (1. - risk) - stolen * risk) / w.score as f64;
                let removed = (w.install == 0).then_some(target).or(start.layer);
                if value <= 0. || i == 1 && self.opens_central(w.at_install - rez, removed) {
                    continue;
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
    fn lane_window(
        &self,
        start: Start<'_>,
        rez: i64,
        target: &Seen,
        draw: bool,
    ) -> Option<schedule::Window> {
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
            };
            let before = w(turn);
            (before, w(turn + 1) - before)
        })
        .map(|(_, w)| w)
    }

    fn lane_draws(&self) -> Option<Vec<(Seen, f64)>> {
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
fn comparable(p: &Seen) -> bool {
    !p.cannot_score
        && regular(p)
        && p.id.is_some_and(|id| {
            crate::prizes::award(id, trace7_rules::Side::Corp, false)
                .is_some_and(|n| n as i64 == i64::from(id.card().points.unwrap_or(0)))
        })
}
