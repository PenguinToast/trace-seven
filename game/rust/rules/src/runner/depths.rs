//! Power counters, program searches and ordered run rewards.
//! A choice can suspend another reward or a paid window. Follow-ups run
//! only after the chosen installation and its own triggers have resolved.
use super::{Choice, INVALID, Pending, agenda, finish, install, reactions::interrupt};
use crate::{
    Action, Effect, Event, Game, Kind, Piece, Result, Side::Runner, Uid, effects::Task, pay, run,
};
use serde::{Deserialize, Serialize};

use super::resource;
pub use trace7_cards::modes::Key as Mode;
use trace7_cards::{
    definition,
    modes::{Menu, OptionText, Reward},
};

/// Both old prompt shapes refer to the same immutable set of printed
/// alternatives. Checkpoint data holds only the source and progress.
pub(crate) struct ModePlan {
    pub menu: &'static Menu,
    pub passed: u16,
    pub used: u8,
}

impl ModePlan {
    pub(super) fn load(g: &Game, source: Uid, passed: u16, used: u8) -> Option<Self> {
        let menu = definition(g.piece(source)?.id)?.modes?;
        if (u16::from(used) >> menu.choices.len()) != 0 {
            return None;
        }
        Some(Self { menu, used, passed })
    }

    fn keyed(g: &Game, source: Uid, passed: u16, taken: &[Mode]) -> Option<Self> {
        let mut plan = Self::load(g, source, passed, 0)?;
        plan.used = plan.menu.mask(taken)?;
        Some(plan)
    }

    pub fn count(&self) -> usize {
        self.used.count_ones() as usize
    }
    pub fn limit(&self) -> usize {
        self.menu.limit(usize::from(self.passed))
    }
    pub fn remaining(&self) -> impl Iterator<Item = (u8, &'static OptionText)> {
        self.menu.available(self.used)
    }

    fn select(&self, index: u8) -> Result<Reward> {
        self.remaining()
            .find(|(i, _)| *i == index)
            .map(|(_, o)| o.reward)
            .ok_or(INVALID)
    }
}

pub(crate) fn mode_plan(g: &Game, pending: &Pending) -> Option<ModePlan> {
    let plan = match pending {
        Pending::Modes {
            source,
            passed,
            taken,
        } => ModePlan::keyed(g, *source, *passed, taken)?,
        Pending::Resource(p) => {
            let resource::Question::Rewards(used) = p.question else {
                return None;
            };
            ModePlan::load(g, p.source, 0, used)?
        }
        _ => return None,
    };
    (plan.count() < plan.limit()).then_some(plan)
}

/// An ineffective mode still consumes a choice. Evaluate warnings on
/// demand: an earlier draw, install, or credit gain may change the targets.
pub(crate) fn mode_warning(g: &Game, option: &OptionText) -> Option<&'static str> {
    let warning = option.warning?;
    let useful = match option.reward {
        Reward::Program => programs(g).next().is_some(),
        Reward::Charge => g.rig.iter().any(|p| p.power > 0),
        Reward::Install { discount } => install::discounted_grip(g, discount).next().is_some(),
        Reward::RemoveTags(_) => g.runner.tags > 0,
        _ => true,
    };
    (!useful).then_some(warning)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum After {
    Modes {
        source: Uid,
        passed: u16,
        taken: Vec<Mode>,
    },
    ChargeInstalled {
        source: Uid,
        target: Uid,
    },
    CountAccess,
}

pub(crate) fn after(g: &mut Game, next: After) -> Result<()> {
    match next {
        After::Modes {
            source,
            passed,
            taken,
        } => {
            let plan = ModePlan::keyed(g, source, passed, &taken).ok_or(INVALID)?;
            if plan.count() >= plan.limit() {
                return Ok(());
            }
            if plan.count() + 1 == plan.menu.choices.len() && !g.manual_windows[Runner as usize] {
                let (_, last) = plan.remaining().next().ok_or(INVALID)?;
                return resolve_mode(g, source, last.reward);
            }
            interrupt(
                g,
                Pending::Modes {
                    source,
                    passed,
                    taken,
                },
            )
        }
        After::ChargeInstalled { source, target } => {
            if g.rig.iter().any(|p| p.uid == target && p.power > 0) {
                interrupt(g, Pending::ChargeInstalled { source, target })?;
            }
            Ok(())
        }
        After::CountAccess => {
            if run::remaining(g) >= 2 {
                agenda(g, Event::RdMultiAccess)?;
            }
            Ok(())
        }
    }
}

pub(super) fn modes(g: &mut Game, source: Uid) -> Result<()> {
    let passed = u16::try_from(run::passed_count(g)).map_err(|_| INVALID)?;
    after(
        g,
        After::Modes {
            source,
            passed,
            taken: Vec::new(),
        },
    )
}

pub(super) fn reward(g: &mut Game, source: Uid, used: u8, index: u8) -> Result<()> {
    let plan = ModePlan::load(g, source, 0, used).ok_or(INVALID)?;
    let reward = plan.select(index)?;
    if plan.count() + 1 < plan.limit() {
        let next = trace7_cards::Response::Rewards(used | (1 << index));
        g.effects(
            Runner,
            source,
            &[Effect::Runner(trace7_cards::RunnerEffect::Response(next))],
        )?;
    }
    resolve_mode(g, source, reward)
}

fn resolve_mode(g: &mut Game, source: Uid, reward: Reward) -> Result<()> {
    match reward {
        Reward::Gain(credits) => g.effects(Runner, source, &[Effect::Gain(credits)]),
        Reward::Program => search(g, source),
        Reward::Charge => charge(g, source, false),
        Reward::Draw(n) => g.draw(Runner, n.into()),
        Reward::Install { discount } => resource::install_discounted(g, source, discount),
        Reward::RemoveTags(n) => {
            resource::resolve_effect(g, source, trace7_cards::Response::RemoveTags(n))
        }
        Reward::TrashBudget(credits) => {
            g.piece_mut(source).ok_or(INVALID)?.credits += credits;
            Ok(())
        }
    }
}

pub(super) fn charge(g: &mut Game, source: Uid, optional: bool) -> Result<()> {
    if g.rig.iter().any(|p| p.power > 0) {
        interrupt(g, Pending::Charge { source, optional })?;
    }
    Ok(())
}

fn add_power(g: &mut Game, uid: Uid) -> Result<()> {
    let p = g
        .rig
        .iter_mut()
        .find(|p| p.uid == uid && p.power > 0)
        .ok_or(INVALID)?;
    p.power = p.power.checked_add(1).ok_or(INVALID)?;
    Ok(())
}

/// Resolve all optional counter spends before checking any abilities
/// conditional on the *final* access quota, even if R&D has fewer cards.
pub fn rd_access(g: &mut Game) -> Result<()> {
    g.queue.push(Task::RunnerAfter(After::CountAccess));
    agenda(g, Event::RdBreach)
}

pub(super) fn access(g: &mut Game, source: Uid, cost: u8) -> Result<()> {
    if g.piece(source).is_some_and(|p| p.power >= i16::from(cost)) {
        interrupt(g, Pending::AccessPower { source, cost })?;
    }
    Ok(())
}

pub fn programs(g: &Game) -> impl Iterator<Item = &Piece> {
    g.runner.deck.iter().filter(|p| {
        p.id.card().kind == Kind::Program
            && install::eligible(g, p)
            && install::cost(g, p) <= pay::install(g)
    })
}

pub(super) fn search(g: &mut Game, source: Uid) -> Result<()> {
    // Always offer the private decline, even if no eligible program exists.
    interrupt(g, Pending::ProgramSearch { source })
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
    match pending {
        Pending::ProgramSearch { .. } => {
            let mut eligible = programs(g).collect::<Vec<_>>();
            eligible.sort_by_key(|p| p.id.name());
            out.extend(eligible.into_iter().map(pick));
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::Charge { optional, .. } => {
            out.extend(g.rig.iter().filter(|p| p.power > 0).map(pick));
            if *optional {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::AccessPower { cost, .. } if *cost > 0 => {
            out.extend([false, true].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::ChargeInstalled { .. } | Pending::AccessPower { .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::Modes { .. } => {
            if let Some(plan) = mode_plan(g, pending) {
                out.extend(
                    plan.remaining()
                        .map(|(_, option)| Action::Runner(Choice::Mode(option.reward.key()))),
                );
            }
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::ProgramSearch { .. }, Choice::Pick(uid)) => {
            // Set aside the selected program and shuffle before determining
            // installation costs or running any install/draw triggers.
            let mut incoming = g.take(*uid)?;
            incoming.faceup = true;
            g.shuffle(Runner);
            install::begin(g, incoming)
        }
        (Pending::ProgramSearch { .. }, Choice::Pass) => {
            g.shuffle(Runner);
            finish(g)
        }
        (Pending::Charge { optional: true, .. }, Choice::Pass) => finish(g),
        (Pending::Charge { .. }, Choice::Pick(uid)) => {
            add_power(g, *uid)?;
            finish(g)
        }
        (Pending::ChargeInstalled { target, .. }, Choice::Confirm(yes)) => {
            if *yes {
                add_power(g, target)?;
            }
            finish(g)
        }
        (Pending::AccessPower { source, cost }, Choice::Confirm(yes)) => {
            if *yes {
                let p = g.piece_mut(source).ok_or(INVALID)?;
                if p.power < i16::from(cost) {
                    return Err(INVALID);
                }
                p.power -= i16::from(cost);
                run::extra_access(g, 1)?;
            }
            finish(g)
        }
        (
            Pending::Modes {
                source,
                passed,
                mut taken,
            },
            Choice::Mode(mode),
        ) => {
            let plan = ModePlan::keyed(g, source, passed, &taken).ok_or(INVALID)?;
            let reward = plan.select(plan.menu.slot(*mode).ok_or(INVALID)?)?;
            finish(g)?;
            taken.push(*mode);
            if taken.len() < plan.limit() {
                g.queue.push(Task::RunnerAfter(After::Modes {
                    source,
                    passed,
                    taken,
                }));
            }
            resolve_mode(g, source, reward)
        }
        _ => Err(INVALID),
    }
}
