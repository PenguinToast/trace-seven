//! A multi-part cost earns one simultaneous window. Keep each seat's
//! occurrences and their causes together until the last debit, including
//! when another cost is waiting on exactly the same event underneath.
use super::Boundary;
use crate::{Event, EventRef, Game, Result, effects::Task, runner, triggers::CorpInstruction};
use serde::{Deserialize, Serialize};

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
        if !super::WRITE_FRAMES {
            return match spends {
                Spends::Separate => Self::Components(Vec::new()),
                Spends::OnePrice { observed } => Self::OnePrice {
                    pending: Vec::new(),
                    outside_spent: observed,
                },
            };
        }
        Self::Collecting {
            pending: Vec::new(),
            spends,
            corp: Vec::new(),
            next: None,
        }
    }

    pub(crate) fn one_price() -> Self {
        Self::new(Spends::OnePrice { observed: false })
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
    /// A replacement or a choice of losses may suspend one component.
    /// Finish the charge before releasing any payment reactions.
    pub(crate) fn continue_cost(&mut self, part: crate::run::StealPart) -> Result<()> {
        let Some(Task::CostObservers(CostObservers::Collecting { next, .. })) =
            self.queue.last_mut()
        else {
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
        match self.queue.last_mut()? {
            Task::CostObservers(CostObservers::Collecting { corp, .. }) => Some(corp),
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
        } else if matches!(self.queue.last(), Some(Task::CostObservers(_))) {
            // Preserve a partly paid split from an earlier save.
            self.before_top().defer_effects(self, |g| {
                g.queue_instructions(event, None, pending);
                Ok(())
            })
        } else {
            self.order_instructions_for(event, None, pending)
        }
    }

    /// The instruction owed after payment belongs below the group.
    pub(crate) fn begin_cost_group(&mut self) -> Boundary {
        let checkpoint = self.before_cost();
        self.queue
            .push(Task::CostObservers(CostObservers::new(Spends::Separate)));
        checkpoint
    }
}
