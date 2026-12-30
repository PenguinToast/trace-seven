//! A multi-part cost earns one simultaneous window. Keep each seat's
//! occurrences and their causes together until the last debit, including
//! when another cost is waiting on exactly the same event underneath.
use super::Boundary;
use crate::{Event, EventRef, Game, Result, effects::Task, runner, triggers::CorpInstruction};
use serde::{Deserialize, Serialize};

/// Declare the debits before executing any of them. The terms live for
/// one call. Once a cost pauses, the stack alone owns the remaining work.
#[must_use]
pub(crate) struct Cost<D> {
    debit: D,
    components: usize,
}

pub(crate) fn debit<D: FnOnce(&mut Game) -> Result<()>>(debit: D) -> Cost<D> {
    Cost {
        debit,
        components: 1,
    }
}

pub(crate) fn optional<T>(
    term: Option<T>,
    charge: impl FnOnce(&mut Game, T) -> Result<()>,
) -> Cost<impl FnOnce(&mut Game) -> Result<()>> {
    Cost {
        components: usize::from(term.is_some()),
        debit: move |g: &mut Game| term.map_or(Ok(()), |t| charge(g, t)),
    }
}

pub(crate) fn credits(
    amount: i16,
    charge: impl FnOnce(&mut Game, i16) -> Result<()>,
) -> Cost<impl FnOnce(&mut Game) -> Result<()>> {
    // A zero price can still own a bill, receipt or validation. Only an
    // absent term skips execution. No spend is earned for zero credits.
    Cost {
        components: usize::from(amount != 0),
        debit: move |g: &mut Game| charge(g, amount),
    }
}

pub(crate) fn each<I: IntoIterator>(
    terms: I,
    mut charge: impl FnMut(&mut Game, I::Item) -> Result<()>,
) -> Cost<impl FnOnce(&mut Game) -> Result<()>>
where
    I::IntoIter: ExactSizeIterator,
{
    let mut items = terms.into_iter();
    Cost {
        components: items.len(),
        debit: move |g: &mut Game| {
            while let Some(item) = items.next() {
                component(g, items.len() != 0, |g| charge(g, item))?;
            }
            Ok(())
        },
    }
}

/// A selected payment has a known size even before the copies are
/// chosen. Keep its observer window across the picker. Two damage events
/// are separate components even when the first suspends for replacement.
pub(crate) fn steal_parts(
    tax: u8,
    printed: Option<crate::run::StealPart>,
) -> Cost<impl FnOnce(&mut Game) -> Result<()>> {
    use crate::run::StealPart;
    let (first, next) = if tax > 0 {
        (Some(StealPart::Net(tax)), printed)
    } else {
        (printed, None)
    };
    let components = first
        .iter()
        .chain(&next)
        .map(|part| match part {
            StealPart::Shuffle { count, .. } => usize::from(*count),
            StealPart::Net(_) | StealPart::Trash(_) => 1,
        })
        .sum();
    Cost {
        components,
        debit: move |g: &mut Game| {
            if let Some(part) = next {
                g.continue_cost(part)?;
            }
            first.map_or(Ok(()), |part| part.resume(g))
        },
    }
}

/// A required Stealth credit and the remaining credits are two stages
/// of one spend. The balance is a task because it can require input.
pub(crate) fn restricted(
    g: &mut Game,
    source: crate::Uid,
    price: i16,
    paid: impl FnOnce(&mut Game, Boundary, Option<EventRef>) -> Result<()>,
) -> Result<()> {
    let caller = g.before_cost();
    let balance = (price > 1).then(|| price - 1);
    if balance.is_some() {
        collect(g, Spends::OnePrice { observed: false });
        g.runner_state.interface_payments = true;
    }
    let receipt = crate::pay::ability_payment(g, source, 1, true)?;
    g.during_event(receipt, |g| {
        if let Some(cost) = balance {
            g.queue.push(Task::AbilityBalance { source, cost });
        }
        paid(g, caller, receipt)
    })
}

/// Keep a second component under the receipt of the first. The same
/// debit order applies when recording is off and the receipt is absent.
pub(crate) fn linked(
    g: &mut Game,
    first: impl FnOnce(&mut Game) -> Result<Option<EventRef>>,
    next: impl FnOnce(&mut Game, Boundary) -> Result<()>,
) -> Result<()> {
    let caller = g.before_cost();
    collect(g, Spends::Separate);
    let receipt = component(g, true, first)?;
    g.during_event(receipt, |g| next(g, caller))
}

fn collect(g: &mut Game, spends: Spends) {
    g.queue
        .push(Task::CostObservers(CostObservers::new(spends)));
}

/// A non-final component must return to its own collector. A child
/// asking a question has to take ownership of the unpaid tail instead.
fn component<T>(
    g: &mut Game,
    more: bool,
    charge: impl FnOnce(&mut Game) -> Result<T>,
) -> Result<T> {
    if !more {
        return charge(g);
    }
    let at = g.boundary();
    let owner = g.answer_owner();
    let result = charge(g)?;
    if g.boundary() != at || g.answer_owner() != owner || g.top_cost_mut().is_none() {
        return Err("Unfinished cost component");
    }
    Ok(result)
}

impl<D: FnOnce(&mut Game) -> Result<()>> Cost<D> {
    /// Distinct debits, even of the same resource, earn separate
    /// occurrences. Both sets of observers wait for this cost to finish.
    pub(crate) fn and(
        self,
        next: Cost<impl FnOnce(&mut Game) -> Result<()>>,
    ) -> Cost<impl FnOnce(&mut Game) -> Result<()>> {
        Cost {
            components: self.components.saturating_add(next.components),
            debit: move |g: &mut Game| {
                component(g, self.components > 0 && next.components > 0, self.debit)?;
                (next.debit)(g)
            },
        }
    }

    pub(crate) fn pay(self, g: &mut Game) -> Result<Boundary> {
        let caller = g.before_cost();
        if self.components > 1 {
            collect(g, Spends::Separate);
        }
        (self.debit)(g)?;
        Ok(caller)
    }

    /// The continuation is already queued.
    pub(crate) fn settle(self, g: &mut Game) -> Result<()> {
        self.pay(g).map(drop)
    }

    /// Only the final term can open another funding choice, cost picker
    /// or interrupt. It receives this cost's original return boundary.
    pub(crate) fn finish_with(
        self,
        g: &mut Game,
        last: impl FnOnce(&mut Game, Boundary) -> Result<()>,
    ) -> Result<()> {
        let caller = g.before_cost();
        self.and(debit(|g| last(g, caller))).settle(g)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CostObservers {
    Collecting {
        pending: Vec<runner::Trigger>,
        spends: Spends,
        corp: Vec<CorpInstruction>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<crate::run::StealPart>,
    },
    // Earlier saves kept up to one adjacent Corp window on a split.
    Components(Vec<runner::Trigger>),
    OnePrice {
        pending: Vec<runner::Trigger>,
        outside_spent: bool,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Spends {
    Separate,
    OnePrice { observed: bool },
}

impl CostObservers {
    fn new(spends: Spends) -> Self {
        Self::Collecting {
            pending: Vec::new(),
            spends,
            corp: Vec::new(),
            next: None,
        }
    }

    pub(crate) fn collect(&mut self, more: Vec<runner::Trigger>) {
        self.pending_mut().extend(more);
    }

    pub(crate) fn observers(&self) -> &[runner::Trigger] {
        let (Self::Collecting { pending, .. }
        | Self::Components(pending)
        | Self::OnePrice { pending, .. }) = self;
        pending
    }

    /// A Stealth allocation and the balance of the same price count once.
    pub(crate) fn outside_spend(&mut self) -> bool {
        match self {
            Self::Components(_)
            | Self::Collecting {
                spends: Spends::Separate,
                ..
            } => true,
            Self::OnePrice { outside_spent, .. }
            | Self::Collecting {
                spends:
                    Spends::OnePrice {
                        observed: outside_spent,
                    },
                ..
            } => !std::mem::replace(outside_spent, true),
        }
    }

    pub(crate) fn pending_mut(&mut self) -> &mut Vec<runner::Trigger> {
        let (Self::Collecting { pending, .. }
        | Self::Components(pending)
        | Self::OnePrice { pending, .. }) = self;
        pending
    }

    pub(crate) fn finish(mut self, g: &mut Game) -> Result<()> {
        if let Self::Collecting { next, .. } = &mut self
            && let Some(part) = next.take()
        {
            g.queue.push(Task::CostObservers(self));
            return part.resume(g);
        }
        let (pending, corp) = match self {
            Self::Collecting { pending, corp, .. } => {
                let event = corp.first().map(|t| t.event);
                let boundary = event.map(|event| {
                    let boundary = g.boundary();
                    g.queue_instructions(event, None, corp);
                    boundary
                });
                (pending, boundary)
            }
            Self::Components(pending) | Self::OnePrice { pending, .. } => (
                pending,
                g.queue.last().is_some_and(outside).then(|| g.before_top()),
            ),
        };
        runner::finish_cost_group(g, pending, corp)
    }
}

impl Task {
    pub(crate) fn corp_observers(&self) -> &[CorpInstruction] {
        match self {
            Self::Triggers { remaining, .. } => remaining,
            Self::CostObservers(CostObservers::Collecting { corp, .. }) => corp,
            _ => &[],
        }
    }
}

fn outside(task: &Task) -> bool {
    matches!(
        task,
        Task::Triggers {
            event: Event::OutsideSpent,
            ..
        }
    )
}

impl Boundary {
    /// Older split allocations also kept a spending window adjacent
    /// to the collector. Never search past a child for either form.
    pub(crate) fn owns_group(&self, g: &Game) -> bool {
        let mut tasks = g.queue.iter().skip(self.depth);
        match tasks.next_back() {
            Some(Task::CostObservers(CostObservers::Collecting { .. })) => tasks.next().is_none(),
            Some(Task::CostObservers(_)) => {
                tasks.next().is_none_or(outside) && tasks.next().is_none()
            }
            _ => false,
        }
    }
}

impl Game {
    /// Older saves could stop at the installed-card picker before there
    /// was a collector. Rejoin a live cost or supply only its missing
    /// collection step. Never join a different instruction's payment.
    pub(crate) fn resume_steal_selection(
        &mut self,
        source: crate::Uid,
        pay: impl FnOnce(&mut Game) -> Result<()>,
    ) -> Result<()> {
        if matches!(self.current_instructions().next(), Some((_, Task::CompleteSteal(uid))) if *uid == source)
        {
            collect(self, Spends::Separate);
        }
        pay(self)
    }

    /// A replacement or a choice of losses may suspend one component.
    /// Finish the charge before releasing any payment reactions.
    pub(crate) fn continue_cost(&mut self, part: crate::run::StealPart) -> Result<()> {
        let Some(CostObservers::Collecting { next, .. }) = self.top_cost_mut() else {
            return Err("Missing cost group");
        };
        if next.is_some() {
            return Err("Pending cost component");
        }
        *next = Some(part);
        Ok(())
    }

    /// Only the collector on top can acquire these occurrences.
    pub(crate) fn collecting_corp_reactions(&mut self) -> Option<&mut Vec<CorpInstruction>> {
        match self.top_cost_mut()? {
            CostObservers::Collecting { corp, .. } => Some(corp),
            _ => None,
        }
    }

    /// CR 9.2.8. A click, credit, trash and damage payment can each earn
    /// Corp reactions. The controller chooses their order in one window.
    pub(crate) fn corp_cost_reactions(
        &mut self,
        event: Event,
        receipt: Option<EventRef>,
        mut pending: Vec<CorpInstruction>,
    ) -> Result<()> {
        if pending.is_empty() {
            return Ok(());
        }
        if let Some(corp) = self.collecting_corp_reactions() {
            for t in &mut pending {
                t.payment = receipt;
            }
            corp.append(&mut pending);
            Ok(())
        } else if self.top_cost_mut().is_some() {
            // Preserve a partly paid split from an earlier save.
            self.before_top().defer_effects(self, |g| {
                g.queue_instructions(event, None, pending);
                Ok(())
            })
        } else {
            self.queue_instructions(event, None, pending);
            Ok(())
        }
    }
}
