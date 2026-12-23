//! An open agenda can carry damage and tags on access. Preparation, a
//! sacrifice and the post-run cleanup each have to fit in the same turn.
use super::economy::Income;
use super::*;
use trace7_rules::{
    Event,
    cards::{Condition, effects, preventable_damage},
};

#[derive(Default)]
struct Penalty {
    damage: i64,
    tags: i64,
}

impl Seat<'_> {
    fn faceup_cost(&self) -> Option<Penalty> {
        let mut cost = Penalty::default();
        for effect in effects(self.view.corp.active_identity?, Event::FaceupAgendaAccessed) {
            match effect {
                Effect::Damage(_, n) => cost.damage += i64::from(n),
                Effect::Tag(n) => cost.tags += i64::from(n),
                _ => (),
            }
        }
        (cost.tags > 0 || cost.damage > 0).then_some(cost)
    }

    /// A previously exposed facedown agenda is remembered separately in
    /// seen_id or memory. Only the faceup root can trigger this penalty.
    pub(super) fn faceup_damage(&self, site: &Server) -> i64 {
        if site
            .root
            .iter()
            .any(|p| p.id.is_some_and(|id| id.card().kind == Kind::Agenda))
        {
            self.faceup_cost().map_or(0, |cost| cost.damage)
        } else {
            0
        }
    }

    // If the opposing registration is private, leave room for one
    // successful-run response, subject to the printed threat threshold.
    fn post_steal_reserve(&self, points: i64, grip: i64) -> i64 {
        let threat = self.view.corp.points.max(self.view.runner.points + points);
        preventable_damage()
            .iter()
            .filter_map(|&id| {
                let d = definition(id)?;
                let (hit, payment) = d.timing.preventable_damage?;
                (d.requires.contains(&Condition::SuccessfulLastTurn)
                    && !d
                        .requires
                        .iter()
                        .any(|r| matches!(r,Condition::Threat(n) if threat<i64::from(*n)))
                    && self.opponent.is_none_or(|list| {
                        self.memory.knowledge.possible(Some(list), id.name()) > 0
                    })
                    && grip < hit as i64)
                    .then_some(i64::from(payment))
            })
            .max()
            .unwrap_or(0)
    }

    pub(super) fn prepare_faceup_access(&self) -> Option<usize> {
        let v = self.view;
        if v.active.is_corp() || v.phase != "action" || v.run.is_some() || self.clicks <= 0 {
            return None;
        }
        let penalty = self.faceup_cost()?;
        let options = &v.offers;
        let basic = |kind| {
            options
                .iter()
                .position(|a| a.kind == kind && !a.early_answer)
        };
        if v.runner.tags > 0 && penalty.tags > 0 {
            return basic("remove-tag").or_else(|| basic("credit"));
        }
        let hand = self.hand.len() as i64;
        for (i, a) in options
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == "run" && !a.early_answer)
        {
            let site = self.server(a.server.as_deref()?);
            if !site.ice.is_empty() {
                continue;
            }
            let Some(root) = site
                .root
                .iter()
                .filter_map(|p| p.id)
                .find(|p| p.card().kind == Kind::Agenda)
            else {
                continue;
            };
            let prize = crate::prizes::prize(root, true)? as i64;
            let wins = near_win(&v.runner, prize);
            let must_contest = wins || near_win(&v.corp, prize);
            let fee = cost(a);
            if hand < penalty.damage {
                return basic("draw");
            }
            if definition(root).is_some_and(|d| d.steal_trash.is_some())
                && !self
                    .rig()
                    .any(|p| p.id.is_some_and(|id| id.card().kind == Kind::Program))
            {
                if !wins || self.clicks < 2 {
                    continue;
                }
                return options
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.kind == "play" && !a.early_answer && !a.secondary)
                    .filter(|(_, a)| {
                        a.id.is_some_and(|id| {
                            id.card().kind == Kind::Program
                                && hand - 1 - self.install_core(id) >= penalty.damage
                        })
                    })
                    .filter(|(_, a)| a.click_cost < self.clicks && cost(a) + fee <= self.credits)
                    .min_by_key(|(_, a)| cost(a))
                    .map(|(slot, _)| slot);
            }
            if must_contest {
                return Some(i);
            }
            if penalty.tags == 0 {
                continue;
            }
            let spare = self.clicks - 1 - penalty.tags;
            let clear = fee + 2 * penalty.tags;
            if spare < 0 {
                return basic("draw").or_else(|| basic("credit"));
            }
            if spare > 0 && self.level == ARCHITECT {
                let reserve = clear + self.post_steal_reserve(prize, hand - penalty.damage);
                if self.credits < reserve {
                    let payout = options
                        .iter()
                        .enumerate()
                        .filter_map(|(slot, a)| Some((slot, Income::from_offer(a)?)))
                        .filter(|(_, p)| {
                            p.clicks <= spare
                                && p.credits - p.cost > p.clicks
                                && hand - 1 + p.draw >= penalty.damage
                        })
                        .max_by_key(|(_, p)| p.credits - p.cost);
                    if let Some((slot, p)) = payout
                        && self.credits + p.credits - p.cost >= reserve
                    {
                        return Some(slot);
                    }
                }
            }
            if self.credits < clear {
                return basic("credit");
            }
            return Some(i);
        }
        None
    }
}
