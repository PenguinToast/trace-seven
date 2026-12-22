//! Shared Smart ordering for simultaneous reactions. Resolve one source,
//! then query the remaining sources again against the updated board.
use crate::{Event, Game, Piece, Uid, definition};
use trace7_cards::reactions::{Change, Facts, Hint, Quote};

struct Context<'a> {
    game: &'a Game,
    source: &'a Piece,
}

impl Facts for Context<'_> {
    fn credits(&self) -> i16 {
        self.source.credits
    }

    fn viruses(&self) -> i16 {
        self.source.virus
    }

    fn power(&self) -> i16 {
        self.source.power
    }

    fn can_charge(&self) -> bool {
        self.game.rig.iter().any(|p| p.power > 0)
    }

    fn unused_memory(&self) -> i16 {
        crate::runner::max_memory(self.game) - crate::runner::memory(self.game)
    }

    fn ice_passed(&self) -> usize {
        self.game.run.as_ref().map_or(0, |run| run.passed)
    }

    fn host_rezzed(&self) -> bool {
        self.source
            .host
            .and_then(|uid| self.game.piece(uid))
            .is_some_and(|p| p.rezzed)
    }

    fn has_hosted(&self) -> bool {
        self.game
            .installed()
            .any(|p| p.host == Some(self.source.uid))
    }

    fn action_count(&self) -> usize {
        self.game.action_count()
    }

    fn runner_has_drawn(&self) -> bool {
        self.game.runner_state.draw_turn == Some(self.game.serial)
    }

    fn observes(&self, change: Change) -> bool {
        let g = self.game;
        // A reaction's target may only become eligible during resolution.
        // Ask the active definitions, without inspecting any hidden zones.
        let installed = g
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed);
        let run_event = g
            .run
            .as_ref()
            .and_then(|run| run.source)
            .and_then(|uid| g.runner.resolving.iter().find(|p| p.uid == uid && p.faceup));
        [&g.corp.identity, &g.runner.identity]
            .into_iter()
            .chain(&g.corp.scored)
            .chain(installed)
            .chain(g.rig.iter().filter(|p| p.faceup))
            .chain(run_event)
            .any(|source| {
                definition(source.id)
                    .is_some_and(|d| (d.observes)(change, &Context { game: g, source }))
            })
    }
}

impl Game {
    /// Check eligibility once, when the triggering event occurs. An earlier
    /// resolution can change the ordering hints without unmatching a trigger.
    pub(crate) fn matches_trigger(&self, source: &Piece, event: Event) -> bool {
        definition(source.id).is_some_and(|d| {
            d.triggers.iter().any(|t| t.on == event)
                && d.reaction(event)
                    .is_none_or(|rule| (rule.eligible)(&Context { game: self, source }))
        })
    }

    pub(crate) fn trigger_available(&self, uid: Uid, event: Event) -> bool {
        self.piece(uid).is_some_and(|source| {
            definition(source.id)
                .and_then(|d| d.reaction(event))
                .is_none_or(|rule| (rule.available)(&Context { game: self, source }))
        })
    }

    pub(crate) fn order_hint(&self, uid: Uid, event: Event) -> Option<Hint> {
        let source = self.piece(uid)?;
        let rule = definition(source.id)?.reaction(event)?;
        (rule.hint)(&Context { game: self, source })
    }

    pub(crate) fn order_quote(&self, source: &Piece, event: Event) -> Option<Quote> {
        let rule = definition(source.id)?.reaction(event)?;
        let facts = Context { game: self, source };
        if !(rule.available)(&facts) {
            return Some(Quote::text("Can’t use this ability right now."));
        }
        Some((rule.quote?)(&facts))
    }

    /// Independent instructions can resolve alongside one compatible group.
    /// Count all required draws together to avoid choosing who decks out.
    pub(crate) fn automatic_order(&self, hints: impl Iterator<Item = Option<Hint>>) -> bool {
        let mut group = None;
        let mut draws = 0;
        for hint in hints {
            let Some(hint) = hint else { return false };
            if let Some(next) = hint.group {
                if group.is_some_and(|current| current != next) {
                    return false;
                }
                group = Some(next);
            }
            draws += usize::from(hint.corp_draws);
        }
        self.corp.deck.len() >= draws
    }
}
