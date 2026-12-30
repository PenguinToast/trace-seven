//! Incremental income options acquired by an observed draw. Never
//! credit a sampled card as payment for the action which finds it.
use super::*;
use crate::plans::budget::{Budget, Timeline};
use race::Wallet;

impl Seat<'_> {
    /// One opportunity value for a discretionary draw of any kind.
    /// On an attack the bid already prices the approach and its payoff.
    pub(in crate::runner) fn draw_value(
        &self,
        next: &Seat<'_>,
        after: Wallet,
        drawn: i64,
        baseline: Option<f64>,
    ) -> f64 {
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || drawn <= 0
            || after.grip <= 0
            || after.cash < 0
            || after.clicks < 0
        {
            return 0.;
        }
        let unit = BASIC_CREDIT as f64 / 10.;
        let limit = self.view.runner.limit;
        let before = self.hand.len() as i64;
        let per = self.grip_price(before.min(limit - 1), 1).min(1.);
        let mut value = 0.;
        if let Some(bid) = baseline {
            // A draw may spend a card, return one, or include immediate
            // cash. Count what remains after those costs and discard.
            let kept = after.grip.min(limit) - before.min(limit);
            let cash = self.cash_price(after.cash, after.cash)
                - self.cash_price(self.credits, self.credits);
            let actions = (self.clicks - after.clicks).max(1) as f64;
            let cover = if kept > 0 {
                self.theft_preparation(before, before + kept)
            } else {
                0.
            };
            value = (per * (kept as f64 + cover) + cash) * unit / actions - bid;
        }
        if self.view.stack.top.is_empty()
            && let Some(stack) = self.remaining_stack()
        {
            value += unit * next.purchase_option(after, drawn, stack, per);
        }
        // A verified refill or a more urgent contest may already
        // pay more. Do not add both bids for the same click.
        value.max(0.)
    }

    /// A card can also make the next theft possible. Weight preparation
    /// by the share of unclaimed prizes that need those cards. Going
    /// first matters when waiting would forfeit the contest. Reserve
    /// public start hits and one possible operation unless the game ends.
    fn theft_preparation(&self, before: i64, after: i64) -> f64 {
        let mut copies = 0;
        let mut cover = 0.;
        let mut reserve = None;
        for p in self.grip_stakes() {
            copies += p.copies;
            if p.cards == 0 {
                continue;
            }
            let extra = if p.wins {
                0
            } else {
                *reserve.get_or_insert_with(|| {
                    let start = self.start_damage();
                    (start - self.net_guard(start)).max(0) + i64::from(self.net_reply(start, false))
                })
            };
            cover += p.copies as f64 * (p.cards + extra - before).clamp(0, after - before) as f64;
        }
        cover / copies.max(1) as f64
    }

    /// Reverse the preparation bought by a draw. Losing surplus
    /// cards above the discard limit needn't delay the next theft.
    pub(in crate::runner) fn lost_preparation(&self, grip: i64, hits: i64) -> f64 {
        let before = grip.min(self.view.runner.limit).max(0);
        let after = (grip - hits).clamp(0, before);
        if before == after {
            return 0.;
        }
        self.theft_preparation(after, before) * self.grip_price(after, 1) * BASIC_CREDIT as f64
            / 10.
    }

    fn purchase_option(&self, after: Wallet, drawn: i64, stack: List, per: f64) -> f64 {
        let r = &self.view.runner;
        let reply = self.turn_end_hit()
            + self
                .score_exposure()
                .max(self.tag_damage_at(after.tags, true));
        let risk = self.exposed_to_response() && self.response_risk(0, 0, self.steal_threat());
        if after.grip <= reply || risk {
            return 0.;
        }
        let now = after.clicks.min(4);
        // No specific card survives random damage with certainty.
        let later = if reply == 0 && r.limit > 0 {
            (4 - now).min(self.runner_turn_clicks())
        } else {
            0
        };
        if now + later == 0 {
            return 0.;
        }
        let t = self.runner_timeline(after.cash, now);
        let start = t.start();
        let ordinary = bank(&t, start, later);
        let margin = |cash: i64, late: bool| {
            let retained = if after.grip <= r.limit || late {
                per
            } else {
                0.
            };
            self.cash_price(cash, cash - ordinary) - retained
        };
        let purchase = |id: PrintId, held: Option<&Seen>| -> Option<f64> {
            let d = definition(id)?;
            let c = id.card();
            if c.has_subtype("priority") || d.has_play_restrictions() || !d.pay_extra.is_empty() {
                return None;
            }
            let offer = held.and_then(|p| {
                self.view
                    .offers
                    .iter()
                    .find(|a| a.kind == OfferKind::Play && a.card.as_ref() == Some(&p.uid))
            });
            if offer.is_some_and(|a| a.secondary || a.early_answer || a.play_warning) {
                return None;
            }
            let clicks = i64::from(trace7_rules::printed_play_clicks(id));
            let (payout, clicks, fee) = if c.kind == Kind::Event {
                let fee = offer.map_or_else(|| i64::from(c.cost.unwrap_or_default()), cost);
                if let [Effect::Gain(paid), Effect::LoseClick] = d.play {
                    (i64::from(*paid), clicks + 1, fee)
                } else {
                    let e = Income::quote(id, offer, Some(self))?;
                    if e.draw > 0 {
                        return None;
                    }
                    (e.credits, e.clicks, e.cost)
                }
            } else {
                if c.unique && self.installed(id.name())
                    || self.install_damage(id) > 0
                    || c.kind == Kind::Program && self.new_install(id).space() < 0
                    || c.kind == Kind::Resource && after.tags > 0
                {
                    return None;
                }
                let (fee, paid) = match offer {
                    Some(a) => self.install_payment(id, cost(a), None),
                    None => self.grip_install(id).price(0, None)?,
                };
                if let Some(gain) = investment::power_income(d).or_else(|| loaded_payout(id, || 0))
                {
                    (gain, clicks, fee)
                } else {
                    // For a funded installation now, compare two income
                    // timelines on identical clocks. Hosted credits need
                    // their own withdrawal actions and turn refreshes.
                    if clicks > now
                        || fee > after.cash
                        || self.projected_install.is_some()
                        || !(development::repeatable(id)
                            || d.abilities.iter().any(|a| a.payout.is_some()))
                    {
                        return None;
                    }
                    let tool = self.grip_install(id).program(self.server("rd"));
                    return Some(self.with_payment(&paid, |s| {
                        s.with_rig(after, &[], Some(&tool), |p| {
                            let line = p.runner_timeline(after.cash - fee, now - clicks);
                            margin(bank(&line, line.start(), later), false)
                                / (1 + now + later) as f64
                        })
                    }));
                }
            };
            let play = |b: Budget| {
                let fee = if b.turn > 0 && c.kind != Kind::Event {
                    self.uncommitted_install(id, InstallWindow::NextTurn, None)?
                } else {
                    fee
                };
                if payout - fee <= clicks {
                    return None;
                }
                let paid = t.pay(b, clicks, fee)?.gain(payout);
                // Acquisition, any advance wages and the play itself
                // compete with attacks. Price the premium per action.
                let time = 1 + b.clicks - paid.clicks + if b.turn > 0 { now } else { 0 };
                Some(margin(bank(&t, paid, later), b.turn > 0) / time as f64)
            };
            [play(start), refresh(&t, start, later).and_then(play)]
                .into_iter()
                .flatten()
                .max_by(f64::total_cmp)
        };
        let held = self
            .hand
            .iter()
            .filter_map(|p| purchase(p.id?, Some(p)))
            .fold(0., f64::max);
        let hits = stack
            .iter()
            .filter(|(_, n)| **n > 0)
            .filter_map(|(&id, _)| {
                let value = purchase(id, None)? - held;
                (value > 0.).then(|| crate::draw::Line {
                    needs: vec![id],
                    value,
                })
            })
            .collect::<Vec<_>>();
        // Credit only the best new purchase in each complete sample.
        crate::draw::odds(&stack, r.deck as usize, drawn as usize, &[], &hits, 0.).score
    }
}

fn refresh(t: &Timeline<'_>, b: Budget, later: i64) -> Option<Budget> {
    if later <= 0 || b.turn > 0 {
        return None;
    }
    let mut next = t.next(t.earn(b, b.clicks)?)?;
    next.clicks = later;
    Some(next)
}

fn bank(t: &Timeline<'_>, b: Budget, later: i64) -> i64 {
    let b = refresh(t, b, later).unwrap_or(b);
    t.earn(b, b.clicks).expect("remaining actions").cash
}
