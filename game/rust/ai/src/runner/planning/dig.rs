//! Price complete winning hands rather than adding the marginal odds of
//! two unrelated draws. An out must pay for its own install, the remaining
//! encounters and the steal before the turn ends.
use super::*;
use crate::draw::{self, Line};
use trace7_rules::cards::{Event, effects_on, selection::GripInstall};

#[derive(Debug, PartialEq)]
pub(in crate::runner) struct Dig {
    pub action: usize,
    pub server: String,
    pub draws: usize,
    pub follow_draw: bool,
    pub probability: f64,
    pub outs: Vec<PrintId>,
    pub sets: Vec<Vec<PrintId>>,
}

#[derive(Clone, Copy)]
struct Goal<'a> {
    site: &'a Server,
    run: &'a Offer,
    toll: Spend,
    priority: f64,
    commit_attack: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Draw {
    pub(super) action: usize,
    pub(super) cards: usize,
    pub(super) cash: i64,
    pub(super) clicks: i64,
    pub(super) grip: i64,
    pub(super) follow: bool,
}

impl Seat<'_> {
    /// A second install may use neither the first install's discount nor
    /// an extra click granted for the first installation twice.
    pub(in crate::runner) fn program_pair_cost(&self, ids: &[PrintId]) -> Spend {
        let fresh = |equipment: bool| {
            !self.rig().any(|p| {
                p.installed_this_turn
                    && printed(p).is_some_and(|card| {
                        !equipment || matches!(card.kind, Kind::Program | Kind::Hardware)
                    })
            })
        };
        let current = self
            .view
            .runner
            .active_identity
            .filter(|_| !self.view.runner.identity_used.iter().any(|&used| used));
        let discount = if fresh(true) {
            current
                .and_then(definition)
                .into_iter()
                .flat_map(|d| d.modifiers)
                .map(|m| match m {
                    Modifier::FirstHardwareOrProgramDiscount(n) => i64::from(*n),
                    _ => 0,
                })
                .sum::<i64>()
        } else {
            0
        };
        let joined = ids.len() == 2
            && fresh(false)
            && current.is_some_and(|id| {
                effects_on(id, Event::FirstRunnerInstall, None, Some(ids[0])).any(|e| {
                    matches!(e,Effect::Runner(RunnerEffect::DiscountInstall{
                      cards:GripInstall::SameType(k),..
                 }) if k==ids[1].card().kind)
                })
            });
        let every = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
            .map(|m| match m {
                Modifier::ProgramDiscount(n) => i64::from(*n),
                _ => 0,
            })
            .sum::<i64>();
        let credits = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let rebate = if i == 0 {
                    discount + self.program_discount(true)
                } else {
                    every
                };
                (i64::from(id.card().cost.unwrap_or_default()) - rebate).max(0)
            })
            .sum();
        Spend {
            credits,
            clicks: ids.len() as i64 - i64::from(joined),
            cards: ids.len() as i64,
        }
    }

    fn dig_goal<'a>(&self, site: &'a Server, run: &'a Offer, covered: bool) -> Option<Goal<'a>> {
        if site.ice.is_empty() || site_tolls(site).next().is_some() {
            return None;
        }
        let need = self.view.runner.goal - self.view.runner.points;
        let prize = self.prize(site);
        let (mut toll, priority, commit_attack) = if !covered && prize.points >= need {
            (prize.spend, 1., site.ice.len() > 1)
        } else if site.id == "rd" && self.access_width(true, Access::None, None) > 1 {
            // Repeating a wide breach revisits the same positions. A
            // cheaper prize elsewhere in the list cannot fund this dig.
            let list = self.opponent?;
            let k = &self.memory.knowledge;
            let quota = if covered {
                self.below_cover(Access::None.into(), None)
            } else {
                Access::None.into()
            };
            let width = self
                .access_width(true, quota, None)
                .min(self.view.corp.deck)
                .max(0) as usize;
            let known = || k.rd_sample(width);
            let blind = known().count() < width;
            let remaining = list
                .keys()
                .filter_map(|&p| {
                    let prize = self.steal_cost(site, Some(p));
                    if prize.points - prize.contested < need {
                        return None;
                    }
                    if known().any(|id| id == p) {
                        return Some(prize.spend);
                    }
                    (blind && k.unlocated(list, p).unwrap_or_default() > 0).then_some(prize.spend)
                })
                .min_by_key(|p| (p.clicks, p.credits, p.cards))?;
            (remaining, 0.5, true)
        } else if site.root.iter().any(|p| p.print().is_none()) {
            let wins = self.score_window(site).wins;
            if wins > 0. {
                (Spend::default(), wins, false)
            } else if site.ice.last().is_some_and(|outer| !outer.rezzed)
                && site.root.iter().any(|card| card.counters.advancement > 0)
                && self.remote_forecast(site).is_some_and(|f| f.agenda >= 0.75)
            {
                (Spend::default(), 0.5, false)
            } else {
                return None;
            }
        } else {
            return None;
        };
        toll.credits += cost(run);
        toll.clicks += run.click_cost.max(1);
        Some(Goal {
            site,
            run,
            toll,
            priority,
            commit_attack,
        })
    }

    pub(super) fn draws(&self) -> Vec<Draw> {
        let mut plans = vec![];
        for (action, offer) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, o)| !o.early_answer && !o.secondary)
        {
            let basic = offer.kind == "draw";
            let (cards, cash, clicks) = if basic {
                (
                    self.basic_cards(1),
                    self.view.runner.basic_draw_rewards[0],
                    1,
                )
            } else if let Some(income) =
                Income::from_offer(self, offer).or_else(|| self.paid_draw(offer))
            {
                (income.draw, income.credits - income.cost, income.clicks)
            } else {
                continue;
            };
            if cards <= 0 || clicks >= self.clicks {
                continue;
            }
            for follow in [false, true] {
                if follow && (!basic || self.clicks < 3 || cards >= self.view.runner.deck) {
                    continue;
                }
                let n = if follow {
                    self.basic_cards(2)
                } else {
                    cards.min(self.view.runner.deck)
                };
                plans.push(Draw {
                    action,
                    cards: n as usize,
                    cash: self.credits
                        + cash
                        + i64::from(follow) * self.view.runner.basic_draw_rewards[1],
                    clicks: self.clicks - clicks - i64::from(follow),
                    grip: self.hand.len() as i64 + n - i64::from(offer.kind == "play"),
                    follow,
                });
            }
        }
        plans
    }

    fn fits(&self, goal: Goal<'_>, draw: Draw, tools: &[PrintId], via: Option<PrintId>) -> bool {
        // Only the actual run event can establish that a bypass protects
        // the central prize used to pick this goal.
        if self.changes_known_pile(goal.site, via) {
            return false;
        }
        if tools
            .iter()
            .map(|p| i64::from(p.card().memory.unwrap_or_default()))
            .sum::<i64>()
            > self.view.runner.max_memory - self.view.runner.memory
        {
            return false;
        }
        let setup = self.program_pair_cost(tools);
        let clicks = draw.clicks - setup.clicks;
        let fee = via.and_then(|id| id.card().cost).map_or(0, i64::from);
        let mut left = draw.cash - setup.credits - fee;
        let mut grip = draw.grip - setup.cards - i64::from(via.is_some());
        if left < 0 || clicks < goal.toll.clicks || grip < goal.toll.cards {
            return false;
        }
        let seat = Seat {
            clicks,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let source = via.and_then(definition);
        let mut remaining = clicks;
        left += self.view.corp.bad_pub;
        for (i, layer) in goal.site.ice.iter().enumerate() {
            if source.is_some_and(|d| {
                d.run_notes.automatic_bypass(
                    goal.site.ice.len() - i,
                    i == 0,
                    self.view.corp.points.max(self.view.runner.points),
                )
            }) && !crate::runner::bypass_blocked(layer, goal.site)
            {
                continue;
            }
            if !layer.rezzed {
                return false;
            }
            let quote = tools
                .iter()
                .filter_map(|&id| {
                    seat.cross_layer(
                        layer,
                        Some(&Seen {
                            id: Some(id),
                            installed_this_turn: true,
                            ..Default::default()
                        }),
                        true,
                    )
                })
                .chain(seat.cross_layer(layer, None, true))
                .min_by_key(|q| (q.clicks, q.cards, q.credits));
            let Some(price) = quote else { return false };
            remaining -= price.clicks;
            left -= price.credits;
            grip -= price.cards;
        }
        // The actual crossing, including this hand's bypass or breaker,
        // determines which positions can contain the winning agenda. Recheck
        // its price too. Setup, launch and steal clicks do not trigger this.
        let toll = if self.can_cover_rd(goal.site, remaining < clicks) {
            let Some(shifted) = self.dig_goal(goal.site, goal.run, true) else {
                return false;
            };
            shifted.toll
        } else {
            goal.toll
        };
        remaining -= toll.clicks;
        left -= toll.credits;
        grip -= toll.cards;
        // An install also spends a card from the grip. If this turn still
        // has a draw available, preserve it for cover before committing to
        // an unknown scoring remote. The setup search prices that draw.
        let drawn = draw.cards as i64;
        let can_draw = remaining > 0 && self.view.runner.deck > drawn;
        remaining >= 0
            && left >= 0
            && grip >= 0
            && !(can_draw
                && self.ambush_shortfall(goal.site, grip + self.access_cover(&goal.site.id, drawn)))
    }

    /// Resolve a complete line in the current hand. The bypass pays for
    /// the run click itself. Rechecking the remaining costs after each
    /// installation avoids assuming that a predicted draw occurred.
    pub(crate) fn finish_hand(&self) -> Option<(usize, String)> {
        if self.clicks <= 0 || self.view.phase != "action" {
            return None;
        }
        let current = Draw {
            action: 0,
            cards: 0,
            cash: self.credits,
            clicks: self.clicks,
            grip: self.hand.len() as i64,
            follow: false,
        };
        let plays = || {
            self.view.offers.iter().enumerate().filter(|(_, a)| {
                a.kind == "play" && !a.secondary && !a.early_answer && !a.play_warning
            })
        };
        let tools = || {
            plays().filter_map(|(i, a)| {
                a.id.filter(|id| {
                    definition(*id).is_some_and(|d| {
                        d.breaker.is_some()
                            && d.power_purchase.is_none()
                            && !d.modifiers.contains(&Modifier::HostIce)
                    })
                })
                .map(|id| (i, id))
            })
        };
        let events = || {
            plays().filter_map(|(i, a)| {
                a.id.filter(|id| {
                    definition(*id).is_some_and(|d| {
                        d.run_notes.automatic.is_some()
                            && d.pay_extra.is_empty()
                            && d.play_runs().standalone().is_some()
                    })
                })
                .map(|id| (i, id))
            })
        };
        let mut best: Option<(f64, usize, &str)> = None;
        for (i, run) in self
            .view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == "run" && !a.early_answer)
        {
            let Some(name) = run.server.as_deref() else {
                continue;
            };
            let site = self.server(name);
            let Some(goal) = self.dig_goal(site, run, false) else {
                continue;
            };
            let mut keep = |action| {
                if best.is_none_or(|b| goal.priority > b.0) {
                    best = Some((goal.priority, action, name))
                }
            };
            if self.fits(goal, current, &[], None) {
                // An ordinary single-layer attack still needs the usual
                // access, trace and diversion checks.
                if goal.commit_attack {
                    keep(i)
                }
                continue;
            }
            for (slot, id) in tools() {
                if self.fits(goal, current, &[id], None) {
                    keep(slot);
                }
            }
            for (slot, id) in events() {
                let event = &self.view.offers[slot];
                if !event.run_targets.is_empty() && !event.run_targets.contains(&site.id) {
                    continue;
                }
                if self.fits(goal, current, &[], Some(id)) {
                    keep(slot);
                    continue;
                }
                for (index, breaker) in tools() {
                    if self.fits(goal, current, &[breaker], Some(id)) {
                        keep(index)
                    }
                }
            }
        }
        best.map(|(_, slot, name)| (slot, name.to_owned()))
    }

    pub(in crate::runner) fn winning_dig(&self) -> Option<Dig> {
        if self.clicks < 2
            || self.view.phase != "action"
            || self.own.is_none()
            || self.view.runner.deck <= 0
            || self.view.runner.points >= self.view.runner.goal
        {
            return None;
        }
        let goals = self
            .view
            .offers
            .iter()
            .filter(|a| a.kind == "run" && !a.early_answer)
            .filter_map(|a| self.dig_goal(self.server(a.server.as_deref()?), a, false))
            .collect::<Vec<_>>();
        if goals.is_empty() {
            return None;
        }
        let pool = self.remaining_stack()?;
        let mut pieces = self
            .tools()
            .into_iter()
            .filter(|t| {
                definition(t.id).is_some_and(|d| {
                    d.power_purchase.is_none() && !d.modifiers.contains(&Modifier::HostIce)
                })
            })
            .map(|t| (t.id, t.held.is_some(), false))
            .collect::<Vec<_>>();
        for id in self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .chain(pool.iter().filter(|(_, n)| **n > 0).map(|(&id, _)| id))
        {
            let Some(d) = definition(id) else { continue };
            if id.card().kind == Kind::Event
                && d.run_notes.automatic.is_some()
                && !d.has_play_restrictions()
                && d.pay_extra.is_empty()
                && d.play_runs().standalone().is_some()
                && !pieces.iter().any(|t| t.0 == id)
            {
                pieces.push((id, self.hand.iter().any(|p| p.id == Some(id)), true));
            }
        }
        let mut best: Option<(f64, Dig)> = None;
        for draw in self.draws() {
            for &goal in &goals {
                if self.fits(goal, draw, &[], None) {
                    continue;
                }
                let mut lines: Vec<Line> = vec![];
                let mut ready = false;
                for (i, &first) in pieces.iter().enumerate() {
                    for second in
                        std::iter::once(None).chain(pieces[i + 1..].iter().copied().map(Some))
                    {
                        let mut tools = vec![];
                        let mut needs = vec![];
                        let mut via = None;
                        for (id, held, event) in [Some(first), second].into_iter().flatten() {
                            if event {
                                via = Some(id)
                            } else {
                                tools.push(id)
                            }
                            if !held {
                                needs.push(id)
                            }
                        }
                        if (first.2 && second.is_some_and(|p| p.2))
                            || needs.len() > draw.cards
                            || !self.fits(goal, draw, &tools, via)
                        {
                            continue;
                        }
                        if needs.is_empty() {
                            ready = true;
                            break;
                        }
                        needs.sort_by_key(|p| p.name());
                        lines.push(Line {
                            needs,
                            value: goal.priority,
                        });
                    }
                    if ready {
                        break;
                    }
                }
                if ready || lines.is_empty() {
                    continue;
                }
                lines.sort_by_key(|l| (l.needs.len(), l.needs.clone()));
                lines.dedup_by(|a, b| a.needs == b.needs);
                let mut outs = vec![];
                let mut sets = vec![];
                lines.retain(|line| {
                    if line.needs.len() == 1 {
                        outs.push(line.needs[0])
                    } else if line.needs.iter().any(|p| outs.contains(p)) {
                        return false;
                    } else {
                        sets.push(line.needs.clone())
                    }
                    true
                });
                let odds = draw::odds(
                    &pool,
                    self.view.runner.deck as usize,
                    draw.cards,
                    &[],
                    &lines,
                    0.,
                );
                if odds.probability > 0. && best.as_ref().is_none_or(|(old, _)| odds.score > *old) {
                    best = Some((
                        odds.score,
                        Dig {
                            action: draw.action,
                            server: goal.site.id.clone(),
                            draws: draw.cards,
                            follow_draw: draw.follow,
                            probability: odds.probability,
                            outs,
                            sets,
                        },
                    ));
                }
            }
        }
        best.map(|(_, plan)| plan)
    }
}
