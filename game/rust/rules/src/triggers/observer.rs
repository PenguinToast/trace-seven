//! An occurrence identifies one option to order. Its observer determines
//! how long that option exists. Neither is a receipt or a menu position.
//! Once triggered, the instructions are independent of this check (CR 9.6).
use super::CorpInstruction;
use crate::{Event, Game, Source, Uid, runner};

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
}

impl Observer {
    pub(crate) fn for_event(event: Event, source: Uid, run_source: Option<Uid>) -> Self {
        match event {
            Event::WouldEndRun if Some(source) == run_source => Self::Run,
            Event::OwnFirstNonAgenda
            | Event::OwnFirstRemoteNonAgenda
            | Event::OwnRunStarted
            | Event::OwnEncounter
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
            Event::Uninstalled
            | Event::DelayedTurnEnd
            | Event::NonzeroCostInstall
            | Event::PredictedAccess
            | Event::PredictionMatched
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
            Self::Run => g.run.as_ref().is_some_and(|r| r.source == Some(source)),
            Self::Corp(event) => g.active_source(source, event).is_some() && !g.suppressed(source),
            Self::Access => g.accessed_card() == Some(source),
            Self::Delayed => true,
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
            Event::OutsideSpent => g
                .piece(self.source)
                .is_some_and(|p| g.matches_trigger(p, self.event)),
            _ => true,
        };
        can_use && self.observer(window, subject).available(g, self.source)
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
            Observer::Trashed | Observer::Heap => self == Self::LeftZone,
            Observer::Active => matches!(self, Self::LeftPlay | Self::Blanked),
            Observer::Corp(event) => {
                if self == Self::Derezzed
                    && event == Event::TurnStarted
                    && super::installed_start(card.print)
                {
                    return false;
                }
                // Only the printed persistent events are kept by the original run.
                !(lingering
                    && crate::definition(card.print)
                        .is_some_and(|d| d.persistent_events.contains(&event)))
            }
        }
    }
}

impl Game {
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
        let active = self.queue.iter().flat_map(|t| {
            t.corp_observers()
                .iter()
                .map(|i| i.source)
                .chain(t.runner_observers().iter().map(|i| i.source))
        });
        let runs = self.run.iter();
        for uid in active.chain(runs.flat_map(|r| r.pending_sources())) {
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
