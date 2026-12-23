//! Value a private R&D selection from the cards the Corp is entitled to
//! look at. Reordering uses the same forecast, with each previously
//! chosen card counting as the next draw.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects};

fn copy(id: PrintId, uid: String) -> Seen {
    Seen {
        id: Some(id),
        uid,
        ..Default::default()
    }
}

pub(super) fn recycler(d: &Definition) -> Option<usize> {
    d.abilities.iter().find_map(|a| match a.effects() {
        [Effect::Corp(CorpEffect::Recycle(n))] => Some(*n as usize),
        _ => None,
    })
}

impl Seat<'_> {
    /// A free draw can remove cover from a known winning access. Compare
    /// single access and the Runner's current multiaccess separately.
    pub(super) fn exposes_top(&self, draw: usize) -> bool {
        let known = self.memory.knowledge.depths();
        if known.len() <= draw {
            return false;
        }
        let points = |start: usize, width: usize| {
            known[start..]
                .iter()
                .take(width)
                .flatten()
                .filter_map(|&id| crate::prizes::prize(id, false))
                .sum::<usize>() as i64
        };
        let r = &self.view.runner;
        let width = self.installed_accesses("rd") as usize;
        if ![1, width]
            .into_iter()
            .any(|n| !near_win(r, points(0, n)) && near_win(r, points(draw, n)))
        {
            return false;
        }
        let guard = self.guard(self.server("rd"), self.credits);
        !guard.stop && guard.tax <= self.contest_bank(3) as f64
    }

    pub(super) fn optional_draw(&self) -> Option<bool> {
        let source = self.view.focus.as_ref()?.id?;
        let start = definition(source)?.ai.iter().find_map(|hint| match hint {
            Hint::OptionalStartDraw(n) => Some(i64::from(*n)),
            _ => None,
        });
        let mandatory = i64::from(start.is_some());
        let count = start.or_else(|| {
            effects(source, Event::Scored).find_map(|effect| match effect {
                Effect::OptionalDraw(n) => Some(i64::from(n)),
                _ => None,
            })
        })?;
        let c = &self.view.corp;
        let room = c.limit - c.hand_size as i64 - mandatory;
        if c.deck <= count + mandatory || (mandatory > 0 && room < count) {
            return Some(false);
        }
        // Leave a cover card above a known winning access. At turn start
        // compare after accounting for the mandatory draw as well.
        if self
            .memory
            .knowledge
            .prefix()
            .nth((count + mandatory) as usize)
            .and_then(|id| crate::prizes::prize(id, false))
            .is_some_and(|n| self.view.runner.points + n as i64 >= self.view.runner.goal)
        {
            return Some(false);
        }
        if (room < count || c.deck <= 5)
            && let Some(pool) = self.remaining_corp_deck()
        {
            let agendas = pool
                .iter()
                .filter(|(id, _)| id.card().kind == Kind::Agenda)
                .map(|(_, n)| i64::from(*n))
                .sum::<i64>();
            if c.deck <= count + 2
                || room < count
                    && (self.hand.iter().any(agenda) || self.clicks == 0)
                    && agendas * (3 + self.pressure_on_draw()) >= c.deck
            {
                return Some(false);
            }
        }
        Some(true)
    }
    fn pressure_on_draw(&self) -> i64 {
        let pressure = |name| {
            let seen = self.installed_accesses(name) > 1.;
            let listed =
                self.memory
                    .knowledge
                    .expected_extra_accesses(self.view, self.opponent, name)
                    > 0.;
            i64::from(seen) + i64::from(listed)
        };
        pressure("hq") - pressure("rd")
    }
    fn safe_for_discard(&self) -> bool {
        let mut agendas = 0;
        let mut hidden = 0;
        for c in self.view.corp.discard.iter().filter(agenda) {
            agendas += 1;
            hidden += usize::from(c.facedown_in_archives);
        }
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(rules)
            .any(|d| {
                recycler(d).is_some_and(|n| n > agendas)
                    || recycle::capacity(d).is_some_and(|n| usize::from(n) > hidden)
            })
            || self.guard(self.server("archives"), self.credits).stop
    }
    fn research_value(&self, p: &Seen, hand: &[Seen]) -> i64 {
        let Some(id) = p.id else {
            return 0;
        };
        let face = id.card();
        let held = hand.iter().any(|t| t.id == Some(id));
        let roots = || self.view.servers.iter().flat_map(|s| &s.root);
        let installed = roots().any(|t| t.id == Some(id));
        if face.unique && (held || installed) {
            return 0;
        }
        let count = hand.iter().filter(agenda).count();
        let target = roots().any(agenda);
        if agenda(p) {
            return if count > 0 || target {
                -left(p) - self.pressure_on_draw()
            } else {
                14 - left(p)
            };
        }
        let price = i64::from(face.cost.unwrap_or_default());
        if let Some(d) = rules(p) {
            if !held
                && !installed
                && d.ai
                    .iter()
                    .any(|h| matches!(h, Hint::FirstAgendaDamage { .. }))
            {
                return 12;
            }
            if recycle::capacity(d).is_some() {
                let fuel = count
                    + self
                        .view
                        .corp
                        .discard
                        .iter()
                        .filter(|t| t.facedown_in_archives && agenda(*t))
                        .count();
                return if !held && (target || count > 0) && fuel > usize::from(!target) {
                    10
                } else {
                    3
                };
            }
            if recycler(d).is_some() {
                return if count > 0 { 10 } else { 5 };
            }
            let payout = trace7_rules::cards::effects(id, trace7_rules::cards::Event::TurnStarted)
                .any(|e| matches!(e, Effect::Take(_)));
            if income(d) || payout || face.has_subtype("transaction") {
                return if self.credits < 5 && price <= self.credits {
                    13
                } else {
                    6
                };
            }
        }
        if face.kind == Kind::Ice {
            let need = !hand
                .iter()
                .any(|c| printed(c).is_some_and(|f| f.kind == Kind::Ice))
                && self
                    .view
                    .servers
                    .iter()
                    .any(|s| matches!(s.id.as_str(), "hq" | "rd") && s.ice.is_empty());
            return if need && price <= self.credits { 9 } else { 4 };
        }
        if held { 1 } else { 2 }
    }

    fn research_finish(&self, hand: &[Seen], trashed: Option<&Seen>) -> i64 {
        let candidate = Seat {
            hand,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        if candidate.funded_from_hand() {
            return 100;
        }
        let fuel = self
            .view
            .corp
            .discard
            .iter()
            .filter(|p| p.facedown_in_archives && agenda(*p))
            .count()
            + usize::from(trashed.is_some_and(agenda));
        let mut tools = Vec::new();
        for p in self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| !p.suppressed)
        {
            if let Some(cap) = rules(p).and_then(recycle::capacity) {
                tools.push((
                    usize::from(cap),
                    0,
                    if p.rezzed { 0 } else { defense::fee(p) },
                ));
            }
        }
        for p in hand {
            if let Some(cap) = rules(p).and_then(recycle::capacity) {
                tools.push((
                    usize::from(cap),
                    1,
                    i64::from(printed(p).and_then(|f| f.cost).unwrap_or_default()),
                ));
            }
        }
        let agendas = hand.iter().filter(agenda).count();
        let installed = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(agenda)
            .map(|p| (p, false));
        let held = hand.iter().filter(agenda).map(|p| (p, true));
        let points = installed
            .chain(held)
            .filter_map(|(p, install)| {
                if install && self.blocks_same_turn_score(p) {
                    return None;
                }
                let need = left(p);
                let clicks = self.clicks - i64::from(install);
                let available = fuel + agendas - usize::from(install);
                let ready = need <= clicks.min(self.credits)
                    || tools.iter().any(|&(cap, actions, cost)| {
                        let left = (need - cap.min(available) as i64).max(0);
                        left + actions <= clicks && left + cost <= self.credits
                    });
                if ready {
                    Some(i64::from(p.id?.card().points?))
                } else {
                    None
                }
            })
            .max()
            .unwrap_or_default();
        if near_win(&self.view.corp, points) {
            100
        } else {
            10 * points
        }
    }

    fn placement_from_top(&self) -> bool {
        use trace7_rules::cards::{CorpEffect, Orders, Origin};
        self.view.corp.identity_counters.power > 0
            && self
                .view
                .corp
                .active_identity
                .and_then(definition)
                .is_some_and(|d| {
                    d.abilities.iter().flat_map(|a| a.effects()).any(|e| {
                        matches!(
                            e,
                            Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Top(_))))
                        )
                    })
                })
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| score::local_placement(p, self.view.corp.installed_hq).is_some())
    }

    /// A known agenda can skip HQ. That matters for local advancement
    /// whose size depends on where the agenda was installed from.
    pub(super) fn place_known_agenda(&self) -> Option<usize> {
        if self.level != ARCHITECT || !self.placement_from_top() {
            return None;
        }
        let prize = self.memory.knowledge.top()?.card();
        if prize.kind != Kind::Agenda
            || prize.points?
                <= self
                    .hand
                    .iter()
                    .filter_map(|p| p.id?.card().points)
                    .max()
                    .unwrap_or_default()
        {
            return None;
        }
        let action = self.view.offers.iter().position(|a| {
            a.kind == "ability" && a.id == self.view.corp.active_identity && legal(a)
        })?;
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| {
                let Some((cost, counters)) = score::local_placement(p, self.view.corp.installed_hq)
                else {
                    return false;
                };
                let left = (i64::from(prize.advancement.unwrap_or(0)) - counters).max(0);
                let rez = if p.rezzed { 0 } else { defense::fee(p) };
                left + 2 <= self.clicks && left + cost + rez <= self.credits
            })
            .then_some(action)
    }

    pub(super) fn research_choice(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        let focus = self.view.focus.as_ref().and_then(rules);
        let start = focus.is_some_and(|d| {
            d.ai.iter().any(|h| matches!(h, Hint::OptionalStartDraw(_))) && d.order_rule.is_some()
        });
        if start
            && let Some(yes) = a.answer
            && self.view.active.is_corp()
        {
            let prefix = self.memory.knowledge.prefix().take(3).collect::<Vec<_>>();
            if let [_, second, third] = prefix.as_slice()
                && third.card().kind == Kind::Agenda
                && second.card().kind != Kind::Agenda
                && !self.guard(self.server("rd"), self.credits).stop
            {
                return Some(if yes { 0 } else { 120 });
            }
        }
        let position = a.deck_position?;
        let p = copy(a.id?, format!("look:{position}"));
        let mut hand = self
            .hand
            .iter()
            .filter_map(|p| Some(copy(p.id?, p.uid.clone())))
            .collect::<Vec<_>>();
        match a.pick_purpose {
            Some("trash")
                if focus.is_some_and(|d| {
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::OptionalStartFilter { .. }))
                }) =>
            {
                hand.extend(self.view.offers.iter().filter_map(|t| {
                    let pos = t.deck_position?;
                    if pos == position {
                        return None;
                    }
                    Some(copy(t.id?, format!("look:{pos}")))
                }));
                let risk = if agenda(&p) && !self.safe_for_discard() {
                    60 + crate::prizes::prize(a.id?, true).unwrap_or(0) as i64
                } else {
                    0
                };
                Some(self.research_finish(&hand, Some(&p)) - risk - self.research_value(&p, &hand))
            }
            Some("order") => {
                // Leave the highest-value affordable scoring target beneath
                // the optional and mandatory draws for an install from R&D.
                if start && self.view.active.is_corp() && self.placement_from_top() {
                    let face = a.id?.card();
                    let hints = rules(a).map_or(&[][..], |d| d.ai);
                    return Some(
                        if hints.iter().any(|h| matches!(h, Hint::DrawForAgenda(_))) {
                            1
                        } else if hints
                            .iter()
                            .any(|h| matches!(h, Hint::OutsideHqBonus { .. }))
                        {
                            2
                        } else {
                            7 - i64::from(face.points.unwrap_or_default())
                        },
                    );
                }
                let prior = self.memory.knowledge.ordering_prefix();
                hand.extend(
                    prior
                        .iter()
                        .enumerate()
                        .map(|(i, &id)| copy(id, format!("prior:{i}"))),
                );
                if !start || !self.view.active.is_corp() {
                    return Some(if agenda(&p) {
                        -20 - crate::prizes::prize(a.id?, false).unwrap_or_default() as i64
                    } else {
                        self.research_value(&p, &hand)
                    });
                }
                let pull = prior.is_empty()
                    && agenda(&p)
                    && !self.guard(self.server("rd"), self.credits).stop
                    && (self
                        .view
                        .offers
                        .iter()
                        .filter(|a| a.deck_position.is_some() && agenda(*a))
                        .count()
                        > 1
                        || self.pressure_on_draw() < 0
                        || self.guard(self.server("hq"), self.credits).stop);
                let rating = if pull {
                    19 - left(&p)
                } else {
                    self.research_value(&p, &hand)
                };
                hand.push(p);
                Some(rating + self.research_finish(&hand, None))
            }
            _ => None,
        }
    }
}
