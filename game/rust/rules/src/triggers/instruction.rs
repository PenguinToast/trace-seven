//! Each instruction owns its identity for the lifetime of a simultaneous
//! window, including while another question is above it on the stack.
use crate::{Action, Event, Game, Result, Uid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InstructionId(u64);

/// Reactions can have several occurrences per physical card. Each breach
/// alternative appears once per copy and belongs to the current run. Keep
/// the original scalar encoding for scheduled reaction occurrences.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum OrderKey {
    Occurrence(InstructionId),
    Replacement { source: Uid },
}

/// Preserve the ordinary card selection for an unambiguous source. When
/// one card offers several instructions *every* part stays explicit, even
/// after all its siblings resolve. Never reassign a part to another card.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Binding {
    pub(crate) id: InstructionId,
    split: bool,
}

impl Binding {
    pub(crate) fn part(self) -> Option<InstructionId> {
        self.split.then_some(self.id)
    }
}

/// An actor-visible draw in the current order window. Repeated prints
/// follow the original instruction order. A remaining copy cannot stand
/// in for a sibling that resolved or left the player's hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DrawSubject {
    print: crate::PrintId,
    occurrence: usize,
    copies: usize,
}

impl Game {
    pub fn draw_subject(&self, menu: &[Action], action: &Action) -> Option<DrawSubject> {
        let print = self.ordered_draw_subject(action)?;
        let (OrderKey::Occurrence(id), source, event) = self.order_binding(action)? else {
            return None;
        };
        let mut occurrence = 0;
        let mut copies = 0;
        for sibling in menu {
            let Some((OrderKey::Occurrence(other), by, trigger)) = self.order_binding(sibling)
            else {
                continue;
            };
            if by == source && trigger == event && self.ordered_draw_subject(sibling) == Some(print)
            {
                occurrence += usize::from(other.0 < id.0);
                copies += 1;
            }
        }
        Some(DrawSubject {
            print,
            occurrence,
            copies,
        })
    }

    /// Project only the event and its local rank among this source's
    /// currently offered parts. The global IDs could disclose past windows.
    pub fn trigger_part<'a>(
        &self,
        menu: impl IntoIterator<Item = &'a Action>,
        action: &Action,
    ) -> Option<(Option<Event>, usize)> {
        fn part(a: &Action) -> Option<(Uid, InstructionId)> {
            match a {
                Action::CorpChoice(crate::corp_extra::orders::Choice::OrderPart(uid, id))
                | Action::Runner(crate::runner::Choice::OrderPart(uid, id))
                | Action::Encounter(crate::run::Choice::OrderPart(uid, id)) => Some((*uid, *id)),
                _ => None,
            }
        }
        let (source, id) = part(action)?;
        let (_, _, event) = self.order_binding(action)?;
        let rank = menu
            .into_iter()
            .filter_map(part)
            .filter(|(uid, sibling)| *uid == source && sibling.0 < id.0)
            .count();
        Some((event, rank))
    }

    pub(crate) fn bind_instructions<T>(
        &mut self,
        group: &mut [T],
        source: fn(&T) -> Uid,
        binding: fn(&mut T) -> &mut Binding,
    ) -> Result<()> {
        if group.len() < 2 || binding(&mut group[0]).id != InstructionId::default() {
            return Ok(());
        }
        let mut counts = std::collections::HashMap::with_capacity(group.len());
        for t in group.iter() {
            *counts.entry(source(t)).or_insert(0usize) += 1;
        }
        for t in group {
            self.next_instruction = self
                .next_instruction
                .checked_add(1)
                .ok_or("Too many triggers")?;
            *binding(t) = Binding {
                id: InstructionId(self.next_instruction),
                split: counts[&source(t)] > 1,
            };
        }
        Ok(())
    }

    /// Restore cannot manufacture an extra turn for an instruction by
    /// copying it into a second stack frame. Unscheduled groups have no
    /// IDs yet. The same physical source may legitimately trigger again.
    pub(crate) fn validate_pending_instructions(&self) -> Result<()> {
        use crate::{effects::Task, runner::Pending};
        let mut seen = std::collections::HashSet::new();
        let mut validate = |Binding { id, .. }: Binding| {
            if id != InstructionId::default() && (id.0 > self.next_instruction || !seen.insert(id))
            {
                return Err("Invalid trigger identity");
            }
            Ok(())
        };
        for task in self.queue.iter() {
            for t in task.runner_observers() {
                validate(t.binding)?;
            }
            if let Task::Triggers { remaining, .. } = task {
                for t in remaining {
                    validate(t.binding)?;
                }
            }
        }
        if let Some(Pending::CounterRewards { remaining, .. } | Pending::Order { remaining }) =
            &self.runner_pending
        {
            for t in remaining {
                validate(t.binding)?;
            }
        }
        Ok(())
    }

    /// Private signing and scheduling share the exact physical instruction
    /// selected by the menu. No position, label or public card handle is a key.
    pub(crate) fn order_binding(&self, action: &Action) -> Option<(OrderKey, Uid, Option<Event>)> {
        match action {
            Action::Select(uid)
                if self
                    .replacement_order()
                    .is_some_and(|group| group.contains(uid)) =>
            {
                Some((OrderKey::Replacement { source: *uid }, *uid, None))
            }
            Action::Select(_)
            | Action::CorpChoice(crate::corp_extra::orders::Choice::OrderPart(..)) => {
                let t = self.ordered_instruction(action)?;
                Some((OrderKey::Occurrence(t.binding.id), t.source, Some(t.event)))
            }
            Action::Runner(choice) => {
                let t = self.ordered_runner_trigger(choice)?;
                Some((OrderKey::Occurrence(t.binding.id), t.source, Some(t.event)))
            }
            Action::Encounter(choice) => {
                let (id, source, event) = self.run.as_ref()?.order_binding(choice)?;
                Some((OrderKey::Occurrence(id), source, event))
            }
            _ => None,
        }
    }
}
