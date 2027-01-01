//! A suspended caller keeps its place when a sibling is chosen, declined
//! or invalidated. Only executing an instruction adopts its recording scope.
use super::{Game, Stack, Task};
use crate::{
    Action, Event, InstallationId, InstructionId, Result, Side, Uid,
    effects::CostObservers,
    prevention, runner,
    triggers::{CorpInstruction, OrderKey, Schedule},
};

// The read-only slice and the stack's private edit borrow must find exactly
// the same group. In particular, collecting a cost parks BOTH seats and a
// grouped trace still owns every copy, even if its representative leaves.
macro_rules! observer_group {
    ($read:ident, $edit:ident, $item:ty, $owner:pat => $group:ident) => {
        pub(crate) fn $read(&self) -> &[$item] {
            match self {
                $owner => $group,
                _ => &[],
            }
        }

        fn $edit(&mut self) -> Option<&mut Vec<$item>> {
            match self {
                $owner => Some($group),
                _ => None,
            }
        }
    };
}

impl Task {
    observer_group!(corp_observers, corp_group_mut, CorpInstruction,
        Task::Triggers { remaining: corp, .. }
        | Task::CostObservers(CostObservers::Collecting { corp, .. }) => corp);
    observer_group!(runner_observers, runner_group_mut, runner::Trigger,
        Task::RunnerTriggers(pending)
        | Task::CostObservers(CostObservers::Collecting { pending, .. }
            | CostObservers::Components(pending)
            | CostObservers::OnePrice { pending, .. }) => pending);
    observer_group!(trace_observers, trace_group_mut, InstallationId,
        Task::TraceBids { reducers: Some(copies), .. } => copies);
}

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
    pub(crate) fn lose_observer(
        &mut self,
        card: crate::Source,
        loss: crate::triggers::Loss,
        run: Option<&crate::run::Run>,
    ) {
        use crate::triggers::{Loss, Observer};
        let uid = card.uid;
        for (slot, frame) in self.pending.iter_mut().enumerate() {
            // A source can leave while a different access owns priority.
            // Its parked instruction still belongs to the original window.
            let run = crate::run::queued_run(run, slot);
            if let Some(group) = frame.task.runner_group_mut() {
                group.retain(|t| {
                    t.source != uid
                        || (t.event == Event::BeforeTrace
                            && crate::trace::reducer_print(card.print))
                        || !loss.ends(
                            Observer::for_event(t.event, uid, run.and_then(|r| r.attack_source())),
                            card,
                            false,
                        )
                });
            }
            // Before a cost closes each component still owns its own event.
            let window = match &frame.task {
                Task::Triggers { event, subject, .. } => Some((*event, *subject)),
                _ => None,
            };
            if let Some(group) = frame.task.corp_group_mut() {
                group.retain(|t| {
                    let (event, subject) = window.unwrap_or((t.event, None));
                    t.source != uid
                        || !loss.ends(
                            t.observer(event, subject),
                            card,
                            run.and_then(|r| r.persistent_upgrade(uid, t.upgrade_handle))
                                .is_some(),
                        )
                });
            }
            // Keep an empty group final. An already paid reduction has its
            // own instruction and never depends on these candidates.
            if let Some(copies) = frame.task.trace_group_mut()
                && loss.ends(Observer::Active, card, false)
            {
                copies.retain(|copy| copy.uid != uid);
            }
            if loss != Loss::LeftPlay {
                continue;
            }
            match &mut frame.task {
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

    /// Each reaction keeps its own instruction identity and receipt.
    /// A swap redirects the drawn member for both seats. Otherwise a
    /// departing card can no longer be acted on by a waiting observer.
    pub(crate) fn change_draw(&mut self, side: Side, uid: Uid, new: Option<Uid>) {
        let keep = |event, target: &mut Uid| {
            if *target != uid || crate::state::draw::subject_owner(event) != Some(side) {
                return true;
            }
            if let Some(new) = new {
                *target = new;
                true
            } else {
                false
            }
        };
        for frame in &mut self.pending {
            if let Some(group) = frame.task.corp_group_mut() {
                group.retain_mut(|t| t.target.as_mut().is_none_or(|p| keep(t.event, &mut p.uid)));
            }
            if let Some(group) = frame.task.runner_group_mut() {
                group.retain_mut(|t| t.target.as_mut().is_none_or(|uid| keep(t.event, uid)));
            }
        }
    }
}
