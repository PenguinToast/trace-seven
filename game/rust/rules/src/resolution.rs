//! The durable stack is the queued instructions and their saved decisions.
//! Never rebuild a return from the journal. A boundary names the caller
//! below its children, including when recording is disabled.
pub(crate) mod cost;
mod stack;
pub(crate) use stack::{Scope, Stack};
#[cfg(test)]
mod tests;

// Keep compatible writers until the upgraded readers are serving.
pub(crate) const WRITE_FRAMES: bool = cfg!(test);
use crate::{
    Game, Phase, Result,
    Side::{Corp, Runner},
    effects::{Prompt, Task},
    run, runner,
};
use serde::{Deserialize, Serialize};

/// The existing integer in saved run and payment frames. A child may
/// append work above this mark, never reorder the caller below it.
#[must_use]
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Boundary {
    depth: usize,
}

impl Game {
    pub(crate) fn before_cost(&self) -> Boundary {
        self.boundary()
    }

    pub(crate) fn before_top(&self) -> Boundary {
        Boundary {
            depth: self
                .queue
                .len()
                .checked_sub(1)
                .expect("missing parent instruction"),
        }
    }

    pub(crate) fn boundary(&self) -> Boundary {
        Boundary {
            depth: self.queue.len(),
        }
    }
}

impl Boundary {
    pub(crate) fn depth(self) -> usize {
        self.depth
    }

    /// A trash destination can be awaiting replacement outside the stack.
    /// Whether the journal observed the debit never decides game timing.
    pub(crate) fn settled(self, g: &Game) -> bool {
        self == g.boundary() && !g.waiting_for_answer() && !g.replacing_heap()
    }

    pub(crate) fn advanced(self, g: &Game) -> bool {
        g.boundary() > self
    }

    pub(crate) fn defer_since(self, g: &mut Game, from: Self) {
        g.queue
            .defer_effects(self.depth, g.queue.len() - from.depth);
    }

    pub(crate) fn before_play(self, g: &mut Game, end: Self) {
        g.queue.before_play(self.depth..end.depth);
    }

    /// Keep all reactions above the continuation, and its caller below it.
    /// For several dependent steps, insert them in execution order.
    pub(crate) fn defer(&self, g: &mut Game, task: crate::effects::Task) {
        g.queue.insert(self.depth, task);
    }

    /// Some costs enqueue a whole set of effects. Capture them now, but
    /// leave them below the payment observers and above the original caller.
    pub(crate) fn defer_effects(
        self,
        g: &mut Game,
        enqueue: impl FnOnce(&mut Game) -> Result<()>,
    ) -> Result<()> {
        let start = g.boundary();
        enqueue(g)?;
        self.defer_since(g, start);
        Ok(())
    }

    /// The common path needs no boxed task. Both paths consume the same
    /// committed instruction, so neither can restart payment.
    pub(crate) fn finish<T>(
        self,
        g: &mut Game,
        next: T,
        resume: impl FnOnce(T, &mut Game) -> Result<()>,
        suspend: impl FnOnce(T) -> crate::effects::Task,
    ) -> Result<()> {
        if self.settled(g) {
            resume(next, g)
        } else {
            self.defer(g, suspend(next));
            Ok(())
        }
    }
}

/// An outstanding answer owns control before the next queued instruction.
/// The data stays on the family that consumes it. This is a view of those
/// fields, not a second persisted status to update when a prompt changes.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum Answer {
    Funding,
    Prevention,
    Prompt,
    Runner,
    Replacement,
    Raid,
    Entry,
    Break,
}

impl Game {
    /// These frames cannot be executed by a reader that only recognizes
    /// the old task variants or ignores the new suspended payload.
    pub fn has_resolution_frames(&self) -> bool {
        self.has_run_continuation()
            || self.has_corp_continuation()
            || self.funding.as_ref().is_some_and(|p| p.has_bound_rez())
            || self.queue.iter().any(|t| {
                t.corp_observers().iter().any(|t| t.payment.is_some())
                    || matches!(
                        t,
                        Task::CostObservers(cost::CostObservers::Collecting { .. })
                            | Task::Apply {
                                event: Some(crate::Event::Played),
                                effect: crate::Effect::Runner(
                                    trace7_cards::RunnerEffect::ReturnSelfToGrip
                                ),
                                ..
                            }
                            | Task::PaidAccessHost {
                                installation: Some(_),
                                ..
                            }
                            | Task::RemoveAccess { claimed: true, .. }
                            | Task::RunnerAfter(
                                runner::After::PowerPurchase { .. }
                                    | runner::After::RemoveTag
                                    | runner::After::PurchasedTagRemoval(_)
                            )
                    )
            })
    }

    pub(crate) fn answer_owner(&self) -> Option<Answer> {
        if self.is_finished() {
            return None;
        }
        if self
            .funding
            .as_ref()
            .is_some_and(|p| p.awaiting_allocation())
        {
            return Some(Answer::Funding);
        }
        if self.prevention.is_some() {
            return Some(Answer::Prevention);
        }
        if self.prompt.is_some() {
            return Some(Answer::Prompt);
        }
        if self.runner_pending.is_some() {
            return Some(Answer::Runner);
        }
        if self.replacement.is_some() {
            return Some(Answer::Replacement);
        }
        if self.phase == Phase::RaidPayout {
            return Some(Answer::Raid);
        }
        let run = self.run.as_ref()?;
        if run.entry_question().is_some() {
            return Some(Answer::Entry);
        }
        if self.phase == Phase::Run
            && run.phase == run::Window::Break
            && matches!(self.queue.last(), Some(Task::ResumeBreak(_)))
        {
            return Some(Answer::Break);
        }
        None
    }

    pub(crate) fn waiting_for_answer(&self) -> bool {
        self.answer_owner().is_some()
    }

    pub(crate) fn ordinary_prompt(&self) -> Option<&Prompt> {
        self.prompt
            .as_ref()
            .filter(|_| self.answer_owner() == Some(Answer::Prompt))
    }

    pub(crate) fn answer_overlay(&self) -> bool {
        matches!(
            self.answer_owner(),
            Some(Answer::Funding | Answer::Prevention)
        )
    }

    pub(crate) fn replacing_heap(&self) -> bool {
        !self.runner_state.heap_targets.is_empty()
    }

    /// Both resolution and order controls stop at the run's caller.
    /// Depth includes the task being inspected.
    pub(crate) fn instruction_blocked(&self, depth: usize, task: &Task) -> bool {
        let Some(run) = &self.run else { return false };
        run.waiting_on_access(depth)
            || (matches!(task, Task::ResumeBreak(_)) && run.phase == run::Window::Break)
            || matches!(
                task,
                Task::FinishPlay { source, .. }
                    | Task::BeforeEventDiscard(source)
                    | Task::AfterPlay(source)
                    | Task::AwaitRun(source)
                    if run.source == Some(*source)
            )
            // An ice instruction can ask directly in the run window.
            || matches!(
                task,
                Task::SubroutineResolved { .. } | Task::SubroutineEffect { .. }
            ) && run.awaiting_subroutine_choice()
    }

    /// An order, prevention or replacement may inspect a sibling in this
    /// window, but may not take an instruction from a suspended caller.
    pub(crate) fn current_instructions(&self) -> impl Iterator<Item = (usize, &Task)> {
        self.queue
            .iter()
            .enumerate()
            .rev()
            .take_while(|(i, task)| !self.instruction_blocked(i + 1, task))
    }

    /// Collect both sides before dispatching either side. Stack order
    /// delivers the active side first. Each seat orders its own siblings.
    pub(crate) fn simultaneous(
        &mut self,
        corp: impl FnOnce(&mut Game) -> Result<()>,
        runner: impl FnOnce(&mut Game) -> Result<()>,
    ) -> Result<()> {
        if self.active == Corp {
            runner(self)?;
            corp(self)
        } else {
            corp(self)?;
            runner(self)
        }
    }

    fn checkpoint(&mut self) -> Result<()> {
        if self.run.as_ref().is_some_and(run::Run::forced_encounter) {
            self.retire_lost_encounters();
        }
        // An empty remote is destroyed before a triggered effect can
        // offer it as a target. A replacement reserves its server
        // through both discount allocation and source selection.
        let reserved = self
            .replacement
            .as_ref()
            .map(|r| r.server.as_str())
            .or_else(|| self.funding.as_ref()?.installation_site());
        self.servers.retain(|s| {
                !s.root.is_empty()
                    || !s.ice.is_empty()
                    || run::central(&s.id)
                    || reserved == Some(s.id.as_str())
                    || self.queue.iter().any(|task| {
                        matches!(task, Task::FundCorpInstall(plan) | Task::PlacePaidCorpInstall(plan) if plan.server == s.id)
                            || crate::corp_extra::orders::top::reserves(task, &s.id)
                    })
            });
        // A paid action may suspend for target selection before the
        // window resumes. Never retain a queued choice for a lost site.
        if let Some(r) = &mut self.run
            && r.moving.is_some()
            && !self.servers.iter().any(|s| s.id == r.server)
        {
            r.moving = None;
        }
        if self.runner_point_tax.is_some() {
            self.refresh_runner_points()?;
            if self.has_winning_score(Runner) {
                self.win(Runner, "points");
            }
        }
        if std::mem::take(&mut self.runner_state.recheck_corp_score) && self.has_winning_score(Corp)
        {
            self.win(Corp, "points");
        }

        Ok(())
    }

    pub(crate) fn settle(&mut self) -> Result<()> {
        // Allocation is the only point at which the debit itself has
        // not committed. In particular do not run a state checkpoint.
        if self.answer_owner() == Some(Answer::Funding) {
            return Ok(());
        }
        // Entry decisions live on the run, outside the regular prompt.
        // Stop when one opens, before the next reaction can take its place.
        // Older saves may already be resolving a trace above such a decision.
        // Let that trace and its consequences finish before returning to it.
        let pending_entry = self.run.as_ref().and_then(run::Run::entry_question);
        // Earlier choices can leave an arbitrarily deep stack of callers.
        // Bound automatic work between returns to those callers. Only a
        // new minimum depth counts as progress, so pushing and popping the
        // same work cannot keep a runaway reaction alive.
        const MAX_STEPS_WITHOUT_PROGRESS: usize = 1024;
        let mut min_depth = self.queue.len();
        let mut steps = 0;
        loop {
            if self.queue.len() < min_depth {
                min_depth = self.queue.len();
                steps = 0;
            }
            if steps == MAX_STEPS_WITHOUT_PROGRESS {
                return Err("Too many effects in one decision");
            }
            steps += 1;
            // A win freezes the board at the award, before the next checkpoint
            // can destroy the remote from which the last agenda was scored.
            if self.is_finished() {
                return Ok(());
            }

            self.checkpoint()?;
            if self.is_finished() {
                return Ok(());
            }
            match self.answer_owner() {
                Some(Answer::Entry)
                    if self.run.as_ref().and_then(run::Run::entry_question) == pending_entry => {}
                Some(Answer::Break) | None => {}
                Some(_) => return Ok(()),
            }
            // A queued trash destination has priority over an unpaid
            // next activation or the return to a suspended break.
            if self.settle_heap()? || self.answer_owner() == Some(Answer::Break) {
                return Ok(());
            }
            if self.current_instructions().next().is_some() {
                let (task, encounter) = self.queue.pop_instruction().expect("current instruction");
                self.resolve_instruction(task, encounter)?;
                continue;
            }
            if runner::enforce_hosts(self)? {
                continue;
            }
            if runner::enforce_memory(self) {
                return Ok(());
            }
            if self.phase == Phase::Run && run::resume(self)? {
                continue;
            }
            if self.heist.is_some()
                && self.active == Runner
                && self.run.is_none()
                && matches!(self.phase, Phase::Action | Phase::Response)
            {
                self.raid_exit();
            }
            return Ok(());
        }
    }
}
