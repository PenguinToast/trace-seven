//! An occurrence identifies one option to order. Its observer determines
//! how long that option exists. Neither is a receipt or a menu position.
//! Once triggered, the instructions are independent of this check (CR 9.6).
use super::CorpInstruction;
use crate::{Event, Game, Source, Uid, effects::Task, runner};

pub(crate) enum TriggerOrigin {
    Current,
    Play(crate::Origin),
    Persistent(Source),
}

impl Source {
    pub(crate) fn persists_for(self, event: Event) -> bool {
        crate::definition(self.print).is_some_and(|d| d.persistent_events.contains(&event))
    }
}

impl Game {
    /// CR 1.12 and 9.12.5. A persistent ability belongs to its original
    /// root object. Moving or blanking a later copy cannot affect it.
    pub(crate) fn trigger_origin(
        &self,
        uid: Uid,
        event: Event,
        handle: Option<u64>,
    ) -> Option<TriggerOrigin> {
        if let Some(source) = self
            .run
            .as_ref()
            .and_then(|run| run.persistent_upgrade(uid, handle))
            .filter(|source| source.persists_for(event))
        {
            return Some(TriggerOrigin::Persistent(source));
        }
        if let Some(handle) = handle
            && self.piece(uid).is_none_or(|p| p.handle != handle)
        {
            return None;
        }
        Some(TriggerOrigin::Current)
    }
}

/// What must still exist when the player gets to this instruction?
/// A run or delayed effect can keep observing after its source leaves play.
#[derive(Clone, Copy)]
pub(crate) enum Observer {
    /// The original Corp ability must remain active, including in a
    /// non-installed zone if the card explicitly works there.
    Corp(Event),
    /// Access text belongs to that access even on an inactive card.
    Access,
    Active,
    Run,
    Delayed,
    Heap,
    Trashed,
    /// CR 9.1.8g. The source survives this move in its new zone, but
    /// another move creates a different object (CR 1.12).
    Departed,
}

impl Observer {
    pub(crate) fn for_event(event: Event, source: Uid, run_source: Option<Uid>) -> Self {
        match event {
            Event::WouldEndRun if Some(source) == run_source => Self::Run,
            Event::OwnRunStarted
            | Event::OwnEncounter
            | Event::AfterAttackedBreach
            | Event::OwnFirstEncounter
            | Event::OwnFirstMatchingBreak
            | Event::OwnPassInReach
            | Event::OwnHqAccessCount
            | Event::OwnTagApplied
            | Event::OwnRunEnded
            | Event::OwnRunSuccessful
            | Event::OwnTargetSuccessful => Self::Run,
            // A leave-play trigger is earned as the card departs. It survives
            // that departure even when grouped with other payment reactions.
            Event::Uninstalled => Self::Departed,
            Event::TrashedFromRig
            | Event::DelayedTurnEnd
            | Event::NonzeroCostInstall
            | Event::PredictedAccess
            | Event::PredictionMatched
            | Event::OwnFirstNonAgenda
            | Event::OwnFirstRemoteNonAgenda
            | Event::DelayedBreach
            | Event::DelayedCardAccess
            | Event::DelayedAgendaAccess
            | Event::ChosenIceRezzed
            | Event::SuccessfulRunAfterActivation => Self::Delayed,
            Event::GripOrDeckTrash => Self::Trashed,
            Event::NetOrMeatDamageTrash
            | Event::BypassFromHeap
            | Event::EncounterFromHeap
            | Event::ThreeSuccessesFromHeap
            | Event::ScoreFromHeap
            | Event::StartFromHeap
            | Event::BrokeAtStartFromHeap => Self::Heap,
            _ => Self::Active,
        }
    }

    pub(crate) fn available(self, g: &Game, source: Uid) -> bool {
        match self {
            Self::Run => g.attack_source() == Some(source),
            Self::Corp(event) => g.active_source(source, event).is_some() && !g.suppressed(source),
            Self::Access => g.accessed_card() == Some(source),
            Self::Delayed | Self::Departed => true,
            Self::Heap => g.runner.discard.iter().any(|p| p.uid == source),
            Self::Trashed => g
                .runner
                .discard
                .iter()
                .chain(&g.runner.removed)
                .any(|p| p.uid == source),
            // Older orders stored the hosted identity's UID. Keep its
            // signed choice while the same active card holds that guest.
            Self::Active => runner::active(g).any(|p| {
                p.uid == source
                    || g.hosted_identity(p)
                        .is_some_and(|guest| guest.uid == source)
            }),
        }
    }
}

impl CorpInstruction {
    pub(crate) fn observer(&self, window: Event, subject: Option<Uid>) -> Observer {
        use Event::*;
        match self.event {
            // Trash observers were captured together before the batch moved.
            _ if window == CorpCardTrashedByRunner || self.intrinsic() => Observer::Delayed,
            Stolen if subject == Some(self.source) => Observer::Delayed,
            DelayedSuccess | NextEncounterUnbroken | Forfeited => Observer::Delayed,
            _ if window == Accessed && subject == Some(self.source) => Observer::Access,
            event => Observer::Corp(event),
        }
    }

    pub(super) fn pending(&self, g: &Game, window: Event, subject: Option<Uid>) -> bool {
        // A previous sibling may have used the same once-per-turn ability.
        // Do not re-match any condition that was true only at the event.
        let can_use = match self.event {
            Event::TrashedOwnRezzed if window == Event::CorpCardTrashedByRunner => {
                g.matches_trigger(&g.corp.identity, self.event)
            }
            // Only the per-turn allowance can change here. Printed
            // subject conditions were already checked at the draw.
            Event::OutsideSpent | Event::CorpCardDrawn => g
                .piece(self.source)
                .is_some_and(|p| g.matches_trigger(p, self.event)),
            _ => true,
        };
        if !can_use {
            return false;
        }
        let observer = self.observer(window, subject);
        if let Observer::Corp(event) = observer {
            match g.trigger_origin(self.source, event, self.upgrade_handle) {
                Some(TriggerOrigin::Persistent(_)) => return true,
                None => return false,
                _ => {}
            }
        }
        observer.available(g, self.source)
    }
}

/// Loss of activity is an edge, not a question about the final board.
/// A new copy of an ability cannot regain a cancelled occurrence. Remove
/// it in place, including inside dormant callers and unfinished payments.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loss {
    LeftPlay,
    LeftZone,
    Derezzed,
    Blanked,
}

impl Loss {
    pub(crate) fn ends(self, observer: Observer, card: Source, lingering: bool) -> bool {
        match observer {
            Observer::Delayed | Observer::Run => false,
            Observer::Access => matches!(self, Self::LeftZone | Self::LeftPlay),
            Observer::Trashed | Observer::Heap | Observer::Departed => self == Self::LeftZone,
            Observer::Active => matches!(self, Self::LeftPlay | Self::Blanked),
            Observer::Corp(event) => {
                if self == Self::Derezzed
                    && event == Event::TurnStarted
                    && super::installed_start(card.print)
                {
                    return false;
                }
                // Only the printed persistent events are kept by the original run.
                !(lingering && card.persists_for(event))
            }
        }
    }
}

impl Game {
    /// Every occurrence still waiting for control, including parked runs.
    /// A Runner order moves out of these frames while being answered. It
    /// returns its siblings before the chosen effect can change the board.
    pub(super) fn queued_reactions(&self) -> impl Iterator<Item = (Uid, super::Binding)> + '_ {
        self.queue
            .iter()
            .flat_map(|task| {
                task.corp_observers()
                    .iter()
                    .map(|t| (t.source, t.binding))
                    .chain(
                        task.runner_observers()
                            .iter()
                            .map(|t| (t.source, t.binding)),
                    )
            })
            .chain(self.run.iter().flat_map(|run| run.pending_reactions()))
    }

    pub(crate) fn lose_observer(&mut self, card: Source, loss: Loss) {
        let run = self.run.as_ref();
        self.queue.lose_observer(card, loss, run);
        if let Some(run) = &mut self.run {
            run.including_suspended(|r| r.lose_observer(card, loss));
        }
    }

    /// Continuous effects can blank an ability without moving its card.
    /// Inspect only pending sources. An unavailable target or an inability
    /// to pay is not a loss of the printed ability.
    pub(crate) fn retire_blanked_observers(&mut self) {
        let mut blanked = Vec::new();
        let active = self.queued_reactions().map(|(uid, _)| uid);
        // A grouped trace has one occurrence, but every original copy can
        // independently lose eligibility before it is chosen.
        let reducers = self.queue.iter().flat_map(Task::trace_observers);
        for uid in active.chain(reducers.map(|copy| copy.uid)) {
            if self.suppressed(uid)
                && let Some(p) = self.piece(uid)
                && !blanked.contains(&Source::from(p))
            {
                blanked.push(Source::from(p));
            }
        }
        for card in blanked {
            self.lose_observer(card, Loss::Blanked);
        }
    }
}
