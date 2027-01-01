//! Forfeit only to complete an affordable, profitable score. The tool
//! and its agenda have to reach the right remote before paying the cost.
use super::*;
use crate::plans::Value;
use trace7_rules::cards::{CorpEffect, Event, Orders, condition::Host, effects, rez::Cost};

fn worth(card: &Seen) -> i64 {
    card.score_points
        .or_else(|| printed(card).and_then(|c| c.points))
        .map_or(1, i64::from)
}
fn free_rez(d: &Definition) -> bool {
    d.play.iter().any(|e| {
        matches!(
            e,
            Effect::Corp(CorpEffect::Attach(Host::RezFree { bioroid: false }))
        )
    })
}
fn reclaim(card: &Seen) -> i64 {
    let Some(id) = card.id else { return 0 };
    if !card.rezzed || card.suppressed {
        return 0;
    }
    let contract = card
        .operation_conditions()
        .any(|p| rules(p).is_some_and(free_rez));
    let final_draw = card.counters.credit > 0 && crate::income::empties_by_start(card, 1);
    if contract || final_draw {
        i64::from(id.card().cost.unwrap_or_default())
    } else {
        0
    }
}
fn advance_bonus(card: &Seen) -> i64 {
    if card.used.iter().any(|u| *u) {
        return 0;
    }
    card.id
        .and_then(|id| {
            effects(id, Event::FirstAdvanceHere).find_map(|e| match e {
                Effect::AdvanceSubject(n) => Some(i64::from(n)),
                _ => None,
            })
        })
        .unwrap_or_default()
}

impl Seat<'_> {
    fn sacrifice_line(&self, counters: i64) -> Option<(usize, Value)> {
        let c = &self.view.corp;
        let sources = || {
            self.view
                .servers
                .iter()
                .flat_map(|s| s.root_contents().map(move |p| (p, Some(s))))
                .chain(self.hand.iter().map(|p| (p, None)))
        };
        let agenda_live = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .any(agenda);
        let mut best = None;
        for (tool, location) in sources() {
            let Some(face) = printed(tool) else { continue };
            if !matches!(face.kind, Kind::Asset | Kind::Upgrade)
                || tool.suppressed
                || !rules(tool)
                    .and_then(|d| d.rez_cost)
                    .is_some_and(Cost::requires_forfeit)
            {
                continue;
            }
            let bonus = advance_bonus(tool);
            let price = if tool.rezzed {
                0
            } else {
                i64::from(face.cost.unwrap_or_default())
            };
            if !tool.rezzed && !c.forfeitable_agendas().any(|p| worth(p) == 1) {
                continue;
            }
            for (target, room) in
                sources().filter(|(p, site)| agenda(p) && (site.is_some() || !agenda_live))
            {
                if left(target) == 0
                    || room.is_none() && self.blocks_same_turn_score(target)
                    || target.cannot_score
                {
                    continue;
                }
                if !tool.rezzed && worth(target) <= 1 {
                    continue;
                }
                let compatible = match (location, room) {
                    (Some(site), Some(room)) => site.id == room.id,
                    _ => true,
                };
                if location.is_some() && room.is_some() && (face.kind == Kind::Asset) == compatible
                {
                    continue;
                }
                let steps = (left(target) - if tool.rezzed { 0 } else { counters }).max(0);
                let saved = (steps - 1).max(0).min(bonus);
                let paid = steps - saved;
                if self.clicks < paid + i64::from(room.is_none()) + i64::from(location.is_none())
                    || self.credits < price + paid
                {
                    continue;
                }
                if tool.rezzed && saved == 0 {
                    continue;
                }
                let action = if location.is_none() {
                    let destination = if face.kind == Kind::Asset {
                        "new"
                    } else {
                        room.map_or("new", |s| s.id.as_str())
                    };
                    self.play_at(tool, destination)
                } else if room.is_none() {
                    let destination = if face.kind == Kind::Asset {
                        "new"
                    } else {
                        location?.id.as_str()
                    };
                    self.play_at(target, destination)
                } else if !tool.rezzed {
                    self.offer(OfferKind::Rez, tool)
                } else {
                    self.offer(OfferKind::Advance, target)
                };
                if let Some(i) = action {
                    let net = worth(target) - i64::from(!tool.rezzed);
                    let quality = (near_win(c, net), net, saved);
                    if best.is_none_or(|(old, _)| quality > old) {
                        best = Some((quality, i));
                    }
                }
            }
        }
        best.map(|((_, net, saved), i)| (i, Value::new(net as f64).contest(0.004 * saved as f64)))
    }

    fn play_at(&self, card: &Seen, site: &str) -> Option<usize> {
        self.view.offers.iter().position(|a| {
            a.kind == OfferKind::Play
                && a.server.as_deref() == Some(site)
                && a.card.as_ref() == Some(&card.uid)
                && legal(a)
        })
    }

    fn refund_choice(&self) -> Option<usize> {
        let v = self.view;
        let cards = || {
            v.servers
                .iter()
                .flat_map(|s| s.root_contents().chain(&s.ice))
        };
        let reclaimable = cards()
            .filter(|c| reclaim(c) > 0)
            .max_by_key(|c| reclaim(c));
        if let Some(i) = v
            .offers
            .iter()
            .position(|a| a.trigger && a.id == v.corp.identity)
            && reclaimable.is_some()
        {
            return Some(i);
        }
        if v.focus.as_ref().is_some_and(|f| f.id == v.corp.identity) {
            if let Some(p) = reclaimable {
                return self.offer(OfferKind::Select, p);
            }
            return v.offers.iter().position(crate::choices::closes_selection);
        }
        None
    }

    fn refund_line(&self) -> Option<(usize, Value)> {
        let v = self.view;
        let cards = || {
            v.servers
                .iter()
                .flat_map(|s| s.root_contents().chain(&s.ice))
        };
        let guarded = self
            .server("hq")
            .root_contents()
            .find(|p| !p.suppressed && crate::tolls::suppresses_success(*p));
        let closed = v.servers.iter().filter(|s| remote(s)).find_map(|s| {
            s.root_contents()
                .find(|p| !p.suppressed && crate::tolls::locks_until_hq(*p))
                .map(|p| (s, p))
        });
        let locked_hq = self
            .hand
            .iter()
            .find(|p| crate::tolls::suppresses_success(*p));
        let remote_lock = self.hand.iter().find(|p| crate::tolls::locks_until_hq(*p));
        if let (Some(upgrade), Some(grid)) = (
            guarded.or(locked_hq),
            closed.map(|(_, p)| p).or(remote_lock),
        ) {
            let fee = |p: &Seen| {
                if p.rezzed {
                    0
                } else {
                    printed(p).and_then(|p| p.cost).map_or(0, i64::from)
                }
            };
            let reserve = fee(grid) + fee(upgrade);
            let staged = closed.and_then(|(site, _)| site.root_contents().find(agenda));
            let setup = i64::from(guarded.is_none())
                + i64::from(closed.is_none())
                + i64::from(staged.is_none());
            let target = staged
                .into_iter()
                .chain(self.hand.iter().filter(agenda).filter(|_| staged.is_none()))
                .filter(|p| left(p) + setup <= self.clicks + 3 && reserve + left(p) <= self.credits)
                .max_by_key(|p| (worth(p), -left(p)));
            if let Some(target) = target {
                let first = if guarded.is_none() {
                    self.play_at(upgrade, "hq")
                } else if let Some((site, grid)) = closed {
                    if staged.is_none() {
                        self.play_at(target, &site.id)
                    } else {
                        self.offer(OfferKind::Rez, grid)
                            .or_else(|| self.offer(OfferKind::Rez, upgrade))
                    }
                } else {
                    self.play_at(grid, "new")
                };
                // The Runner can still breach HQ and trash its shield.
                // Value one protected score over two turns, never a finish.
                if let Some(i) = first {
                    return Some((i, Value::new(worth(target) as f64 / 2.)));
                }
            }
        }
        if cards().any(agenda) {
            return None;
        }
        let op = self.hand.iter().find(|p| rules(*p).is_some_and(free_rez))?;
        let valuable = |p: &Seen| {
            printed(p)
                .is_some_and(|f| f.kind == Kind::Ice && f.cost.is_some_and(|price| price >= 6))
        };
        // The refund arrives next turn only if the ice survives. Price
        // the net cash after both purchases, below a point scored now.
        let income = |net: i64| Value::new((net as f64 / 12.).clamp(0., 0.95));
        if let Some(refund) = cards()
            .filter(|p| !p.rezzed && valuable(p))
            .filter_map(|p| printed(p)?.cost)
            .max()
        {
            let i = self.offer(OfferKind::Play, op)?;
            return Some((i, income(i64::from(refund) - cost(&v.offers[i]))));
        }
        if self.clicks < 2 {
            return None;
        }
        let operation = i64::from(printed(op)?.cost?);
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == OfferKind::Play
                    && legal(a)
                    && matches!(a.server.as_deref(), Some("hq" | "rd"))
                    && self.credits >= cost(a) + operation
            })
            .filter_map(|(i, a)| {
                let p = self
                    .hand
                    .iter()
                    .find(|p| Some(&p.uid) == a.card.as_ref() && valuable(p))?;
                let net = i64::from(printed(p)?.cost?) - cost(a) - operation;
                Some((i, net, self.server(a.server.as_deref()?).ice.len()))
            })
            .max_by_key(|(_, net, layers)| (*net, std::cmp::Reverse(*layers)))
            .map(|(i, net, _)| (i, income(net)))
    }

    pub(super) fn identity_line(&self) -> Option<(usize, Value)> {
        if self.level == APPRENTICE
            || !self.view.active.is_corp()
            || self.view.run.is_some()
            || self.view.phase != "action"
        {
            return None;
        }
        let id = self.view.corp.active_identity?;
        if let Some(award) = definition(id)?.forfeit_reward {
            let Effect::Corp(CorpEffect::Orders(Orders::PlaceAnywhere(n))) = award(1)? else {
                return None;
            };
            if !self.compare_corp_plans() && self.fast_score().is_some() {
                return None;
            }
            self.sacrifice_line(i64::from(n))
        } else if effects(id, Event::TurnStarted)
            .any(|e| matches!(e, Effect::Corp(CorpEffect::Orders(Orders::RefundRez))))
        {
            self.refund_line()
        } else {
            None
        }
    }

    pub(super) fn identity_plan(&self) -> Option<usize> {
        if self.view.phase == "action" {
            return self.identity_line().map(|(i, _)| i);
        }
        if self.level == APPRENTICE || !self.view.active.is_corp() || self.view.run.is_some() {
            return None;
        }
        let id = self.view.corp.identity?;
        if definition(id)?.forfeit_reward.is_some() {
            let pick = |p: &Seen| self.offer(OfferKind::Select, p);
            if let Some((i, _)) = self
                .view
                .corp
                .scored
                .iter()
                .filter_map(|p| Some((pick(p)?, p)))
                .min_by_key(|(_, p)| 3 * worth(p) + p.counters.agenda.min(2))
            {
                return Some(i);
            }
            if self.view.focus.as_ref().is_some_and(|p| p.id == Some(id)) {
                return self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.root_contents())
                    .filter(|p| agenda(*p) && left(p) > 0)
                    .filter_map(|p| Some((pick(p)?, p)))
                    .max_by_key(|(_, p)| worth(p))
                    .map(|(i, _)| i);
            }
        } else if effects(id, Event::TurnStarted)
            .any(|e| matches!(e, Effect::Corp(CorpEffect::Orders(Orders::RefundRez))))
        {
            return self.refund_choice();
        }
        None
    }
}
