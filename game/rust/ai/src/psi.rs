//! A sealed bid is a simultaneous decision. Score every affordable pair from
//! this seat's view, then sample the maximin strategy with the caller's roll.
mod access;
mod mix;
#[cfg(test)]
mod tests;

use super::*;
use mix::{Matrix, decisive, draw, mix, price};
use serde::{Deserialize, Serialize};
use trace7_rules::cards::{Event, psi::Stakes};
use trace7_rules::observation::Psi;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Contest {
    id: PrintId,
    limit: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct History {
    corp: Option<bool>,
    ordinal: u32,
    pending: Option<Contest>,
    samples: Vec<(Contest, u8)>,
}

impl History {
    /// Only completed, revealed contests transfer. Never carry a pending bid
    /// or reuse the TypeScript event ordinal in the new observation stream.
    pub(super) fn from_checkpoint(
        corp: bool,
        bids: impl DoubleEndedIterator<Item = (PrintId, u8, u8)>,
    ) -> Self {
        let mut samples: Vec<_> = bids
            .rev()
            .filter(|&(_, limit, bid)| (1..=2).contains(&limit) && bid <= limit)
            .take(8)
            .map(|(id, limit, bid)| (Contest { id, limit }, bid))
            .collect();
        samples.reverse();
        Self {
            corp: Some(corp),
            samples,
            ..Self::default()
        }
    }

    pub(super) fn observe(&mut self, v: &Observation, level: u8) {
        if level != ARCHITECT || v.heist.is_some() || v.mission.is_some() {
            return;
        }
        let corp = v.side.is_corp();
        let rival = usize::from(corp);
        let ordinal = v.psi_result.map_or(0, |r| r.0);
        // Re-reading a checkpoint cannot count its last reveal again. Never
        // join a skipped contest, a different seat or an earlier branch.
        if self.corp != Some(corp) || ordinal < self.ordinal {
            *self = Self {
                corp: Some(corp),
                ordinal,
                ..Self::default()
            };
        }
        if ordinal != self.ordinal {
            if let Some(contest) = self.pending.take()
                && let Some((_, id, bids)) = v.psi_result
                && ordinal - self.ordinal == 1
                && contest.id == id
                && contest.limit > 0
                && bids[rival] <= contest.limit
            {
                if self.samples.len() >= 8 {
                    self.samples.remove(0);
                }
                self.samples.push((contest, bids[rival]));
            }
            self.ordinal = ordinal;
        }
        if let Some(bid) = &v.psi {
            self.pending = Some(Contest {
                id: bid.id,
                limit: bid.limit.min(bid.available[rival]).clamp(0, 2) as u8,
            });
        }
    }

    pub(super) fn remember(&mut self, v: &Observation, level: u8, selected: &Offer) {
        if v.psi.is_some() && selected.amount.is_some() {
            // Record the observed range only. The opposing amount stays
            // unknown until a public result arrives on a later revision.
            self.observe(v, level);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Value(f64),
    Win,
    Flatline,
}

use Outcome::{Flatline, Value, Win};

#[derive(Clone, Copy)]
struct Bid {
    index: usize,
    amount: usize,
    outcomes: [Outcome; 3],
}

fn stakes(id: PrintId) -> Option<Stakes> {
    definition(id)?.psi.map(|terms| terms.stakes)
}

impl Seat<'_> {
    pub(crate) fn first_core_reward(&self) -> i64 {
        let r = &self.view.runner;
        let c = &self.view.corp;
        r.active_identity
            .filter(|_| r.identity_used.first() != Some(&true))
            .and_then(definition)
            .and_then(|d| d.optional_choice(Event::FirstCore, Default::default()))
            .and_then(|q| q.optional_sabotage())
            .map_or(0, |terms| {
                r.deck
                    .min(r.draw_limit.map_or(r.deck, |n| n as i64))
                    .min(terms.draw)
                    + (c.deck + c.hand_size as i64).min(terms.amount)
            })
    }

    fn tag_hit(&self, budget: i64) -> i64 {
        let hit = |id: PrintId| {
            let c = id.card();
            if c.kind != Kind::Operation || i64::from(c.cost.unwrap_or(0)) > budget {
                return 0;
            }
            let Some(d) = definition(id) else { return 0 };
            self.tag_attack(id, d, self.view.runner.tags)
        };
        if self.corp() {
            self.hand.iter().filter_map(Visible::print).map(hit).max()
        } else {
            self.opponent
                .into_iter()
                .flat_map(|list| list.keys().copied())
                .map(hit)
                .max()
        }
        .unwrap_or(0)
    }

    // Outcomes are from the Runner's perspective, before paying bid prices.
    fn payoff(&self, bid: &Psi, aim: Stakes, remaining: i64) -> [Outcome; 2] {
        use Stakes::*;
        let v = self.view;
        let (c, r) = (&v.corp, &v.runner);
        let grip = r.hand_size as i64;
        let hit = |n: u8| {
            if i64::from(n) > grip {
                Flatline
            } else {
                Value(-2. * f64::from(n))
            }
        };
        let loss = |n: i64| [Value(0.), Value(-n as f64)];
        let site = v
            .run
            .as_ref()
            .and_then(|run| v.servers.iter().find(|s| s.id == run.server));
        match aim {
            Damage { same, different } => [hit(same), hit(different)],
            DamageAfterDraw { draw, damage } => [
                hit(damage),
                if grip + r.deck.min(i64::from(draw)) < i64::from(damage) {
                    Flatline
                } else {
                    Value(0.)
                },
            ],
            NetPerGrip => loss(2 * grip),
            LoseCredits(n) => loss(remaining.min(i64::from(n))),
            TrashResource => loss(
                if self
                    .rig()
                    .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Resource))
                {
                    5
                } else {
                    0
                },
            ),
            ChooseHq => loss(if c.hand_size > 1 { 4 } else { 0 }),
            BonusAccessRd => [Value(if c.deck >= 2 { 3. } else { 0. }), Value(0.)],
            CoreOrTag => loss(3),
            CoreInsteadOfNet => {
                if grip == 0 {
                    return loss(0);
                }
                let cost = if r.limit <= 2 {
                    8
                } else if r.limit <= 3 || self.tag_hit(c.credits + 2) >= r.limit - 1 {
                    3
                } else {
                    1
                };
                // Both hits cost a card. Only the core hit may give the
                // Runner a first-core trigger, capped by the actual piles.
                let reward = self.first_core_reward();
                loss(cost - reward)
            }
            StealUninstalled => {
                let Some(rule) = definition(bid.id) else {
                    return loss(0);
                };
                let origin = v.access_server.as_deref().or(site.map(|s| s.id.as_str()));
                let local = origin
                    .map(|s| prizes::SiteTax::active(self.server(s)))
                    .unwrap_or_default();
                let fees = self.taxes_with_local(local);
                if !local.permits(r, bid.id, origin == Some("archives"))
                    || v.run.as_ref().is_some_and(|run| run.no_steal)
                    || remaining < fees.pool + i64::from(rule.steal_fee)
                    || grip < fees.grip + crate::prizes::steal_cards(rule)
                    || r.clicks < fees.clicks + i64::from(rule.steal_clicks)
                {
                    return loss(0);
                }
                let points = i64::from(bid.id.card().points.unwrap_or(0)) - fees.points;
                [
                    if near_win(r, points) {
                        Win
                    } else {
                        Value(4. * points as f64)
                    },
                    Value(0.),
                ]
            }
            AccessOnlySource => site.map_or(loss(0), |s| {
                [
                    self.access_value(s, remaining, &bid.uid, false),
                    self.access_value(s, remaining, &bid.uid, true),
                ]
            }),
            Redirect | MoveIce | AdvanceAndEndRun | FireSubroutine | EndRun | ForceEncounter
            | RepeatIce => {
                let Some(site) = site else { return loss(0) };
                let income = v
                    .run
                    .as_ref()
                    .filter(|r| {
                        matches!(aim, EndRun | ForceEncounter | RepeatIce)
                            && !bid.pool_locked
                            && !r.no_spend
                            && self.projected_success().is_some()
                            && matches!(
                                r.phase,
                                "movement" | "encounter" | "approach-server" | "approach-ice"
                            )
                    })
                    .map_or(0, |_| {
                        let event = v
                            .run
                            .as_ref()
                            .and_then(|r| r.instruction)
                            .map_or(0, |p| i64::from(p.gain_after_success));
                        self.successful_run_income(&site.id) + event
                    });
                let prize = self.contest_value(site, remaining + income, &bid.uid);
                let differ = match aim {
                    Redirect => {
                        let risk = v
                            .servers
                            .iter()
                            .filter(|s| s.id != site.id)
                            .map(|s| self.redirect_risk(s, remaining))
                            .fold(f64::INFINITY, f64::min);
                        if risk.is_finite() { Value(risk) } else { Win }
                    }
                    FireSubroutine => Value(-3.),
                    ForceEncounter | RepeatIce => {
                        let obstacle = if aim == RepeatIce {
                            self.obstacle(&site.ice, remaining, false)
                        } else {
                            v.servers
                                .iter()
                                .flat_map(|s| &s.ice)
                                .filter(|ice| ice.uid != bid.uid)
                                .map(|ice| {
                                    self.obstacle(std::slice::from_ref(ice), remaining, true)
                                })
                                .max_by(|a, b| {
                                    a.lethal
                                        .cmp(&b.lethal)
                                        .then_with(|| a.risk.total_cmp(&b.risk))
                                })
                                .unwrap_or_default()
                        };
                        if obstacle.lethal {
                            Flatline
                        } else if obstacle.paid > remaining {
                            Value(0.)
                        } else {
                            match self.contest_value(
                                site,
                                remaining - obstacle.paid + income,
                                &bid.uid,
                            ) {
                                Value(n) => Value((n - obstacle.risk).max(0.)),
                                result => result,
                            }
                        }
                    }
                    _ => Value(0.),
                };
                [prize, differ]
            }
        }
    }

    pub(super) fn psi_bid(&self) -> Option<usize> {
        let v = self.view;
        let psi = v.psi.as_ref()?;
        let aim = stakes(psi.copied_from.unwrap_or(psi.id))?;
        let corp = self.corp();
        let [attack, defense] = psi.available;
        let limit = psi.limit.min(psi.available[usize::from(corp)]).clamp(0, 2) as u8;
        let replies = usize::from(limit) + 1;
        let contest = Contest { id: psi.id, limit };
        let (win, loss) = if corp {
            (Flatline, Win)
        } else {
            (Win, Flatline)
        };
        let values: [[Outcome; 2]; 3] =
            std::array::from_fn(|i| self.payoff(psi, aim, (defense - i as i64).max(0)));
        let mut bids: Vec<_> = v
            .offers
            .iter()
            .enumerate()
            .filter_map(|(index, a)| {
                let amount = usize::try_from(a.amount?).ok()?;
                if amount > 2
                    || a.early_answer
                    || amount as i64 > psi.limit.min(psi.available[usize::from(!corp)])
                {
                    return None;
                }
                let outcomes = std::array::from_fn(|j| {
                    values[if corp { j } else { amount }][usize::from(j != amount)]
                });
                Some(Bid {
                    index,
                    amount,
                    outcomes,
                })
            })
            .collect();
        if bids.is_empty() || bids.len() > 3 {
            return None;
        }
        let retain = |bids: &mut Vec<Bid>, test: &dyn Fn(&Bid) -> bool| {
            if bids.iter().any(test) {
                bids.retain(test);
            }
        };
        retain(&mut bids, &|b| {
            b.outcomes[..replies].iter().all(|&o| o == win)
        });
        retain(&mut bids, &|b| !b.outcomes[..replies].contains(&loss));
        retain(&mut bids, &|b| b.outcomes[..replies].contains(&win));
        let c = &v.corp;
        let r = &v.runner;
        let refund = c
            .active_identity
            .and_then(definition)
            .and_then(|d| {
                d.modifiers.iter().find_map(|m| {
                    if let Modifier::PsiIncome(n) = m {
                        Some(i64::from(*n))
                    } else {
                        None
                    }
                })
            })
            .unwrap_or(0);
        if corp && aim == Stakes::CoreInsteadOfNet && r.tagged() && c.clicks > 0 && r.hand_size > 0
        {
            retain(&mut bids, &|b| {
                self.tag_hit(c.credits - b.amount as i64 + refund) >= r.hand_size as i64
            });
        }
        // A bid that denies a non-winning steal can still lose a whole turn.
        // Protect a funded finish elsewhere after applying the identity refund.
        if corp
            && bids
                .iter()
                .all(|b| b.outcomes[..replies].iter().all(|o| matches!(o, Value(_))))
        {
            retain(&mut bids, &|b| {
                !self.spends_winning_score(c.credits - b.amount as i64 + refund)
            });
        }
        if bids.len() == 1 {
            return Some(bids[0].index);
        }
        let clear = |cash: i64| self.clicks_to_clear_tags(r.tags, cash) <= r.clicks;
        let need_clear = !corp
            && v.run.is_some()
            && r.tags > 0
            && clear(r.credits)
            && self.tag_hit(c.credits + 3) > r.hand_size as i64;
        let terminal = decisive(&bids, contest, &self.memory.psi, win, loss);
        let p = terminal.unwrap_or_else(|| {
            let mut rows: Matrix = [[0.; 3]; 3];
            for (row, bid) in rows.iter_mut().zip(&bids) {
                for (j, entry) in row.iter_mut().enumerate().take(replies) {
                    let (cb, rb) = if corp {
                        (bid.amount, j)
                    } else {
                        (j, bid.amount)
                    };
                    let exposed = need_clear && !clear(r.credits.min(defense - rb as i64));
                    let net = match bid.outcomes[j] {
                        Win => -50.,
                        Flatline => 50.,
                        Value(n) => {
                            if exposed {
                                20. - n
                            } else {
                                -n
                            }
                        }
                    } + price(r.credits, defense, rb)
                        - price(c.credits + refund, attack + refund, cb);
                    *entry = if corp { net } else { -net };
                }
            }
            mix(&rows[..bids.len()], replies)
        });
        let slot = draw(p, bids.len(), terminal.is_some(), self.roll);
        Some(bids[slot].index)
    }
}
