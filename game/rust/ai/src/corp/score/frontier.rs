//! Keep the first legal action and its ending resources together. A
//! cheaper action can preserve a defense, but a spare click instead
//! can sometimes pay for another score before yielding the turn.
mod finish;
use super::*;
use crate::corp::breach::Exposure;
use crate::corp::plans::Award;

#[derive(Default)]
pub(super) struct Frontier<'a>(Vec<Line<'a>>, Vec<Line<'a>>);

fn dominates(a: &Line<'_>, b: &Line<'_>) -> bool {
    a.action == b.action
        && a.target == b.target
        && a.hq == b.hq
        && a.recycle == b.recycle
        && a.remaining_bank >= b.remaining_bank
        && a.quality.3 >= b.quality.3
        && (a.wins, a.quality) >= (b.wins, b.quality)
}

impl<'a> Frontier<'a> {
    pub(super) fn offer(&mut self, line: &Line<'a>) {
        // Two independent ordered lists prevent an arbitrarily late
        // alternative from displacing a stronger first action at the cap.
        // Compare on quality in one and spendable budget in the other.
        for (lines, funded) in [(&mut self.0, false), (&mut self.1, true)] {
            let key = |l: &Line<'a>| {
                (
                    l.wins,
                    if funded {
                        l.remaining_bank + l.quality.3
                    } else {
                        0
                    },
                    l.quality,
                    l.remaining_bank,
                    l.hq,
                    l.recycle,
                    std::cmp::Reverse(l.action),
                    l.target,
                )
            };
            let i = lines
                .partition_point(|l| (key(l), &l.donor_target) >= (key(line), &line.donor_target));
            if i >= 6 {
                continue;
            }
            if let Some(old) = lines
                .iter()
                .position(|l| l.action == line.action && l.target == line.target)
            {
                if old < i {
                    continue;
                }
                lines.remove(old);
            }
            lines.insert(i, line.clone());
            lines.truncate(6);
        }
    }
}

/// A single-run estimate against either central or an unsurrendered
/// prize. Reuse the guard quote for lines that leave the same budget.
struct Replies {
    rooms: horizon::RoomPrices,
    guards: Vec<(usize, i64, defense::Guard)>,
    paid_rd: Vec<(i64, f64)>,
    rd: Option<Exposure>,
}
impl Seat<'_> {
    fn reply_after_score(
        &self,
        replies: &mut Replies,
        bank: schedule::Bank,
        hq: usize,
        removed: &[&str],
    ) -> f64 {
        let runner = &self.view.runner;
        let needed = (runner.goal - runner.points).max(1) as usize;
        let reserve = bank.credits + bank.clicks;
        let mut worst = 0_f64;
        for (i, site) in self.view.servers.iter().enumerate() {
            let stake = |r: Exposure| r.points + r.win * runner.goal as f64;
            let archives = site.id == "archives";
            let hq_site = site.id == "hq";
            let payable = |id, guard: Option<defense::Guard>| {
                let value = prizes::prize(id, archives)?;
                guard
                    .is_none_or(|g| self.can_contest(site, id, g))
                    .then_some(value)
            };
            let visible = |guard| {
                let pile = if hq_site {
                    self.hand
                } else {
                    site.root.as_slice()
                };
                let discards = if archives {
                    self.view.corp.discard.as_slice()
                } else {
                    &[]
                };
                let values = pile
                    .iter()
                    .chain(discards)
                    .filter(|p| !removed.contains(&p.uid.as_str()))
                    .filter_map(|p| payable(p.id?, guard));
                if hq_site {
                    let prizes: Vec<_> = values.collect();
                    if prizes.is_empty() || prizes.len() > hq {
                        return 0.;
                    }
                    stake(Exposure::random(
                        hq,
                        self.installed_accesses("hq") as usize,
                        &prizes,
                        needed,
                    ))
                } else {
                    let points = values.sum::<usize>();
                    points as f64
                        + if points >= needed {
                            runner.goal as f64
                        } else {
                            0.
                        }
                }
            };
            let rd = site.id == "rd";
            let loss = if rd {
                replies.rd.map_or(0., stake)
            } else {
                visible(None)
            };
            if loss <= worst {
                continue;
            }
            let wall = if let Some(&(_, _, quote)) = replies
                .guards
                .iter()
                .find(|&&(s, b, _)| s == i && b == reserve)
            {
                quote
            } else {
                let g = self.scoring_guard(site, self.guard(site, reserve), reserve);
                replies.guards.push((i, reserve, g));
                g
            };
            let live = if wall.stop {
                0.
            } else if rd {
                if let Some(&(_, cost)) = replies.paid_rd.iter().find(|&&(b, _)| b == reserve) {
                    cost
                } else {
                    let cost = self
                        .sample_rd(0, self.installed_accesses("rd") as usize, needed, |id| {
                            payable(id, Some(wall))
                        })
                        .map_or(loss, stake);
                    replies.paid_rd.push((reserve, cost));
                    cost
                }
            } else {
                visible(Some(wall))
            };
            // A visible stop can still face new cards from grip.
            worst = worst.max(0.25 * loss + 0.75 * live.min(loss));
        }
        worst
    }

    fn after_score(
        &self,
        line: &Line<'_>,
        replies: &mut Replies,
        draws: &std::cell::OnceCell<Vec<(Seen, f64)>>,
    ) -> Option<(f64, f64, schedule::Bank)> {
        let hq = line.hq?;
        if line.recycle != 0 {
            return None;
        }
        let staged = || self.view.servers.iter().flat_map(|s| &s.root);
        let first = self
            .hand
            .iter()
            .chain(staged())
            .find(|p| p.uid == line.target)?;
        let mut bank = schedule::Bank {
            credits: line.remaining_bank,
            clicks: line.quality.3,
            ..self.bank()
        }
        .scored(first.id?, schedule::mandatory_draw(first));
        bank.points = self.view.corp.points + line.quality.0;
        // No count of known HQ prizes describes this new sample.
        if bank.deck != self.view.corp.deck {
            return None;
        }
        // A negative grip limit puts the entire remaining goal at
        // stake at discard, even with damage immunity. The Runner
        // still gets a turn, so keep the reply cost and no win flag.
        let limit = self.threatens_limit(first);
        let stake = |points: i64, threatened: bool| {
            if threatened {
                (bank.goal - points).max(0) as f64
            } else {
                0.
            }
        };
        let held_loss = self.reply_after_score(replies, bank, hq, &[line.target]);
        let mut best = stake(bank.points, limit) - held_loss;
        // Consider basic follow-ups only. Spent counters, installs
        // without a legal quote, and guessed draws cannot be reused.
        for (p, fresh) in staged()
            .map(|p| (p, false))
            .chain(self.hand.iter().map(|p| (p, true)))
            .filter(|(p, _)| agenda(*p) && p.uid != line.target)
            .take(6)
        {
            let due = left(p);
            if p.cannot_score
                || due <= 0
                || due + i64::from(fresh) > bank.clicks
                || (fresh || p.installed_this_turn) && self.blocks_same_turn_score(p)
                || !rules(p).is_some_and(|d| {
                    d.requirement.is_none()
                        && d.scoring.is_none_or(|s| s.cost_restriction.is_none())
                })
                || schedule::mandatory_draw(p) > 0
            {
                continue;
            }
            let price = if fresh {
                let Some(a) = self.view.offers.iter().find(|a| {
                    a.kind == OfferKind::Play
                        && legal(a)
                        && a.card.as_ref() == Some(&p.uid)
                        && a.server.as_deref() == Some("new")
                        && a.click_cost <= 1
                }) else {
                    continue;
                };
                cost(a) + due
            } else {
                if self.offer(OfferKind::Advance, p).is_none() {
                    continue;
                }
                due
            };
            let spare = bank.clicks - due - i64::from(fresh);
            if bank.credits + spare < price {
                continue;
            }
            let next = schedule::Bank {
                credits: bank.credits + spare - price,
                clicks: 0,
                ..bank
            }
            .scored(p.id?, 0);
            let loss = if next.points >= bank.goal {
                0.
            } else {
                self.reply_after_score(
                    replies,
                    next,
                    hq.saturating_sub(usize::from(fresh)),
                    &[line.target, &p.uid],
                )
            };
            // Unconfirmed continuations never claim a terminal result.
            let pressure = stake(next.points, limit || self.threatens_limit(p));
            best = best.max((next.points - bank.points) as f64 * 0.8 + pressure - loss);
        }
        // Compare spending the *remaining* money on a distinct held
        // prize with keeping it in HQ and with any immediate second
        // score. Existing vacant rooms are alternatives, not extra
        // awards. Only freeing a better room adds value to a lone bid.
        // If a hand alone contains the whole finish, consider all
        // its orders together. Chasing the largest *next* prize can
        // strand the last one before R&D runs out.
        if line.installing
            && self
                .hand
                .iter()
                .filter(|p| p.uid != line.target && schedule::regular(p))
                .filter_map(|p| prizes::award(p.id?, trace7_rules::Side::Corp, false))
                .sum::<usize>() as i64
                >= bank.goal - bank.points
        {
            return Some((best, 0., bank));
        }
        let mut room_values = |next: &Seen, draw: bool| {
            let mut prepared = best;
            let mut opened = best;
            for (i, site) in self.view.servers.iter().enumerate() {
                let vacated = site.root.iter().any(|p| p.uid == line.target);
                if !remote(site)
                    || site.ice.is_empty()
                    || !site.ice.iter().all(horizon::reusable)
                    || (!vacated && !install::vacant(site))
                {
                    continue;
                }
                let Some((w, rez, value)) =
                    self.reuse_after_score(i, next, draw, bank, &mut replies.rooms)
                else {
                    continue;
                };
                let budget = schedule::Bank {
                    credits: w.at_install - rez,
                    clicks: 0,
                    ..bank
                };
                let size = hq.saturating_sub(usize::from(!draw));
                let mut loss =
                    self.reply_after_score(replies, budget, size, &[line.target, &next.uid]);
                if w.install > 0 {
                    // Before installation the original HQ or R&D
                    // still offers the prize to the Runner.
                    loss = loss.max(held_loss);
                }
                let bid = value - loss;
                if vacated {
                    opened = opened.max(bid);
                } else {
                    prepared = prepared.max(bid);
                }
            }
            (opened.max(prepared), prepared)
        };
        let mut hand = self
            .hand
            .iter()
            .filter(|p| agenda(*p) && p.uid != line.target)
            .take(6)
            .peekable();
        let (mut value, mut alternative) = (best, best);
        if hand.peek().is_some() {
            for next in hand {
                let (all, already) = room_values(next, false);
                value = value.max(all);
                alternative = alternative.max(already);
            }
        } else if self.own.is_some() && bank.deck >= 2 {
            // The next draw is one card. Choose the best room *after*
            // seeing it. Charge no premium when an equally funded
            // vacant room provides that opportunity already.
            for (next, chance) in draws.get_or_init(|| self.lane_draws().unwrap_or_default()) {
                let (all, already) = room_values(next, true);
                value += chance * (all - best);
                alternative += chance * (already - best);
            }
        }
        Some((value, (value - alternative).max(0.), bank))
    }

    pub(in crate::corp) fn competing_scores(&self) -> Vec<(Line<'_>, Award)> {
        let mut frontier = Frontier::default();
        let Some(first) = self.score_into(Some(&mut frontier)) else {
            return Vec::new();
        };
        let award = |line: &Line<'_>| {
            Award::score(line.action, line.quality.0, line.wins).position(line.quality.1)
        };
        let base = award(&first);
        for l in frontier.1 {
            if !frontier.0.iter().any(|other| dominates(other, &l)) {
                frontier.0.push(l);
            }
        }
        frontier.0.retain(|l| !dominates(&first, l));
        // A triggered install before a repeat operation changes both
        // room occupancy and the prizes left in HQ. The dedicated
        // placement/refund search understands that chain. A basic
        // advance forecast against the old board cannot replace it.
        let changes_board = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| !p.suppressed && p.id.is_some_and(remotes::grants_install));
        let opens = self
            .view
            .servers
            .iter()
            .any(|s| !s.ice.is_empty() && s.root.iter().any(|p| p.uid == first.target))
            && (self.hand.iter().any(agenda) || self.own.is_some() && self.view.corp.deck >= 2);
        if first.wins || frontier.0.is_empty() && !opens || changes_board {
            return vec![(first, base)];
        }
        let mut replies = Replies {
            rooms: Default::default(),
            guards: Vec::new(),
            paid_rd: Vec::new(),
            rd: self.sample_rd(
                0,
                self.installed_accesses("rd") as usize,
                (self.view.runner.goal - self.view.runner.points).max(1) as usize,
                |id| prizes::prize(id, false),
            ),
        };
        let draws = std::cell::OnceCell::new();
        let Some((prior, marginal, bank)) = self.after_score(&first, &mut replies, &draws) else {
            return vec![(first, base)];
        };
        let base = if marginal > 0. {
            base.contest(marginal)
        } else {
            base
        };
        let mut lines = vec![(first, base, bank)];
        for line in frontier.0 {
            let Some((result, _, bank)) = self.after_score(&line, &mut replies, &draws) else {
                continue;
            };
            let value = award(&line).contest(result - prior + marginal);
            lines.push((line, value, bank));
        }
        lines.sort_by(|(l, a, _), (r, b, _)| {
            b.value().cmp(&a.value()).then(l.intent().cmp(&r.intent()))
        });
        self.compare_score_finishes(&mut lines);
        lines
            .into_iter()
            .map(|(line, award, _)| (line, award))
            .collect()
    }
}
