//! A plan belongs to one pending list. The marker goes directly below its
//! task on the effect stack so a nested question never consumes the plan.
//! Run windows keep their equivalent marker next to the pending run list.
use super::*;
use crate::{Phase, PrintId, turns::Batch};
use std::collections::HashSet;

/// The client's two shortcuts have different promises about what can
/// remain pending when another choice interrupts the same window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerPlan {
    /// A permutation of every currently offered reaction.
    Order,
    /// A grouped pick from one offer, without crossing another question.
    Collect,
}

const INVALID: &str = "Invalid trigger selection";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Slot {
    uid: Uid,
    instruction: OrderKey,
    id: PrintId,
    handle: u64,
    installed: u32,
    rezzed: bool,
    faceup: bool,
    income: Option<i16>,
}

impl Slot {
    fn valid(&self, g: &Game) -> bool {
        g.piece(self.uid).is_some_and(|p| {
            p.id == self.id
                && p.handle == self.handle
                && p.installed == self.installed
                && p.rezzed == self.rezzed
                && p.faceup == self.faceup
                && self.income.is_none_or(|n| {
                    g.order_quote(p, Event::TurnStarted).and_then(|q| q.income) == Some(n)
                })
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Schedule {
    owner: Side,
    remaining: Vec<Slot>,
    /// A player can arrange the currently usable instructions while others
    /// wait for a target. A newly usable instruction invalidates that plan.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    ready_only: bool,
}

impl Schedule {
    pub(crate) fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    fn income(&self) -> bool {
        self.remaining.first().is_some_and(|s| s.income.is_some())
    }

    pub(crate) fn next(
        &mut self,
        g: &Game,
        live: impl Iterator<Item = InstructionId>,
    ) -> Option<InstructionId> {
        match self.advance(g, live.map(OrderKey::Occurrence))? {
            OrderKey::Occurrence(id) => Some(id),
            _ => None,
        }
    }

    pub(crate) fn next_replacement(&mut self, g: &Game, live: &[Uid]) -> Option<Uid> {
        let keys = live.iter().map(|&source| OrderKey::Replacement { source });
        match self.advance(g, keys)? {
            OrderKey::Replacement { source } => Some(source),
            _ => None,
        }
    }

    /// A full permutation expires if any source leaves or a new one becomes
    /// eligible. An income batch only promises to take the named payouts.
    fn advance(&mut self, g: &Game, live: impl Iterator<Item = OrderKey>) -> Option<OrderKey> {
        let mut sources = HashSet::new();
        // Validate the exact set of pending instruction identities.
        // Ambiguous occurrences are left for the player to resolve.
        for key in live {
            if !sources.insert(key) {
                return None;
            }
        }
        let first = self.remaining.first()?;
        if self.income() {
            if !sources.contains(&first.instruction) || !first.valid(g) {
                return None;
            }
        } else if self.remaining.len() != sources.len()
            || !self
                .remaining
                .iter()
                .all(|slot| sources.remove(&slot.instruction) && slot.valid(g))
        {
            return None;
        }
        Some(self.remaining.remove(0).instruction)
    }
}

impl Game {
    /// Authorize against one immutable, live menu. Never resolve a signed
    /// slot as an ordinary target, or identify repeated occurrences by title.
    fn order_batch(&self, selected: &[Action], plan: TriggerPlan) -> Result<Batch> {
        if plan == TriggerPlan::Collect
            && let Some(Action::Encounter(crate::run::Choice::SkipFaceup(_))) = selected.first()
        {
            return self.archive_declines(selected).map(Batch::DeclineArchives);
        }
        if plan == TriggerPlan::Collect && matches!(selected.first(), Some(Action::Name(_))) {
            return crate::effects::pile::event_batch(self, selected)
                .map(Batch::EventNames)
                .ok_or(INVALID);
        }
        let income = plan == TriggerPlan::Collect;
        if selected.is_empty() {
            return Err(INVALID);
        }
        let offered = self.actions();
        // Joint declines and other shortcuts are not pending effects.
        let required = offered.iter().filter_map(|a| self.order_binding(a)).count();
        let ready_only = !income && selected.len() != required;
        if required < 2 {
            return Err(INVALID);
        }
        if ready_only {
            // Only windows offering a filtered order support this shortcut.
            // Run and rig windows still require their entire instruction set.
            let ready = self
                .order_occurrences()
                .filter(|&(uid, event)| self.trigger_available(uid, event))
                .count();
            if ready < 2 || selected.len() != ready {
                return Err(INVALID);
            }
        }
        let mut seen = HashSet::new();
        let mut slots = Vec::with_capacity(selected.len());
        for action in selected {
            if offered.iter().filter(|&a| a == action).count() != 1 {
                return Err(INVALID);
            }
            let (instruction, uid, event) = self.order_binding(action).ok_or(INVALID)?;
            if !seen.insert(instruction)
                || (ready_only && !event.is_some_and(|e| self.trigger_available(uid, e)))
            {
                return Err(INVALID);
            }
            let p = self.piece(uid).ok_or(INVALID)?;
            let amount = if income {
                if event != Some(Event::TurnStarted) {
                    return Err(INVALID);
                }
                Some(
                    self.order_quote(p, Event::TurnStarted)
                        .and_then(|q| q.income)
                        .filter(|&n| n > 0)
                        .ok_or(INVALID)?,
                )
            } else {
                None
            };
            slots.push(Slot {
                uid,
                instruction,
                id: p.id,
                handle: p.handle,
                installed: p.installed,
                rezzed: p.rezzed,
                faceup: p.faceup,
                income: amount,
            });
        }
        // The ordinary answer consumes the first source. The remaining
        // sources share its rollback boundary, even if an effect fails.
        slots.remove(0);
        Ok(Batch::Order(Schedule {
            owner: self.side,
            remaining: slots,
            ready_only,
        }))
    }

    pub fn check_order(&self, selected: &[Action], plan: TriggerPlan) -> Result<()> {
        self.order_batch(selected, plan).map(drop)
    }

    pub fn apply_order(&mut self, selected: &[Action], plan: TriggerPlan) -> Result<Vec<Action>> {
        let batch = self.order_batch(selected, plan)?;
        let income = plan == TriggerPlan::Collect && matches!(batch, Batch::Order(_));
        let menu = self.perform(selected[0].clone(), batch)?;
        // A group of fixed payouts must stop at a fresh question.
        if income {
            self.queue
                .retain(|t| !matches!(t,Task::Scheduled(s) if s.income()));
        }
        Ok(menu)
    }

    pub(crate) fn schedule(&mut self, plan: Schedule) -> Result<()> {
        if plan.is_empty() {
            return Ok(());
        }
        match self.phase {
            Phase::Choice if !self.corp_instructions().is_empty() => {
                self.queue
                    .insert(self.queue.len() - 1, Task::Scheduled(plan));
            }
            Phase::Runner => self.queue.push(Task::Scheduled(plan)),
            _ if self.phase == Phase::Run || self.replacement_order().is_some() => {
                self.run.as_mut().ok_or(INVALID)?.schedule = Some(plan);
            }
            _ => return Err(INVALID),
        }
        Ok(())
    }

    pub(crate) fn scheduled(
        &mut self,
        owner: Side,
        live: impl Iterator<Item = (InstructionId, Uid, Event)>,
    ) -> Option<InstructionId> {
        if !matches!(self.queue.last(), Some(Task::Scheduled(plan)) if plan.owner == owner) {
            return None;
        }
        let Task::Scheduled(mut plan) = self.queue.pop()? else {
            return None;
        };
        let ready_only = plan.ready_only;
        let instruction = plan.next(
            self,
            live.filter_map(|(id, uid, event)| {
                (!ready_only || self.trigger_available(uid, event)).then_some(id)
            }),
        )?;
        if !plan.is_empty() {
            self.queue.push(Task::Scheduled(plan));
        }
        Some(instruction)
    }

    pub fn has_schedule(&self) -> bool {
        self.queue.iter().any(|t| matches!(t, Task::Scheduled(_)))
            || self.run.as_ref().is_some_and(|r| r.schedule.is_some())
    }

    fn schedule_index(&self, side: Side) -> Option<usize> {
        self.queue
            .iter()
            .rposition(|t| matches!(t,Task::Scheduled(plan) if plan.owner == side))
    }

    pub fn queued_order(
        &self,
        side: Side,
    ) -> Option<impl Iterator<Item = (Uid, Option<PrintId>)> + '_> {
        if self.is_finished() || side != self.side {
            return None;
        }
        let plan = match self.schedule_index(side).and_then(|i| self.queue.get(i)) {
            Some(Task::Scheduled(plan)) => plan,
            _ => self
                .run
                .as_ref()?
                .schedule
                .as_ref()
                .filter(|p| p.owner == side)?,
        };
        if !plan.remaining.iter().all(|s| s.valid(self)) {
            return None;
        }
        // Match the suspended instruction, never the first card sharing
        // its source. The trigger already owns the physical target.
        Some(plan.remaining.iter().map(move |slot| {
            let target = self.queue.iter().rev().find_map(|task| {
                let Task::RunnerTriggers(pending) = task else {
                    return None;
                };
                pending
                    .iter()
                    .find(|t| OrderKey::Occurrence(t.binding.id) == slot.instruction)
                    .and_then(|t| t.public_subject(self))
                    .map(|p| p.id)
            });
            (slot.uid, target)
        }))
    }

    pub fn cancel_order(&mut self, side: Side) -> Result<()> {
        if !self
            .queued_order(side)
            .is_some_and(|mut ids| ids.next().is_some())
        {
            return Err(INVALID);
        }
        let generation = self.generation.checked_add(1).ok_or("Decision limit")?;
        if let Some(i) = self.schedule_index(side) {
            self.queue.remove(i);
        } else if let Some(run) = self
            .run
            .as_mut()
            .filter(|r| r.schedule.as_ref().is_some_and(|s| s.owner == side))
        {
            run.schedule = None;
        } else {
            return Err(INVALID);
        }
        self.generation = generation;
        self.revealed.clear();
        self.looks.iter_mut().for_each(Vec::clear);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
