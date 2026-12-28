//! Each suspended instruction retains the scope in which it was scheduled.
//! Popping a reaction restores its own parent, so sibling triggers never
//! acquire one another's effects as causes. A prompt suspends the current
//! scope until its answer, even when the game is saved and reopened.
use super::{
    Activation, Cause, EventId, EventRef, JournalEntry, Occurrence, Origin, Receipt, Rule, Source,
};
use crate::effects::Task;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Scope {
    origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<EventId>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    announced: bool,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    play_clicks: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    click_target: Option<crate::Uid>,
    /// A subroutine selection or its prevention may interrupt a paid break.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    break_paid: BreakPrice,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum BreakPrice {
    #[default]
    Free,
    Credits(u16),
    Clicks(u8),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pending {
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
    pub(super) debits: Vec<super::settlement::OpenDebit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cascades: Option<Box<crate::run::cascade::Log>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Pending>,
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

impl crate::Game {
    /// Start a distinct invocation under the currently designated event.
    /// A prompt may separate the authorization from the first child fact.
    pub(crate) fn start_nested_source(
        &mut self,
        uid: crate::Uid,
        cause: fn(Source) -> Cause,
    ) -> Option<Origin> {
        self.activity.as_ref()?;
        let card = self.piece(uid).map(Source::from)?;
        let activation = self.activation(cause(card));
        let child = self.queue.scope(activation, self.queue.current_parent());
        self.queue.current = Some(child);
        Some(child.origin)
    }

    /// Capture the granting action before starting the child's separate
    /// activation. Ordinary click plays never call this path.
    pub(crate) fn start_granted_play(&mut self, uid: crate::Uid) {
        let grant = self.queue.origin();
        let Some(play) = self.start_nested_source(uid, Cause::Play) else {
            return;
        };
        if let Some(grant) = grant
            && matches!(grant.cause, Cause::Play(card) | Cause::Subroutine(card) | Cause::Card(card) if card.uid != uid)
        {
            self.queue.grants.push((play.invocation, grant));
            if let Some(log) = &mut self.queue.cascades {
                log.grant_play(grant.invocation, play.invocation);
            }
        }
    }

    /// Paid plays open the invocation before the first debit. A free grant
    /// may reach the resolving zone without having paid anything at all.
    pub(crate) fn enter_resolving_play(&mut self, card: Source) {
        if self.activity.is_some()
            && !matches!(self.queue.origin().map(|o| o.cause), Some(Cause::Play(p)) if p == card)
        {
            self.start_granted_play(card.uid);
        }
    }

    /// A play remains responsible for its continuous effects between
    /// decisions, including after a run ends and while a nested play runs.
    /// Only the closing instruction for that physical copy owns its origin.
    pub fn resolving_plays(&self) -> impl Iterator<Item = Origin> + '_ {
        self.queue.pending.iter().filter_map(|pending| {
            let Task::FinishPlay { owner, source, .. } = &pending.task else {
                return None;
            };
            let origin = pending.scope?.origin;
            let Cause::Play(card) = origin.cause else {
                return None;
            };
            (*source == card.uid
                && self
                    .player(*owner)
                    .resolving
                    .iter()
                    .any(|p| Source::from(p) == card))
            .then_some(origin)
        })
    }

    /// Apply a rule within an instruction. Descendant tasks retain the rule
    /// while the caller continues in the original invocation afterwards.
    pub(crate) fn during_rule<T>(&mut self, rule: Rule, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = self.queue.suspend();
        self.start_rule(rule);
        let result = f(self);
        self.queue.resume(previous);
        result
    }

    /// Schedule a reaction to a specific event. Instructions copy this parent
    /// when queued. Restore the original parent afterwards without undoing a
    /// cost consumed by the enclosing action or a newly opened invocation.
    pub(crate) fn during_event<T>(
        &mut self,
        event: Option<EventRef>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let Some(event) = event else {
            return f(self);
        };
        let previous = self.queue.current;
        let scoped = self
            .queue
            .current
            .get_or_insert(Scope::new(event.origin, None));
        scoped.parent = Some(event.id);
        let origin = scoped.origin;
        let result = f(self);
        if let Some(current) = &mut self.queue.current
            && current.origin == origin
            && current.parent == Some(event.id)
        {
            if let Some(previous) = previous {
                current.parent = previous.parent;
            } else {
                self.queue.current = None;
            }
        }
        result
    }

    /// A public print can own an effect without exposing the copy entering
    /// a private zone. Keep its causal parent and original physical source
    /// in the journal, without consuming a pending play's clicks or ID.
    pub(crate) fn with_print_source<T>(
        &mut self,
        card: Source,
        effect: impl FnOnce(&mut Self) -> T,
    ) -> T {
        // A variable play can charge a non-credit cost synchronously,
        // before its copy even enters the resolving zone.
        if let Some(play) = self.queue.current
            && play.origin.cause == Cause::Play(card)
        {
            self.queue.current = Some(play.print_only());
            let result = effect(self);
            self.queue.current = Some(play);
            return result;
        }
        self.with_source(Cause::PrintOnly(card), effect)
    }

    /// Give a synchronous reaction its own cause, preserving the enclosing
    /// event and restoring its invocation when the reaction finishes.
    pub(crate) fn with_source<T>(
        &mut self,
        cause: Cause,
        effect: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.queue.current;
        if self.activity.is_some() {
            let parent = self.queue.current_parent();
            let activation = self.activation(cause);
            self.queue.current = Some(self.queue.scope(activation, parent));
        }
        let result = effect(self);
        self.queue.current = previous;
        result
    }
}

impl Scope {
    /// An attempted play can pay extra costs before its announcement or
    /// perform cleanup after leaving play. Neither grants a public slot.
    fn print_only(mut self) -> Self {
        if let Cause::Play(card) = self.origin.cause {
            self.origin.cause = Cause::PrintOnly(card);
            self.origin.public_slot = false;
        }
        self
    }

    pub(crate) fn receipts(&self) -> impl Iterator<Item = Receipt> {
        std::iter::once(Receipt::Invocation(self.origin.invocation))
            .chain(self.parent.map(Receipt::Event))
    }

    fn new(origin: Origin, parent: Option<EventId>) -> Self {
        Self {
            origin,
            parent,
            announced: false,
            play_clicks: 0,
            click_target: None,
            break_paid: BreakPrice::Free,
        }
    }
}

impl Stack {
    pub(super) fn reset_resolutions(&mut self) {
        self.resolutions.clear();
        self.answer_committed = false;
    }

    pub(super) fn resolved_by(&mut self, event: EventRef) {
        if !matches!(event.origin.cause, Cause::Play(_)) || self.origin() != Some(event.origin) {
            return;
        }
        self.resolve_play(event.origin.invocation, event.id);
    }

    pub(super) fn resolve_play(&mut self, invocation: u64, event: EventId) {
        if let Some((_, owner)) = self
            .resolutions
            .iter_mut()
            .rev()
            .find(|(id, _)| *id == invocation)
        {
            *owner = event;
        } else {
            self.resolutions.push((invocation, event));
        }
    }

    pub(super) fn take_resolution(&mut self, card: Source) -> Option<EventId> {
        let origin = self.origin()?;
        if !matches!(origin.cause, Cause::Play(source) if source.uid == card.uid) {
            return None;
        }
        let index = self
            .resolutions
            .iter()
            .rposition(|(id, _)| *id == origin.invocation)?;
        Some(self.resolutions.swap_remove(index).1)
    }

    pub(super) fn begin_revision(&mut self, revision: u32) {
        // Reopening a recording window must never reuse a number, even when
        // resuming work within the same committed revision.
        self.sequence = self.sequence.max(u64::from(revision) << 32);
    }

    fn next(&mut self) -> u64 {
        assert_ne!(self.sequence as u32, u32::MAX, "exhausted journal revision");
        self.sequence += 1;
        self.sequence
    }

    fn scope(&mut self, activation: Activation, parent: Option<EventId>) -> Scope {
        Scope::new(
            Origin {
                invocation: self.next(),
                cause: activation.cause,
                public_slot: activation.public_slot,
                face: 0,
            },
            parent,
        )
    }

    pub(crate) fn retain_lockdown(&mut self, uid: crate::Uid) {
        self.lockdown = self
            .current
            .filter(|s| matches!(s.origin.cause,Cause::Play(card) if card.uid == uid))
            .map(Box::new);
    }

    pub(crate) fn take_lockdown(&mut self, uid: crate::Uid) -> Option<Scope> {
        self.lockdown
            .take()
            .map(|s| *s)
            .filter(|s| matches!(s.origin.cause,Cause::Play(card) if card.uid == uid))
    }

    pub(crate) fn current_parent(&self) -> Option<EventId> {
        self.current.and_then(|scope| scope.parent)
    }

    pub(super) fn take_grant(&mut self) -> Option<Origin> {
        let child = self.origin()?.invocation;
        let index = self.grants.iter().position(|(play, _)| *play == child)?;
        Some(self.grants.swap_remove(index).1)
    }

    pub(super) fn announced(&mut self, id: EventId) {
        if let Some(scope) = &mut self.current {
            scope.announced = true;
            scope.parent = Some(id);
        }
    }

    /// A paid target choice can outlive the interrupt opened by the debit.
    pub(crate) fn suspend(&self) -> Option<Scope> {
        self.current
    }

    pub(crate) fn resume(&mut self, scope: Option<Scope>) {
        self.current = scope;
    }

    pub(crate) fn paid_break(&mut self, uid: crate::Uid, amount: u16) {
        if let Some(scope) = &mut self.current
            && matches!(scope.origin.cause, Cause::Card(source) if source.uid == uid)
        {
            scope.break_paid = BreakPrice::Credits(amount);
        }
    }

    pub(crate) fn paid_click_break(&mut self, uid: crate::Uid, clicks: u8) {
        if let Some(scope) = &mut self.current
            && matches!(scope.origin.cause, Cause::Card(source) if source.uid == uid)
        {
            scope.break_paid = BreakPrice::Clicks(clicks);
        }
    }

    pub(crate) fn take_break_price(&mut self, source: Source) -> (u16, u8) {
        match self
            .current
            .as_mut()
            .filter(|scope| scope.origin.cause == Cause::Card(source))
            .map_or(BreakPrice::Free, |scope| {
                std::mem::take(&mut scope.break_paid)
            }) {
            BreakPrice::Credits(n) => (n, 0),
            BreakPrice::Clicks(n) => (0, n),
            BreakPrice::Free => (0, 0),
        }
    }

    // Variable costs and funding can suspend an action between spending its
    // clicks and announcing the card. Later click losses are effects.
    pub(crate) fn click_target(&mut self, uid: crate::Uid) {
        if let Some(scope) = &mut self.current {
            scope.click_target = Some(uid);
        }
    }

    /// Subsequent effects of this activation share its public payment
    /// receipt. A toll or click loss cannot take over that ownership.
    pub(crate) fn anchor_activation(&mut self, click: EventRef) {
        if let Some(current) = &mut self.current
            // The click captures the public identity face at resolution.
            // The same activation can flip that face before its next fact.
            && current.origin.invocation == click.origin.invocation
        {
            current.parent = Some(click.id);
        }
    }

    pub(crate) fn activation_paid(&mut self, side: crate::Side, amount: u8) -> bool {
        let Some(scope) = &mut self.current else {
            return false;
        };
        match scope.origin.cause {
            Cause::Play(card) if !scope.announced && card.print.card().side == side => {
                scope.play_clicks = amount
            }
            Cause::Rule(Rule::Action | Rule::Install) if scope.click_target.is_some() => {
                scope.play_clicks = amount
            }
            Cause::Card(card) | Cause::Expend(card)
                if scope.click_target == Some(card.uid) && card.print.card().side == side =>
            {
                scope.click_target = None;
                return true;
            }
            _ => (),
        }
        false
    }

    pub(super) fn installed_clicks(&mut self, uid: crate::Uid) -> u8 {
        let Some(scope) = &mut self.current else {
            return 0;
        };
        if scope.click_target != Some(uid) || scope.origin.cause != Cause::Rule(Rule::Install) {
            return 0;
        }
        scope.click_target = None;
        std::mem::take(&mut scope.play_clicks)
    }

    pub(super) fn play_clicks(&self, card: Source) -> u8 {
        self.current
            .filter(|s| s.origin.cause == Cause::Play(card))
            .map_or(0, |s| s.play_clicks)
    }

    pub(crate) fn origin(&self) -> Option<Origin> {
        self.current.map(|scope| scope.origin)
    }

    pub(crate) fn resume_event(&mut self, started: EventRef) {
        self.resume_invocation(started.origin, started.id);
    }

    pub(crate) fn resume_invocation(&mut self, origin: Origin, parent: EventId) {
        let mut scope = Scope::new(origin, Some(parent));
        scope.announced = true;
        self.current = Some(scope);
    }

    /// Only these instructions belong to the original play. Leave the
    /// triggering access or run result in place for the other reactions.
    pub(crate) fn extend_play(&mut self, origin: Origin, tasks: impl Iterator<Item = Task>) {
        let mut scope = Scope::new(origin, self.current_parent());
        scope.announced = true;
        self.pending.extend(tasks.map(|task| Pending {
            task,
            scope: Some(scope),
            encounter: None,
        }));
    }

    pub(super) fn reminder(&mut self, fact: Occurrence, owner: Option<EventRef>) -> JournalEntry {
        let origin = owner
            .map(|event| event.origin)
            .or_else(|| self.origin())
            .unwrap_or_else(|| Origin {
                invocation: self.next(),
                cause: Cause::Rule(Rule::Action),
                public_slot: false,
                face: 0,
            });
        JournalEntry {
            id: EventId(self.next()),
            parent: owner
                .map(|event| event.id)
                .or_else(|| self.current_parent()),
            origin,
            fact,
        }
    }

    pub(crate) fn source(&self, uid: crate::Uid) -> Option<Source> {
        self.current?.origin.cause.source().filter(|c| c.uid == uid)
    }

    /// A suspended task may refer both to the invocation it belongs to
    /// and to the event that triggered it. Keep each key independently.
    pub(super) fn pending_receipts(&self) -> impl Iterator<Item = Receipt> + '_ {
        self.current
            .iter()
            .chain(self.pending.iter().filter_map(|p| p.scope.as_ref()))
            .chain(self.lockdown.as_deref())
            .flat_map(Scope::receipts)
            .chain(
                self.grants
                    .iter()
                    .map(|(_, o)| Receipt::Invocation(o.invocation)),
            )
            .chain(
                self.pending
                    .iter()
                    .flat_map(|p| p.task.runner_observers())
                    .flat_map(crate::runner::Trigger::receipts),
            )
            .chain(
                self.pending
                    .iter()
                    .filter_map(|p| match &p.task {
                        Task::TrashDestination(choice) => Some(choice.receipts()),
                        _ => None,
                    })
                    .flatten(),
            )
            .chain(
                self.pending
                    .iter()
                    .filter_map(|p| match &p.task {
                        Task::Triggers { remaining, .. } => Some(remaining.as_slice()),
                        _ => None,
                    })
                    .flatten()
                    .filter_map(|t| t.target?.movement)
                    .flat_map(EventRef::receipts),
            )
            .chain(
                self.pending
                    .iter()
                    .filter_map(|p| match &p.task {
                        Task::PaidActivation(paid) => paid.payment_receipt(),
                        Task::DamageLosses { hit, .. } => *hit,
                        _ => None,
                    })
                    .flat_map(EventRef::receipts),
            )
    }

    pub(super) fn start_rule(&mut self, rule: Rule) {
        self.start_child(
            Activation {
                cause: Cause::Rule(rule),
                public_slot: false,
            },
            None,
        );
    }

    pub(super) fn start_child(&mut self, activation: Activation, parent: Option<EventRef>) {
        self.current = Some(self.scope(activation, parent.map(|event| event.id)));
    }

    /// Most facts use the active instruction's invocation. A completed
    /// run can supply its own owner without changing the interrupted queue.
    pub(super) fn record(
        &mut self,
        fact: Occurrence,
        parent: Option<EventId>,
        owner: Option<EventRef>,
    ) -> JournalEntry {
        let (origin, parent) = match owner {
            Some(event) => (event.origin, Some(event.id)),
            None => {
                if self.current.is_none() {
                    self.start_rule(Rule::Setup);
                }
                (self.current.expect("active invocation").origin, parent)
            }
        };
        JournalEntry {
            id: EventId(self.next()),
            parent,
            origin,
            fact,
        }
    }

    pub(crate) fn extend_card(
        &mut self,
        activation: Option<Activation>,
        nested: bool,
        encounter: Option<crate::run::EncounterOwner>,
        tasks: impl Iterator<Item = Task>,
    ) {
        let mut tasks = tasks.peekable();
        if tasks.peek().is_none() {
            return;
        }
        let scope = match activation {
            Some(activation)
                if nested
                    || activation
                        .cause
                        .source()
                        .is_some_and(|card| self.source(card.uid).is_none()) =>
            {
                Some(self.scope(activation, self.current_parent()))
            }
            _ => self.current,
        };
        self.pending.extend(tasks.map(|task| Pending {
            task,
            scope,
            encounter,
        }));
    }

    pub(crate) fn pop(&mut self) -> Option<Task> {
        self.pop_instruction().map(|(task, _)| task)
    }

    pub(crate) fn pop_instruction(&mut self) -> Option<(Task, Option<crate::run::EncounterOwner>)> {
        let pending = self.pending.pop()?;
        self.enter_scope(pending.scope);
        Some((pending.task, pending.encounter))
    }

    /// A manual or automatic order decision runs one instruction while
    /// leaving its siblings in place, so it does not pop the scheduled task.
    pub(crate) fn resume_pending(&mut self) {
        if let Some(pending) = self.pending.last() {
            self.enter_scope(pending.scope);
        }
    }

    fn enter_scope(&mut self, scope: Option<Scope>) {
        // Causal ownership is per scheduled instruction. Mutable payments
        // belong to the invocation and must not be consumed twice.
        if let (Some(current), Some(saved)) = (&mut self.current, scope)
            && current.origin == saved.origin
        {
            current.parent = saved.parent;
        } else {
            self.current = scope;
        }
    }

    /// An instruction that follows completion can still be caused by the
    /// original play, even though it no longer acts on the resolving copy.
    /// Preserve the invocation and parent without identifying a new slot.
    pub(crate) fn push_after_play(&mut self, task: Task) {
        self.pending.push(Pending {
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
        self.pending.push(Pending {
            task,
            scope: self.current,
            encounter,
        });
    }

    /// Place a continuation below newly queued reactions without changing
    /// the causal scope of any instruction in the stack.
    pub(crate) fn defer_last(&mut self, depth: usize) {
        self.defer_effects(depth, 1);
    }

    /// New effects occupy the tail of the stack in reverse resolution
    /// order. Keep their relative order below the reactions already queued.
    pub(crate) fn defer_effects(&mut self, depth: usize, count: usize) {
        self.pending[depth..].rotate_right(count);
    }

    /// Pay the entire cost before resolving payment observers. An event
    /// with additional costs queues AnnouncePlay below those costs. Keep
    /// those tasks on top while moving the observers above the announcement.
    pub(crate) fn before_play(&mut self, tasks: std::ops::Range<usize>) {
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

    pub(crate) fn insert(&mut self, index: usize, task: Task) {
        self.pending.insert(
            index,
            Pending {
                task,
                scope: self.current,
                encounter: None,
            },
        );
    }

    pub(crate) fn extend(&mut self, tasks: impl IntoIterator<Item = Task>) {
        self.pending.extend(tasks.into_iter().map(|task| Pending {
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
    pub(crate) fn clear(&mut self) {
        self.pending.clear();
        // A lethal additional cost can end the game before announcement.
        self.grants.clear();
    }
    pub(crate) fn get(&self, i: usize) -> Option<&Task> {
        self.pending.get(i).map(|p| &p.task)
    }
    pub(crate) fn get_mut(&mut self, i: usize) -> Option<&mut Task> {
        self.pending.get_mut(i).map(|p| &mut p.task)
    }
    pub(crate) fn last(&self) -> Option<&Task> {
        self.pending.last().map(|p| &p.task)
    }
    pub(crate) fn last_encounter(&self) -> Option<crate::run::EncounterOwner> {
        self.pending.last()?.encounter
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

#[cfg(test)]
mod tests;
