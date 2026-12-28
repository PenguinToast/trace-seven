//! Paid interactions exposed during runs. Eligibility and ordering are
//! calculated before rendering, including choices granted by another card.
use super::{ActionTerms, ActivationCost, CardPayment, DynamicAbility, Priority};

pub struct PumpTerms {
    pub priority: Priority,
    pub grip: Option<Box<super::GripPump>>,
}
use crate::{
    Action, Game, Piece, Uid, definition,
    run::{self, Choice, Grant, Window},
};
use serde::Serialize;
use trace7_cards::{
    Modifier,
    ability::{AdditionalCost, Encounter, PumpOffer},
    ice::{BreakLimit, BreakPayment, InterfaceCost},
};

/// The cost of a single activation and how many eligible rows it can cover.
/// This is distinct from the affordable maximum across repeated uses.
#[derive(Clone, Copy, Default, Debug, Serialize, PartialEq, Eq, serde::Deserialize)]
pub struct BreakRate {
    pub per: BreakLimit,
    pub credits: i16,
    pub clicks: u8,
    pub payment: BreakPayment,
    pub fixed_batch: bool,
    pub exact: bool,
    pub ability: Option<trace7_cards::Cost>,
    pub grip: u8,
    /// The signed action already binds the ability, including its grant.
    #[serde(skip)]
    pub additional: Option<AdditionalCost>,
}

impl BreakRate {
    /// The amount is fixed even when the payer is chosen at activation.
    pub fn any_installed_counter(self) -> bool {
        self.ability == Some(trace7_cards::Cost::AnyInstalledVirus)
    }

    /// Earlier recordings omitted the counter on a variable break or
    /// when its donor was still to be chosen.
    pub fn omitted_counter(self) -> bool {
        matches!(self.additional, Some(AdditionalCost::Power { .. }))
            || self.any_installed_counter()
    }

    /// The effective amount for ONE activation. Capacity and repetition
    /// belong to the break instruction, not to the payment itself.
    pub fn activation_cost(self) -> ActivationCost {
        let printed = self
            .ability
            .or_else(|| self.additional.map(AdditionalCost::minimum))
            .unwrap_or_else(|| self.payment.cost());
        let mut cost = ActivationCost::printed(printed);
        cost.credits = Some(self.credits);
        if self.clicks > 0 {
            cost.clicks = Some(self.clicks);
        }
        if self.grip > 0 {
            cost.card = Some(CardPayment::TrashGrip(usize::from(self.grip)));
        } else if self.additional == Some(AdditionalCost::FlipHostedCopy) {
            cost.card = Some(CardPayment::FlipHostedCopy);
        }
        cost
    }

    pub fn capacity(self, rows: usize) -> usize {
        self.per.capacity(rows)
    }
}

/// Rules and seat observations use the same limits, row selection and cost
/// calculation. Only the type of the identities changes at the seat boundary.
pub type BreakTerms = BreakQuote<Uid, Option<Uid>, run::RowId>;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BreakQuote<Source, Ice, Row> {
    pub counter_pump: Option<&'static str>,
    pub source: Source,
    pub rate: BreakRate,
    // The indexes only refer to this menu. Authorized rows also bind to
    // encounter-specific identities, including duplicates and granted rows.
    pub rows: Vec<Row>,
    pub full: bool,
    pub ice: Ice,
    pub eligible: Vec<usize>,
    pub printed: Vec<usize>,
    pub limit: usize,
    pub max: usize,
    pub pump: Option<(i16, i16, i16, BreakLimit)>,
}

/// Total debit for a particular set of rows, including the one-time pump.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct BreakCost {
    pub credits: i16,
    pub clicks: usize,
    pub counter_boost: Option<(&'static str, usize)>,
    pub break_counter: Option<(&'static str, usize)>,
    #[serde(skip)]
    pub card: Option<CardPayment>,
}

/// A full shortcut commits to all currently live rows and its first
/// activation. Each subsequent cost is still paid through normal play.
#[derive(Debug, Serialize)]
pub struct FullBreakTerms {
    pub source: Uid,
    pub ice: Uid,
    pub rows: Vec<run::RowId>,
    pub cost: BreakCost,
    pub(crate) activation: Action,
    pub(crate) pump: Option<(i16, i16, i16, BreakLimit)>,
}

impl FullBreakTerms {
    /// A full break is a shortcut for a particular legal activation. Consumers
    /// can distinguish an alias from another ability with the same price.
    pub fn activation(&self) -> &Action {
        &self.activation
    }
}

impl<Source, Ice, Row> BreakQuote<Source, Ice, Row> {
    pub fn cost(&self, rows: &[usize]) -> Option<BreakCost> {
        if !self.accepts(rows) || self.rate.per == BreakLimit::Fixed(0) {
            return None;
        }
        let activations = rows.len().div_ceil(self.rate.capacity(self.max));
        let (pumps, boost, _, _) = self.pump.unwrap_or_default();
        let cost = self.rate.activation_cost();
        let credits = cost
            .credits
            .unwrap_or(0)
            .checked_mul(i16::try_from(activations).ok()?)?
            .checked_add(boost)?;
        Some(BreakCost {
            credits,
            clicks: usize::from(cost.clicks.unwrap_or(0)).checked_mul(activations)?,
            break_counter: match cost.counter {
                Some((kind, n)) => Some((kind, n.checked_mul(activations)?)),
                None => None,
            },
            card: match cost.card {
                Some(CardPayment::TrashGrip(n)) => {
                    Some(CardPayment::TrashGrip(n.checked_mul(activations)?))
                }
                Some(_) if activations > 1 => return None,
                card => card,
            },
            counter_boost: self
                .counter_pump
                .filter(|_| pumps > 0)
                .map(|kind| (kind, pumps as usize)),
        })
    }

    pub fn accepts_count(&self, count: usize) -> bool {
        count > 0
            && count <= self.max
            && (!self.rate.exact || self.rate.per == BreakLimit::Fixed(count))
            && (!self.rate.fixed_batch
                || count == self.max
                || count.is_multiple_of(self.rate.capacity(self.max).max(1)))
    }

    pub fn accepts(&self, rows: &[usize]) -> bool {
        self.accepts_count(rows.len())
            && rows.windows(2).all(|pair| pair[0] < pair[1])
            && rows.iter().all(|i| self.eligible.contains(i))
            && rows.iter().filter(|i| self.printed.contains(i)).count() <= self.limit
    }

    pub fn per_activation(&self) -> usize {
        let per = self.rate.capacity(self.max);
        // A standalone counter ability advertises its printed capacity.
        // A breaker interface quotes the live number of targets instead.
        // Both pay for whole activations at the printed rate.
        if self.rate.ability.is_some() && self.rate.payment.counter().is_some() {
            per
        } else {
            self.max.min(per)
        }
    }
}

impl Game {
    pub(crate) fn break_terms(&self, r: &run::Run, source: Uid, max: usize) -> BreakTerms {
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
        let restricted = printed.len().saturating_sub(limits.printed);
        BreakTerms {
            counter_pump: None,
            source,
            rate: BreakRate::default(),
            full: max.min(eligible.len() - restricted).min(limits.total)
                == r.subs.iter().filter(|s| !s.broken && !s.fired).count(),
            rows: eligible.iter().filter_map(|&i| r.row_id(i)).collect(),
            ice: r.ice,
            max: max.min(eligible.len() - restricted).min(limits.total),
            eligible,
            printed,
            limit: limits.printed,
            pump: None,
        }
    }

    /// A recorded window can outlive its target. Use the physical piece,
    /// including temporary encounters, never the next ice in the same slot.
    pub fn encounter_target(&self) -> Option<&Piece> {
        if self.run.as_ref()?.phase != Window::EncounterIce {
            return None;
        }
        self.rezzed_encounter_ice()
    }

    pub(crate) fn rezzed_encounter_ice(&self) -> Option<&Piece> {
        let run = self.run.as_ref()?;
        let uid = run.ice?;
        self.installed()
            .chain(run.temporary_ice())
            .find(|piece| piece.uid == uid && piece.rezzed)
    }

    pub fn blocked_quick_target(
        &self,
        p: &Piece,
        target: Option<trace7_cards::ability::QuickTarget>,
    ) -> Option<&Piece> {
        use trace7_cards::ability::QuickTarget;
        let target = target?;
        let ice = self.encounter_target()?;
        if self.program_restriction(p).is_some() {
            return None;
        }
        match target {
            QuickTarget::Encounter => true,
            QuickTarget::Matching(class) => {
                class.subtype().is_none_or(|t| self.ice_has_type(ice, t))
            }
            QuickTarget::PumpToBreak => self.can_target_for_pump(p, ice),
        }
        .then_some(ice)
    }

    // A blocked charge has a relevant target even if strength is already
    // sufficient. Suggesting a pump as the next action also needs a shortfall.
    fn can_target_for_pump(&self, p: &Piece, ice: &Piece) -> bool {
        (!definition(p.id).is_some_and(|d| {
            d.modifiers
                .contains(&trace7_cards::Modifier::PumpWithHostedCopy)
        }) || self.requirement_met(p, trace7_cards::ability::Requirement::FaceupHostedCopy))
            && self.breaker_restriction(p).is_none()
            && self.break_limits(p.uid).total > 0
            && (self.pump_interface(p, p, ice)
                || self
                    .rig
                    .iter()
                    .any(|from| run::granted::copies(p, from) && self.pump_interface(p, from, ice)))
    }

    // A strength increase belongs to the recipient. Any of its active
    // interfaces can use it, including one copied from a different program.
    fn pump_interface(&self, p: &Piece, from: &Piece, ice: &Piece) -> bool {
        let alternate = if p.uid == from.uid {
            self.preferred_break(p)
        } else {
            None
        };
        self.has_per_row_interface(p, from, ice)
            || alternate
                .or_else(|| run::breaker(self, from.id))
                .is_some_and(|b| b.class.subtype().is_none_or(|t| self.ice_has_type(ice, t)))
    }

    pub fn pump_can_help(&self, p: &Piece) -> bool {
        self.encounter_target().is_some_and(|ice| {
            run::strength(self, p.uid) < run::strength(self, ice.uid)
                && self.can_target_for_pump(p, ice)
        })
    }

    fn weaken_can_help(&self) -> bool {
        self.run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| run::strength(self, uid))
            .is_some_and(|s| s > 0)
    }

    pub fn ability_boost_duration(
        &self,
        p: &Piece,
        a: &trace7_cards::Ability,
    ) -> Option<run::BoostDuration> {
        a.self_boost().map(|_| self.pump_duration(p.uid))
    }

    pub fn ability_pump_terms(&self, p: &Piece, pump: PumpOffer) -> PumpTerms {
        PumpTerms {
            priority: self.ability_pump_priority(p, pump, self.pump_can_help(p)),
            grip: match pump {
                PumpOffer::Grip(amount) => Some(super::GripPump::new(self, p, amount)),
                _ => None,
            },
        }
    }

    pub(super) fn ability_pump_priority(
        &self,
        p: &Piece,
        pump: PumpOffer,
        helps_break: bool,
    ) -> Priority {
        let active = self
            .run
            .as_ref()
            .filter(|r| r.phase == Window::EncounterIce);
        if active.is_none() && matches!(pump, PumpOffer::Stored) {
            return Priority::Ordinary;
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
                return Priority::Ordinary;
            }
            if active.and_then(|r| r.ice).is_some()
                && let Some(b) = run::breaker(self, p.id)
                && let BreakPayment::Virus(n) = b.payment
                && self.viruses(p) < i16::from(n)
            {
                return Priority::NoCurrentBenefit;
            }
        }
        Priority::for_effect(helps_break)
    }

    fn pump_terms(&self, uid: Uid, from: Uid, cost: i16, amount: i16, t: &mut ActionTerms) {
        let (Some(p), Some(print)) = (self.piece(uid), self.piece(from)) else {
            return;
        };
        t.dynamic_ability = Some(DynamicAbility::Pump);
        t.boost_duration = (amount >= 0).then(|| {
            if from == uid {
                self.pump_duration(uid)
            } else {
                self.granted_pump_duration(uid, from)
            }
        });
        t.activation = true;
        t.credits = Some(cost);
        let useful = self.pump_can_help(p);
        t.priority = Priority::for_effect(useful);
        if let Some(terms) = self.manual_interface(from, true) {
            t.credits = Some(self.interface_fee(terms, true));
            return;
        }
        let Some(d) = definition(print.id) else {
            return;
        };
        for m in d.modifiers {
            match m {
                Modifier::BoostAndBreak { fixed } => {
                    t.credits = Some(self.combined_boost_minimum(*fixed));
                    if let Some((ice, _, gap)) = self.bound_break_target(uid, from) {
                        t.combined_target = Some(ice);
                        t.priority = Priority::Ordinary;
                        // A combined activation can already break at this
                        // strength. Puzzle and replay addresses use that
                        // offered mode, even for a variable boost.
                        if gap <= 0 {
                            t.dynamic_ability = Some(DynamicAbility::Break);
                        }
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
            t.priority = Priority::for_effect(self.weaken_can_help());
            return;
        }
        if d.breaker.is_some_and(|b| b.pump.counter().is_some()) {
            t.credits = None;
        }
        // Only a native pump can promise a follow-up native break plan.
        if uid == from
            && useful
            && run::stealth_cost(self, &Action::Encounter(Choice::Pump { uid, cost, amount }))
                .is_none()
            && let Some(r) = &self.run
            && let Some(plan) = run::break_plan(self, uid)
        {
            let mut terms = self.break_terms(r, uid, plan.max);
            terms.rate = BreakRate {
                per: plan.per,
                credits: plan.price,
                payment: plan.payment,
                ..Default::default()
            };
            terms.counter_pump = d.breaker.and_then(|b| b.pump.counter());
            terms.pump = Some((plan.times, plan.boost, plan.price, plan.per));
            t.breaks = Some(terms);
        }
    }

    fn paid_break(
        &self,
        r: &run::Run,
        source: Uid,
        per: u8,
        credits: i16,
        clicks: u8,
    ) -> BreakTerms {
        let available = if r.ice == Some(source) {
            run::available(self)
        } else {
            crate::pay::ability(self, source)
        };
        let activations = if let Some(times) = self.runner.clicks.checked_div(clicks) {
            usize::from(times)
        } else if credits > 0 {
            usize::try_from(available / credits).unwrap_or_default()
        } else {
            r.subs.len()
        };
        let max = activations.saturating_mul(usize::from(per));
        let mut q = self.break_terms(r, source, max);
        q.rate = BreakRate {
            per: BreakLimit::Fixed(usize::from(per)),
            credits,
            clicks,
            ..Default::default()
        };
        q
    }

    /// Manual payments finish before the engine opens row selection. The
    /// seat can still plan with the ordinary rate. Do not promise a stealth
    /// bonus or enable batch selection before a funding source is chosen.
    pub(crate) fn manual_break_floor(&self, a: &Action) -> Option<BreakTerms> {
        let (source, from) = match *a {
            Action::Encounter(Choice::Interface(uid)) => (uid, uid),
            Action::Encounter(Choice::Granted {
                uid,
                from,
                grant: Grant::Interface,
            }) => (uid, from),
            _ => return None,
        };
        let terms = self.manual_interface(from, false)?;
        if !matches!(terms.cost, InterfaceCost::Credits(_)) || terms.end_run_only {
            return None;
        }
        Some(self.paid_break(
            self.run.as_ref()?,
            source,
            terms.amount,
            self.interface_fee(terms, false),
            0,
        ))
    }

    fn interface_terms(&self, uid: Uid, from: Uid, t: &mut ActionTerms) {
        let Some(terms) = self.manual_interface(from, false) else {
            return;
        };
        let credits = self.interface_fee(terms, false);
        t.activation = true;
        t.credits = Some(credits);
        if let Some(r) = &self.run
            && let InterfaceCost::TrashGrip(grip) = terms.cost
        {
            let mut q = self.break_terms(r, uid, usize::from(terms.amount));
            q.rate = BreakRate {
                credits,
                per: BreakLimit::Fixed(usize::from(terms.amount)),
                grip,
                ..Default::default()
            };
            t.breaks = Some(q);
        }
    }

    pub(crate) fn per_row_cost(&self, uid: Uid, from: Uid, index: usize) -> Option<AdditionalCost> {
        match run::granted::ability(self, uid, from, index)?.encounter()? {
            Encounter::PerRow(extra) => Some(extra),
            _ => None,
        }
    }

    fn per_row_terms(
        &self,
        uid: Uid,
        from: Uid,
        index: usize,
        cost: i16,
        count: usize,
        t: &mut ActionTerms,
    ) {
        let Some(additional) = self.per_row_cost(uid, from, index) else {
            return;
        };
        t.activation = true;
        t.dynamic_ability = Some(DynamicAbility::Break);
        t.credits = Some(cost);
        if let Some(r) = &self.run {
            let mut q = self.break_terms(r, uid, count);
            q.rate = BreakRate {
                credits: cost,
                per: BreakLimit::Fixed(count),
                exact: true,
                additional: Some(additional),
                ..Default::default()
            };
            t.breaks = Some(q);
        }
    }

    pub(super) fn encounter_terms(&self, c: Choice, t: &mut ActionTerms) {
        use Choice::*;
        match c {
            Pump { uid, cost, amount } => self.pump_terms(uid, uid, cost, amount, t),
            HostAccess { cost, .. } => t.credits = Some(cost),
            Granted { uid, from, grant } => {
                let Some(host) = self.piece(uid) else {
                    return;
                };
                match grant {
                    Grant::Ability(index) => {
                        if let Some(a) = run::granted::ability(self, uid, from, index) {
                            self.activation_terms(host, a, t);
                        }
                    }
                    Grant::Boost { cost, amount } => self.pump_terms(uid, from, cost, amount, t),
                    Grant::Interface => self.interface_terms(uid, from, t),
                    Grant::Break { cost, count } => {
                        t.activation = true;
                        t.dynamic_ability = Some(DynamicAbility::Break);
                        t.credits = Some(cost);
                        if let Some(r) = &self.run {
                            t.breaks = run::granted_break_terms(self, r, uid, from, cost, count);
                        }
                    }
                    Grant::PerRow { cost, count, index } => {
                        self.per_row_terms(uid, from, index, cost, count, t)
                    }
                }
            }
            Break { uid, cost, .. } | Alternate { uid, cost } => {
                let (Some(r), Some(p)) = (&self.run, self.piece(uid)) else {
                    return;
                };
                t.activation = true;
                t.dynamic_ability = Some(DynamicAbility::Break);
                t.credits = Some(cost);
                let quote = if matches!(c, Alternate { .. }) {
                    self.paid_break(r, uid, 1, cost, 0)
                } else {
                    if self.preferred_break(p).is_some() {
                        return;
                    }
                    let Some(plan) = run::break_plan(self, uid).filter(|p| {
                        p.times == 0
                            && p.price == cost
                            && matches!(c, Break { count, .. } if count == p.per)
                    }) else {
                        return;
                    };
                    let mut quote = self.break_terms(r, uid, plan.max);
                    quote.full &= plan.full.is_some() || plan.payment == BreakPayment::Credits;
                    quote.rate = BreakRate {
                        credits: plan.price,
                        per: plan.per,
                        payment: plan.payment,
                        fixed_batch: matches!(plan.per, BreakLimit::Fixed(2..))
                            && run::breaker(self, p.id).is_some_and(|b| b.fixed_batch),
                        ..Default::default()
                    };
                    t.credits = Some(plan.price);
                    quote
                };
                if matches!(c, Break { .. })
                    && quote.rate.payment == BreakPayment::Credits
                    && r.subs.iter().filter(|s| !s.broken && !s.fired).count() == 1
                {
                    t.priority = Priority::DuplicateBreak;
                }
                t.breaks = Some(quote);
            }
            PerRow {
                uid,
                cost,
                count,
                index,
            } => self.per_row_terms(uid, uid, index, cost, count, t),
            Interface(uid) => self.interface_terms(uid, uid, t),
            GripBreak | CreditBreak(_) | ClickBreak(_) => {
                let Some(r) = &self.run else { return };
                let Some(ice) = r.ice else { return };
                match c {
                    GripBreak => {
                        t.activation = true;
                        let mut q = self.break_terms(r, ice, 1);
                        q.rate = BreakRate {
                            per: BreakLimit::Fixed(1),
                            grip: 1,
                            ..Default::default()
                        };
                        t.breaks = Some(q);
                    }
                    CreditBreak(price) => {
                        t.credits = Some(price);
                        t.breaks = Some(self.paid_break(r, ice, 1, price, 0));
                    }
                    ClickBreak(clicks) => {
                        t.clicks = Some(clicks);
                        if let Some(per) = run::click_break_count(self) {
                            t.breaks = Some(self.paid_break(r, ice, per, 0, clicks));
                        }
                    }
                    _ => unreachable!(),
                }
            }
            KeepSub { .. } => t.activation = true,
            FullBreak { uid, cost, .. } => {
                t.credits = Some(cost);
                t.full_break = self
                    .full_break_terms(uid)
                    .filter(|f| f.cost.credits == cost)
                    .map(Box::new);
            }
            _ => {}
        }
    }
}
