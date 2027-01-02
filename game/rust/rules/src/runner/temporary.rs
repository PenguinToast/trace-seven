//! Programs that remain installed temporarily, and programs used during a run.
//! Both follow the physical copy across the install/payment continuations.
use super::{Choice, INVALID, Pending, finish, install, interrupt, modifiers};
use crate::{Action, Game, Kind, Piece, Result, Side::Runner, Uid};
use serde::{Deserialize, Serialize};
use trace7_cards::{Modifier, selection::ProgramArea as Area};

/// A lease belongs to this installation until it departs. A return
/// additionally identifies the instruction that can collect the card.
/// The installation lists remain the save representation.
#[derive(Clone, Copy)]
pub(crate) enum ProgramLease {
    Remove,
    Return(Uid),
}

impl super::State {
    pub(crate) fn program_leases(&self) -> impl Iterator<Item = (Uid, ProgramLease)> + '_ {
        self.expiring_installs
            .iter()
            .map(|&target| (target, ProgramLease::Remove))
            .chain(
                self.return_programs
                    .iter()
                    .map(|&(source, target)| (target, ProgramLease::Return(source))),
            )
    }

    pub(crate) fn expiring_programs(&self) -> impl Iterator<Item = Uid> + '_ {
        self.program_leases()
            .filter_map(|(target, lease)| matches!(lease, ProgramLease::Remove).then_some(target))
    }
}

impl Game {
    /// A scheduled turn-end return has no run-end reminder. Project
    /// only public sources and faceup targets for the shared table.
    pub fn returning_after_run(&self) -> impl Iterator<Item = (&Piece, &Piece)> {
        self.runner_state
            .program_leases()
            .filter_map(|(uid, lease)| {
                let ProgramLease::Return(source) = lease else {
                    return None;
                };
                let source = self.public_piece(source)?;
                let rule = crate::definition(source.id)?;
                if !rule
                    .triggers
                    .iter()
                    .any(|t| t.on == crate::Event::OwnRunEnded)
                {
                    return None;
                }
                let target = self.rig.iter().find(|p| p.uid == uid && p.faceup)?;
                Some((source, target))
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgramPrompt {
    ChoosePile,
    Stack,
    Heap,
    Grip,
    Used,
}

impl Game {
    pub fn install_for_run(&self, source: Uid) -> bool {
        self.attack_source() == Some(source)
    }

    pub(crate) fn record_program_use(&mut self, uid: Uid) {
        let Some(event) = self
            .active_run()
            .and_then(|r| r.source)
            .and_then(|id| self.piece(id))
        else {
            return;
        };
        if modifiers(event).contains(&Modifier::TrackProgramUse)
            && self
                .rig
                .iter()
                .any(|p| p.uid == uid && p.id.card().kind == Kind::Program)
            && let Some(run) = self.active_run_mut()
            && !run.run_effects().marked_programs.contains(&uid)
        {
            run.run_effects_mut().marked_programs.push(uid);
        }
    }
}

fn targets(g: &Game, prompt: ProgramPrompt) -> impl Iterator<Item = &Piece> {
    use ProgramPrompt::*;
    let cards: &[Piece] = match prompt {
        Stack => &g.runner.deck,
        Heap if !g.heap_locked() => &g.runner.discard,
        Used => &g.rig,
        _ => &[],
    };
    let grip = (prompt == Grip).then(|| install::grip_sources(g, None));
    cards
        .iter()
        .chain(grip.into_iter().flatten())
        .filter(move |p| {
            p.id.card().kind == Kind::Program
                && match prompt {
                    Used => {
                        p.faceup
                            && g.run
                                .as_ref()
                                .is_some_and(|r| r.run_effects().marked_programs.contains(&p.uid))
                    }
                    _ => install::eligible_free(g, p),
                }
        })
}

pub(super) fn offer(g: &mut Game, source: Uid, prompt: ProgramPrompt) -> Result<()> {
    use ProgramPrompt::*;
    if prompt != ChoosePile && targets(g, prompt).next().is_none() {
        if prompt == Stack {
            g.shuffle(Runner);
        }
        return Ok(());
    }
    if matches!(prompt, Grip | Heap | Stack) {
        g.offer_free_install(source);
    }
    interrupt(g, Pending::Temporary { source, prompt })
}

pub(super) fn options(g: &Game, source: Uid, prompt: ProgramPrompt, out: &mut Vec<Action>) {
    use ProgramPrompt::*;
    if prompt == ChoosePile {
        out.extend([Area::Stack, Area::Heap].map(|area| Action::Runner(Choice::Area(area))));
        if g.install_for_run(source) {
            out.push(Action::Runner(Choice::Decline));
        }
        return;
    }
    let mut cards: Vec<_> = targets(g, prompt).collect();
    if matches!(prompt, Stack | Heap) {
        cards.sort_by_key(|p| p.id.name());
    }
    out.extend(
        cards
            .into_iter()
            .map(|p| Action::Runner(Choice::Pick(p.uid))),
    );
    if matches!(prompt, Stack | Grip) || (prompt == Heap && g.install_for_run(source)) {
        out.push(Action::Runner(Choice::Pass));
    }
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    prompt: ProgramPrompt,
    choice: &Choice,
) -> Result<()> {
    use ProgramPrompt::*;
    finish(g)?;
    match (prompt, choice) {
        (ChoosePile, Choice::Area(Area::Stack)) => {
            super::search_stack(g, super::After::SearchForTurn(source))
        }
        (ChoosePile, Choice::Area(Area::Heap)) => offer(g, source, Heap),
        (ChoosePile, Choice::Decline) if g.install_for_run(source) => Ok(()),
        (Grip | Stack | Heap, Choice::Pass) if prompt != Heap || g.install_for_run(source) => {
            g.runner_state.cancel_install();
            if prompt == Stack {
                g.shuffle(Runner);
            }
            Ok(())
        }
        (_, Choice::Pick(uid)) if targets(g, prompt).any(|p| p.uid == *uid) => {
            let uid = *uid;
            if prompt == Used {
                // Cold Read requires an unpreventable trash at run end.
                return g.trash_unpreventable(Runner, uid);
            }
            let follow = if prompt == Grip || g.install_for_run(source) {
                install::FollowUp::MarkForRun(g.active_run().ok_or(INVALID)?.owner)
            } else {
                install::FollowUp::ReturnAtTurnEnd(source)
            };
            if prompt != Stack {
                super::reactions::set_return(g, (g.phase, g.side))?;
                return install::granted(g, uid, None, Some(follow));
            }
            let mut card = g.take(uid)?;
            card.faceup = true;
            g.shuffle(Runner);
            super::reactions::set_return(g, (g.phase, g.side))?;
            install::begin_with(g, card, crate::Location::Other, None, Some(follow))
        }
        _ => Err(INVALID),
    }
}

pub(crate) fn return_program(g: &mut Game, source: Uid, program: Option<Uid>) -> Result<()> {
    let returning = g.runner_state.program_leases().find_map(|(uid, lease)| {
        (matches!(lease, ProgramLease::Return(s) if s == source)
            && program.is_none_or(|chosen| uid == chosen))
        .then_some(uid)
    });
    let Some(uid) = returning else {
        return Ok(());
    };
    g.runner_state
        .return_programs
        .retain(|&(_, target)| target != uid);
    if g.rig.iter().any(|p| p.uid == uid) {
        g.return_to_stack(uid, false)?;
    }
    Ok(())
}

pub(super) fn return_run_program(g: &mut Game) -> Result<()> {
    let run = g.run.as_ref().ok_or(INVALID)?;
    let target = g
        .rig
        .iter()
        .find(|p| run.run_effects().marked_programs.contains(&p.uid))
        .map(|p| p.uid);
    if let Some(uid) = target {
        g.return_to_stack(uid, true)?;
    }
    Ok(())
}

pub(super) fn trash_programs(g: &mut Game) -> Result<()> {
    let run = g.run.as_ref().ok_or(INVALID)?;
    let ids: Vec<_> = g
        .rig
        .iter()
        .filter(|p| run.run_effects().marked_programs.contains(&p.uid))
        .map(|p| p.uid)
        .collect();
    for uid in ids {
        if g.rig.iter().any(|p| p.uid == uid) {
            g.trash_by(Runner, uid)?;
        }
    }
    Ok(())
}
