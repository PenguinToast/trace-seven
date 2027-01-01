//! A selected break uses the same paid activations and subroutine choices
//! as manual play. Preserve remaining targets across a payment prompt.
use super::*;
use crate::installation::CardBinding;
use crate::terms::{BreakRate, BreakTerms};
use trace7_cards::ice::BreakLimit;

pub(crate) fn click_break_count(g: &Game) -> Option<u8> {
    Some(encounter::ice(g).ok()?.1.break_count)
}

pub(crate) fn granted_break_terms(
    g: &Game,
    run: &Run,
    uid: Uid,
    from: Uid,
    cost: i16,
    count: BreakLimit,
) -> Option<BreakTerms> {
    let p = g.piece(uid)?;
    let b = breaker(g, g.piece(from)?.id)?;
    let plan = breakers::Target::new(g, run)?.plan(g, p, b, 0, crate::pay::ability(g, uid))?;
    if (plan.price, plan.per) != (cost, count) {
        return None;
    }
    let mut q = g.break_terms(run, uid, plan.max.min(count.capacity(run.subs.len())));
    q.rate = BreakRate {
        per: count,
        credits: cost,
        payment: plan.payment,
        fixed_batch: b.fixed_batch,
        ..Default::default()
    };
    Some(q)
}

const INVALID: &str = "Invalid subroutine selection";

fn distinct_rows<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<RowId>, D::Error> {
    let rows = Vec::<RowId>::deserialize(d)?;
    // IDs need not be monotonic. A restored purchase may never spend twice
    // on the same row, even if the encounter changed while paying.
    let mut unique = std::collections::HashSet::with_capacity(rows.len());
    if rows.iter().any(|id| !unique.insert(*id)) {
        return Err(serde::de::Error::custom("Duplicate pending break target"));
    }
    Ok(rows)
}

/// While paying pumps, keep the authorized activation count and the
/// subsequent break terms. A changed price must never buy a different break.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pumps {
    remaining: i16,
    price: i16,
    per: BreakLimit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Batch {
    /// The first activation owns the request. Each subsequent activation
    /// retains its own invocation for costs. Old paused batches have no link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request: Option<u64>,
    ice: Uid,
    source: CardBinding,
    activation: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pumps: Option<Pumps>,
    // Reverse activation order. Positions in the menu are valid only until
    // the next grant, replacement or reaction changes the encounter.
    #[serde(deserialize_with = "distinct_rows")]
    rows: Vec<RowId>,
    // The activation can add a pending instruction at this depth and
    // queue reactions above it. Only that instruction can own this plan.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    base: Boundary,
    // Each card can be declined for this plan independently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    declined: Option<Vec<BreakDecline>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct BreakDecline {
    seat: Side,
    source: Uid,
    event: Event,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResumeBreak(Batch);

impl ResumeBreak {
    pub(crate) fn resume(self, g: &mut Game) -> Result<()> {
        let mut batch = self.0;
        batch.base = g.boundary();
        if !batch.can_resume(g) {
            return Ok(());
        }
        batch.activate(g)?;
        batch.finish(g)
    }
}

fn has_reactions(g: &Game) -> bool {
    crate::runner::active(g).any(|p| g.matches_trigger(p, Event::PartialBreak))
        || g.attacked_root_observers(Event::OutsideSpent)
            .next()
            .is_some()
}

impl Game {
    // A forced encounter can use the very same ice and trigger the
    // same cards. Its choices cannot read or change its caller's answers.
    pub(crate) fn planned_break(&self) -> Option<(usize, &Batch)> {
        let ice = self.run.as_ref()?.ice?;
        self.current_instructions().find_map(|(slot, task)| {
            let plan = match task {
                crate::effects::Task::ResumeBreak(plan) => &plan.0,
                crate::effects::Task::PaidActivation(paid) => paid.plan.as_ref()?,
                _ => return None,
            };
            (plan.ice == ice && plan.declined.is_some()).then_some((slot, plan))
        })
    }

    pub fn set_encounter_smart(&mut self, smart: [bool; 2]) {
        self.encounter_smart = Some(smart);
    }

    /// Read the responding seat's policy before restoring priority. The
    /// plan owner and the owner of a payment reaction can differ.
    fn break_decline(&self) -> Option<BreakDecline> {
        let prompt = self.prompt?;
        let event = prompt.event?;
        let seat = self.side;
        if !self.automation().smart(seat)
            || self
                .encounter_smart
                .is_some_and(|smart| !smart[seat as usize])
        {
            return None;
        }
        let card = self.piece(prompt.source)?;
        let reaction = crate::definition(self.ability_print(card))?.reaction(event)?;
        reaction.decline_for_break.then_some(BreakDecline {
            seat,
            source: prompt.source,
            event,
        })
    }

    pub fn group_break_declines(&self) -> bool {
        self.break_decline().is_some() && self.planned_break().is_some()
    }

    pub(super) fn declined_break_reaction(&self) -> bool {
        self.break_decline().is_some_and(|answer| {
            self.planned_break()
                .and_then(|(_, plan)| plan.declined.as_ref())
                .is_some_and(|group| group.contains(&answer))
        })
    }

    /// A plain No must never authorize automatic answers later, even if
    /// Smart is enabled while this same plan remains suspended.
    pub(crate) fn remember_break_decline(&mut self) {
        let Some(answer) = self.break_decline() else {
            return;
        };
        let Some(group) = self
            .break_plan_mut()
            .and_then(|plan| plan.declined.as_mut())
        else {
            return;
        };
        if !group.contains(&answer) {
            group.push(answer);
        }
    }
}

fn activation(g: &Game, uid: Uid, cost: i16, count: BreakLimit) -> Result<Choice> {
    let p = g.piece(uid).ok_or(INVALID)?;
    Ok(if g.preferred_break(p).is_some() {
        Choice::Alternate { uid, cost }
    } else {
        Choice::Break { uid, cost, count }
    })
}

impl Game {
    /// The one-row shortcut belongs to this decision, including its price,
    /// physical source and active encounter. The answer is never repeatable.
    pub(crate) fn extra_break(&self, source: Uid, price: i16) -> Option<BreakTerms> {
        let r = self.run.as_ref()?;
        let ice = r.ice?;
        if !self.piece(ice)?.rezzed
            || r.phase != Window::EncounterIce
            || !self.rig.iter().any(|p| p.uid == source && p.faceup)
            || self.suppressed(source)
            || crate::pay::ability(self, source) < price
        {
            return None;
        }
        let mut q = self.break_terms(r, source, 1);
        q.rate = BreakRate {
            credits: price,
            per: BreakLimit::Fixed(1),
            ..Default::default()
        };
        (q.max > 0).then_some(q)
    }

    /// Accepting the offer commits one payment. The extra target belongs
    /// to this encounter and is announced only after the cost checkpoint.
    pub(crate) fn buy_extra_break(&mut self, source: Uid, price: i16) -> Result<()> {
        let terms = self
            .extra_break(source, price)
            .ok_or("Break offer expired")?;
        let paid = PaidInteraction::selection(self, terms.rate.per, false)?;
        let checkpoint = self.before_cost();
        crate::pay::ability_pay(self, source, terms.rate.credits)?;
        paid.finish(self, checkpoint, source)
    }

    pub(crate) fn breaks_by(&self, source: Uid) -> usize {
        self.run.as_ref().map_or(0, |r| {
            r.subs.iter().filter(|row| row.broken_by(source)).count()
        })
    }

    pub fn offered_break(&self) -> Option<BreakTerms> {
        let prompt = self.prompt?;
        let crate::Effect::OfferExtraBreak(price) = prompt.effect else {
            return None;
        };
        self.extra_break(prompt.source, price)
    }
}

fn reacts(g: &Game, ice: Uid) -> bool {
    g.piece(ice).is_some_and(|p| {
        g.matches_trigger(p, Event::EachBreak) || g.matches_trigger(p, Event::EachPrintedBreak)
    })
}

/// A full break authorizes a sequence of ordinary activations. Each pump
/// and break has its own cost, funding decision, invocation and reactions.
pub(super) fn full_break(g: &mut Game, action: &Action) -> Result<()> {
    let q = g.action_terms(action).full_break.ok_or(INVALID)?;
    let mut batch = Batch {
        request: None,
        source: CardBinding::capture(g, q.source),
        ice: q.ice,
        activation: q.activation.clone(),
        pumps: q.pump.map(|(remaining, _, price, per)| Pumps {
            remaining,
            price,
            per,
        }),
        rows: q.rows.into_iter().rev().collect(),
        base: g.boundary(),
        declined: has_reactions(g).then(Vec::new),
    };
    // Counter tools are printed abilities. Enter through the same action
    // boundary as a manual activation so each use owns its costs and rows.
    batch.activate(g)?;
    batch.finish(g)
}

impl Game {
    /// Covering all rows at the same price does not make two interfaces
    /// interchangeable. The shortcut starts with one exact activation.
    pub fn full_break_activation(&self, uid: Uid) -> Option<Action> {
        let p = self.piece(uid)?;
        if let Some((index, plan)) = breakers::tool_activation(self, p) {
            plan.full?;
            return Some(Action::Ability { uid, index });
        }
        let plan = break_plan(self, uid)?;
        plan.full?;
        let choice = if plan.times > 0 {
            let b = self.preferred_break(p).or_else(|| breaker(self, p.id))?;
            Choice::Pump {
                uid,
                cost: b.pump_cost,
                amount: breakers::amount(self, b.pump),
            }
        } else {
            activation(self, uid, plan.price, plan.per).ok()?
        };
        Some(Action::Encounter(choice))
    }

    pub(crate) fn full_break_terms(&self, uid: Uid) -> Option<crate::terms::FullBreakTerms> {
        let run = active(self).ok()?;
        let ice = run.ice?;
        let action = self.full_break_activation(uid)?;
        let quote = self.action_terms(&action).breaks?;
        if quote.ice != Some(ice)
            || quote.eligible.len() != run.subs.iter().filter(|s| breakers::live(s)).count()
        {
            return None;
        }
        let cost = quote.cost(&quote.eligible)?;
        Some(crate::terms::FullBreakTerms {
            source: uid,
            ice,
            rows: quote.rows,
            cost,
            activation: action,
            pump: quote.pump,
        })
    }
}

impl Batch {
    pub(crate) fn pending_mut(task: &mut crate::effects::Task) -> Option<&mut Self> {
        match task {
            crate::effects::Task::ResumeBreak(plan) => Some(&mut plan.0),
            crate::effects::Task::PaidActivation(paid) => paid.plan.as_mut(),
            _ => None,
        }
    }

    /// A recording link authenticates no gameplay choice. Keep the same
    /// authorization bytes in a headless game and on an older reader.
    pub(crate) fn signed(&self) -> Self {
        Self {
            request: None,
            ..self.clone()
        }
    }

    pub(crate) fn activate(&mut self, g: &mut Game) -> Result<()> {
        g.advance_with_break(self.activation.clone(), Some(self))
    }

    /// Called at the ordinary activation boundary, before any account or
    /// holder choice. Resuming a payment never opens a second invocation.
    pub(super) fn record_activation(&mut self, g: &mut Game) {
        if let Some(activity) = &mut g.activity
            && let Some(origin) = g.queue.origin()
            && matches!(origin.cause, crate::Cause::Card(card) if card.uid == self.source.uid())
        {
            let request = *self.request.get_or_insert(origin.invocation);
            activity.break_activations.push(crate::BreakActivation {
                request,
                activation: origin.invocation,
            });
        }
    }

    pub(crate) fn new(g: &Game, action: &Action, target: &str, rows: Vec<usize>) -> Result<Self> {
        let run = active(g)?;
        let ice = run.ice.ok_or(INVALID)?;
        // A paid answer interrupts the ordinary encounter window. Its own
        // offer still binds the source, the row and the active ice.
        let expected = if matches!(action, Action::Answer(true)) {
            Phase::Choice
        } else {
            Phase::Run
        };
        if g.side != Side::Runner
            || g.phase != expected
            || run.phase != Window::EncounterIce
            || g.uid(ice) != target
        {
            return Err(INVALID);
        }
        let quote = g.action_terms(action).breaks.ok_or(INVALID)?;
        if quote.pump.is_some_and(|(n, ..)| n <= 0)
            || quote.ice != Some(ice)
            || !quote.accepts(&rows)
        {
            return Err(INVALID);
        }
        let source = CardBinding::capture(g, quote.source);
        let pumps = quote.pump.map(|(remaining, _, price, per)| Pumps {
            remaining,
            price,
            per,
        });
        let rows = rows
            .into_iter()
            .rev()
            .map(|i| {
                quote
                    .eligible
                    .binary_search(&i)
                    .map(|at| quote.rows[at])
                    .map_err(|_| INVALID)
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            request: None,
            ice,
            source,
            activation: action.clone(),
            pumps,
            rows,
            base: g.boundary(),
            // A payment interrupt uses its enclosing plan's decline set.
            // A new set here would hide the decision from the outer plan.
            declined: (expected == Phase::Run && has_reactions(g)).then(Vec::new),
        })
    }

    /// Before charging, every remaining purchase must still be authorized.
    pub(crate) fn available(&self, g: &Game) -> bool {
        self.source.current(g) && self.rows_available(g)
    }

    /// A removed row cannot authorize a replacement or a smaller purchase.
    /// The current paid instruction can outlive its source.
    fn rows_available(&self, g: &Game) -> bool {
        let Some(r) = g.run.as_ref() else {
            return false;
        };
        if self.rows.is_empty() || g.interaction_target(self.ice).is_none() {
            return false;
        }
        let limits = g.break_limits(self.source.uid());
        let mut printed = 0;
        self.rows.len() <= limits.total
            && self.rows.iter().all(|&id| {
                let Some(i) = r.row_index(id) else {
                    return false;
                };
                let row = &r.subs[i];
                printed += usize::from(!row.granted);
                breakers::live(row) && printed <= limits.printed
            })
    }

    /// The Runner has paid for one activation, but has not yet announced
    /// its targets. A stale shortcut leaves the normal row choice open.
    /// Losing a later purchase alone cannot undo this one's valid choice.
    pub(super) fn paid_rows(mut self, g: &Game, limit: BreakLimit) -> Option<Self> {
        if self.rows_available(g) {
            return Some(self);
        }
        // Stored in reverse order, with this activation at the end.
        let future = self
            .rows
            .len()
            .saturating_sub(limit.capacity(self.rows.len()));
        if future == 0 {
            return None;
        }
        self.rows.drain(..future);
        self.rows_available(g).then_some(self)
    }

    pub(super) fn targets(&self, ice: Uid) -> bool {
        self.ice == ice
    }

    // Recheck a suspended payment before debiting. A pump can remain a
    // legal standalone action even after the original plan becomes stale.
    pub(crate) fn validate(&self, g: &Game, action: &Action) -> Result<()> {
        if self.activation != *action || !self.available(g) {
            return Err(INVALID);
        }
        let r = active(g)?;
        let rows = self
            .rows
            .iter()
            .rev()
            .map(|&id| r.row_index(id).ok_or(INVALID))
            .collect::<Result<_>>()?;
        let current = Self::new(g, action, &g.uid(self.ice), rows)?;
        if self.source.uid() != current.source.uid()
            || self.pumps != current.pumps
            || self.base != current.base
        {
            return Err(INVALID);
        }
        Ok(())
    }

    // A reaction may leave enough credits for the next activation but
    // not for all the remaining selected rows. Keep completed breaks and
    // return control before spending on a smaller, unrequested purchase.
    fn can_resume(&self, g: &Game) -> bool {
        g.phase == Phase::Run
            && g.side == Side::Runner
            && self.validate(g, &self.activation).is_ok()
            && g.actions().contains(&self.activation)
    }

    /// The base price is already spent. Requoting the whole purchase
    /// here would require the same credits to be available a second time.
    pub(super) fn accepts_balance(
        &self,
        g: &Game,
        base: Boundary,
        action: &Action,
        count: BreakLimit,
    ) -> bool {
        self.activation == *action
            && matches!(action, Action::Encounter(Choice::Granted { uid, .. }) if *uid == self.source.uid())
            && self.pumps.is_none()
            && self.base == base
            && self.rows.len() <= count.capacity(self.rows.len())
            && self.available(g)
    }

    pub(super) fn pending_grip_break(&self, g: &Game, ice: Uid) -> bool {
        self.activation == Action::Encounter(Choice::GripBreak)
            && self.ice == ice
            && self.source.uid() == ice
            && self.rows.len() == 1
            && self.pumps.is_none()
            && self.base.depth().checked_add(1) == Some(g.boundary().depth())
            && self.available(g)
    }

    pub(super) fn resume_paid(self, g: &mut Game) -> Result<()> {
        // The paid boost stands even if a payment reaction changed
        // eligibility or the cost of the next activation.
        if let Some(pumps) = &self.pumps
            && (!self.available(g)
                || break_plan(g, self.source.uid()).is_none_or(|live| {
                    live.price != pumps.price || live.per != pumps.per || live.max < self.rows.len()
                }))
        {
            return Ok(());
        }
        self.finish(g)
    }

    /// An automatic selection consumes the signed row even when prevention
    /// keeps it unbroken until the Corp answers. Only this activation's
    /// confirmation can stand in for a committed break.
    fn selected(&self, g: &Game, run: &Run, id: RowId) -> bool {
        let Some(index) = run.row_index(id) else {
            return false;
        };
        let row = &run.subs[index];
        (row.broken && row.by == Some(self.source.uid()))
            || g.current_instructions()
                .take_while(|(i, _)| *i >= self.base.depth())
                .any(|(_, task)| {
                    matches!(task, crate::effects::Task::ConfirmBreak { ice, source, rows, .. }
                    if *ice == self.ice && *source == self.source.uid() && rows.contains(&id))
                })
    }

    pub(crate) fn finish(mut self, g: &mut Game) -> Result<()> {
        if matches!(self.source, CardBinding::Installed { .. }) {
            g.runner_state.paid_moves = true;
        }
        let source = self.source.uid();
        loop {
            if let Some(crate::runner::Pending::InterfaceCost(payment)) = &mut g.runner_pending {
                payment.batch = Some(self);
                return Ok(());
            }
            if let Some(crate::runner::Pending::SpendVirus(payment)) = &mut g.runner_pending {
                payment.batch = Some(self);
                return Ok(());
            }
            if let Some(funding) = &mut g.funding {
                funding.batch = Some(self);
                return Ok(());
            }
            if let Some(paid) = g.paid_activation_mut(self.base)
                && paid.source == source
                && paid.plan.is_none()
            {
                paid.plan = Some(self);
                return Ok(());
            }
            let r = active(g)?;
            if r.ice != Some(self.ice) || g.side != Side::Runner {
                return Err(INVALID);
            }
            if let Some(pumps) = &mut self.pumps {
                let plan = break_plan(g, source).ok_or(INVALID)?;
                if plan.times >= pumps.remaining
                    || plan.price != pumps.price
                    || plan.per != pumps.per
                    || self.rows.len() > plan.max
                {
                    return Err(INVALID);
                }
                if plan.times > 0 {
                    pumps.remaining = plan.times;
                } else {
                    // Never fall through to FullBreak, even when all rows
                    // are affordable. Only the selected indices are signed.
                    self.activation =
                        Action::Encounter(activation(g, source, pumps.price, pumps.per)?);
                    self.pumps = None;
                }
            } else if r.phase == Window::Break {
                // A new grant can turn a lone target into a mandatory
                // pair. Never fill in an unrequested second row for it.
                if let Some(choice) = &r.breaking
                    && choice.requires_more(g, self.rows.len())
                {
                    return Ok(());
                }
                while active(g)?.phase == Window::Break {
                    let choice = match self.rows.pop() {
                        Some(id) => Choice::Sub(active(g)?.row_index(id).ok_or(INVALID)?),
                        None => Choice::Done,
                    };
                    apply(g, Action::Encounter(choice))?;
                }
                // A mandatory final row is applied without a second prompt.
                let run = active(g)?;
                if self
                    .rows
                    .last()
                    .is_some_and(|&id| self.selected(g, run, id))
                {
                    self.rows.pop();
                }
            } else {
                // A lone remaining row is selected automatically.
                let id = self.rows.pop().ok_or(INVALID)?;
                if !self.selected(g, r, id) {
                    return Err(INVALID);
                }
            }
            // Payment, the break itself and hosted cards can all open a
            // decision before the next activation. Never let a later break
            // change the eligible targets of that decision.
            if self.base.advanced(g) && (!self.rows.is_empty() || self.declined.is_some()) {
                let parent = self.base;
                parent.defer(
                    g,
                    crate::effects::Task::ResumeBreak(Box::new(ResumeBreak(self))),
                );
                return Ok(());
            }
            if self.rows.is_empty() {
                return Ok(());
            }
            if reacts(g, self.ice) {
                g.settle()?;
            }
            if !self.can_resume(g) {
                return Ok(());
            }
            self.activate(g)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::{install, restore, table},
        view,
    };

    fn encounter(ice: &str, device: &str) -> (Game, String, Uid) {
        let mut g = table();
        let ice = install(&mut g, ice);
        let uid = install(&mut g, device);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            if active(&g).unwrap().phase == Window::EncounterIce {
                let target = g.uid(ice);
                return (g, target, uid);
            }
            g.apply(Action::Continue).unwrap();
        }
        panic!("No encounter");
    }

    fn pump_action(g: &Game) -> Action {
        g.actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
            .unwrap()
    }

    fn tagged_encounter(program: &str) -> (Game, String, Uid) {
        let (mut g, ice, uid) = encounter("information_overload", program);
        g.runner.tags = 255;
        g.apply(Action::Bid(0)).unwrap();
        g.apply(Action::Bid(0)).unwrap();
        assert_eq!(active(&g).unwrap().subs.len(), 256);
        (g, ice, uid)
    }

    #[test]
    fn any_number_breaks_all_256_rows_for_one_activation_after_a_pump() {
        let (mut g, ice, uid) = tagged_encounter("orca");
        // One two-credit pump, then a single two-credit break.
        g.runner.credits = 4;
        let pump = pump_action(&g);
        let all: Vec<_> = (0..256).collect();
        let q = g.action_terms(&pump).breaks.unwrap();
        assert_eq!((q.max, q.per_activation()), (256, 256));
        assert_eq!(q.cost(&all).unwrap().credits, 4);
        let full = Action::Encounter(Choice::FullBreak {
            uid,
            cost: 4,
            boost: 2,
        });
        assert!(g.actions().contains(&full));
        let mut shortcut = restore(&g);
        shortcut.apply(full).unwrap();
        assert_eq!(shortcut.runner.credits, 0);
        assert!(
            active(&shortcut)
                .unwrap()
                .subs
                .iter()
                .all(|s| s.broken && s.by == Some(uid))
        );

        let mut selected = g.clone();
        selected
            .apply_break(pump.clone(), &ice, all[1..].to_vec())
            .unwrap();
        assert_eq!(selected.runner.credits, 0);
        let rows = &active(&selected).unwrap().subs;
        assert!(!rows[0].broken);
        assert!(rows[1..].iter().all(|s| s.broken));

        g.apply(pump).unwrap();
        let pay = Action::Encounter(Choice::Break {
            uid,
            cost: 2,
            count: BreakLimit::Any,
        });
        assert_eq!(
            g.action_terms(&pay)
                .breaks
                .unwrap()
                .cost(&all)
                .unwrap()
                .credits,
            2
        );
        g.apply(pay).unwrap();
        let mut g = restore(&g);
        for i in all {
            g.apply(Action::Encounter(Choice::Sub(i))).unwrap();
        }
        assert_eq!(g.runner.credits, 0);
        assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
    }

    #[test]
    fn a_fixed_255_row_activation_cannot_authorize_an_unlimited_break_after_restore() {
        let (mut g, ice, uid) = tagged_encounter("orca");
        g.runner.credits = 6;
        g.apply(pump_action(&g)).unwrap();
        let mut g = restore(&g);
        let target = breakers::Target::new(&g, active(&g).unwrap()).unwrap();
        let source = g.piece(uid).unwrap();
        let mut printed = breaker(&g, source.id).unwrap();
        let unlimited = target.plan(&g, source, printed, 0, 4).unwrap();
        assert_eq!((unlimited.max, unlimited.full), (256, Some(2)));

        // With a fixed batch the last row requires a second activation.
        printed.break_count = BreakLimit::Fixed(255);
        let one = target.plan(&g, source, printed, 0, 2).unwrap();
        let both = target.plan(&g, source, printed, 0, 4).unwrap();
        assert_eq!((one.max, one.full), (255, None));
        assert_eq!((both.max, both.full), (256, Some(4)));

        let stale = Action::Encounter(Choice::Break {
            uid,
            cost: 2,
            count: printed.break_count,
        });
        assert!(g.action_terms(&stale).breaks.is_none());
        assert!(g.apply_break(stale, &ice, vec![0]).is_err());
        assert_eq!(g.runner.credits, 4);
        assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));
    }

    #[test]
    fn per_row_purchases_distinguish_exact_255_and_256_from_any_number() {
        let (mut g, ice, uid) = tagged_encounter("matryoshka");
        let mut copy = g.runner.hand.pop().unwrap();
        copy.id = crate::id("matryoshka").unwrap();
        copy.host = Some(uid);
        copy.faceup = true;
        let grant = copy.uid;
        g.hosted.push(copy);
        // The breaker starts at strength 2 against strength 4.
        for _ in 0..2 {
            g.apply(pump_action(&g)).unwrap();
        }
        let buy = |count: usize| {
            Action::Encounter(Choice::PerRow {
                uid,
                index: 1,
                count,
                cost: i16::try_from(count).unwrap(),
            })
        };
        g.runner.credits = 255;
        assert!(g.actions().contains(&buy(255)));
        assert!(!g.actions().contains(&buy(256)));
        g.runner.credits = 256;
        for count in [255, 256] {
            let mut branch = restore(&g);
            let rows: Vec<_> = (0..count).collect();
            let q = branch.action_terms(&buy(count)).breaks.unwrap();
            assert_eq!(q.rate.per, BreakLimit::Fixed(count));
            assert_eq!(q.rate.capacity(256), count);
            assert_eq!(q.per_activation(), count);
            assert_eq!(q.cost(&rows).unwrap().credits as usize, count);
            assert!(!q.accepts_count(511 - count));
            branch.apply_break(buy(count), &ice, rows).unwrap();
            assert_eq!(branch.runner.credits as usize, 256 - count);
            assert!(!branch.piece(grant).unwrap().faceup);
            let subs = &active(&branch).unwrap().subs;
            assert_eq!(subs.iter().filter(|s| s.broken).count(), count);
            assert_eq!(subs[255].broken, count == 256);
        }
    }

    #[test]
    fn grip_cost_tracks_a_selected_row_through_an_interrupted_trash() {
        let (mut g, ice, _) = encounter("reboot_thicket", "stick_and_poke");
        assert!(active(&g).unwrap().subs[0].granted);
        g.runner.hand[0].id = crate::id("steelskin_scarring").unwrap();
        let cost = g.runner.hand[0].uid;
        let pay = Action::Select(cost);
        let activate = Action::Encounter(Choice::GripBreak);
        for index in [0, 1] {
            let mut branch = g.clone();
            let target = active(&branch).unwrap().row_id(index).unwrap();
            branch
                .apply_break(activate.clone(), &ice, vec![index])
                .unwrap();
            let mut pending = restore(&branch);
            if index == 0 {
                // Losing a grant before payment invalidates the quote. It
                // must not become a purchase of the first printed row.
                let mut stale = pending.clone();
                current(&mut stale)
                    .unwrap()
                    .run_effects_mut()
                    .grants
                    .clear();
                encounter::refresh_rows(&mut stale).unwrap();
                assert!(stale.bind("production-rules", ["starter"; 2]).is_err());
                assert!(stale.apply(pay.clone()).is_err());
                assert!(stale.runner.hand.iter().any(|p| p.uid == cost));
            }
            pending.apply(pay.clone()).unwrap();
            assert!(active(&pending).unwrap().subs.iter().all(breakers::live));
            let mut paid = restore(&pending);
            // The cost now stands. Drop the grant while the trash
            // reaction waits and move the surviving printed rows up.
            current(&mut paid).unwrap().run_effects_mut().grants.clear();
            encounter::refresh_rows(&mut paid).unwrap();
            paid.apply(Action::Runner(crate::runner::Choice::Confirm(false)))
                .unwrap();
            assert_eq!(
                paid.runner.discard.iter().filter(|p| p.uid == cost).count(),
                1
            );
            let run = active(&paid).unwrap();
            assert_eq!(run.subs.len(), 2);
            assert_eq!(run.row_index(target), (index == 1).then_some(0));
            for row in &run.subs {
                assert_eq!(row.broken, row.id == target);
            }
            if index == 0 {
                assert_eq!(run.phase, Window::Break);
                let mut paid = restore(&paid);
                paid.apply(Action::Encounter(Choice::Sub(1))).unwrap();
                assert_eq!(
                    active(&paid).unwrap().subs[1].by,
                    active(&paid).unwrap().ice
                );
                assert_eq!(
                    paid.runner.discard.iter().filter(|p| p.uid == cost).count(),
                    1
                );
            }
        }
    }

    #[test]
    fn a_grip_payment_cannot_transfer_a_break_to_a_later_encounter_of_the_same_ice() {
        for (wall, tool) in [("reboot_thicket", "stick_and_poke"), ("enigma", "faust")] {
            let (mut g, ice, uid) = encounter(wall, tool);
            g.runner.hand[0].id = crate::id("steelskin_scarring").unwrap();
            let cost = g.runner.hand[0].uid;
            let (activation, pay) = if wall == "reboot_thicket" {
                (Choice::GripBreak, Action::Select(cost))
            } else {
                (
                    Choice::Interface(uid),
                    Action::Runner(crate::runner::Choice::Pick(cost)),
                )
            };
            g.apply_break(Action::Encounter(activation), &ice, vec![0])
                .unwrap();
            let mut stale = restore(&g);
            current(&mut stale).unwrap().subs[0].fired = true;
            assert!(stale.apply(pay.clone()).is_err());
            assert!(stale.runner.hand.iter().any(|p| p.uid == cost));
            g.apply(pay).unwrap();
            let mut g = restore(&g);
            let run = current(&mut g).unwrap();
            run.encounter_index = run.active_encounter() + 1;
            run.run_effects_mut().encounters = run.encounter_index;
            g.apply(Action::Runner(crate::runner::Choice::Confirm(false)))
                .unwrap();
            let run = active(&g).unwrap();
            assert_eq!(run.phase, Window::EncounterIce);
            assert!(run.subs.iter().all(breakers::live));
            assert_eq!(g.runner.discard.iter().filter(|p| p.uid == cost).count(), 1);
        }
    }

    #[test]
    fn the_last_click_break_can_be_protected_without_rebuying_its_row() {
        let (mut g, target, _) = encounter("eli_1_0", "endurance");
        let guard = install(&mut g, "tyrs_hand");
        let clicks = g.runner.clicks;
        let protect = |index| Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(index));
        g.apply_break(
            Action::Encounter(Choice::ClickBreak(1)),
            &target,
            vec![0, 1],
        )
        .unwrap();
        assert_eq!(g.runner.clicks, clicks - 1);
        assert_eq!(g.actions(), [protect(0), Action::Answer(false)]);
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.runner.clicks, clicks - 2);
        assert!(active(&g).unwrap().subs[0].broken);
        assert!(!active(&g).unwrap().subs[1].broken);
        assert_eq!(g.actions(), [protect(1), Action::Answer(false)]);
        for prevent in [true, false] {
            let mut g = restore(&g);
            g.apply(if prevent {
                protect(1)
            } else {
                Action::Answer(false)
            })
            .unwrap();
            let run = active(&g).unwrap();
            assert!(run.subs[0].broken);
            assert_eq!(run.subs[1].broken, !prevent);
            assert_eq!(g.corp.discard.iter().any(|p| p.uid == guard), prevent);
            assert_eq!(g.runner.clicks, clicks - 2);
        }
    }

    #[test]
    fn protecting_the_automatic_row_of_an_exact_pair_does_not_buy_it_again() {
        let (mut g, target, uid) = encounter("viktor_1_0", "savant");
        install(&mut g, "tyrs_hand");
        let credits = g.runner.credits;
        let pair = Action::Encounter(Choice::Break {
            uid,
            cost: 2,
            count: BreakLimit::Fixed(2),
        });
        g.apply_break(pair, &target, vec![0, 1]).unwrap();
        assert_eq!(g.runner.credits, credits - 2);
        assert!(active(&g).unwrap().subs.iter().all(|row| !row.broken));
        assert_eq!(g.breaking_card(1).map(|p| p.uid), Some(uid));
        let mut g = restore(&g);
        g.apply(Action::CorpChoice(
            crate::corp_extra::orders::Choice::Amount(1),
        ))
        .unwrap();
        let run = active(&g).unwrap();
        assert_eq!(run.subs[0].by, Some(uid));
        assert!(!run.subs[1].broken);
        assert_eq!(g.runner.credits, credits - 2);
    }

    #[test]
    fn seidr_interrupts_the_click_before_a_lone_or_preselected_break() {
        for grouped in [false, true] {
            let (mut g, target, tool) = encounter("ansel_1_0", "endurance");
            g.corp.identity.id = crate::id("seidr_laboratories_destiny_defined").unwrap();
            let card = g.corp.deck.pop().unwrap();
            let recover = card.uid;
            g.corp.discard.push(card);
            if !grouped {
                g.piece_mut(tool).unwrap().power = 4;
                g.apply_break(
                    Action::Ability {
                        uid: tool,
                        index: 0,
                    },
                    &target,
                    vec![0, 2],
                )
                .unwrap();
            }
            let clicks = g.runner.clicks;
            g.begin_recording();
            let action = Action::Encounter(Choice::ClickBreak(1));
            if grouped {
                g.apply_break(action, &target, vec![0, 2]).unwrap();
            } else {
                g.apply(action).unwrap();
            }
            assert_eq!(g.side, Side::Corp);
            assert!(g.actions().contains(&Action::Select(recover)));
            assert_eq!(g.runner.clicks, clicks - 1);
            let broken = |g: &Game| {
                active(g)
                    .unwrap()
                    .subs
                    .iter()
                    .map(|row| row.broken)
                    .collect::<Vec<_>>()
            };
            assert_eq!(broken(&g), [!grouped, false, !grouped]);
            assert!(
                !g.activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, crate::Occurrence::Broken { .. }))
            );

            let mut g = restore(&g);
            g.begin_recording();
            g.apply(Action::Select(recover)).unwrap();
            assert_eq!(g.corp.deck[0].uid, recover);
            assert_eq!(g.runner.clicks, clicks - if grouped { 2 } else { 1 });
            assert_eq!(broken(&g), [true, !grouped, true]);
            let charges = g
                .activity()
                .events
                .iter()
                .filter_map(|e| match &e.fact {
                    crate::Occurrence::Broken {
                        indices, clicks, ..
                    } => Some((indices.clone(), *clicks)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            if grouped {
                assert_eq!(charges, [(vec![0], 1), (vec![2], 1)]);
            } else {
                assert_eq!(charges, [(vec![1], 1)]);
            }
        }
    }

    #[test]
    fn resumed_clicks_follow_the_two_selected_rows_when_a_prefix_appears() {
        let (mut g, target, _) = encounter("eli_1_0", "e3_feedback_implants");
        let first = active(&g).unwrap().row_id(0).unwrap();
        let second = active(&g).unwrap().row_id(1).unwrap();
        assert_ne!(first, second);
        let clicks = g.runner.clicks;
        g.manual_windows[Side::Runner as usize] = false;
        g.apply_break(
            Action::Encounter(Choice::ClickBreak(1)),
            &target,
            vec![0, 1],
        )
        .unwrap();
        assert!(g.offered_break().is_some());
        assert_eq!(g.runner.clicks, clicks - 1);
        install(&mut g, "warden_fatuma");
        encounter::refresh_rows(&mut g).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(g.runner.clicks, clicks - 2);
        let r = active(&g).unwrap();
        assert_eq!(r.row_index(first), Some(1));
        assert_eq!(r.row_index(second), Some(2));
        assert!(!r.subs[0].broken);
        assert!(r.subs[1].broken && r.subs[2].broken);
    }

    #[test]
    fn funding_does_not_purchase_a_recreated_grant_in_the_same_position() {
        let (mut g, target, _) = encounter("eli_1_0", "corroder");
        let warden = install(&mut g, "warden_fatuma");
        encounter::refresh_rows(&mut g).unwrap();
        let row = active(&g).unwrap().row_id(0).unwrap();
        for _ in 0..2 {
            g.apply(pump_action(&g)).unwrap();
        }
        current(&mut g).unwrap().credits = 1;
        g.manual_funding[Side::Runner as usize] = true;
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            .unwrap();
        g.apply_break(action, &target, vec![0]).unwrap();
        let mut g = restore(&g);
        assert!(g.actions().contains(&Action::Funding(1)));
        g.derez(warden).unwrap();
        encounter::refresh_rows(&mut g).unwrap();
        g.activate(warden, 0).unwrap();
        encounter::refresh_rows(&mut g).unwrap();
        assert_eq!(active(&g).unwrap().row_index(row), None);
        assert!(active(&g).unwrap().subs[0].granted);
        // A frozen board is still displayable, but live resumption must
        // reject the grant change before offering this split again.
        let saved = serde_json::to_vec(&g).unwrap();
        let mut stale: Game = serde_json::from_slice(&saved).unwrap();
        let formats = [g.formats[0].as_str(), g.formats[1].as_str()];
        stale.bind_recording("production-rules", formats).unwrap();
        assert!(stale.bind("production-rules", formats).is_err());
        assert_eq!(serde_json::to_vec(&stale).unwrap(), saved);
        let credits = g.runner.credits;
        assert!(g.apply(Action::Funding(1)).is_err());
        assert_eq!(serde_json::to_vec(&g).unwrap(), saved);
        assert_eq!(g.runner.credits, credits);
        let r = active(&g).unwrap();
        assert_eq!(r.credits, 1);
        assert!(r.subs.iter().all(super::breakers::live));
    }

    #[test]
    fn counter_tools_charge_once_per_batch_and_reject_a_stale_full_break() {
        let (mut g, ice, uid) = encounter("pharos", "endurance");
        g.piece_mut(uid).unwrap().power = 4;
        let full = Action::Encounter(Choice::FullBreak {
            uid,
            cost: 0,
            boost: 0,
        });
        let manual = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&full));
        assert_eq!(
            view::action(&g, &full)["breakCounter"],
            serde_json::json!({"type":"power","count":4})
        );
        assert_eq!(view::action(&g, &manual)["breakQuote"]["max"], 3);
        let mut poorer = restore(&g);
        poorer.piece_mut(uid).unwrap().power = 3;
        assert!(!poorer.actions().contains(&full));
        assert!(poorer.apply(full.clone()).is_err());
        assert!(
            poorer
                .apply_break(manual.clone(), &ice, vec![0, 1, 2])
                .is_err()
        );
        assert_eq!(poorer.piece(uid).unwrap().power, 3);
        poorer.apply_break(manual, &ice, vec![0, 2]).unwrap();
        assert_eq!(poorer.piece(uid).unwrap().power, 1);
        assert!(!active(&poorer).unwrap().subs[1].broken);
        for selected in [false, true] {
            let mut g = restore(&g);
            g.begin_recording();
            if selected {
                g.apply_break(Action::Ability { uid, index: 0 }, &ice, vec![0, 1, 2])
                    .unwrap();
            } else {
                g.apply(full.clone()).unwrap();
            }
            assert_eq!(g.piece(uid).unwrap().power, 0);
            assert!(
                active(&g)
                    .unwrap()
                    .subs
                    .iter()
                    .all(|s| s.broken && s.by == Some(uid))
            );
            let source = crate::Source::from(g.piece(uid).unwrap());
            let mut debits = Vec::new();
            let mut breaks = Vec::new();
            for e in &g.activity().events {
                match e.fact {
                    crate::Occurrence::Counter {
                        card,
                        kind: crate::CounterKind::Power,
                        delta: -2,
                        ..
                    } if card == source => debits.push(e.origin),
                    crate::Occurrence::Broken { source: card, .. } if card == source => {
                        breaks.push(e.origin)
                    }
                    _ => continue,
                }
                assert_eq!(e.origin.cause, crate::Cause::Card(source));
            }
            assert_eq!(debits.len(), 2);
            assert_ne!(debits[0].invocation, debits[1].invocation);
            assert_eq!(breaks, debits);
        }
    }

    #[test]
    fn quoted_boosts_buy_only_the_selected_row_even_when_a_full_break_is_available() {
        for (breaker, boost, price) in [("cleaver", 8, 1), ("battering_ram", 4, 2)] {
            let (mut g, ice, uid) = encounter("hadrians_wall", breaker);
            let pump = pump_action(&g);
            let before = g.runner.credits;
            let quote = view::action(&g, &pump);
            assert_eq!(
                quote["breakQuote"],
                serde_json::json!({
                    "ice": ice, "eligible":[0,1], "boost":boost, "price":price, "per":2, "max":2
                })
            );
            assert!(quote["fullBreakActivation"].is_null());
            let full = g
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
                .unwrap();
            assert!(g.apply_break(full, &ice, vec![1]).is_err());
            g.apply_break(pump.clone(), &ice, vec![1]).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.runner.credits, before - boost - price);
            assert!(view::action(&g, &pump)["breakQuote"].is_null());
            assert!(g.apply_break(pump, &ice, vec![0]).is_err());
            let r = active(&g).unwrap();
            assert_eq!(r.subs[1].by, Some(uid));
            assert!(!r.subs[0].broken);
            assert_eq!(strength(&g, uid), strength(&g, r.ice.unwrap()));
        }
    }

    #[test]
    fn a_legal_standalone_boost_cannot_start_an_unaffordable_or_incompatible_plan() {
        let (mut g, ice, _) = encounter("pharos", "cleaver");
        let pump = pump_action(&g);
        g.runner.credits = 4;
        assert!(g.actions().contains(&pump));
        assert!(view::action(&g, &pump)["breakQuote"].is_null());
        assert!(g.apply_break(pump.clone(), &ice, vec![1]).is_err());
        g.runner.credits = 5;
        assert_eq!(view::action(&g, &pump)["breakQuote"]["max"], 2);
        assert!(
            !g.actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::FullBreak { .. })))
        );
        assert!(g.apply_break(pump.clone(), &ice, vec![0, 1, 2]).is_err());
        assert_eq!(g.runner.credits, 5);
        g.apply_break(pump, &ice, vec![1, 2]).unwrap();
        assert_eq!(g.runner.credits, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, true]
        );

        let (mut g, ice, _) = encounter("hadrians_wall", "echelon");
        let pump = pump_action(&g);
        assert!(view::action(&g, &pump)["breakQuote"].is_null());
        assert!(g.apply_break(pump, &ice, vec![1]).is_err());
    }

    #[test]
    fn ordered_damage_requotes_all_remaining_breaks_after_prevention() {
        // Three boosts and the first break cost five. After preventing
        // one hit, the Runner can afford zero, one or both remaining rows.
        for (budget, complete, remaining) in [(9, false, 1), (10, false, 2), (12, true, 0)] {
            let (mut g, _, uid) = encounter("anansi", "creeper");
            g.runner.credits = budget;
            install(&mut g, "feedback_filter");
            let [first, second, third] = [1, 2, 3].map(|n| {
                let source = install(&mut g, "synth_dna_modification");
                let mut site = crate::Server::new(format!("remote{n}"));
                site.root.push(g.take(source).unwrap());
                g.servers.push(site);
                source
            });
            let grip = g.runner.hand.len();
            g.apply(Action::Encounter(Choice::FullBreak {
                uid,
                cost: 9,
                boost: 3,
            }))
            .unwrap();
            assert_eq!(g.runner.credits, budget - 5);
            g.apply(Action::Select(second)).unwrap();
            g.apply(Action::Prevent(1)).unwrap();
            assert_eq!(g.runner.credits, budget - 8);
            for next in [first, third] {
                let mut resumed = restore(&g);
                resumed.apply(Action::Select(next)).unwrap();
                if complete {
                    // Decline each remaining prevention offer to fund both breaks.
                    resumed.apply(Action::Prevent(0)).unwrap();
                    resumed.apply(Action::Prevent(0)).unwrap();
                }
                assert_eq!(resumed.runner.hand.len(), grip - 2);
                assert_eq!(resumed.runner.credits, remaining);
                let run = active(&resumed).unwrap();
                assert_eq!(run.phase, Window::EncounterIce);
                assert_eq!(
                    run.subs.iter().map(|s| s.broken).collect::<Vec<_>>(),
                    [true, complete, complete]
                );
                if budget == 10 {
                    let single = Action::Encounter(Choice::Break {
                        uid,
                        cost: 2,
                        count: BreakLimit::Fixed(1),
                    });
                    assert!(resumed.actions().contains(&single));
                }
            }
        }
    }

    #[test]
    fn full_break_resumes_each_activation_without_prepaying_the_remainder() {
        let (mut g, _, uid) = encounter("pharos", "cleaver");
        g.runner.credits = 6;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        let full = g.actions().into_iter().find(|a|
            matches!(a, Action::Encounter(Choice::FullBreak { uid: source, cost: 6, .. }) if *source == uid)
        ).unwrap();
        g.apply(full).unwrap();
        // Two pumps, then two activations breaking two rows and one row.
        // Keep both accounts available until the last payment.
        for (price, paid, power, broken, part) in [
            (2, 0, 3, 0, 1),
            (2, 2, 4, 0, 0),
            (1, 4, 5, 0, 0),
            (1, 5, 5, 2, 1),
        ] {
            g = restore(&g);
            assert_eq!(g.funding.as_ref().unwrap().cost, price);
            assert_eq!(g.runner.credits + active(&g).unwrap().credits, 8 - paid);
            assert_eq!(strength(&g, uid), Some(power));
            assert_eq!(
                active(&g).unwrap().subs.iter().filter(|s| s.broken).count(),
                broken
            );
            g.apply(Action::Funding(part)).unwrap();
        }
        assert!(g.funding.is_none());
        assert_eq!(g.runner.credits, 2);
        assert_eq!(active(&g).unwrap().credits, 0);
        assert!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .all(|s| s.broken && s.by == Some(uid))
        );
    }

    #[test]
    fn selective_pumps_and_break_each_resume_their_own_payment() {
        let (mut g, ice, uid) = encounter("pharos", "cleaver");
        let pump = pump_action(&g);
        g.runner.credits = 4;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        g.apply_break(pump, &ice, vec![1]).unwrap();
        for (cost, part, power) in [(2, 1, 3), (2, 0, 4), (1, 1, 5)] {
            g = restore(&g);
            assert_eq!(g.funding.as_ref().unwrap().cost, cost);
            assert_eq!(strength(&g, uid), Some(power));
            assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));

            let mut stale = g.clone();
            current(&mut stale).unwrap().subs[1].fired = true;
            assert!(stale.apply(Action::Funding(part)).is_err());
            assert_eq!(stale.runner.credits, g.runner.credits);
            assert_eq!(active(&stale).unwrap().credits, active(&g).unwrap().credits);
            g.apply(Action::Funding(part)).unwrap();
        }
        assert!(g.funding.is_none());
        assert_eq!(g.runner.credits, 1);
        assert_eq!(active(&g).unwrap().credits, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn manual_splits_resume_only_the_signed_rows_and_charge_once_per_activation() {
        let (mut g, target, _) = encounter("bran_1_0", "cleaver");
        loop {
            let menu = g.actions();
            if menu
                .iter()
                .any(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            {
                break;
            }
            let pump = pump_action(&g);
            g.apply(pump).unwrap();
        }
        g.runner.credits = 4;
        current(&mut g).unwrap().credits = 2;
        g.manual_funding[Side::Runner as usize] = true;
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Break { .. })))
            .unwrap();
        let before = g.generation;
        assert!(g.apply_break(action.clone(), "other", vec![0]).is_err());
        for bad in [vec![], vec![1, 0], vec![1, 1], vec![3]] {
            assert!(g.apply_break(action.clone(), &target, bad).is_err());
            assert_eq!(g.generation, before);
            assert_eq!(g.runner.credits, 4);
        }
        let mut partial = g.clone();
        partial
            .apply_break(action.clone(), &target, vec![1])
            .unwrap();
        partial.apply(Action::Funding(1)).unwrap();
        assert_eq!(active(&partial).unwrap().phase, Window::EncounterIce);
        assert_eq!(
            active(&partial)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
        assert!(
            partial
                .apply_break(action.clone(), &target, vec![1])
                .is_err()
        );

        g.apply_break(action, &target, vec![0, 1, 2]).unwrap();
        assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));
        let mut g = restore(&g);
        g.apply(Action::Funding(0)).unwrap();
        assert!(g.funding.is_some());
        assert_eq!(g.runner.credits, 3);
        let mut g = restore(&g);
        g.apply(Action::Funding(1)).unwrap();
        assert!(g.funding.is_none());
        assert!(active(&g).unwrap().subs.iter().all(|s| s.broken));
        assert_eq!(g.runner.credits, 3);
        assert_eq!(active(&g).unwrap().credits, 1);
    }

    #[test]
    fn hq_limit_applies_to_the_offer_and_counter_payment() {
        let (mut g, target, uid) = encounter("afshar", "endurance");
        g.piece_mut(uid).unwrap().power = 3;
        let action = Action::Ability { uid, index: 0 };
        assert_eq!(view::action(&g, &action)["breakQuote"]["max"], 1);
        assert!(g.apply_break(action.clone(), &target, vec![0, 1]).is_err());
        assert_eq!(g.piece(uid).unwrap().power, 3);
        g.apply_break(action, &target, vec![1]).unwrap();
        assert_eq!(g.piece(uid).unwrap().power, 1);
        assert!(active(&g).unwrap().subs[1].broken);
        assert!(!active(&g).unwrap().subs[0].broken);
    }

    #[test]
    fn click_break_cannot_overdraw() {
        let (mut g, target, _) = encounter("bran_1_0", "endurance");
        let action = Action::Encounter(Choice::ClickBreak(1));
        g.runner.clicks = 2;
        assert!(
            g.apply_break(action.clone(), &target, vec![0, 1, 2])
                .is_err()
        );
        g.apply_break(action, &target, vec![0, 2]).unwrap();
        assert_eq!(g.runner.clicks, 0);
        assert_eq!(
            active(&g)
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [true, false, true]
        );
    }
}
