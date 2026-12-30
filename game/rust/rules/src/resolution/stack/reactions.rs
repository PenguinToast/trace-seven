//! A suspended caller keeps its place when a sibling is chosen, declined
//! or invalidated. Only executing an instruction adopts its recording scope.
use super::{Game, Stack, Task};
use crate::{
    Action, Event, InstructionId, Result, Side, Uid, prevention, runner,
    triggers::{CorpInstruction, OrderKey, Schedule},
};

impl Game {
    // Eligibility depends on the suspended window. With no observers
    // reclaim the frame synchronously, without running it or its scope.
    fn observe_interrupt(&mut self, task: Task, event: Event) -> Result<Option<Task>> {
        self.queue.push(task);
        let mut pending = Vec::new();
        runner::collect_observers(self, &[Some(event)], None, &mut pending);
        if pending.is_empty() {
            return Ok(self.queue.pending.pop().map(|frame| frame.task));
        }
        runner::queue_observers(self, pending)?;
        Ok(None)
    }

    pub(crate) fn wait_before_tags(
        &mut self,
        window: runner::TagWindow,
        notify: Option<Uid>,
    ) -> Result<bool> {
        self.runner_state.tag_windows.push(window);
        if self
            .observe_interrupt(Task::FinishTags { notify }, Event::BeforeTag)?
            .is_none()
        {
            return Ok(true);
        }
        self.runner_state.tag_windows.pop();
        Ok(false)
    }

    pub(crate) fn wait_before_net(
        &mut self,
        hit: prevention::Pending,
    ) -> Result<Option<prevention::Pending>> {
        match self.observe_interrupt(Task::Prevent(Box::new(hit)), Event::BeforeNetDamage)? {
            Some(Task::Prevent(hit)) => Ok(Some(*hit)),
            None => Ok(None),
            _ => Err("Missing damage window"),
        }
    }

    pub(crate) fn take_ordered_trigger(
        &mut self,
        event: Event,
        action: Action,
    ) -> Result<(CorpInstruction, Option<Uid>, Option<InstructionId>)> {
        let (pending, _) = self.pending_corp_group().ok_or("No pending abilities")?;
        if pending != event {
            return Err("Unexpected trigger event");
        }
        let Some(Task::Triggers {
            subject, remaining, ..
        }) = self.active_top_mut()
        else {
            return Err("No pending abilities");
        };
        let i = remaining
            .iter()
            .position(|t| t.action() == action)
            .ok_or("Unknown trigger instruction")?;
        let t = remaining.remove(i);
        let sibling = remaining.first().map(|t| t.binding.id);
        let subject = *subject;
        self.queue.resume_pending();
        Ok((t, subject, sibling))
    }

    pub(crate) fn decline_corp_siblings(&mut self, action: &Action) -> Result<()> {
        if self.decline_window().as_ref() != Some(action) {
            return Err("No matching reactions");
        }
        let Some(Task::Triggers { remaining, .. }) = self.active_top_mut() else {
            return Err("Missing reaction window");
        };
        remaining.clear();
        Ok(())
    }

    pub(crate) fn decline_encounter_siblings(&mut self, source: Uid) -> Result<()> {
        if self.joint_encounter_decline() != Some(source) {
            return Err("No matching encounter copies");
        }
        // The Runner's direct question owns this entire group. Declining
        // the siblings does not execute their frame.
        self.queue.pending.pop();
        Ok(())
    }

    pub(crate) fn take_schedule(&mut self, owner: Side) -> Option<Schedule> {
        let (_, Task::Scheduled(plan)) = self.current_instructions().next()? else {
            return None;
        };
        if plan.owner != owner {
            return None;
        }
        let (Task::Scheduled(plan), _) = self.queue.pop_instruction()? else {
            unreachable!()
        };
        Some(plan)
    }

    pub(crate) fn cancel_scheduled_order(&mut self, slot: usize) -> Result<()> {
        if !self
            .stack_order()
            .is_some_and(|(i, plan)| i == slot && plan.owner == self.side)
        {
            return Err("Missing scheduled order");
        }
        self.queue.pending.remove(slot);
        Ok(())
    }

    // Income lasts only until the next question. If that question opened
    // a child run, expire the exact unpaid suffix in place. Removing a
    // dormant frame would change the child's saved return depth.
    pub(crate) fn stop_income_at(&mut self, last: OrderKey) -> bool {
        let Some(slot) = self.queue.iter().rposition(
            |task| matches!(task, Task::Scheduled(plan) if plan.last_income() == Some(last)),
        ) else {
            return false;
        };
        if self.stack_order().is_some_and(|(i, _)| i == slot) {
            self.queue.pending.remove(slot);
        } else if let Task::Scheduled(plan) = &mut self.queue.pending[slot].task {
            plan.expire();
        }
        true
    }
}

impl Stack {
    /// Departure expires unchosen observers and outstanding costs on
    /// this installation, even in a parked caller. Earlier saves name
    /// those costs by UID alone. Preserve the frame and all paid effects.
    pub(crate) fn retire_installation(
        &mut self,
        uid: Uid,
        expired: impl Fn(&runner::Trigger) -> bool,
    ) {
        for frame in &mut self.pending {
            match &mut frame.task {
                Task::RunnerTriggers(pending) => pending.retain(|t| t.source != uid || !expired(t)),
                Task::CostObservers(group) => group
                    .pending_mut()
                    .retain(|t| t.source != uid || !expired(t)),
                Task::ResolveInterface(payment) => payment.retire_sacrifice(uid),
                Task::Breach(breach) => breach.retire_sacrifice(uid),
                Task::PowerTrashAccess {
                    source, retired, ..
                }
                | Task::PayTrade {
                    source, retired, ..
                } if *source == uid => *retired = true,
                _ => {}
            }
        }
    }

    /// Only a draw replacement transfers pending draw occurrences. All
    /// other movement leaves the original target and its causal event.
    pub(crate) fn replace_draw(&mut self, uid: Uid, other: Uid) {
        for frame in &mut self.pending {
            let Task::Triggers { remaining, .. } = &mut frame.task else {
                continue;
            };
            for instruction in remaining {
                if instruction.event == Event::CorpCardDrawn
                    && let Some(target) = &mut instruction.target
                    && target.uid == uid
                {
                    target.uid = other;
                }
            }
        }
    }
}
