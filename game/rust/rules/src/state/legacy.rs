//! A one-command handle allocation for an authenticated recording. Some
//! writers allocated the selected copy's new hand handle before rotating
//! the remaining pile. No issuer references survive this command.
use crate::{Action, Game, Phase, Piece, Result, Side::Corp};

/// One recorded decision boundary or attribution, independent of the user's
/// timing policy. Recovery cannot make an illegal cost payable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryStop {
    Order(crate::Side),
    OrderInstruction(crate::InstructionId),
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
    ProgramReview(crate::Uid),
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

fn pending_derez(task: &crate::effects::Task) -> Option<crate::Uid> {
    match task {
        crate::effects::Task::Apply {
            owner: crate::Side::Runner,
            source,
            effect: crate::Effect::DerezAndLock(_),
            ..
        } => Some(*source),
        _ => None,
    }
}

impl Game {
    /// Earlier Councilman saves could pause after the credit debit
    /// with only the sacrifice and its benefit left on the stack. Decode
    /// the pair once, preserving each task's own payment and event scope.
    pub(super) fn bind_source_costs(&mut self) {
        if !crate::runner::WRITE_PAID_INSTRUCTIONS {
            return;
        }
        let mut payer = None;
        for task in self.queue.iter_mut() {
            if let crate::effects::Task::Apply {
                owner: crate::Side::Runner,
                source,
                effect,
                ..
            } = task
                && *effect == crate::Effect::TrashSourceAsCost
                && Some(*source) == payer
            {
                *effect = crate::Effect::SacrificeSource;
            }
            payer = pending_derez(task);
        }
    }

    pub(crate) fn prior_sacrifice(&self, source: crate::Uid) -> bool {
        self.queue.last().and_then(pending_derez) == Some(source)
    }

    pub fn set_recovery_stop(&mut self, stop: Option<RecoveryStop>) {
        self.recovery_stop = stop;
    }

    /// A single card can react to both an installation and a second
    /// installation caused by the first. The copy in a recorded order
    /// alone cannot identify which of the nested groups was interrupted.
    /// Retain the first stop and also try following ordinary Smart policy
    /// to the suspended instruction, without answering a player decision.
    pub fn suspended_recovery_order(&self, menu: &[Action]) -> Result<Option<(Self, Vec<Action>)>> {
        use crate::{InstructionId, effects::Task};
        let source: Option<crate::Uid> = match self.recovery_stop {
            Some(RecoveryStop::Order(_)) => None,
            #[cfg(feature = "replay-audit")]
            Some(RecoveryStop::OrderFrom { source, .. }) => Some(source),
            _ => return Ok(None),
        };
        if !self.at_recovery_stop(menu) || !self.automation().smart(self.side) {
            return Ok(None);
        }
        let repeated = |uid: crate::Uid| {
            source.map_or_else(
                || menu.iter().any(|a| self.ordered_source(a) == Some(uid)),
                |expected| uid == expected,
            )
        };
        // Corp orders use the top stack entry as their active group.
        // Runner orders move it into the prompt while it is active.
        let active = usize::from(!self.corp_instructions().is_empty());
        let suspended = self
            .queue
            .iter()
            .rev()
            .skip(active)
            .filter_map(|task| match task {
                Task::RunnerTriggers(group)
                    if self.side == crate::Side::Runner && group.len() > 1 =>
                {
                    group
                        .iter()
                        .find(|t| repeated(t.source))
                        .map(|t| t.binding.id)
                }
                Task::Triggers { remaining, .. } if self.side == Corp && remaining.len() > 1 => {
                    remaining
                        .iter()
                        .find(|t| repeated(t.source))
                        .map(|t| t.binding.id)
                }
                _ => None,
            })
            .find(|id| *id != InstructionId::default());
        let Some(id) = suspended else {
            return Ok(None);
        };
        let mut next = self.clone();
        next.set_recovery_stop(Some(RecoveryStop::OrderInstruction(id)));
        let actions = next.resolve_forced()?;
        if !next.at_recovery_stop(&actions) {
            return Ok(None);
        }
        next.set_recovery_stop(self.recovery_stop);
        next.observe_settlement();
        Ok(next.at_recovery_stop(&actions).then_some((next, actions)))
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
            Some(RecoveryStop::OrderInstruction(id)) => actions.iter().any(|a| {
                self.order_binding(a)
                    .is_some_and(|(key, _, _)| key == crate::triggers::OrderKey::Occurrence(id))
            }),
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
            Some(RecoveryStop::ProgramReview(uid)) => {
                self.side == crate::Side::Runner
                    && self.program_under_review().is_some_and(|p| p.uid == uid)
            }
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
    fn nested_orders_of_the_same_source_keep_their_distinct_installations() {
        use super::RecoveryStop;
        use crate::{
            Side::Runner,
            runner::{self, Choice},
        };
        use trace7_cards::selection::ProgramArea;

        let mut g = table();
        let testing = install(&mut g, "environmental_testing");
        let draw = install(&mut g, "lilypad");
        g.piece_mut(testing).unwrap().power = 2;
        g.runner.hand[0].id = id("muse").unwrap();
        let muse = g.runner.hand[0].uid;
        g.runner.deck[0].id = id("coalescence").unwrap();
        let program = g.runner.deck[0].uid;
        let order = |uid| Action::Runner(Choice::Order(uid));
        runner::install_free(&mut g, muse).unwrap();
        g.settle().unwrap();
        g.apply(order(muse)).unwrap();
        g.apply(Action::Runner(Choice::Area(ProgramArea::Stack)))
            .unwrap();
        let prepared = restore(&g);
        for manual in [true, false] {
            let mut game = prepared.clone();
            game.manual_windows[Runner as usize] = manual;
            game.begin_revision(4);
            game.begin_recording();
            let play = Action::Runner(Choice::Pick(program));
            let mut live = game.clone();
            live.apply(play.clone()).unwrap();
            game.set_recovery_stop(Some(RecoveryStop::Order(Runner)));
            let inner = game.apply_and_offer(play).unwrap();
            assert!(inner.contains(&order(program)) && inner.contains(&order(testing)));
            assert_eq!(game.piece(testing).unwrap().power, 2);
            let candidate = game.suspended_recovery_order(&inner).unwrap();
            if manual {
                assert!(candidate.is_none());
                assert_eq!(inner, live.actions());
                continue;
            }
            let (mut next, outer) = candidate.unwrap();
            assert!(outer.contains(&order(draw)) && outer.contains(&order(testing)));
            assert_eq!(next.generation, live.generation);
            assert_eq!(next.random_index, live.random_index);
            assert_eq!(next.activity(), live.activity());
            assert_eq!(next.piece(program).unwrap().power, 2);
            assert_eq!(next.piece(testing).unwrap().power, 3);
            assert_eq!(outer, live.actions());
            assert!(next.suspended_recovery_order(&outer).unwrap().is_none());
            next.set_recovery_stop(None);
            let mut resumed = restore(&next);
            let credits = resumed.runner.credits;
            resumed.apply(order(testing)).unwrap();
            assert_eq!(resumed.runner.credits, credits + 9);
            assert!(resumed.runner.discard.iter().any(|p| p.uid == testing));
        }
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
