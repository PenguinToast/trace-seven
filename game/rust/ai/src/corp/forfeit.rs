//! Forfeit only to complete an affordable, profitable score. The tool
//! and its agenda have to reach the right remote before paying the cost.
use super::*;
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
    let contract = card.hosted.iter().any(|p| rules(p).is_some_and(free_rez));
    let final_draw=effects(id,Event::TurnStarted).any(|e|matches!(e,Effect::Take(n) if i64::from(n)>=card.counters.credit&&card.counters.credit>0))
        && effects(id,Event::Emptied).any(|e|matches!(e,Effect::TrashSelf));
    if contract || final_draw {
        i64::from(id.card().cost.unwrap_or_default())
    } else {
        0
    }
}
fn shield(card: &impl Visible) -> bool {
    rules(card).is_some_and(|d| d.modifiers.contains(&Modifier::SuppressSuccess))
}
fn lock(card: &impl Visible) -> bool {
    rules(card).is_some_and(|d| d.modifiers.contains(&Modifier::NoRunHere))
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
    fn sacrifice_line(&self, counters: i64) -> Option<usize> {
        let c = &self.view.corp;
        let sources = || {
            self.view
                .servers
                .iter()
                .flat_map(|s| s.root.iter().map(move |p| (p, Some(s))))
                .chain(self.hand.iter().map(|p| (p, None)))
        };
        let agenda_live = self.view.servers.iter().flat_map(|s| &s.root).any(agenda);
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
                    self.offer("rez", tool)
                } else {
                    self.offer("advance", target)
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
        best.map(|(_, i)| i)
    }

    fn play_at(&self, card: &Seen, site: &str) -> Option<usize> {
        self.view.offers.iter().position(|a| {
            a.kind == "play"
                && a.server.as_deref() == Some(site)
                && a.card.as_ref() == Some(&card.uid)
                && legal(a)
        })
    }

    fn refund_plan(&self) -> Option<usize> {
        let v = self.view;
        let cards = || v.servers.iter().flat_map(|s| s.root.iter().chain(&s.ice));
        if v.phase != "action" {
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
                    return self.offer("select", p);
                }
                return v.offers.iter().position(crate::choices::closes_selection);
            }
            return None;
        }
        let guarded = self
            .server("hq")
            .root
            .iter()
            .find(|p| !p.suppressed && shield(*p));
        let closed = v.servers.iter().filter(|s| remote(s)).find_map(|s| {
            s.root
                .iter()
                .find(|p| !p.suppressed && lock(*p))
                .map(|p| (s, p))
        });
        let locked_hq = self.hand.iter().find(|p| shield(*p));
        let remote_lock = self.hand.iter().find(|p| lock(*p));
        if guarded.is_none()
            && (closed.is_some() || remote_lock.is_some())
            && let Some(upgrade) = locked_hq
        {
            return self.play_at(upgrade, "hq");
        }
        if let Some(upgrade) = guarded {
            let fee = |p: &Seen| {
                if p.rezzed {
                    0
                } else {
                    printed(p).and_then(|p| p.cost).map_or(0, i64::from)
                }
            };
            if let Some((site, grid)) = closed {
                let reserve = fee(grid) + fee(upgrade);
                if let Some(target) = site.root.iter().find(agenda) {
                    if self.credits >= reserve + left(target) {
                        return self
                            .offer("rez", grid)
                            .or_else(|| self.offer("rez", upgrade));
                    }
                } else if let Some(target) = self
                    .hand
                    .iter()
                    .filter(agenda)
                    .find(|p| left(p) <= self.clicks + 2 && self.credits >= left(p) + reserve)
                {
                    return self.play_at(target, &site.id);
                }
            } else if let Some(grid) = remote_lock
                && self.credits >= fee(grid) + fee(upgrade)
            {
                return self.play_at(grid, "new");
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
        if cards().any(|p| !p.rezzed && valuable(p)) {
            return self.offer("play", op);
        }
        if self.clicks < 2 {
            return None;
        }
        v.offers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.kind == "play"
                    && legal(a)
                    && matches!(a.server.as_deref(), Some("hq" | "rd"))
                    && self.credits > cost(a)
            })
            .filter_map(|(i, a)| {
                let p = self
                    .hand
                    .iter()
                    .find(|p| Some(&p.uid) == a.card.as_ref() && valuable(p))?;
                Some((
                    i,
                    i64::from(printed(p)?.cost?)
                        - 10 * self.server(a.server.as_deref()?).ice.len() as i64,
                ))
            })
            .max_by_key(|(_, value)| *value)
            .map(|(i, _)| i)
    }

    pub(super) fn identity_plan(&self) -> Option<usize> {
        if self.level == APPRENTICE || !self.view.active.is_corp() || self.view.run.is_some() {
            return None;
        }
        let id = self.view.corp.identity?;
        let d = definition(id)?;
        if let Some(award) = d.forfeit_reward {
            if self.view.phase == "action" {
                let Effect::Corp(CorpEffect::Orders(Orders::PlaceAnywhere(n))) = award(1)? else {
                    return None;
                };
                if self.fast_score().is_some() {
                    return None;
                }
                return self.sacrifice_line(i64::from(n));
            }
            let pick = |p: &Seen| self.offer("select", p);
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
                    .flat_map(|s| &s.root)
                    .filter(|p| agenda(*p) && left(p) > 0)
                    .filter_map(|p| Some((pick(p)?, p)))
                    .max_by_key(|(_, p)| worth(p))
                    .map(|(i, _)| i);
            }
        } else if effects(id, Event::TurnStarted)
            .any(|e| matches!(e, Effect::Corp(CorpEffect::Orders(Orders::RefundRez))))
        {
            return self.refund_plan();
        }
        None
    }
}
