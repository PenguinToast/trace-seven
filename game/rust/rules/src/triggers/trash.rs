//! Capture paid and mandatory Corp reactions before the physical move.
//! A departing observer may remain effective for one batch or for one run.
//! The batch list is local to resolution. The run owns longer lifetimes.
use super::CorpInstruction;
use crate::{Event, Game, Side, Uid};

/// An observer removed during a single simultaneous instruction.
pub(crate) struct BatchObserver {
    server: String,
    source: Uid,
    event: Event,
}

impl Game {
    pub(crate) fn corp_trash_observers(
        &mut self,
        uid: Uid,
        actor: Side,
        retained: Option<&mut Vec<BatchObserver>>,
    ) -> Vec<CorpInstruction> {
        use Event::*;
        let installed = self
            .servers
            .iter()
            .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid));
        let (origin, content) = if let Some(site) = installed {
            (
                Some(site.id.as_str()),
                site.root.iter().any(|p| p.uid == uid && p.host.is_none()),
            )
        } else if self.corp.hand.iter().any(|p| p.uid == uid) {
            (Some("hq"), true)
        } else if self.corp.deck.iter().any(|p| p.uid == uid) {
            (Some("rd"), true)
        } else if self.corp.discard.iter().any(|p| p.uid == uid) {
            (Some("archives"), false)
        } else {
            (None, false)
        };
        let mut instructions = Vec::new();
        if actor == Side::Runner {
            let first = installed.is_some()
                && self.runner_state.trashed_installed_corp != Some(self.serial);
            if first {
                self.runner_state.trashed_installed_corp = Some(self.serial);
            }
            self.observe_runner_trash(uid, origin, content, first, &mut instructions);
        }
        // A local observer can watch either player trash an installation.
        if let Some(site) = installed {
            instructions.extend(
                site.root
                    .iter()
                    .filter(|p| p.rezzed && self.matches_trigger(p, InstalledCorpTrashHere))
                    .map(|p| CorpInstruction::new(p.uid, InstalledCorpTrashHere)),
            );
        }
        if let (Some(site), Some(retained)) = (origin, retained) {
            // The run may also retain this source. Earn each instruction once.
            for t in retained
                .iter()
                .filter(|t| t.server == site || t.event == CorpCardTrashedByRunner)
            {
                let applies = match t.event {
                    RunnerTrashBatchHere | CorpCardTrashedByRunner => actor == Side::Runner,
                    RunnerTrashedContentHere => actor == Side::Runner && content,
                    InstalledCorpTrashHere => installed.is_some(),
                    _ => false,
                };
                if applies
                    && !instructions
                        .iter()
                        .any(|i| i.source == t.source && i.event == t.event)
                {
                    instructions.push(CorpInstruction::new(t.source, t.event));
                }
            }
            for t in &instructions {
                if t.source == uid
                    && matches!(
                        t.event,
                        RunnerTrashBatchHere
                            | RunnerTrashedContentHere
                            | InstalledCorpTrashHere
                            | CorpCardTrashedByRunner
                    )
                {
                    retained.push(BatchObserver {
                        server: site.to_owned(),
                        source: uid,
                        event: t.event,
                    });
                }
            }
        }
        instructions
    }

    fn observe_runner_trash(
        &self,
        uid: Uid,
        origin: Option<&str>,
        content: bool,
        first_installed: bool,
        instructions: &mut Vec<CorpInstruction>,
    ) {
        use Event::*;
        let first = !self.trashed_corp_this_turn;
        let local = origin.and_then(|id| self.server(id));
        // Intrinsic trash abilities precede the active sources. An ordinary
        // observer of its own departure follows the other active sources.
        let departing = self.piece(uid);
        if let Some(p) = departing.filter(|p| self.matches_trigger(p, TrashedRezzedByRunner)) {
            let event = TrashedRezzedByRunner;
            let effect = origin
                .and_then(trace7_cards::selection::Site::from_id)
                .and_then(|site| {
                    crate::definition(self.ability_print(p))?
                        .triggers
                        .iter()
                        .filter(|t| t.on == event)
                        .find_map(|t| t.at_site(site))
                });
            // A printed trash instruction participates in the window even
            // when its "was rezzed" condition will fail at resolution.
            // Snapshot the result now, before the card enters Archives.
            instructions.push(match effect {
                _ if !p.rezzed => CorpInstruction {
                    consequence: Some(Box::new(super::Consequence::Inactive)),
                    ..CorpInstruction::new(uid, event)
                },
                Some(effect) => CorpInstruction::bound(uid, event, effect),
                None => CorpInstruction::new(uid, event),
            });
        }
        let roots = self
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && p.uid != uid);
        let agendas = self.scored_agendas(Side::Corp).filter(|p| {
            self.active == Side::Runner || self.matches_trigger(p, FirstCorpCardTrashedByRunner)
        });
        for card in std::iter::once(&self.corp.identity)
            .chain(roots)
            .chain(agendas)
            .chain(departing.filter(|p| p.rezzed))
        {
            let here = local.is_some_and(|s| s.root.iter().any(|p| p.uid == card.uid));
            for (eligible, event) in [
                (first, FirstCorpCardTrashedByRunner),
                (first_installed, FirstInstalledCorpTrash),
                (first && !self.stolen_this_turn, FirstInterference),
                (here, RunnerTrashBatchHere),
                (here && content, RunnerTrashedContentHere),
                (true, CorpCardTrashedByRunner),
            ] {
                if eligible && self.matches_trigger(card, event) {
                    instructions.push(CorpInstruction::new(card.uid, event));
                }
            }
        }
        if content && let Some(site) = origin {
            for card in self.persistent_observers(site, RunnerTrashedContentHere) {
                if card.uid != uid && self.matches_trigger(card, RunnerTrashedContentHere) {
                    instructions.push(CorpInstruction::new(card.uid, RunnerTrashedContentHere));
                }
            }
        }
    }
}
