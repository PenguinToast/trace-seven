//! Shared Smart ordering for simultaneous reactions. Resolve one source,
//! then query the remaining sources again against the updated board.
use crate::{Event, Game, Piece, Uid, definition};
use trace7_cards::reactions::{Change, Facts, Group, Hint, Quote};

struct Context<'a> {
    game: &'a Game,
    source: &'a Piece,
}

impl Facts for Context<'_> {
    fn successful_here_last_turn(&self) -> bool {
        self.game
            .successful_servers_last_turn
            .servers()
            .iter()
            .any(|id| {
                self.game
                    .server(id)
                    .is_some_and(|s| s.root.iter().any(|p| p.uid == self.source.uid))
            })
    }

    fn has_hq_or_facedown_archive(&self) -> bool {
        !self.game.corp.hand.is_empty() || self.game.corp.discard.iter().any(|p| !p.faceup)
    }

    fn hq_at_limit(&self) -> bool {
        self.game.corp.hand.len() == self.game.hand_limit(crate::Side::Corp)
    }

    fn runner_clicks(&self) -> u8 {
        self.game.runner.clicks
    }
    fn runner_credits(&self) -> i16 {
        self.game.runner.credits
    }

    fn credits(&self) -> i16 {
        self.source.credits
    }

    fn viruses(&self) -> i16 {
        self.game.viruses(self.source)
    }

    fn at_designated_server(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| {
            self.game
                .runner_state
                .designated
                .iter()
                .any(|(uid, site)| *uid == self.source.uid && *site == r.server)
        })
    }

    fn power(&self) -> i16 {
        self.source.power
    }

    fn agenda(&self) -> i16 {
        self.source.agenda
    }

    fn can_charge(&self) -> bool {
        self.game.rig.iter().any(|p| p.power > 0)
    }

    fn unused_memory(&self) -> i16 {
        crate::runner::max_memory(self.game) - crate::runner::memory(self.game)
    }

    fn protecting_ice(&self) -> usize {
        self.game
            .run
            .as_ref()
            .and_then(|r| self.game.server(&r.server))
            .map_or(0, |s| s.ice.len())
    }

    fn ice_passed(&self) -> usize {
        self.game.run.as_ref().map_or(0, |run| run.passed)
    }

    fn archives_flipped(&self) -> usize {
        self.game.archives_revealed.len()
    }

    fn heap_empty(&self) -> bool {
        self.game.runner.discard.is_empty()
    }

    fn archives_empty(&self) -> bool {
        self.game.corp.discard.is_empty()
    }

    fn stolen(&self) -> bool {
        self.game
            .runner
            .scored
            .iter()
            .any(|p| p.uid == self.source.uid)
    }

    fn tagged(&self) -> bool {
        self.game.runner.tags > 0
    }

    fn has_target(&self) -> bool {
        crate::corp_extra::selection::has_target(self.game, self.source)
    }

    fn scored_this_turn(&self) -> bool {
        self.source.scored_turn == Some(self.game.serial)
    }

    fn other_scored_copy(&self) -> bool {
        self.game
            .corp
            .scored
            .iter()
            .chain(&self.game.runner.scored)
            .any(|p| p.uid != self.source.uid && p.id == self.source.id)
    }

    fn has_unrezzed_ice(&self) -> bool {
        self.game
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .any(|p| !p.rezzed)
    }

    fn has_resource(&self) -> bool {
        self.game.installed_resource()
    }

    fn unused_in_run(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|run| !run.activated.contains(&self.source.uid))
    }

    fn host_protects_attacked(&self) -> bool {
        self.game
            .run
            .as_ref()
            .and_then(|r| self.game.server(&r.server))
            .is_some_and(|server| server.ice.iter().any(|p| Some(p.uid) == self.source.host))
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

    fn distinct_actions(&self, count: usize) -> bool {
        self.game.repeats.as_ref().is_some_and(|actions| {
            actions.len() == count
                && actions
                    .iter()
                    .enumerate()
                    .all(|(i, key)| !actions[..i].contains(key))
        })
    }

    fn operation_played(&self) -> bool {
        self.game.operation_played
    }

    fn attacked(&self, id: &str) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.server == id)
    }

    fn action_count(&self) -> usize {
        self.game.action_count()
    }

    fn has_mark(&self) -> bool {
        self.game.runner_state.mark.is_some()
    }

    fn runner_has_drawn(&self) -> bool {
        self.game.runner_state.draw_turn == Some(self.game.serial)
    }

    fn grip_size(&self) -> usize {
        self.game.runner.hand.len()
    }

    fn corp_credits(&self) -> i16 {
        self.game.corp.credits
    }

    fn advancement(&self) -> i16 {
        self.source.advancement
    }

    fn agenda_op_credit(&self) -> bool {
        self.game.agenda_op_credit
    }

    fn hq_size(&self) -> usize {
        self.game.corp.hand.len()
    }

    fn all_centrals(&self) -> bool {
        self.game.all_centrals()
    }
    fn threat(&self) -> i16 {
        self.game.stats().threat
    }
    fn can_install_from_heap(&self) -> bool {
        crate::runner::heap_installable(self.game, self.source.uid)
    }
    fn accessed_this_turn(&self) -> bool {
        self.game.accessed_turn == Some(self.game.serial)
    }

    fn face(&self) -> u8 {
        self.source.face
    }

    fn resolved_subroutine(&self) -> bool {
        self.game
            .run
            .as_ref()
            .is_some_and(|r| r.resolved_subroutine)
    }

    fn breached_target(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| r.breached_target)
    }

    fn used(&self) -> bool {
        self.source.used == Some(self.game.serial)
    }

    fn observes(&self, change: Change) -> bool {
        let g = self.game;
        // A reaction's target may only become eligible during resolution.
        // Ask the active definitions, without inspecting any hidden zones.
        let installed = g
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && !g.suppressed(p.uid));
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
        !self.suppressed(source.uid)
            && definition(source.id).is_some_and(|d| {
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
        self.automatic_first(hints).is_some()
    }

    pub(crate) fn automatic_first(
        &self,
        hints: impl Iterator<Item = Option<Hint>>,
    ) -> Option<usize> {
        let mut group = None;
        let mut draws = 0;
        let mut first_fixed = None;
        let mut needs_choice = false;
        for (i, hint) in hints.enumerate() {
            let Some(hint) = hint else {
                needs_choice = true;
                continue;
            };
            if let Some(next) = hint.group {
                if next == Group::Inert {
                    return Some(i);
                }
                if group.is_some_and(|current| current != next || next == Group::SingleChoice) {
                    needs_choice = true;
                }
                group = Some(next);
            } else {
                first_fixed.get_or_insert(i);
            }
            draws += usize::from(hint.corp_draws);
        }
        let first = if matches!(group, Some(Group::SingleChoice | Group::OptionalCorpDraw)) {
            first_fixed.unwrap_or(0)
        } else {
            0
        };
        (!needs_choice && self.corp.deck.len() >= draws).then_some(first)
    }
}
