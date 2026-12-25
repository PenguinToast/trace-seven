//! The Runner can observe a scoring deadline without knowing the agenda.
//! Count each possible one-card answer once, reserving the agenda's own
//! slot for a score that still needs an install from HQ.
use super::*;

#[derive(Default)]
struct Tool {
    amount: i64,
    clicks: i64,
    cost: i64,
    income: i64,
    extra: i64,
    copies: Option<usize>,
}

pub(super) struct Budget<'a> {
    memory: &'a crate::knowledge::Knowledge,
    list: &'a List,
    pub(super) discount: i64,
    pub(super) alternatives: usize,
    install: bool,
    income: i64,
    clicks: i64,
    wages: crate::plans::window::Income,
    free: i64,
    placed: i64,
    refund: i64,
    unseen: usize,
    draws: usize,
    deck: bool,
    tools: Vec<Tool>,
    repeats: Vec<(i64, i64)>,
    local: Option<crate::corp::LocalPlacement>,
}

impl<'a> Budget<'a> {
    pub(super) fn remaining(&self, id: PrintId) -> usize {
        self.memory.unlocated(self.list, id).unwrap_or_default()
    }

    pub(super) fn new(seat: &'a Seat<'_>, site: &Server, list: &'a List, install: bool) -> Self {
        Self::without_source(seat, site, list, install, None)
    }

    fn without_source(
        seat: &'a Seat<'_>,
        site: &Server,
        list: &'a List,
        install: bool,
        removed: Option<&Seen>,
    ) -> Self {
        use trace7_rules::cards::{orders::Rule, selection::Destination};
        // A physical pile cannot supply counters to itself. An optional
        // sale may consume another root, but never a defending ice.
        let target = (!install)
            .then(|| {
                site.root
                    .iter()
                    .filter(|p| p.print().is_none_or(|id| id.card().kind == Kind::Agenda))
                    .max_by_key(|p| p.counters.advancement)
            })
            .flatten();
        let available = |p: &Seen| {
            !removed.is_some_and(|r| r.uid == p.uid) && !target.is_some_and(|t| t.uid == p.uid)
        };
        let mut counters = 0;
        let mut root = 0;
        let mut best = 0;
        for s in &seat.view.servers {
            for p in s.ice.iter().chain(&s.root).filter(|p| available(p)) {
                counters += p.counters.advancement;
                best = best.max(p.counters.advancement);
            }
            for p in s.root.iter().filter(|p| available(p)) {
                root = root.max(p.counters.advancement);
            }
        }
        let memory = &seat.memory.knowledge;
        let v = seat.view;
        let c = &v.corp;
        let hidden = c.hand_size.saturating_sub(memory.known_hq().count());
        let free = if install {
            0
        } else {
            c.active_identity
                .and_then(definition)
                .and_then(|d| d.start_advancement(seat.memory.runs.successful()))
                .map(i64::from)
                .unwrap_or(0)
        };
        let mut result = Self {
            memory,
            list,
            discount: 0,
            alternatives: 0,
            install,
            income: seat.start_income() - removed.map_or(0, |root| seat.root_income(root))
                + if install {
                    seat.first_install_income()
                } else {
                    0
                },
            free,
            placed: target.map_or(0, |p| p.counters.advancement),
            refund: seat.first_advance_income(),
            wages: seat.corp_withdrawals(removed),
            clicks: 3,
            unseen: (c.deck as usize
                + hidden
                + c.discard.iter().filter(|p| p.print().is_none()).count())
            .saturating_sub(memory.depths().iter().flatten().count()),
            draws: hidden + usize::from(c.deck > 0 && memory.top().is_none()),
            deck: c.deck > 0,
            tools: vec![Tool::default()],
            repeats: Vec::new(),
            local: if install {
                None
            } else {
                site.root
                    .iter()
                    .filter(|p| available(p))
                    .find_map(crate::corp::LocalPlacement::next_turn)
            },
        };
        let mut double_discount = false;
        for s in &v.servers {
            for p in s
                .root
                .iter()
                .filter(|p| p.rezzed && !p.suppressed && removed.is_none_or(|r| r.uid != p.uid))
            {
                double_discount |= crate::corp::first_double_discount(p, true);
                let discount = crate::corp::local_discount(p);
                if install {
                    result.discount = result.discount.max(discount);
                } else if s.id == site.id {
                    result.discount += discount;
                }
                if let Some(net) = rules(p).and_then(crate::income::stored_clicks) {
                    result.clicks += net;
                }
                if let Some(refund) = rules(p).and_then(|d| d.repeat_refund()) {
                    result
                        .repeats
                        .push((refund.threshold.into(), refund.clicks.into()));
                }
            }
        }
        for &id in list.keys() {
            let face = id.card();
            if matches!(face.kind, Kind::Asset | Kind::Upgrade) {
                result.alternatives += result.remaining(id);
            }
            if face.kind != Kind::Operation || face.has_subtype("terminal") {
                continue;
            }
            let Some(d) = definition(id) else { continue };
            if d.has_play_restrictions() {
                continue;
            }
            // The same distinct modes can pay for and advance a
            // score. Credit their shared receipt to just one play.
            let placement = crate::corp::placement_play(d);
            let amount = match d.order_rule {
                Some(Rule::Transfer {
                    ice_only: false,
                    amount_limit,
                    ..
                }) => amount_limit.map_or(counters, |(n, _)| best.min(i64::from(n))),
                // A local grid and a vacant room occupy different sites.
                // Do not credit the extra room as well as the discount.
                _ if crate::corp::protected_placement(d) => {
                    seat.protected_roots(removed, install && result.discount == 0) as i64
                }
                _ => placement
                    .as_ref()
                    .map(|p| p.amount)
                    .or_else(|| crate::corp::placement_count(d.play, !install))
                    .unwrap_or(0),
            };
            let income = match d.order_rule {
                Some(Rule::Target(p)) if p.remote_root => match p.destination {
                    Destination::AdvancementCredits { per, trash: true } => root * i64::from(per),
                    _ => 0,
                },
                _ => placement.map_or(0, |p| p.income),
            };
            let extra = seat.operation_clicks(d).unwrap_or_default();
            if amount == 0 && extra == 0 && income == 0 {
                continue;
            }
            let copies = if memory.held(id.name()) || memory.top() == Some(id) {
                None
            } else {
                let count = result.remaining(id);
                if count == 0 {
                    continue;
                }
                Some(count)
            };
            result.tools.push(Tool {
                amount,
                income,
                extra,
                copies,
                clicks: if double_discount && face.has_subtype("double") {
                    1
                } else {
                    play_clicks(id)
                },
                cost: i64::from(face.cost.unwrap_or(0)),
            });
        }
        result
    }

    pub(super) fn ready(&self, id: PrintId, requirement: i64, bank: i64) -> f64 {
        let need = (requirement - self.free).max(0);
        if need == 0 {
            return 1.;
        }
        if !self.deck {
            return 0.;
        }
        let cash = bank + self.income;
        if self
            .local
            .is_some_and(|q| q.finishes(need, self.clicks, cash))
        {
            return 1.;
        }
        let mut hits = 0;
        for tool in &self.tools {
            let left = (need - tool.amount).max(0);
            let base = self.clicks - i64::from(self.install) - tool.clicks;
            let turns = base + tool.extra;
            let mut earn = turns - left;
            for &(at, refund) in &self.repeats {
                if at <= left
                    && at <= turns
                    && at + tool.cost <= cash + self.wages.available(turns - at) + tool.income
                {
                    earn += refund;
                }
            }
            if earn < 0 || tool.cost > cash + self.wages.available(base.min(earn)) {
                continue;
            }
            // Pay the accelerator first. Placed counters earn no
            // advance income, and a rebate cannot fund its own action.
            let bank = cash + self.wages.available(earn) + tool.income - tool.cost;
            let from = self.placed + self.free + tool.amount;
            if !crate::corp::advances_fit(id, self.refund, bank, from, left) {
                continue;
            }
            let Some(n) = tool.copies else { return 1. };
            hits += n;
        }
        1. - (usize::from(self.install)..self.draws.min(self.unseen))
            .map(|i| (1. - hits as f64 / (self.unseen - i) as f64).max(0.))
            .product::<f64>()
    }
}

impl Seat<'_> {
    /// Compare the best next-turn score with and without this physical
    /// pile. Duplicates remain available and a spent ambush itself has
    /// no denial value when every relevant line still works.
    pub(crate) fn scoring_denial(&self, source: &Seen) -> f64 {
        if self.corp()
            || (source.counters.advancement == 0
                && self.root_income(source) == 0
                && source.counters.credit <= 1
                && !(source.rezzed
                    && !source.suppressed
                    && (crate::corp::first_double_discount(source, true)
                        || rules(source).is_some_and(|d| self.tempo_asset(d))))
                && crate::corp::LocalPlacement::next_turn(source).is_none())
        {
            return 0.;
        }
        let Some(list) = self.opponent else {
            return 0.;
        };
        let corp = &self.view.corp;
        let threat = |removed| {
            let mut high: f64 = 0.;
            let knowledge = &self.memory.knowledge;
            for site in &self.view.servers {
                let install = site.id == "hq";
                if !install && !site.id.starts_with("remote") {
                    continue;
                }
                let budget = Budget::without_source(self, site, list, install, removed);
                let grade = |id: PrintId, need: i64| {
                    if install && self.blocks_same_turn_score(&id) {
                        return 0.;
                    }
                    let points = i64::from(id.card().points.unwrap_or_default());
                    let premium = if near_win(corp, points) { 8. } else { 0. };
                    budget.ready(id, need, corp.credits) * (points as f64 + premium)
                };
                if install {
                    for id in knowledge.known_hq().chain(knowledge.top()) {
                        if id.card().kind == Kind::Agenda {
                            high = high
                                .max(grade(id, self.estimated_requirement(id, budget.discount)));
                        }
                    }
                }
                let shown = site.root.iter().find_map(|p| {
                    let id = p.print().or_else(|| knowledge.known_root(&p.uid))?;
                    (id.card().kind == Kind::Agenda).then_some((p, id))
                });
                if let Some((p, id)) = shown {
                    let need = p
                        .advancement
                        .unwrap_or_else(|| self.estimated_requirement(id, budget.discount));
                    high = high.max(grade(id, need - p.counters.advancement));
                    continue;
                }
                let blind = site
                    .root
                    .iter()
                    .filter(|p| p.print().is_none() && knowledge.known_root(&p.uid).is_none())
                    .map(|p| p.counters.advancement)
                    .max();
                if !install && blind.is_none() {
                    continue;
                }
                let mut total = 0;
                let mut score = 0.;
                for &id in list.keys() {
                    if id.card().kind != Kind::Agenda || !install && id.card().has_subtype("public")
                    {
                        continue;
                    }
                    let copies = budget.remaining(id);
                    let need =
                        self.estimated_requirement(id, budget.discount) - blind.unwrap_or_default();
                    total += copies;
                    score += copies as f64 * grade(id, need);
                }
                if total > 0 {
                    let chance = if install {
                        (total as f64 / budget.unseen.max(1) as f64).min(1.)
                    } else {
                        knowledge.remote(self.view, site, self.opponent).estimate
                    };
                    high = high.max(score * chance / total as f64);
                }
            }
            high
        };
        (threat(None) - threat(Some(source))).max(0.)
    }

    /// Chance that a blind central card is an agenda, and what portion
    /// of that mass can be scored before the Runner's next turn.
    pub(in crate::runner) fn fast_window(&self) -> (f64, ScoreWindow) {
        let Some(list) = self.opponent else {
            return Default::default();
        };
        let budget = Budget::new(self, self.server("hq"), list, true);
        let blind = self
            .view
            .servers
            .iter()
            .filter(|s| s.id.starts_with("remote") && s.root.iter().any(|p| p.print().is_none()))
            .count();
        let slots = budget.unseen + blind;
        let mut total = 0;
        let mut window = ScoreWindow::default();
        if slots == 0 {
            return Default::default();
        }
        for &id in list.keys().filter(|id| id.card().kind == Kind::Agenda) {
            let n = budget.remaining(id);
            if n == 0 {
                continue;
            }
            total += n;
            let card = id.card();
            // Still an access prize, even if installation locks the score.
            if self.blocks_same_turn_score(&id) {
                continue;
            }
            let need = self.estimated_requirement(id, budget.discount);
            let ready = budget.ready(id, need, self.view.corp.credits) * n as f64 / slots as f64;
            window.ready += ready;
            window.points += ready * f64::from(card.points.unwrap_or_default());
            if near_win(&self.view.corp, i64::from(card.points.unwrap_or_default())) {
                window.wins += ready;
            }
        }
        if total > slots {
            return Default::default();
        }
        (total as f64 / slots as f64, window)
    }

    /// Value denying an install-and-score through the Corp's next
    /// turn. No staged agenda is affected. Known draws and cards in
    /// HQ compete with the hidden sample for the same scoring clicks.
    pub(in crate::runner) fn lock_value(&self, d: &Definition) -> Option<i64> {
        if self.level != ARCHITECT || !d.modifiers.contains(&Modifier::BlockFastScore) {
            return None;
        }
        let list = self.opponent?;
        let budget = Budget::new(self, self.server("hq"), list, true);
        let (_, unknown) = self.fast_window();
        // The slots share hidden tools. Approximate at least one
        // feasible score, without adding the points of rival finishes.
        let probability = 1. - (1. - unknown.ready.clamp(0., 1.)).powi(budget.draws as i32);
        let mut prevented = if unknown.ready > 0. {
            probability * urgency(unknown.points, unknown.wins) / unknown.ready
        } else {
            0.
        };
        let memory = &self.memory.knowledge;
        for id in memory.known_hq().chain(memory.top()) {
            if id.card().kind != Kind::Agenda || self.blocks_same_turn_score(&id) {
                continue;
            }
            let need = self.estimated_requirement(id, budget.discount);
            let ready = budget.ready(id, need, self.view.corp.credits);
            let points = id.card().points.unwrap_or_default();
            let win = near_win(&self.view.corp, i64::from(points));
            prevented = prevented.max(ready * urgency(f64::from(points), f64::from(win)));
        }
        // Denial can buy a turn or force a purge. The agenda remains
        // live and a Corp with another scoring room may score anyway.
        Some(if prevented > 0. {
            (45. + 18. * prevented).min(155.).round() as i64
        } else {
            0
        })
    }
}

#[cfg(test)]
mod tests;
