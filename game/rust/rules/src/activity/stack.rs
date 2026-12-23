//! Each suspended instruction retains the scope in which it was scheduled.
//! Popping a reaction restores its own parent, so sibling triggers never
//! acquire one another's effects as causes. A prompt suspends the current
//! scope until its answer, even when the game is saved and reopened.
use super::{Cause, JournalEntry, Occurrence, Origin, Rule, Source};
use crate::effects::Task;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Scope {
    origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pending {
    task: Task,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<Scope>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Stack {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Pending>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    sequence: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current: Option<Scope>,
}

impl Stack {
    fn next(&mut self) -> u64 {
        self.sequence += 1;
        self.sequence
    }

    fn scope(&mut self, cause: Cause, parent: Option<u64>) -> Scope {
        Scope {
            origin: Origin {
                invocation: self.next(),
                cause,
            },
            parent,
        }
    }

    pub(crate) fn source(&self, uid: crate::Uid) -> Option<Source> {
        self.current?.origin.cause.source().filter(|c| c.uid == uid)
    }

    /// Invocations and facts share one sequence. A suspended play can
    /// reference its original announcement. An action may reference its
    /// previous fact. Keep only the anchors needed by live continuations.
    pub(super) fn pending_receipts(&self) -> impl Iterator<Item = u64> + '_ {
        self.current
            .iter()
            .chain(self.pending.iter().filter_map(|p| p.scope.as_ref()))
            .filter_map(|s| match s.origin.cause {
                Cause::Play(_) => Some(s.origin.invocation),
                Cause::Rule(Rule::Action) => s.parent,
                _ => None,
            })
    }

    pub(super) fn start(&mut self, cause: Cause) {
        self.current = Some(self.scope(cause, None));
    }

    /// A passive reward is its own invocation, caused by this payment or
    /// reveal. Subsequent instructions still belong to the original action.
    pub(super) fn record_modifier(&mut self, source: Source, fact: Occurrence) -> JournalEntry {
        let invocation = self.current;
        self.current = Some(self.scope(Cause::Card(source), invocation.and_then(|s| s.parent)));
        let entry = self.record(fact);
        self.current = invocation;
        entry
    }

    pub(super) fn record(&mut self, fact: Occurrence) -> JournalEntry {
        if self.current.is_none() {
            self.start(Cause::Rule(Rule::Setup));
        }
        let id = self.next();
        let scope = self.current.as_mut().expect("active invocation");
        let parent = scope.parent.replace(id);
        // A nested trigger may interrupt this invocation before its remaining
        // instructions resume. Preserve the last actual effect, even on disk.
        for pending in self.pending.iter_mut().rev() {
            if let Some(saved) = &mut pending.scope
                && saved.origin == scope.origin
            {
                saved.parent = Some(id);
            }
        }
        JournalEntry {
            id,
            parent,
            origin: scope.origin,
            fact,
        }
    }

    pub(crate) fn extend_card(
        &mut self,
        card: Option<Source>,
        nested: bool,
        tasks: impl Iterator<Item = Task>,
    ) {
        let mut tasks = tasks.peekable();
        if tasks.peek().is_none() {
            return;
        }
        let scope = match card {
            Some(source) if nested || self.source(source.uid).is_none() => {
                Some(self.scope(Cause::Card(source), self.current.and_then(|s| s.parent)))
            }
            _ => self.current,
        };
        self.pending
            .extend(tasks.map(|task| Pending { task, scope }));
    }

    pub(crate) fn pop(&mut self) -> Option<Task> {
        let Pending { task, scope } = self.pending.pop()?;
        if scope.map(|s| s.origin) != self.current.map(|s| s.origin) {
            self.current = scope;
        }
        Some(task)
    }

    pub(crate) fn push(&mut self, task: Task) {
        self.pending.push(Pending {
            task,
            scope: self.current,
        });
    }

    /// Place a continuation below newly queued reactions without changing
    /// the causal scope of any instruction in the stack.
    pub(crate) fn defer_last(&mut self, depth: usize) {
        self.pending[depth..].rotate_right(1);
    }

    pub(crate) fn insert(&mut self, index: usize, task: Task) {
        self.pending.insert(
            index,
            Pending {
                task,
                scope: self.current,
            },
        );
    }

    pub(crate) fn extend(&mut self, tasks: impl IntoIterator<Item = Task>) {
        self.pending.extend(tasks.into_iter().map(|task| Pending {
            task,
            scope: self.current,
        }));
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
    pub(crate) fn len(&self) -> usize {
        self.pending.len()
    }
    pub(crate) fn clear(&mut self) {
        self.pending.clear();
    }
    pub(crate) fn get(&self, i: usize) -> Option<&Task> {
        self.pending.get(i).map(|p| &p.task)
    }
    pub(crate) fn last(&self) -> Option<&Task> {
        self.pending.last().map(|p| &p.task)
    }
    pub(crate) fn last_mut(&mut self) -> Option<&mut Task> {
        self.pending.last_mut().map(|p| &mut p.task)
    }
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &Task> + DoubleEndedIterator {
        self.pending.iter().map(|p| &p.task)
    }
    pub(crate) fn iter_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Task> {
        self.pending.iter_mut().map(|p| &mut p.task)
    }
    pub(crate) fn retain(&mut self, keep: impl Fn(&Task) -> bool) {
        self.pending.retain(|p| keep(&p.task));
    }
    pub(crate) fn remove(&mut self, i: usize) {
        self.pending.remove(i);
    }
}
