//! A plan belongs to one pending list. The marker goes directly below its
//! task on the effect stack so a nested question never consumes the plan.
//! Run windows keep their equivalent marker next to the pending run list.
use super::*;
use crate::{Action, Phase, PrintId, run, runner, turns::Batch};
use std::collections::HashSet;

/// The client's two shortcuts have different promises about what can
/// remain pending when another choice interrupts the same window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerPlan {
    /// A permutation of every currently offered reaction.
    Order,
    /// Only the quoted fixed payouts, without crossing another question.
    Collect,
}

const INVALID: &str = "Invalid trigger selection";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Slot {
    uid: Uid,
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
}

impl Schedule {
    pub(crate) fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    fn income(&self) -> bool {
        self.remaining.first().is_some_and(|s| s.income.is_some())
    }

    /// A full permutation expires if any source leaves or a new one becomes
    /// eligible. An income batch only promises to take the named payouts.
    pub(crate) fn next(&mut self, g: &Game, live: impl Iterator<Item = Uid>) -> Option<Uid> {
        let mut sources = HashSet::new();
        // One source key cannot distinguish two occurrences of the same
        // physical card. Return to manual choice if this becomes ambiguous.
        for uid in live {
            if !sources.insert(uid) {
                return None;
            }
        }
        let first = self.remaining.first()?;
        if self.income() {
            if !sources.contains(&first.uid) || !first.valid(g) {
                return None;
            }
        } else if self.remaining.len() != sources.len()
            || !self
                .remaining
                .iter()
                .all(|slot| sources.remove(&slot.uid) && slot.valid(g))
        {
            return None;
        }
        Some(self.remaining.remove(0).uid)
    }
}

impl Game {
    /// Authorize against one immutable, live menu. Never resolve a signed
    /// slot as an ordinary target, or identify repeated occurrences by title.
    pub fn apply_order(&mut self, selected: &[Action], plan: TriggerPlan) -> Result<Vec<Action>> {
        if plan == TriggerPlan::Collect
            && let Some(first @ Action::Encounter(crate::run::Choice::SkipFaceup(_))) =
                selected.first()
        {
            return self.perform(
                first.clone(),
                crate::turns::Batch::DeclineArchives(selected.to_vec()),
            );
        }
        let income = plan == TriggerPlan::Collect;
        let first = selected.first().ok_or(INVALID)?;
        let offered = self.actions();
        if offered.len() < 2 || (!income && selected.len() != offered.len()) {
            return Err(INVALID);
        }
        let mut seen = HashSet::new();
        let mut slots = Vec::with_capacity(selected.len());
        for action in selected {
            if offered.iter().filter(|&a| a == action).count() != 1 {
                return Err(INVALID);
            }
            let (uid, event) = match action {
                Action::Select(uid) if self.trigger_order().contains(uid) => {
                    let Effect::Order(event) = self.prompt.ok_or(INVALID)?.effect else {
                        return Err(INVALID);
                    };
                    (*uid, Some(event))
                }
                Action::Runner(runner::Choice::Order(uid)) => {
                    let Some(runner::Pending::Order { remaining }) = &self.runner_pending else {
                        return Err(INVALID);
                    };
                    let t = remaining
                        .iter()
                        .find(|t| t.source == *uid && !t.deferred)
                        .ok_or(INVALID)?;
                    (*uid, Some(t.event))
                }
                Action::Encounter(run::Choice::Order(uid)) if !income => (*uid, None),
                _ => return Err(INVALID),
            };
            if !seen.insert(uid) {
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
        let plan = Schedule {
            owner: self.side,
            remaining: slots,
        };
        let menu = self.perform(first.clone(), Batch::Order(plan))?;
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
            Phase::Choice if !self.trigger_order().is_empty() => {
                self.queue
                    .insert(self.queue.len() - 1, Task::Scheduled(plan));
            }
            Phase::Runner => self.queue.push(Task::Scheduled(plan)),
            Phase::Run => self.run.as_mut().ok_or(INVALID)?.schedule = Some(plan),
            _ => return Err(INVALID),
        }
        Ok(())
    }

    pub(crate) fn scheduled(
        &mut self,
        owner: Side,
        live: impl Iterator<Item = Uid>,
    ) -> Option<Uid> {
        if !matches!(self.queue.last(), Some(Task::Scheduled(plan)) if plan.owner == owner) {
            return None;
        }
        let Task::Scheduled(mut plan) = self.queue.pop()? else {
            return None;
        };
        let uid = plan.next(self, live)?;
        if !plan.is_empty() {
            self.queue.push(Task::Scheduled(plan));
        }
        Some(uid)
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

    pub(crate) fn queued_order(&self, side: Side) -> Option<impl Iterator<Item = Uid> + '_> {
        if self.winner.is_some() || side != self.side {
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
        plan.remaining
            .iter()
            .all(|s| s.valid(self))
            .then(|| plan.remaining.iter().map(|s| s.uid))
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
