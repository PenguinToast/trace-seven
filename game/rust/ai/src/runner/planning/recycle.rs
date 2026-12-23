//! Pay for a stack reset while it can still refill a grip. A replay
//! pays the target's fee at activation, whereas returning it to grip
//! requires a separate play. Use balances tied to the physical offers.
use super::*;
use crate::draw::{self, Line};
use earn::Bank;
use trace7_rules::cards::{
    Event,
    ability::Cost,
    effects,
    selection::{RunnerPile, ToGrip},
};

#[derive(Debug)]
pub(in crate::runner) struct Recovery {
    pub action: usize,
    #[cfg(test)]
    pub path: Vec<PrintId>,
    pub probability: f64,
    #[cfg(test)]
    pub sets: Vec<Vec<PrintId>>,
}

fn reset(id: PrintId) -> Option<(i64, i64)> {
    let d = definition(id)?;
    let mut shuffle = false;
    let mut removed = 0;
    for e in d.play.iter().copied().chain(effects(id, Event::Played)) {
        match e {
            Effect::ShuffleHandAndDiscard => shuffle = true,
            Effect::RemoveFromTop(n, _) if shuffle => removed += i64::from(n),
            Effect::Draw(n) if shuffle => return Some((i64::from(n), removed)),
            _ => {}
        }
    }
    None
}
#[derive(Clone, Copy)]
enum RecoveryTool {
    Return,
    Replay(i64),
}
fn tool(id: PrintId) -> Option<RecoveryTool> {
    let d = definition(id)?;
    if matches!(d.play, [Effect::ToGrip(ToGrip::Heap { .. })]) {
        return Some(RecoveryTool::Return);
    }
    d.abilities
        .iter()
        .find_map(|a| match (a.cost, a.effects()) {
            (
                Cost::ClickAndTrash(n),
                [Effect::RunnerPile(RunnerPile::ReplayEvent { free: false })],
            ) => Some(RecoveryTool::Replay(i64::from(n))),
            _ => None,
        })
}

struct Need {
    clicks: i64,
    cost: i64,
    #[cfg(test)]
    target: PrintId,
    #[cfg(test)]
    route: Option<PrintId>,
    first: Option<usize>,
    remove: i64,
    draw: i64,
}

impl Seat<'_> {
    fn reset_tools(&self, extra: &[PrintId]) -> Vec<Need> {
        let offered = |p: &Seen, kind: &str| {
            self.view.offers.iter().position(|a| {
                a.kind == kind
                    && !a.secondary
                    && !a.early_answer
                    && !a.play_warning
                    && a.card.as_deref() == Some(&p.uid)
            })
        };
        let held = || {
            self.hand
                .iter()
                .filter_map(|p| Some((p.id?, offered(p, "play"))))
                .chain(extra.iter().copied().map(|id| (id, None)))
        };
        let mut paths = vec![];
        for (target, hand, first) in held().map(|(id, i)| (id, true, i)).chain(
            self.view
                .runner
                .discard
                .iter()
                .filter_map(|p| Some((p.id?, false, None))),
        ) {
            let Some((draw, remove)) = reset(target) else {
                continue;
            };
            let price = i64::from(target.card().cost.unwrap_or(0));
            let play = i64::from(trace7_rules::printed_play_clicks(target));
            if hand {
                paths.push(Need {
                    #[cfg(test)]
                    target,
                    first,
                    draw,
                    remove,
                    #[cfg(test)]
                    route: None,
                    cost: price,
                    clicks: play,
                });
                continue;
            }
            for (id, live, first) in held().map(|(id, i)| (id, false, i)).chain(
                self.rig()
                    .filter(|p| !p.suppressed)
                    .filter_map(|p| Some((p.id?, true, Some(offered(p, "ability")?)))),
            ) {
                let Some(route) = tool(id) else { continue };
                let offer = first.map(|i| &self.view.offers[i]);
                let setup = if live {
                    0
                } else {
                    offer.map_or_else(|| i64::from(id.card().cost.unwrap_or(0)), cost)
                };
                let setup_clicks = if live {
                    0
                } else {
                    offer.map_or(1, |a| a.click_cost.max(1))
                };
                let pay = match route {
                    RecoveryTool::Return => play,
                    RecoveryTool::Replay(n) => {
                        play - 1
                            + if live {
                                offer.map_or(n, |a| a.click_cost.max(1))
                            } else {
                                n
                            }
                    }
                };
                paths.push(Need {
                    #[cfg(test)]
                    target,
                    first,
                    draw,
                    remove,
                    #[cfg(test)]
                    route: Some(id),
                    clicks: setup_clicks + pay,
                    cost: price + setup,
                });
            }
        }
        paths.sort_by_key(|n| (n.remove, n.clicks, n.cost));
        paths
    }

    fn recycle_path(
        &self,
        opening: Bank,
        extra: &[PrintId],
        draw: Option<usize>,
    ) -> Option<Recovery> {
        let limit = self.view.runner.draw_limit.map_or(i64::MAX, |n| n as i64);
        let paths = self.reset_tools(extra);
        if paths.is_empty() {
            return None;
        }
        let r = &self.view.runner;
        let pool = r.deck + r.discard.len() as i64 + self.hand.len() as i64 - 1;
        let (sources, _) = self.setup_actions();
        let mut queue = std::collections::VecDeque::from([(opening, draw, Vec::new())]);
        // Dig candidates are already a hypothetical hand. Their first
        // action is the actual draw and never a speculative heap choice.
        let mut fuel = if draw.is_some() { 64 } else { 256 };
        while let Some((bank, chosen, prefix)) = queue.pop_front() {
            if fuel == 0 {
                break;
            }
            fuel -= 1;
            for goal in &paths {
                let Some(action) = chosen.or(goal.first) else {
                    continue;
                };
                if bank.clicks < goal.clicks || bank.credits < goal.cost {
                    continue;
                }
                let grip = goal.draw.min(pool - goal.remove).min(limit - bank.drawn);
                if grip < goal.draw.min(bank.grip.max(self.hand.len() as i64).max(1)) {
                    continue;
                }
                #[cfg(test)]
                let path = prefix
                    .into_iter()
                    .chain(goal.route)
                    .chain([goal.target])
                    .collect();
                return Some(Recovery {
                    action,
                    #[cfg(test)]
                    path,
                    probability: 1.,
                    #[cfg(test)]
                    sets: vec![],
                });
            }
            if bank.clicks <= 1 || prefix.len() >= 4 {
                continue;
            }
            for (i, source) in sources.iter().enumerate() {
                if draw == Some(source.action) && self.view.offers[source.action].kind == "play" {
                    continue;
                }
                let mut future = bank.clone();
                if future.pay(self, source, i).is_none()
                    || (future.credits <= bank.credits && future.clicks <= bank.clicks)
                {
                    continue;
                }
                let mut path = prefix.clone();
                path.extend(self.view.offers[source.action].id);
                queue.push_back((future, chosen.or(Some(source.action)), path));
            }
        }
        None
    }

    fn reset_before_exhaustion(&self) -> bool {
        let identity = self.view.corp.active_identity;
        let recurring_loss = identity.is_some_and(|id| {
            effects(id, Event::NetDamageSuffered).any(|fx| matches!(fx, Effect::TrashStack { .. }))
                || effects(id, Event::Scored).any(|fx| matches!(fx, Effect::Damage(_, n) if n>0))
        });
        recurring_loss
            || self.view.runner.draw_limit.is_some()
            || self.start_damage() > 0
            || self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed
                    && !p.suppressed
                    && p.id.is_some_and(|id| {
                        effects(id, Event::InstalledTrashedByRunner)
                            .any(|e| matches!(e, Effect::Damage(_, n) if n>0))
                    })
            })
            || self.opponent.is_some_and(|list| {
                list.keys()
                    .any(|id| definition(*id).is_some_and(|d| d.steal_net > 0))
            })
    }

    pub(in crate::runner) fn recover_stack(&self) -> Option<Recovery> {
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || self.view.run.is_some()
            || self.view.active.is_corp()
            || r.discard.len() < 9
            || r.deck > 8
            || (r.deck > 4 && !self.reset_before_exhaustion())
            || self.view.mission.is_some()
            || self.view.heist.is_some()
            || self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed
                    && !p.suppressed
                    && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::LockHeap))
            })
            || r.draw_limit
                .is_some_and(|n| n < self.hand.len().clamp(1, 5))
        {
            return None;
        }
        if self.view.phase == "choice" {
            self.view.focus.as_ref().and_then(|p| p.id).and_then(tool)?;
            let action = self.view.offers.iter().position(|a| {
                a.kind == "select" && !a.unselect && a.id.and_then(reset).is_some()
            })?;
            return Some(Recovery {
                action,
                #[cfg(test)]
                path: self.view.offers[action].id.into_iter().collect(),
                probability: 1.,
                #[cfg(test)]
                sets: vec![],
            });
        }
        if self.view.phase != "action" {
            return None;
        }
        let (_, bank) = self.setup_actions();
        if let Some(ready) = self.recycle_path(bank.clone(), &[], None) {
            return Some(ready);
        }
        if r.deck == 0
            || self.clicks < 2
            || !self.own?.keys().copied().any(|id| reset(id).is_some())
        {
            return None;
        }
        let pool = self.remaining_stack()?;
        let candidates = pool
            .iter()
            .filter_map(|(&id, &copies)| {
                (copies > 0
                    && (reset(id).is_some()
                        || tool(id).is_some()
                        || Income::from_print(id, None).is_some_and(|i| i.credits > i.cost)))
                .then_some(id)
            })
            .collect::<Vec<_>>();
        let mut best: Option<Recovery> = None;
        for draw in self.draws() {
            if r.draw_limit.is_some_and(|n| n <= draw.cards) {
                continue;
            }
            let mut after = bank.clone();
            after.clicks = draw.clicks;
            after.credits = draw.cash;
            after.drawn = draw.cards as i64;
            after.grip = draw.grip;
            let mut lines: Vec<Line> = vec![];
            for (i, &first) in candidates.iter().enumerate() {
                for second in
                    std::iter::once(None).chain(candidates[i + 1..].iter().copied().map(Some))
                {
                    let needs = std::iter::once(first).chain(second).collect::<Vec<_>>();
                    if needs.len() > draw.cards
                        || lines
                            .iter()
                            .any(|l| l.needs.iter().all(|id| needs.contains(id)))
                    {
                        continue;
                    }
                    let mut state = after.clone();
                    for &id in &needs {
                        if let Some(income) = Income::from_print(id, None)
                            && income.credits > income.cost
                            && state.credits >= income.cost
                            && state.clicks > income.clicks
                        {
                            state.clicks -= income.clicks;
                            state.credits += income.credits - income.cost;
                            state.grip -= 1;
                        }
                    }
                    if self
                        .recycle_path(state, &needs, Some(draw.action))
                        .is_some()
                    {
                        lines.push(Line { needs, value: 16.1 });
                    }
                }
            }
            if lines.is_empty() {
                continue;
            }
            let odds = draw::odds(&pool, r.deck as usize, draw.cards, &[], &lines, 0.);
            if odds.probability >= 0.25
                && best
                    .as_ref()
                    .is_none_or(|p| odds.probability > p.probability)
            {
                best = Some(Recovery {
                    action: draw.action,
                    probability: odds.probability,
                    #[cfg(test)]
                    sets: lines.into_iter().map(|l| l.needs).collect(),
                    #[cfg(test)]
                    path: vec![],
                });
            }
        }
        best
    }
}

#[cfg(test)]
mod tests;
