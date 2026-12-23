//! Paid interactions exposed during runs. Eligibility and ordering are
//! calculated before rendering, including choices granted by another card.
use super::ActionTerms;

pub struct PumpTerms {
    pub secondary: bool,
    pub grip: Option<Box<super::GripPump>>,
}
use crate::{
    Action, Game, Piece, Uid, definition,
    run::{self, Choice, Grant, Window},
};
use serde::Serialize;
use trace7_cards::{
    Modifier,
    ability::PumpOffer,
    ice::{BreakPayment, InterfaceCost},
};

#[derive(Debug, Serialize)]
pub struct BreakTerms {
    pub ice: Option<Uid>,
    pub eligible: Vec<usize>,
    pub printed: Vec<usize>,
    pub limit: usize,
    pub max: usize,
    pub(super) pump: Option<(i16, i16, i16, u8)>,
}

impl Game {
    pub fn break_terms(&self, r: &run::Run, source: Uid, max: usize) -> BreakTerms {
        let limits = self.break_limits(source);
        let mut eligible = Vec::new();
        let mut printed = Vec::new();
        for (i, s) in r.subs.iter().enumerate() {
            if limits.eligible(s) {
                eligible.push(i);
                if !s.granted && limits.printed != usize::MAX {
                    printed.push(i)
                }
            }
        }
        BreakTerms {
            ice: r.ice,
            max: max.min(eligible.len()).min(limits.total),
            eligible,
            printed,
            limit: limits.printed,
            pump: None,
        }
    }

    pub fn pump_can_help(&self, p: &Piece) -> bool {
        self.run
            .as_ref()
            .filter(|r| r.phase == Window::EncounterIce)
            .and_then(|r| r.ice)
            .and_then(|uid| self.piece(uid))
            .is_some_and(|ice| {
                (!definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::PumpWithHostedCopy)
                }) || self
                    .requirement_met(p, trace7_cards::ability::Requirement::FaceupHostedCopy))
                    && run::strength(self, p.uid) < run::strength(self, ice.uid)
                    && self.breaker_restriction(p).is_none()
                    && self.break_limits(p.uid).total > 0
                    && self
                        .preferred_break(p)
                        .or_else(|| run::breaker(self, p.id))
                        .is_some_and(|b| {
                            b.class.subtype().is_none_or(|t| self.ice_has_type(ice, t))
                        })
            })
    }

    pub fn pump_secondary(&self, p: &Piece) -> bool {
        !self.pump_can_help(p) && !run::combined_movement(self)
    }

    pub fn weaken_secondary(&self) -> bool {
        self.run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| run::strength(self, uid))
            .is_none_or(|s| s <= 0)
    }

    pub fn ability_pump_terms(&self, p: &Piece, pump: PumpOffer) -> PumpTerms {
        PumpTerms {
            secondary: self.ability_pump_secondary(p, pump),
            grip: match pump {
                PumpOffer::Grip(amount) => Some(super::GripPump::new(self, p, amount)),
                _ => None,
            },
        }
    }

    fn ability_pump_secondary(&self, p: &Piece, pump: PumpOffer) -> bool {
        let active = self
            .run
            .as_ref()
            .filter(|r| r.phase == Window::EncounterIce);
        if active.is_none() && matches!(pump, PumpOffer::Stored) {
            return false;
        }
        if matches!(pump, PumpOffer::Grip(_)) {
            // This is the actor's private menu. Never use the grip to infer
            // whether the opponent has passed or has a paid ability.
            if self
                .runner
                .hand
                .iter()
                .any(|c| self.matches_trigger(c, crate::Event::GripOrDeckTrash))
            {
                return false;
            }
            if active.and_then(|r| r.ice).is_some()
                && let Some(b) = run::breaker(self, p.id)
                && let BreakPayment::Virus(n) = b.payment
                && self.viruses(p) < i16::from(n)
            {
                return true;
            }
        }
        self.pump_secondary(p)
    }

    pub fn simple_granted_pump(&self, p: &Piece) -> bool {
        definition(p.id).is_some_and(|d| {
            d.breaker.is_some_and(|b| {
                b.pump.counter().is_none() && b.pump != trace7_cards::Pump::Fixed(0)
            }) && !d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::ManualPump(_)
                        | Modifier::BoostAndBreak { .. }
                        | Modifier::MixedStealthPump { .. }
                        | Modifier::StealthPump(_)
                )
            })
        })
    }

    fn pump_terms(&self, uid: Uid, cost: i16, amount: i16, t: &mut ActionTerms) {
        let Some(p) = self.piece(uid) else { return };
        t.activation = true;
        t.credits = Some(cost);
        t.secondary = self.pump_secondary(p);
        if let Some(terms) = self.manual_interface(uid, true) {
            t.credits = Some(self.interface_fee(terms, true));
            return;
        }
        let Some(d) = definition(p.id) else { return };
        for m in d.modifiers {
            match m {
                Modifier::BoostAndBreak { fixed } => {
                    t.credits = Some(
                        fixed
                            .unwrap_or_default()
                            .0
                            .max(1)
                            .saturating_add(self.run_breaker_tax()),
                    );
                    if self
                        .combined_break_target(uid)
                        .is_some_and(|(_, _, gap)| gap <= 0)
                    {
                        t.secondary = false;
                    }
                    return;
                }
                Modifier::MixedStealthPump { .. } => {
                    t.credits = Some(cost.max(1));
                    return;
                }
                _ => {}
            }
        }
        if amount < 0 {
            t.secondary = self.weaken_secondary();
            return;
        }
        if d.breaker.is_some_and(|b| b.pump.counter().is_some()) {
            t.credits = None;
        }
        if self.pump_can_help(p)
            && run::stealth_cost(self, &Action::Encounter(Choice::Pump { uid, cost, amount }))
                .is_none()
            && let Some(r) = &self.run
            && let Some(plan) = run::break_plan(self, uid)
        {
            let mut terms = self.break_terms(r, uid, plan.max);
            terms.pump = Some((plan.times, plan.boost, plan.price, plan.per));
            t.breaks = Some(terms);
        }
    }

    pub fn break_activation(
        &self,
        r: &run::Run,
        uid: Uid,
        per: u8,
        cost: i16,
        clicks: u8,
    ) -> (usize, bool) {
        let live = r.subs.iter().filter(|s| !s.broken && !s.fired).count();
        let affordable = if let Some(times) = self.runner.clicks.checked_div(clicks) {
            usize::from(times)
        } else if cost > 0 {
            (crate::pay::ability(self, uid) / cost) as usize
        } else {
            live
        };
        let max = if per == u8::MAX {
            usize::MAX
        } else {
            affordable.saturating_mul(usize::from(per))
        };
        (
            max.min(live).min(self.break_limits(uid).total),
            r.ice != Some(uid) && live == 1,
        )
    }

    pub(super) fn encounter_terms(&self, c: Choice, t: &mut ActionTerms) {
        use Choice::*;
        match c {
            Pump { uid, cost, amount } => self.pump_terms(uid, cost, amount, t),
            Granted { uid, from, grant } => {
                let (Some(host), Some(source)) = (self.piece(uid), self.piece(from)) else {
                    return;
                };
                match grant {
                    Grant::Ability(index) => {
                        if let Some(a) = run::granted::ability(self, uid, from, index) {
                            self.activation_terms(host, a, t);
                        }
                    }
                    Grant::Boost { cost, amount } => {
                        if self.simple_granted_pump(source) {
                            t.activation = true;
                            t.credits = Some(cost);
                        } else {
                            self.pump_terms(from, cost, amount, t);
                        }
                    }
                    Grant::Interface => self.encounter_terms(Interface(from), t),
                    Grant::Break { cost, count } => {
                        t.activation = true;
                        t.credits = Some(cost);
                        if let Some(r) = &self.run {
                            t.breaks = Some(self.break_terms(r, uid, usize::from(count)));
                        }
                    }
                    Grant::PerRow { cost, count, index } => self.encounter_terms(
                        PerRow {
                            uid,
                            index,
                            cost,
                            count,
                        },
                        t,
                    ),
                }
            }
            Break { uid, cost, .. } | Alternate { uid, cost } => {
                let (Some(r), Some(p)) = (&self.run, self.piece(uid)) else {
                    return;
                };
                t.activation = true;
                t.credits = Some(cost);
                let per = if let Break { count, .. } = c {
                    count
                } else {
                    1
                };
                let (mut max, secondary) = self.break_activation(r, uid, per, cost, 0);
                if definition(p.id)
                    .and_then(|d| d.breaker)
                    .is_some_and(|b| b.payment != BreakPayment::Credits)
                    && let Some(plan) = run::break_plan(self, uid)
                {
                    max = plan.max;
                    t.credits = Some(plan.price);
                } else {
                    t.secondary = secondary && matches!(c, Break { .. });
                }
                if matches!(c, Alternate { .. }) || self.preferred_break(p).is_none() {
                    t.breaks = Some(self.break_terms(r, uid, max));
                }
            }
            PerRow {
                uid, cost, count, ..
            } => {
                t.activation = true;
                t.credits = Some(cost);
                if let Some(r) = &self.run {
                    t.breaks = Some(self.break_terms(r, uid, usize::from(count)));
                }
            }
            Interface(uid) => {
                if let Some(terms) = self.manual_interface(uid, false) {
                    t.activation = true;
                    t.credits = Some(self.interface_fee(terms, false));
                    if let Some(r) = &self.run
                        && matches!(terms.cost, InterfaceCost::TrashGrip(_))
                    {
                        t.breaks = Some(self.break_terms(r, uid, usize::from(terms.amount)));
                    }
                }
            }
            GripBreak => {
                t.activation = true;
                if let Some(r) = &self.run
                    && let Some(uid) = r.ice
                {
                    t.breaks = Some(self.break_terms(r, uid, 1));
                }
            }
            KeepSub { .. } => t.activation = true,
            FullBreak { cost, .. } | CreditBreak(cost) => t.credits = Some(cost),
            ClickBreak(n) => t.clicks = Some(n),
            _ => {}
        }
    }
}
