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
    /// Once the heap and refill rival the remaining stack, keep a
    /// direct reset available without needing to find a second tool.
    pub(in crate::runner) fn keep_reset(&self, a: &Offer) -> bool {
        let r = &self.view.runner;
        self.level == ARCHITECT
            && a.pick_purpose == Some(PickPurpose::Discard)
            && a.id.and_then(reset).is_some_and(|(draw, removed)| {
                let recovered = r.discard.len() as i64 - removed;
                recovered > 0 && r.deck <= recovered + draw
            })
            && !self.view.offers.iter().any(|other| {
                other.card != a.card
                    && !other.unselect
                    && other.pick_purpose == a.pick_purpose
                    && other.id.and_then(reset).is_some()
            })
    }

    fn reset_tools(&self, extra: &[PrintId]) -> Vec<Need> {
        let offered = |p: &Seen, kind: OfferKind| {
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
                .filter_map(|p| Some((p.id?, offered(p, OfferKind::Play))))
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
                    .filter_map(|p| Some((p.id?, true, Some(offered(p, OfferKind::Ability)?)))),
            ) {
                let Some(route) = tool(id) else { continue };
                let offer = first.map(|i| &self.view.offers[i]);
                let setup = if live {
                    0
                } else if let Some(a) = offer {
                    cost(a)
                } else if id.card().kind == Kind::Event {
                    i64::from(id.card().cost.unwrap_or(0))
                } else if let Some((due, _)) =
                    self.install_price(id, InstallFrom::Standard(0), None, None)
                {
                    due
                } else {
                    continue;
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
                if draw == Some(source.action)
                    && self.view.offers[source.action].kind == OfferKind::Play
                {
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

    pub(crate) fn stack_loss_on_net(&self) -> bool {
        self.view.corp.active_identity.is_some_and(|id| {
            effects(id, Event::NetDamageSuffered)
                .any(|fx| matches!(fx, Effect::TrashStack { count: 1.., .. }))
        })
    }

    fn reset_before_exhaustion(&self) -> bool {
        let recurring_loss = self.stack_loss_on_net()
            || self.view.corp.active_identity.is_some_and(|id| {
                effects(id, Event::Scored).any(|fx| matches!(fx, Effect::Damage(_, n) if n>0))
            });
        recurring_loss
            || self.view.runner.draw_limit.is_some()
            || self.start_damage() > 0
            || self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .any(|p| {
                    p.rezzed
                        && !p.suppressed
                        && p.id.is_some_and(|id| {
                            effects(id, Event::InstalledTrashedByRunner)
                                .any(|e| matches!(e, Effect::Damage(_, n) if n>0))
                        })
                })
            || self.opponent.is_some_and(|list| {
                list.keys()
                    .any(|id| definition(*id).is_some_and(|d| d.steal_requirement.net() > 0))
            })
    }

    pub(in crate::runner) fn recover_stack(&self) -> Option<Recovery> {
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || self.view.run.is_some()
            || self.view.active.is_corp()
            || self.view.mission.is_some()
            || self.view.heist.is_some()
        {
            return None;
        }
        let ready = |action: usize| Recovery {
            action,
            #[cfg(test)]
            path: self.view.offers[action].id.into_iter().collect(),
            probability: 1.,
            #[cfg(test)]
            sets: vec![],
        };
        // A draw filter stops producing cards when the stack runs out.
        // Sacrificing its host returns just that pile and leaves the
        // click to draw. Neither the heap nor its shuffle is needed.
        if self.view.phase == "action"
            && self.clicks > 0
            && r.deck == 0
            && r.draw_limit != Some(0)
            && (self.hand.len() as i64) < r.limit
            && let Some(action) = self.view.offers.iter().position(|a| {
                a.kind == OfferKind::Ability
                    && a.click_cost == 0
                    && cost(a) == 0
                    && !a.play_warning
                    && !a.early_answer
                    && !a.secondary
                    && a.direct_ability().is_some_and(|b| {
                        matches!(b.cost, Cost::TrashAndPay(0))
                            && b.shuffles_held()
                            && b.extra.is_none()
                    })
                    && rules(a).is_some_and(|d| {
                        d.abilities.len() == 1
                            && d.modifiers.is_empty()
                            && d.breaker.is_none()
                            && d.storage.is_some_and(|s| s.install.is_none())
                    })
                    && self.rig().any(|p| {
                        Some(&p.uid) == a.card.as_ref()
                            && !p.suppressed
                            && p.stored_cards().next().is_some()
                            && !p.has_active_children()
                    })
            })
        {
            return Some(ready(action));
        }
        // Returning a heap card costs a recycler. Its passive return
        // from grip/stack has no eligible cards when both are empty.
        if r.deck == 0
            && self.hand.is_empty()
            && r.limit > 0
            && self.clicks > 0
            && r.draw_limit != Some(0)
            && !r.discard.is_empty()
            && !self.heap_locked()
        {
            let recover = |b: &trace7_rules::cards::Ability| {
                b.cost == Cost::RemoveSelf
                    && b.extra.is_none()
                    && matches!(b.effects(), [Effect::Runner(RunnerEffect::TopFromHeap)])
            };
            let offers = &self.view.offers;
            if self.view.phase == "action"
                && let Some(i) = offers.iter().position(|a| {
                    a.kind == OfferKind::Ability
                        && !a.early_answer
                        && !a.secondary
                        && !a.play_warning
                        && a.direct_ability().is_some_and(recover)
                        && rules(a).is_some_and(|d| {
                            d.abilities.len() == 1 && d.modifiers == [Modifier::RecycleTrashed]
                        })
                })
            {
                return Some(ready(i));
            }
            if self.view.phase == "choice"
                && self
                    .view
                    .focus
                    .as_ref()
                    .and_then(rules)
                    .is_some_and(|d| d.abilities.iter().any(recover))
                && let Some((i, _)) = offers
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| {
                        a.pick_purpose == Some(PickPurpose::ReturnToDeck) && !a.unselect
                    })
                    .min_by_key(|(_, a)| {
                        (a.id.and_then(reset).is_none(), self.discard_from_grip(a))
                    })
            {
                return Some(ready(i));
            }
        }
        if r.discard.len() < 9
            || r.deck > 8
            || (r.deck > 4 && !self.reset_before_exhaustion())
            || self.heap_locked()
            || r.draw_limit
                .is_some_and(|n| n < self.hand.len().clamp(1, 5))
        {
            return None;
        }
        if self.view.phase == "choice" {
            self.view.focus.as_ref().and_then(|p| p.id).and_then(tool)?;
            let action = self.view.offers.iter().position(|a| {
                a.kind == OfferKind::Select && !a.unselect && a.id.and_then(reset).is_some()
            })?;
            return Some(ready(action));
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

impl Seat<'_> {
    /// Restrict hypothetical events to attacks with the same passage as
    /// a basic run. The access count comes from the current rig, including
    /// available memory and first-breach modifiers.
    pub(in crate::runner) fn widening_event(
        &self,
        id: PrintId,
    ) -> Option<(&'static trace7_rules::cards::Run, &'static str, usize)> {
        let v = self.view;
        let d = definition(id)?;
        let [Effect::StartRun(run)] = d.play else {
            return None;
        };
        let name = runs::fixed(run.target)?;
        if id.card().kind != Kind::Event
            || !matches!(name, "rd" | "hq")
            || !matches!(
                run.extra_access,
                Access::Extra(1..) | Access::UnusedMemory(1..)
            )
            || !d.triggers.is_empty()
            || d.run_notes.instead.is_some()
            || *run
                != (trace7_rules::cards::Run {
                    target: run.target,
                    extra_access: run.extra_access,
                    ..trace7_rules::cards::Run::ANY
                })
            || d.has_play_restrictions()
            || !d.pay_extra.is_empty()
            || id.card().has_subtype("priority")
            || d.extra_play_clicks > 0
            || !self.arrival_succeeds(name)
            || self.breach_reward(name).is_some()
        {
            return None;
        }
        let site = self.server(name);
        if site.ice.iter().any(|p| !p.rezzed)
            || v.phase == "action"
                && !v.offers.iter().any(|o| {
                    o.kind == OfferKind::Run && o.server.as_deref() == Some(name) && !o.play_warning
                })
        {
            return None;
        }
        let rd = name == "rd";
        let (size, known) = if rd {
            (v.corp.deck, self.memory.knowledge.prefix().count() as i64)
        } else {
            (v.corp.hand_size as i64, 0)
        };
        let width = self.access_width(rd, run.extra_access, Some(id)).min(size);
        let basic = self.access_width(rd, Access::None, None);
        (width > known.max(basic)).then_some((run, name, (width - basic) as usize))
    }

    pub(in crate::runner) fn replay_access(
        &self,
        id: PrintId,
        setup: i64,
        clicks: i64,
        install: bool,
    ) -> Option<i64> {
        if self.hand.iter().any(|q| q.id == Some(id)) {
            return None;
        }
        use trace7_rules::cards::{Target, selection::Instead};
        let d = definition(id)?;
        let [Effect::StartRun(run)] = d.play else {
            return None;
        };
        let widening = self.widening_event(id);
        // A profitable run remains useful even when no central breach
        // can widen. Reuse the approach and optional transfer prices.
        let income = run.gain_after_success > 0
            || run.take_on_success > 0
            || matches!(d.run_notes.instead, Some(Instead::Transfer { .. }))
                && self.view.corp.credits > 0;
        if widening.is_none()
            && (!income
                || id.card().kind != Kind::Event
                || d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || id.card().has_subtype("priority")
                || d.extra_play_clicks > 0)
        {
            return None;
        }
        let price = i64::from(id.card().cost?);
        let event_cost = self.event_payment(id, price).pool;
        let v = self.view;
        let quote = |name: &str| {
            let site = self.server(name);
            let (entry, tax) = runs::card_fees(v, site, id, true);
            let fee = entry + setup + event_cost;
            if fee > self.credits || tax + clicks > self.clicks {
                return None;
            }
            // Installing the tool spends one grip card, as an event would.
            let launch = Launch::FromHeap {
                purchase: install.then_some(setup),
            };
            let (fee, spent) = if v.phase == "action" {
                (setup + price, clicks)
            } else {
                (fee, tax + clicks)
            };
            let bid = self.route(name, Some(id), fee, spent, Some(run), launch);
            (bid > 0).then_some(bid)
        };
        if let Some((_, name, _)) = widening {
            return quote(name);
        }
        v.servers
            .iter()
            .filter(|site| {
                (matches!(run.target, Target::Any) || runs::attacks(run.target, &site.id))
                    && self.arrival_succeeds(&site.id)
                    && site.ice.iter().all(|ice| ice.rezzed)
                    && (v.phase != "action"
                        || v.offers.iter().any(|a| {
                            a.kind == OfferKind::Run
                                && a.server.as_deref() == Some(&site.id)
                                && !a.play_warning
                        }))
            })
            .filter_map(|site| quote(&site.id))
            .max()
    }

    pub(in crate::runner) fn replay_clicks(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT
            || self.view.phase != "action"
            || !matches!(a.kind, OfferKind::Play | OfferKind::Ability)
        {
            return None;
        }
        let id = a.id?;
        let RecoveryTool::Replay(clicks) = tool(id)? else {
            return None;
        };
        let install = a.kind == OfferKind::Play;
        let clicks = if install {
            clicks + a.click_cost.max(1)
        } else {
            clicks.max(a.click_cost)
        };
        if clicks > self.clicks || self.heap_locked() || install && self.installed(id.name()) {
            return None;
        }
        Some(clicks)
    }

    pub(in crate::runner) fn replay_bid(&self, a: &Offer) -> Option<i64> {
        let clicks = self.replay_clicks(a)?;
        let install = a.kind == OfferKind::Play;
        let best = self
            .view
            .runner
            .discard
            .iter()
            .filter_map(|p| self.replay_access(p.id?, cost(a), clicks, install))
            .max()?;
        // An extra click spent on the replay competes with earning a credit.
        Some((best - 10 * (clicks - 1)).max(0))
    }

    pub(in crate::runner) fn replay_pick(&self) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT
            || v.phase != "choice"
            || v.run.is_some()
            || !matches!(tool(v.focus.as_ref()?.id?), Some(RecoveryTool::Replay(_)))
        {
            return None;
        }
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Select && !a.unselect && !a.play_warning)
            .filter_map(|(i, a)| {
                use trace7_rules::cards::Central;
                let id = a.id?;
                let bid = self.replay_access(id, 0, 0, false)?;
                let following = self.widening_event(id).is_some_and(|(_, name, _)| {
                    let goal = if name == "hq" {
                        Central::Hq
                    } else {
                        Central::Rd
                    };
                    self.memory.runs.following(goal)
                });
                Some((following, bid, i))
            })
            .max()
            .map(|(_, _, i)| i)
    }
}
