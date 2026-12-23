//! A one-command handle allocation for an authenticated recording. Some
//! writers allocated the selected copy's new hand handle before rotating
//! the remaining pile. No issuer references survive this command.
use crate::{Action, Game, Phase, Piece, Result, Side::Corp};

/// One recorded decision boundary or attribution, independent of the user's
/// timing policy. Recovery cannot make an illegal cost payable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryStop {
    Order(crate::Side),
    #[cfg(feature = "replay-audit")]
    OrderFrom {
        actor: crate::Side,
        source: crate::Uid,
        batch: Option<usize>,
    },
    Host,
    EncounterCost(crate::Uid),
    #[cfg(feature = "replay-audit")]
    ArchiveAccess(crate::Uid),
    #[cfg(feature = "replay-audit")]
    Selected {
        actor: crate::Side,
        source: crate::Uid,
        target: crate::Uid,
    },
    #[cfg(feature = "replay-audit")]
    BreakRow {
        source: crate::Uid,
        ice: crate::Uid,
        row: crate::run::RowId,
    },
    TrashActor {
        source: crate::Uid,
        target: crate::Uid,
        actor: crate::Side,
    },
}

impl Game {
    pub fn set_recovery_stop(&mut self, stop: Option<RecoveryStop>) {
        self.recovery_stop = stop;
    }

    /// Consume a proved historical attribution once, at the exact mutation.
    /// An interrupted or retargeted instruction cannot inherit it.
    pub(super) fn recorded_trash_actor(
        &mut self,
        source: crate::Uid,
        target: crate::Uid,
    ) -> Result<Option<crate::Side>> {
        let Some(RecoveryStop::TrashActor {
            source: from,
            target: paid,
            actor,
        }) = self.recovery_stop
        else {
            return Ok(None);
        };
        if (from, paid) != (source, target) {
            return Err("Unexpected trash attribution");
        }
        self.recovery_stop = None;
        Ok(Some(actor))
    }

    pub(crate) fn at_recovery_stop(&self, actions: &[Action]) -> bool {
        match self.recovery_stop {
            Some(RecoveryStop::Order(side)) if self.side == side => {
                actions.iter().any(|a| self.order_binding(a).is_some())
            }
            #[cfg(feature = "replay-audit")]
            Some(RecoveryStop::OrderFrom {
                actor,
                source,
                batch,
            }) if self.side == actor => {
                let mut offered = actions.iter().filter_map(|a| self.order_binding(a));
                // Run and rig plans permute the whole group. Let Smart
                // resolve independent effects preceding the recorded group.
                // Corp orders can also permute just the ready subset.
                if let Some(count) = batch
                    && matches!(self.phase, Phase::Run | Phase::Runner)
                    && offered.clone().count() != count
                {
                    return false;
                }
                // This locates the stop only. The scheduler still checks
                // every selected instruction before applying the plan.
                offered.any(|(_, uid, _)| uid == source)
            }
            Some(RecoveryStop::Host) => actions
                .iter()
                .any(|a| matches!(a, Action::Runner(crate::runner::Choice::Host(_)))),
            #[cfg(feature = "replay-audit")]
            Some(RecoveryStop::Selected {
                actor,
                source,
                target,
            }) if actor == self.side => match actions {
                [Action::Select(uid)] if *uid == target => {
                    self.prompt.is_some_and(|p| p.source == source)
                }
                [Action::Runner(crate::runner::Choice::Pick(uid))] if *uid == target => {
                    matches!(self.runner_pending.as_ref(),
                            Some(crate::runner::Pending::InstallHeld { source: owner, .. })
                                if *owner == source)
                }
                _ => false,
            },
            #[cfg(feature = "replay-audit")]
            Some(RecoveryStop::ArchiveAccess(uid)) if self.side == crate::Side::Runner => {
                actions.contains(&Action::Encounter(crate::run::Choice::Archives(uid)))
            }
            _ => false,
        }
    }
}

pub(crate) struct Allocation {
    pub(super) handle: u64,
}

impl Game {
    /// Only the archive adapter calls this after authenticating the
    /// selection and the exact order of the recorded fresh handles.
    pub fn apply_staged_allocation(&mut self, action: Action) -> Result<Vec<Action>> {
        const INVALID: &str = "Invalid staged handle allocation";
        let Action::Select(target) = action else {
            return Err(INVALID);
        };
        if self.side != Corp
            || self.phase != Phase::Choice
            || self.prompt.is_none_or(|p| p.owner != Corp)
            || self.staged_allocation.is_some()
            || !self.corp.deck.iter().any(|p| p.uid == target)
        {
            return Err(INVALID);
        }
        // A failed validation or a different continuation must never arm
        // the next action or leave behind a partially consumed shuffle.
        let mut candidate = self.clone();
        candidate.staged_allocation = Some(target);
        let menu = candidate.apply_and_offer(action)?;
        if candidate.staged_allocation.is_some()
            || candidate
                .corp
                .hand
                .last()
                .is_none_or(|p| p.uid != target || p.handle != self.next_handle)
            || self.next_handle.checked_add(self.corp.deck.len() as u64)
                != Some(candidate.next_handle)
        {
            return Err(INVALID);
        }
        *self = candidate;
        Ok(menu)
    }

    /// Reserve once at the physical allocation point. The ordinary
    /// shuffle, reveal, movement and any later reactions run unchanged.
    pub(crate) fn allocate_selected(&mut self, target: &Piece) -> Option<Allocation> {
        if self.staged_allocation != Some(target.uid) {
            return None;
        }
        self.staged_allocation = None;
        let handle = self.next_handle;
        self.next_handle += 1;
        Some(Allocation { handle })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Action, Game, Occurrence, Phase,
        Side::Corp,
        Source, id,
        test_support::{install, restore, table},
    };

    fn at_search(sibling: Option<&str>) -> Game {
        let mut g = table();
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        g.phase = Phase::Response;
        let vault = install(&mut g, "malapert_data_vault");
        if let Some(name) = sibling {
            install(&mut g, name);
            g.runner.hand[0].id = id("corroder").unwrap();
        }
        let scored = install(&mut g, "offworld_office");
        let agenda = g.piece_mut(scored).unwrap();
        agenda.rezzed = false;
        agenda.advancement = agenda.id.card().advancement.unwrap();
        let mut remote = crate::Server::new("remote1".into());
        remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
        g.servers.push(remote);
        g.next_remote = 2;
        let mut actions = vec![Action::Score(scored), Action::Select(scored)];
        if sibling == Some("tucana") {
            actions.push(Action::Select(vault));
        }
        actions.push(Action::Answer(true));
        for (rev, action) in actions.into_iter().enumerate() {
            g.begin_revision(3 + rev as u32);
            g.begin_recording();
            g.apply(action).unwrap();
        }
        let mut g = restore(&g);
        g.begin_revision(7);
        g.begin_recording();
        g
    }

    #[test]
    fn reconcile_a_single_revealed_rd_search() {
        for sibling in [None, Some("tucana"), Some("pantograph")] {
            let mut game = at_search(sibling);
            let first = game.next_handle();
            let found = game.corp.deck[1].uid;
            let mut live = game.clone();
            let expected = live.apply_and_offer(Action::Select(found)).unwrap();
            let actual = game.apply_staged_allocation(Action::Select(found)).unwrap();
            assert_eq!(expected, actual);
            assert_eq!(game.phase, live.phase);
            assert_eq!(game.side, live.side);
            assert_eq!(game.random_index, live.random_index);
            assert_eq!(game.revealed, live.revealed);
            assert_eq!(game.next_handle(), live.next_handle());
            assert_eq!(game.runner.credits, live.runner.credits);
            assert_eq!(game.corp.deck.len(), live.corp.deck.len());
            for (ordinary, imported) in live.corp.deck.iter().zip(&game.corp.deck) {
                assert_eq!(imported.uid, ordinary.uid);
                assert_eq!(imported.id, ordinary.id);
                assert_eq!(imported.handle, ordinary.handle + 1);
            }
            let added = game.corp.hand.last().unwrap();
            assert_eq!(added.uid, found);
            assert_eq!(added.handle, first);
            assert_eq!(
                live.corp.hand.last().unwrap().handle,
                live.next_handle() - 1
            );
            // The movement issues its own receipt and refers to the actual
            // reveal. No journal entry may require a retroactive edit.
            let mut expected = live.activity().clone();
            let [_, reveal, moved, ..] = expected.events.as_mut_slice() else {
                panic!("Expected a public search");
            };
            assert_eq!(moved.parent, Some(reveal.id));
            let Occurrence::ToHand { card, .. } = &mut moved.fact else {
                panic!("Expected a hand arrival");
            };
            card.handle = first;
            assert_eq!(*card, Source::from(added));
            assert_eq!(game.activity(), &expected);
            assert!(game.staged_allocation.is_none());
            let restored = restore(&game);
            assert_eq!(restored.corp.hand.last(), Some(added));
            assert_eq!(restored.corp.deck, game.corp.deck);
            assert!(restored.staged_allocation.is_none());
        }
    }

    #[test]
    fn failed_staging_cannot_reserve_the_next_selection() {
        let mut g = at_search(None);
        let found = g.corp.deck[1].uid;
        let forbidden = g.corp.deck[0].uid;
        g.corp.deck[0].id = id("tomorrows_headline").unwrap();
        let before = (g.next_handle(), g.random_index);
        assert!(
            g.apply_staged_allocation(Action::Select(forbidden))
                .is_err()
        );
        assert_eq!(before, (g.next_handle(), g.random_index));
        assert!(g.staged_allocation.is_none());
        g.apply(Action::Select(found)).unwrap();
        assert_eq!(g.corp.hand.last().unwrap().handle, g.next_handle() - 1);
    }
}
