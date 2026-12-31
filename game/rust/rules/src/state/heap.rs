//! A replacement decides one destination. Damage and grip costs retain
//! their sampled cards until the instruction resumes, and a resolving event
//! stays with FinishPlay. Only detached cards need a separate origin snapshot.
use super::*;
use crate::effects::{HeapDestination, Task};
use crate::runner::PendingHeapTarget;
use Side::{Corp, Runner};
use std::borrow::Cow;

#[cfg(test)]
mod tests;

const REPLACE: Effect = Effect::Corp(cards::CorpEffect::ReplaceHeapTrash);

/// Where the answer goes is a property of the offer. A card that has
/// returned to hand cannot turn a detached movement into a grip cost.
#[derive(Clone, Copy)]
enum Offer<'a> {
    Staged(&'a PendingHeapTarget),
    Grip(Uid, Option<EventRef>),
    Event(Uid),
}

impl<'a> Offer<'a> {
    fn uid(self) -> Uid {
        match self {
            Self::Staged(t) => t.uid,
            Self::Grip(uid, _) | Self::Event(uid) => uid,
        }
    }

    fn target(self) -> Cow<'a, PendingHeapTarget> {
        match self {
            Self::Staged(t) => Cow::Borrowed(t),
            Self::Grip(uid, parent) => {
                Cow::Owned(PendingHeapTarget::new(uid, Location::Hand, parent))
            }
            Self::Event(uid) => Cow::Owned(PendingHeapTarget::new(uid, Location::Resolving, None)),
        }
    }
}

#[derive(Clone, Copy)]
enum Loss {
    Damage(Option<EventRef>),
    Payment,
}

impl Loss {
    fn targets<'g>(self, g: &'g Game, losses: &'g [Uid]) -> impl Iterator<Item = Offer<'g>> {
        losses.iter().filter_map(move |&uid| {
            let card = g.runner.hand.iter().find(|p| p.uid == uid)?;
            let parent = match self {
                Self::Damage(hit) => hit,
                // A created copy pays the cost but goes to cleanup.
                Self::Payment if card.created => return None,
                Self::Payment => None,
            };
            Some(Offer::Grip(uid, parent))
        })
    }

    fn validate(self, g: &Game, losses: &[Uid]) -> Result<()> {
        if losses.len() > g.runner.hand.len()
            || losses.iter().enumerate().any(|(i, uid)| {
                losses[..i].contains(uid) || !g.runner.hand.iter().any(|p| p.uid == *uid)
            })
        {
            return Err(match self {
                Self::Payment => "Invalid grip payment",
                Self::Damage(_) => "Invalid pending damage batch",
            });
        }
        Ok(())
    }
}

impl Task {
    fn losses(&self) -> Option<(Loss, &[Uid], HeapDestination)> {
        match self {
            Task::DamageLosses {
                losses,
                hit,
                destination,
                ..
            } => Some((Loss::Damage(*hit), losses, *destination)),
            Task::GripPayment {
                losses,
                destination,
            } => Some((Loss::Payment, losses, *destination)),
            _ => None,
        }
    }
}

impl Game {
    pub(crate) fn has_heap_replacement(&self) -> bool {
        definition(self.corp.identity.id)
            .is_some_and(|d| d.modifiers.contains(&cards::Modifier::RemoveBeforeHeap))
    }

    pub(super) fn can_replace_heap(&self) -> bool {
        let p = &self.corp.identity;
        p.used != Some(self.serial) && self.has_heap_replacement() && !self.suppressed(p.uid)
    }

    pub(super) fn resolve_damage_losses(
        &mut self,
        kind: Damage,
        actor: Side,
        hit: Option<EventRef>,
        losses: Vec<Uid>,
    ) -> Result<()> {
        if !self.can_replace_heap() || losses.is_empty() {
            return self.commit_damage_losses(kind, actor, hit, &losses, None);
        }
        self.queue.push(Task::DamageLosses {
            kind,
            actor,
            hit,
            losses,
            destination: HeapDestination::Pending,
        });
        Ok(())
    }

    pub(crate) fn trash_grip_cost(&mut self, cards: &[Uid]) -> Result<()> {
        Loss::Payment.validate(self, cards)?;
        if self.can_replace_heap() && Loss::Payment.targets(self, cards).next().is_some() {
            self.queue.push(Task::GripPayment {
                losses: cards.to_vec(),
                destination: HeapDestination::Pending,
            });
            return Ok(());
        }
        self.commit_grip_payment(cards, None)
    }

    /// Only the exposed instruction can offer or receive an answer.
    fn pending_losses(&self) -> Option<(Loss, &[Uid])> {
        let (loss, cards, HeapDestination::Pending) = self.queue.last()?.losses()? else {
            return None;
        };
        self.current_instructions().next()?;
        Some((loss, cards))
    }

    pub(crate) fn replacing_heap(&self) -> bool {
        !self.runner_state.staged_heap.is_empty() || self.pending_losses().is_some()
    }

    fn resolving_event(&self) -> Option<Uid> {
        let (
            _,
            Task::FinishPlay {
                source,
                owner: Runner,
                remove_after: None,
            },
        ) = self.current_instructions().next()?
        else {
            return None;
        };
        self.runner
            .resolving
            .iter()
            .find(|p| {
                p.uid == *source
                    && !p.created
                    && self.current(Runner).is_none_or(|c| c.uid != *source)
            })
            .map(|p| p.uid)
    }

    pub(crate) fn offer_event_discard(&mut self, source: Uid) -> Result<()> {
        if self.can_replace_heap() && self.resolving_event() == Some(source) {
            self.ask(Corp, Corp, self.corp.identity.uid, REPLACE)?;
        }
        Ok(())
    }

    /// Event cleanup opens its own window, never as part of an earlier
    /// effect that happened to leave FinishPlay at the top of the stack.
    fn deferred_targets(&self) -> impl Iterator<Item = Offer<'_>> {
        let grip = self
            .pending_losses()
            .into_iter()
            .flat_map(|(loss, cards)| loss.targets(self, cards));
        let event = self
            .runner_state
            .staged_heap
            .is_empty()
            .then(|| self.resolving_event())
            .flatten()
            .map(Offer::Event);
        grip.chain(event)
    }

    fn heap_offers(&self) -> impl Iterator<Item = Offer<'_>> {
        self.runner_state
            .staged_heap
            .iter()
            .filter(|t| self.still_staged(t.uid))
            .map(Offer::Staged)
            .chain(self.deferred_targets())
    }

    pub(crate) fn heap_options(&self) -> impl Iterator<Item = Uid> {
        self.heap_offers().map(Offer::uid)
    }

    pub(crate) fn heap_target(&self, uid: Uid) -> Option<Cow<'_, PendingHeapTarget>> {
        self.heap_prompt()?;
        self.heap_offers()
            .find(|t| t.uid() == uid)
            .map(Offer::target)
    }

    fn still_staged(&self, uid: Uid) -> bool {
        self.runner.discard.iter().any(|p| p.uid == uid)
            || self.rig.iter().any(|p| p.uid == uid && !p.faceup)
    }

    fn retain_staged(&mut self) {
        let mut staged = std::mem::take(&mut self.runner_state.staged_heap);
        staged.retain(|t| self.still_staged(t.uid));
        self.runner_state.staged_heap = staged;
    }

    pub(crate) fn settle_heap(&mut self) -> Result<bool> {
        if !self.replacing_heap() {
            return Ok(false);
        }
        self.retain_staged();
        if self.replacing_heap() && self.can_replace_heap() {
            self.ask(Corp, Corp, self.corp.identity.uid, REPLACE)?;
            return Ok(true);
        }
        self.finish_heap()?;
        Ok(false)
    }

    pub(crate) fn answer_heap(&mut self, answer: Option<Action>) -> Result<()> {
        let choice = match answer {
            Some(Action::Answer(false)) => None,
            Some(Action::Select(uid)) if self.can_replace_heap() => Some(
                self.heap_offers()
                    .find(|t| t.uid() == uid)
                    .ok_or("Invalid trash replacement")?,
            ),
            _ => return Err("Invalid trash replacement"),
        };
        // One source and the entire grip can be one payment. Choosing the
        // source also settles the grip with its ordinary destinations.
        let used = choice.is_some();
        match choice {
            Some(Offer::Grip(uid, _)) => self.set_grip_destination(HeapDestination::Remove(uid))?,
            Some(Offer::Event(uid)) => self.replace_event_trash(uid)?,
            Some(Offer::Staged(t)) => {
                let (uid, parent, from) = (t.uid, t.parent, t.from.clone());
                // This is the original move, not a second departure from
                // the heap. Preserve abilities earned on uninstall.
                let mut p = if let Some(i) = self.runner.discard.iter().position(|p| p.uid == uid) {
                    self.runner.discard.remove(i)
                } else {
                    self.take(uid)?
                };
                p.host = None;
                self.during_event(parent, |g| {
                    g.place_removed(p, from, cards::Removal::ReplaceTrash)
                });
            }
            None => {}
        }
        self.finish_heap()?;
        if used {
            self.corp.identity.used = Some(self.serial);
        }
        Ok(())
    }

    fn finish_heap(&mut self) -> Result<()> {
        if self.pending_losses().is_some() {
            self.set_grip_destination(HeapDestination::Heap)?;
        }
        self.runner_state.staged_heap.clear();
        Ok(())
    }

    fn heap_prompt(&self) -> Option<effects::Prompt> {
        self.prompt.filter(|p| p.effect == REPLACE)
    }

    pub(super) fn validate_heap(&self) -> Result<()> {
        let replacing = self.heap_prompt();
        for (slot, task) in self.queue.iter().enumerate() {
            let Some((loss, cards, destination)) = task.losses() else {
                continue;
            };
            loss.validate(self, cards)?;
            let mut targets = loss.targets(self, cards).peekable();
            if targets.peek().is_none() {
                return Err("Missing eligible grip loss");
            }
            match destination {
                HeapDestination::Pending
                    if replacing.is_some()
                        && self
                            .current_instructions()
                            .next()
                            .is_some_and(|(i, _)| i == slot) => {}
                HeapDestination::Heap if replacing.is_none() => {}
                HeapDestination::Remove(uid)
                    if replacing.is_none()
                        && self.has_heap_replacement()
                        && self.corp.identity.used == Some(self.serial)
                        && self.runner_state.staged_heap.is_empty()
                        && targets.any(|t| t.uid() == uid) => {}
                _ => return Err("Invalid grip destination"),
            }
        }
        let staged = &self.runner_state.staged_heap;
        if staged.iter().enumerate().any(|(i, t)| {
            !self.still_staged(t.uid)
                || staged[..i].iter().any(|s| s.uid == t.uid)
                || t.installation
                    .as_ref()
                    .is_some_and(|old| old.piece.uid != t.uid)
        }) {
            return Err("Invalid staged heap destination");
        }
        if let Some(p) = replacing
            && (self.phase != Phase::Choice
                || self.side != Corp
                || !self.can_replace_heap()
                || p.owner != Corp
                || p.source != self.corp.identity.uid
                || self.heap_options().next().is_none())
        {
            return Err("Invalid heap replacement");
        }
        Ok(())
    }

    /// Preserve the named-map checkpoint and its original field order for
    /// older readers. The duplicated rows exist only in this projection.
    pub(crate) fn checkpoint_runner(&self) -> Cow<'_, runner::State> {
        let mut state = Cow::Borrowed(&self.runner_state);
        for &(print, _) in &self.runner_state.access_removals {
            state.to_mut().remove_on_access.push(print);
        }
        for uid in self.runner_state.repeated_access_sources() {
            state.to_mut().legacy_access.push(uid);
        }
        if self.heap_prompt().is_some() {
            for target in self.deferred_targets() {
                state
                    .to_mut()
                    .staged_heap
                    .push(target.target().into_owned());
            }
        }
        state
    }

    // The old field named only the printed target. Its sole generator
    // is limited to one per deck. Never consult an optional event log.
    fn import_removal_grants(&mut self) -> Result<()> {
        let prints = std::mem::take(&mut self.runner_state.remove_on_access);
        if prints.is_empty()
            || self
                .runner_state
                .access_removals
                .iter()
                .map(|&(p, _)| p)
                .eq(prints.iter().copied())
        {
            return Ok(());
        }
        if !self.runner_state.access_removals.is_empty() {
            return Err("Inconsistent access removals");
        }
        let source = self
            .runner
            .pieces()
            .chain(&self.rig)
            .chain(&self.hosted)
            .find(|p| {
                crate::definition(p.id).is_some_and(|d| {
                    d.triggers
                        .iter()
                        .any(|t| t.on == crate::Event::OwnFirstRemoteNonAgenda)
                })
            })
            .map(crate::Source::from)
            .ok_or("Missing access removal source")?;
        self.runner_state
            .access_removals
            .extend(prints.into_iter().map(|id| (id, source)));
        Ok(())
    }

    fn import_heap(&mut self) -> Result<()> {
        // A concession retired the instructions but older writers retained
        // their hand and resolving rows. Keep only the detached cards needed
        // to project the final board. There is no decision left to resume.
        if self.is_finished() {
            self.retain_staged();
            return Ok(());
        }
        if self.heap_prompt().is_none() {
            return Ok(());
        }
        let mut saved = std::mem::take(&mut self.runner_state.staged_heap);
        // Earlier writers could collect several origins in one window.
        // Preserve the order within each batch, including hosted children.
        let deferred = saved
            .extract_if(.., |t| !self.still_staged(t.uid))
            .collect::<Vec<_>>();
        self.runner_state.staged_heap = saved;
        let mut expected = self.deferred_targets().map(Offer::target);
        for target in deferred {
            if target.installation.is_some()
                || target.held_faceup
                || !expected.next().is_some_and(|t| {
                    t.uid == target.uid && t.from == target.from && t.parent == target.parent
                })
            {
                return Err("Unexpected suspended movement");
            }
        }
        if expected.next().is_some() {
            return Err("Missing suspended movement");
        }
        Ok(())
    }
}

// Serde's remote derive delegates every other field to Game as before.
impl Serialize for Game {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        Game::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for Game {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let mut game = Game::deserialize(d)?;
        game.import_heap().map_err(serde::de::Error::custom)?;
        game.import_removal_grants()
            .map_err(serde::de::Error::custom)?;
        game.import_delayed_access()
            .map_err(serde::de::Error::custom)?;
        game.import_derez().map_err(serde::de::Error::custom)?;
        Ok(game)
    }
}
