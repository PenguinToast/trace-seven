//! Frames are the work stack, even when the recorder is absent.
//! The encounter guard expires an unstarted reaction. The optional
//! scope only attributes facts after the frame gets control.
use crate::{
    Game,
    activity::{EventId, Origin},
    effects::Task,
};
use serde::{Deserialize, Serialize};

mod instructions;
mod reactions;
mod recording;
pub(crate) use recording::Scope;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Frame {
    task: Task,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<Scope>,
    /// Eligibility of an unstarted reaction is independent of its journal
    /// cause. Never inherit this guard in a continuation or paid effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encounter: Option<crate::run::EncounterOwner>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Stack {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) debits: Vec<crate::activity::OpenDebit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cascades: Option<Box<crate::run::cascade::Log>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Frame>,
    /// A lockdown resolves at the following Corp turn, after its final
    /// instruction has left the queue. Keep the play and its parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lockdown: Option<Box<Scope>>,
    /// Only a granted play still awaiting its announcement needs to
    /// remember the authorizing instruction across payment prompts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    grants: Vec<(u64, Origin)>,
    /// Only an explicitly designated public effect in the current decision
    /// may own a delayed cleanup. Usually at most one play is resolving.
    #[serde(skip)]
    resolutions: Vec<(u64, EventId)>,
    /// Only one priority answer can be outstanding. This resolution
    /// confirms that it actually ran, even when it produced no effect.
    #[serde(skip)]
    pub(crate) answer_committed: bool,
    /// Synchronous only. Each suspended task or prompt saves its own origin.
    #[serde(skip)]
    pub(crate) dispatch: Option<crate::effects::Dispatch>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    sequence: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current: Option<Scope>,
}

impl Stack {
    #[cfg(test)]
    pub(crate) fn pop(&mut self) -> Option<Task> {
        self.pop_instruction().map(|(task, _)| task)
    }

    pub(super) fn pop_instruction(&mut self) -> Option<(Task, Option<crate::run::EncounterOwner>)> {
        let pending = self.pending.pop()?;
        self.enter_scope(pending.scope);
        Some((pending.task, pending.encounter))
    }

    /// A manual or automatic order decision runs one instruction while
    /// leaving its siblings in place, so it does not pop the scheduled task.
    fn resume_pending(&mut self) {
        if let Some(pending) = self.pending.last() {
            self.enter_scope(pending.scope);
        }
    }

    /// An instruction that follows completion can still be caused by the
    /// original play, even though it no longer acts on the resolving copy.
    /// Preserve the invocation and parent without identifying a new slot.
    pub(crate) fn push_after_play(&mut self, task: Task) {
        self.pending.push(Frame {
            task,
            scope: self.current.map(Scope::print_only),
            encounter: None,
        });
    }

    /// Keep the original activation on AnnouncePlay while extra costs
    /// and any nested choices use only the print of the attempted play.
    pub(crate) fn before_announcement(&mut self, announcement: Task) {
        self.push(announcement);
        self.current = self.current.map(Scope::print_only);
    }

    pub(crate) fn push(&mut self, task: Task) {
        self.push_reaction(task, None);
    }

    pub(crate) fn push_reaction(
        &mut self,
        task: Task,
        encounter: Option<crate::run::EncounterOwner>,
    ) {
        self.pending.push(Frame {
            task,
            scope: self.current,
            encounter,
        });
    }

    /// New effects occupy the tail of the stack in reverse resolution
    /// order. Keep their relative order below the reactions already queued.
    pub(super) fn defer_effects(&mut self, depth: usize, count: usize) {
        self.pending[depth..].rotate_right(count);
    }

    /// Pay the entire cost before resolving payment observers. An event
    /// with additional costs queues AnnouncePlay below those costs. Keep
    /// those tasks on top while moving the observers above the announcement.
    pub(super) fn before_play(&mut self, tasks: std::ops::Range<usize>) {
        if tasks.is_empty() {
            return;
        }
        let end = if self
            .pending
            .get(tasks.end)
            .is_some_and(|p| matches!(p.task, Task::AnnouncePlay { .. }))
        {
            tasks.end + 1
        } else {
            self.pending.len()
        };
        self.pending[tasks.start..end].rotate_left(tasks.len());
    }

    pub(super) fn insert(&mut self, index: usize, task: Task) {
        self.pending.insert(
            index,
            Frame {
                task,
                scope: self.current,
                encounter: None,
            },
        );
    }

    pub(crate) fn extend(&mut self, tasks: impl IntoIterator<Item = Task>) {
        self.pending.extend(tasks.into_iter().map(|task| Frame {
            task,
            scope: self.current,
            encounter: None,
        }));
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
    pub(crate) fn len(&self) -> usize {
        self.pending.len()
    }
    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        self.pending.clear();
        self.grants.clear();
    }
    pub(crate) fn get(&self, i: usize) -> Option<&Task> {
        self.pending.get(i).map(|p| &p.task)
    }
    #[cfg(test)]
    pub(crate) fn get_mut(&mut self, i: usize) -> Option<&mut Task> {
        self.pending.get_mut(i).map(|p| &mut p.task)
    }
    pub(crate) fn last(&self) -> Option<&Task> {
        self.pending.last().map(|p| &p.task)
    }
    pub(crate) fn last_encounter(&self) -> Option<crate::run::EncounterOwner> {
        self.pending.last()?.encounter
    }
    #[cfg(test)]
    pub(crate) fn last_mut(&mut self) -> Option<&mut Task> {
        self.pending.last_mut().map(|p| &mut p.task)
    }
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &Task> + DoubleEndedIterator {
        self.pending.iter().map(|p| &p.task)
    }
    #[cfg(test)]
    pub(crate) fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Task> {
        self.pending.iter_mut().map(|p| &mut p.task)
    }
}

// Only live checkpoint binding can repair old instructions in place. A
// repair may not remove a frame, change its guard or overwrite its scope.
impl crate::state::Binding {
    pub(crate) fn tasks(self, stack: &mut Stack) -> impl Iterator<Item = &mut Task> {
        stack.pending.iter_mut().map(|p| &mut p.task)
    }

    pub(crate) fn task(self, stack: &mut Stack, slot: usize) -> Option<&mut Task> {
        stack.pending.get_mut(slot).map(|p| &mut p.task)
    }
}

impl Game {
    pub(crate) fn retire_finished_instructions(&mut self) {
        if self.is_finished() {
            self.queue.pending.clear();
            // A lethal additional cost can end the game before announcement.
            self.queue.grants.clear();
        }
    }

    // An intervention can change the relevant payload in this window.
    // Only ordinary resolution can consume an arbitrary frame.
    fn active_mut(&mut self, select: impl Fn(usize, &Task) -> bool) -> Option<&mut Task> {
        let (slot, _) = self.current_instructions().find(|(i, t)| select(*i, t))?;
        Some(&mut self.queue.pending[slot].task)
    }

    fn active_task_mut(&mut self, slot: usize) -> Option<&mut Task> {
        self.active_mut(|i, _| i == slot)
    }

    fn active_top_mut(&mut self) -> Option<&mut Task> {
        self.active_mut(|_, _| true)
    }
}
