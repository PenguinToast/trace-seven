//! Two complementary breaker classes, optionally with one searched tool.
//! The plan buys a missing click first, searches before installing, and
//! is recomputed from the live offers after every action.
use super::*;

pub(in crate::runner) struct Pair {
    pub action: usize,
    pub search: Option<PrintId>,
}

impl Seat<'_> {
    pub(in crate::runner) fn install_pair(&self) -> Option<Pair> {
        if self.clicks < 2 || self.hand.len() < 2 || self.view.phase != "action" {
            return None;
        }
        let need = self.view.runner.goal - self.view.runner.points;
        let goals = self
            .prize_runs()
            .into_iter()
            .filter(|r| {
                r.prize.points >= need
                    && r.server.ice.len() > 1
                    && r.server.ice.iter().all(|ice| ice.rezzed)
                    && site_tolls(r.server).next().is_none()
            })
            .collect::<Vec<_>>();
        if goals.is_empty() {
            return None;
        }
        let offers = &self.view.offers;
        let search = offers.iter().position(horizon::tutor);
        let tools = self
            .tools()
            .into_iter()
            .filter(|tool| {
                (tool.held.is_some() || search.is_some())
                    && definition(tool.id).is_some_and(|d| {
                        d.power_purchase.is_none()
                            && !d.modifiers.contains(&Modifier::HostIce)
                            && d.host_move.is_none()
                    })
            })
            .collect::<Vec<_>>();
        let mut best = None;
        for (i, a) in tools.iter().enumerate() {
            let Some(slot) = a.held else { continue };
            let install = offers.iter().position(|offer| {
                offer.kind == "play"
                    && !offer.secondary
                    && offer.card.as_ref() == Some(&self.hand[slot].uid)
            });
            for b in &tools[i + 1..] {
                let memory = [a, b]
                    .iter()
                    .map(|t| i64::from(t.id.card().memory.unwrap_or_default()))
                    .sum::<i64>();
                if self.view.runner.memory + memory > self.view.runner.max_memory {
                    continue;
                }
                let tutor = b.held.is_none().then_some(search).flatten();
                let Some(combo) = self.program_pair_cost(&[a.id, b.id]) else {
                    continue;
                };
                let setup = combo.credits + tutor.map_or(0, |t| cost(&offers[t]));
                let moves = combo.clicks + tutor.map_or(0, |t| offers[t].click_cost.max(1));
                for goal in &goals {
                    let hit = goal.prize.spend;
                    if hit.cards + 2 > self.hand.len() as i64 {
                        continue;
                    }
                    let mut turns = moves + hit.clicks + offers[goal.action].click_cost.max(1);
                    let mut cash = hit.credits;
                    let projected = Seat {
                        clicks: (self.clicks - moves).max(1),
                        estimates: Default::default(),
                        new_server: Server::default(),
                        ..*self
                    };
                    let mut a_needed = false;
                    let mut b_needed = false;
                    let mut payable = true;
                    for ice in &goal.server.ice {
                        let [left, right] = [a, b].map(|tool| {
                            projected.cross_layer(
                                ice,
                                Some(&Seen {
                                    id: Some(tool.id),
                                    installed_this_turn: true,
                                    ..Default::default()
                                }),
                                true,
                            )
                        });
                        a_needed |= right.is_none();
                        b_needed |= left.is_none();
                        let Some(price) = left
                            .into_iter()
                            .chain(right)
                            .filter(|q| q.cards == 0)
                            .min_by_key(|q| (q.clicks, q.credits))
                        else {
                            payable = false;
                            break;
                        };
                        turns += price.clicks;
                        cash += price.credits;
                    }
                    if !payable || !a_needed || !b_needed {
                        continue;
                    }
                    let price =
                        setup + cost(&offers[goal.action]) + (cash - self.view.corp.bad_pub).max(0);
                    let plan = if price > self.credits || turns > self.clicks {
                        let Some((_, action)) = self.earn(Spend {
                            credits: price,
                            clicks: turns,
                            cards: hit.cards + 2,
                        }) else {
                            continue;
                        };
                        Pair {
                            action,
                            search: None,
                        }
                    } else {
                        let Some(action) = tutor.or(install) else {
                            continue;
                        };
                        Pair {
                            action,
                            search: tutor.map(|_| b.id),
                        }
                    };
                    let key = (turns, price);
                    if best.as_ref().is_none_or(|(old, _)| key < *old) {
                        best = Some((key, plan))
                    }
                }
            }
        }
        best.map(|(_, p)| p)
    }
}
