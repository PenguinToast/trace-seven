//! Picking a destination can authorize the debit before the instruction
//! announces a target. Keep that intent only through the cost reactions.
use super::{After, Choice, INVALID, Pending, finish, hosting, install, interrupt, program_hosts};
use crate::{Action, Game, InstallationId, Piece, Result, Source, Uid, effects::Task, pay};
use serde::{Deserialize, Serialize};
use trace7_cards::selection::Program;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum PaidMove {
    Rehost(InstallationId),
    Swap(InstallationId, Program),
}

impl PaidMove {
    fn program(self) -> InstallationId {
        match self {
            Self::Rehost(id) | Self::Swap(id, _) => id,
        }
    }

    pub(super) fn pay(self, g: &mut Game, price: i16, target: Uid) -> Result<()> {
        let intended = Source::from(g.piece(target).ok_or(INVALID)?);
        // Release the picker’s caller before any nested decision takes it.
        finish(g)?;
        let checkpoint = g.before_cost();
        pay::ability_pay(g, self.program().uid, price)?;
        checkpoint.finish(
            g,
            self,
            |paid, g| paid.announce(g, intended),
            |paid| Task::RunnerAfter(After::Move { paid, intended }),
        )
    }

    fn targets(self, g: &Game) -> Vec<&Piece> {
        let Some(program) = self.program().in_rig(g).filter(|p| p.faceup) else {
            return vec![];
        };
        match self {
            Self::Rehost(_) => hosting::targets(g, program.uid).collect(),
            Self::Swap(_, filter) => program_hosts::targets(g, filter, true)
                .filter(|p| {
                    install::permitted(g, p)
                        && program.host.is_none_or(|id| {
                            g.piece(id).is_some_and(|host| {
                                program_hosts::placement_after(g, p, host, Some(program.uid))
                                    .is_some()
                            })
                        })
                })
                .collect(),
        }
    }

    pub(super) fn announce(self, g: &mut Game, intended: Source) -> Result<()> {
        let targets = self.targets(g);
        if targets.iter().any(|p| Source::from(*p) == intended) {
            self.resolve(g, intended.uid)
        } else if targets.is_empty() {
            Ok(())
        } else {
            interrupt(g, Pending::PaidMove(self))
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        out.extend(
            self.targets(g)
                .into_iter()
                .map(|p| Action::Runner(Choice::Pick(p.uid))),
        );
    }

    pub(super) fn apply(self, g: &mut Game, choice: &Choice) -> Result<()> {
        let Choice::Pick(target) = *choice else {
            return Err(INVALID);
        };
        if !self.targets(g).iter().any(|p| p.uid == target) {
            return Err(INVALID);
        }
        finish(g)?;
        self.resolve(g, target)
    }

    fn resolve(self, g: &mut Game, target: Uid) -> Result<()> {
        match self {
            Self::Rehost(id) => g.rehost_on_ice(id.uid, target),
            Self::Swap(id, _) => install::swap(g, id, target),
        }
    }
}
