//! Returning a card to hand removes counters and detaches hosted programs.
//! A cost based on the returned card uses its original printed price.
use super::{Choice, INVALID, Pending, choose_run, finish, install, reactions::interrupt};
use crate::{Action, Game, Kind, Piece, Result, Side, Side::Runner, Uid, effects::Task};
use serde::{Deserialize, Serialize};

/// The continuation belongs to the instruction offering the discount.
/// It must survive the choice and run after any installation triggers.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub enum AfterInstall {
    Done,
    Charge,
    #[default]
    Legacy,
}

impl AfterInstall {
    fn charge(self, g: &Game, source: Uid, amount: i16) -> bool {
        match self {
            Self::Done => false,
            Self::Charge => true,
            // Older checkpoints only saved the discount and source.
            Self::Legacy => g
                .piece(source)
                .and_then(|p| crate::definition(p.id))
                .is_some_and(|d| {
                    d.play.contains(&crate::Effect::Runner(
                        trace7_cards::RunnerEffect::InstallThenCharge(amount),
                    ))
                }),
        }
    }
}

fn hardware_or_program(p: &Piece) -> bool {
    matches!(p.id.card().kind, Kind::Hardware | Kind::Program)
}

pub(super) fn start(g: &mut Game, source: Uid, owner: Side) -> Result<()> {
    if owner == Runner
        || g.servers
            .iter()
            .any(|s| !s.ice.is_empty() || !s.root.is_empty())
    {
        interrupt(g, Pending::Return { source, owner })?;
    }
    Ok(())
}

fn can_install(g: &Game, p: &Piece) -> bool {
    hardware_or_program(p)
        && install::eligible(g, p)
        && install::cost(g, p) <= crate::pay::install(g)
}

pub(crate) fn discount(g: &mut Game, source: Uid, amount: i16) -> Result<()> {
    offer_install(g, source, amount, AfterInstall::Done)
}

pub(super) fn offer_install(
    g: &mut Game,
    source: Uid,
    amount: i16,
    after_install: AfterInstall,
) -> Result<()> {
    g.runner_state.install_discount = amount;
    if g.runner.hand.iter().any(|p| can_install(g, p)) {
        interrupt(
            g,
            Pending::Discount {
                source,
                amount,
                after_install,
            },
        )?;
    } else {
        g.runner_state.install_discount = 0;
    }
    Ok(())
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
    match pending {
        Pending::OptionalRun { .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::Return { owner: Runner, .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && hardware_or_program(p))
                .map(pick),
        ),
        Pending::Return { .. } => out.extend(
            g.servers
                .iter()
                .flat_map(|s| s.ice.iter().chain(&s.root))
                .map(pick),
        ),
        Pending::Discount { .. } => {
            out.extend(g.runner.hand.iter().filter(|p| can_install(g, p)).map(pick))
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::OptionalRun { source }, Choice::Confirm(yes)) => {
            finish(g)?;
            if *yes {
                choose_run(g, source, trace7_cards::Run::ANY)?;
            }
            Ok(())
        }
        (Pending::Return { source, owner }, Choice::Pick(uid)) => {
            let mut returned = g.detach(*uid)?;
            let amount = returned.id.card().cost.unwrap_or_default();
            g.rotate(&mut returned);
            returned.rezzed = false;
            returned.faceup = false;
            g.player_mut(owner).hand.push(returned);
            finish(g)?;
            if owner == Runner {
                // A lost memory bonus must be resolved before the new install.
                g.queue.push(Task::DiscountedInstall { source, amount });
                install::enforce_memory(g);
            }
            Ok(())
        }
        (
            Pending::Discount {
                source,
                amount,
                after_install,
            },
            Choice::Pick(uid),
        ) => {
            let index = g
                .runner
                .hand
                .iter()
                .position(|p| p.uid == *uid && can_install(g, p))
                .ok_or(INVALID)?;
            if after_install.charge(g, source, amount) {
                g.queue
                    .push(Task::RunnerAfter(super::After::ChargeInstalled {
                        source,
                        target: *uid,
                    }));
            }
            let mut incoming = g.runner.hand.remove(index);
            incoming.faceup = true;
            install::begin(g, incoming)
        }
        _ => Err(INVALID),
    }
}
