//! A plan belongs to one pending list. The marker goes directly below its
//! task on the effect stack so a nested question never consumes the plan.
//! Run windows keep their equivalent marker next to the pending run list.
use super::*;
use crate::{Phase, PrintId, installation::CardVersion, turns::Batch};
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

/// The order currently available for review is also the only one the
/// player can stop. This address is local to a single decision.
enum OrderLocation {
    Stack(usize),
    Run,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Slot {
    uid: Uid,
    instruction: OrderKey,
    id: PrintId,
    #[serde(flatten)]
    version: CardVersion,
    installed: u32,
    rezzed: bool,
    faceup: bool,
    income: Option<i16>,
}

impl Slot {
    fn valid(&self, g: &Game) -> bool {
        g.order_piece(self.uid).as_deref().is_some_and(|p| {
            p.id == self.id
                && p.version() == self.version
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
    pub(crate) owner: Side,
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

    pub(crate) fn last_income(&self) -> Option<OrderKey> {
        self.remaining
            .last()
            .filter(|s| s.income.is_some())
            .map(|s| s.instruction)
    }

    pub(crate) fn expire(&mut self) {
        self.remaining.clear();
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
            // Run windows still require their entire instruction set.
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
            let p = self.order_piece(uid).ok_or(INVALID)?;
            let amount = if income {
                if event != Some(Event::TurnStarted) {
                    return Err(INVALID);
                }
                Some(
                    self.order_quote(&p, Event::TurnStarted)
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
                version: p.version(),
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
        // A group of fixed payouts stops at a fresh question. Its final
        // occurrence identifies the unconsumed suffix even after a prefix
        // settled. Never clear an unrelated plan on the stack.
        let last = match &batch {
            Batch::Order(order) => order.last_income(),
            _ => None,
        };
        let menu = self.perform(selected[0].clone(), batch)?;
        if last.is_some_and(|last| self.stop_income_at(last)) {
            return Ok(self.actions());
        }
        Ok(menu)
    }

    pub(crate) fn schedule(&mut self, plan: Schedule) -> Result<()> {
        if plan.is_empty() {
            return Ok(());
        }
        match self.phase {
            Phase::Choice if !self.corp_instructions().is_empty() => {
                self.before_top().defer(self, Task::Scheduled(plan));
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
        let mut plan = self.take_schedule(owner)?;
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

    /// These are precisely the locations covered by the original checkpoint
    /// bit. Suspended encounter state has its own enclosing representation.
    /// Do not extend this traversal to decide which instruction can run.
    fn order_markers(&self) -> impl Iterator<Item = (OrderLocation, &Schedule)> {
        self.run
            .iter()
            .filter_map(|r| r.schedule.as_ref().map(|s| (OrderLocation::Run, s)))
            .chain(
                self.queue
                    .iter()
                    .enumerate()
                    .rev()
                    .filter_map(|(i, task)| match task {
                        Task::Scheduled(plan) => Some((OrderLocation::Stack(i), plan)),
                        _ => None,
                    }),
            )
    }

    /// A parked or expired marker still occupies a checkpoint slot. Older
    /// readers check equality with bit 2, even for an empty suffix.
    pub fn requires_schedule_reader(&self) -> bool {
        self.order_markers().next().is_some()
    }

    /// The old bypass menu kept a separately signed single decline when a
    /// stack order was suspended. The child may add a joint decline alongside
    /// it. A run order of its own is handled by the ordinary bypass rules.
    pub(crate) fn preserve_single_bypass_decline(&self) -> bool {
        self.order_markers()
            .any(|(at, _)| matches!(at, OrderLocation::Stack(_)))
    }

    /// A nested access, encounter or run must leave the caller's stack
    /// intact. Removing a marker below it would also shift its return depth.
    pub(crate) fn stack_order(&self) -> Option<(usize, &Schedule)> {
        self.current_instructions()
            .find_map(|(i, task)| match task {
                Task::Scheduled(plan) => Some((i, plan)),
                _ => None,
            })
    }

    /// A scheduled sibling excludes joint replies for its group only.
    /// Nested instructions can have the same source, event and target.
    pub(crate) fn group_has_order(&self, mut ids: impl Iterator<Item = InstructionId>) -> bool {
        let Some((_, plan)) = self.stack_order() else {
            return false;
        };
        ids.any(|id| {
            plan.remaining
                .iter()
                .any(|s| s.instruction == OrderKey::Occurrence(id))
        })
    }

    fn review_order(&self, side: Side) -> Option<(OrderLocation, &Schedule)> {
        if self.is_finished() || side != self.side {
            return None;
        }
        let (location, plan) = match self.stack_order() {
            Some((i, plan)) => (OrderLocation::Stack(i), plan),
            None => (OrderLocation::Run, self.run.as_ref()?.schedule.as_ref()?),
        };
        (plan.owner == side && !plan.is_empty() && plan.remaining.iter().all(|s| s.valid(self)))
            .then_some((location, plan))
    }

    pub fn queued_order(
        &self,
        side: Side,
    ) -> Option<impl Iterator<Item = (Uid, Option<PrintId>)> + '_> {
        let (location, plan) = self.review_order(side)?;
        // Only the list immediately above this marker owns these subjects.
        let pending: &[crate::runner::Trigger] = match location {
            OrderLocation::Stack(i) => match self.queue.get(i + 1) {
                Some(Task::RunnerTriggers(pending)) => pending.as_slice(),
                _ => &[],
            },
            OrderLocation::Run => &[],
        };
        Some(plan.remaining.iter().map(move |slot| {
            let target = pending
                .iter()
                .find(|t| OrderKey::Occurrence(t.binding.id) == slot.instruction)
                .and_then(|t| t.public_subject(self))
                .map(|p| p.id);
            (slot.uid, target)
        }))
    }

    pub fn cancel_order(&mut self, side: Side) -> Result<Vec<Action>> {
        let (location, _) = self.review_order(side).ok_or(INVALID)?;
        let generation = self.generation.checked_add(1).ok_or("Decision limit")?;
        match location {
            OrderLocation::Stack(i) => self.cancel_scheduled_order(i)?,
            OrderLocation::Run => self.run.as_mut().ok_or(INVALID)?.schedule = None,
        }
        self.generation = generation;
        self.revealed.clear();
        self.looks.iter_mut().for_each(Vec::clear);
        Ok(self.actions())
    }
}

#[cfg(test)]
mod tests;
