//! Power counters, program searches and ordered run rewards.
//! A choice can suspend another reward or a paid window. Follow-ups run
//! only after the chosen installation and its own triggers have resolved.
use super::{Choice, INVALID, Pending, finish, install, notify, reactions::interrupt};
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

/// Preserve the run's original count across nested installs and searches.
/// The choice resolves by key, while a single bit records each spent slot.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Modes {
    pub source: Uid,
    pub passed: u16,
    pub picked: u8,
}

impl Modes {
    pub fn count(self) -> usize {
        self.picked.count_ones() as usize
    }

    pub(crate) fn menu(self, g: &Game) -> Option<&'static Menu> {
        let menu = definition(g.piece(self.source)?.id)?.modes?;
        ((u16::from(self.picked) >> menu.choices.len()) == 0
            && self.count() < menu.limit(self.passed.into()))
        .then_some(menu)
    }

    pub(crate) fn option(self, g: &Game, key: Mode) -> Option<(u8, &'static OptionText)> {
        self.menu(g)?
            .available(self.picked)
            .find(|(_, option)| option.reward.key() == key)
    }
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
    ShuffleHeld,
    Modes(Modes),
    ChargeInstalled { source: Uid, target: Uid },
    ExpireProgram { target: Uid },
    CountAccess,
}

pub(crate) fn after(g: &mut Game, next: After) -> Result<()> {
    match next {
        After::Modes(progress) => {
            let menu = progress.menu(g).ok_or(INVALID)?;
            if progress.picked != 0
                && progress.count() + 1 == menu.choices.len()
                && !g.manual_windows[Runner as usize]
            {
                let (_, last) = menu.available(progress.picked).next().ok_or(INVALID)?;
                return resolve_mode(g, progress.source, last.reward);
            }
            interrupt(g, Pending::Modes(progress))
        }
        After::ExpireProgram { target } => {
            if let Some(run) = &mut g.run
                && g.rig
                    .iter()
                    .any(|p| p.uid == target && !p.id.card().has_subtype("trojan"))
                && !run.trash_on_end.contains(&target)
            {
                run.trash_on_end.push(target);
            }
            Ok(())
        }
        After::ChargeInstalled { source, target } => {
            if g.rig.iter().any(|p| p.uid == target && p.power > 0) {
                interrupt(g, Pending::ChargeInstalled { source, target })?;
            }
            Ok(())
        }
        After::ShuffleHeld => super::set_aside::shuffle(g),
        After::CountAccess => {
            if run::remaining(g) >= 2 {
                notify(g, Event::RdMultiAccess)?;
            }
            Ok(())
        }
    }
}

pub(super) fn modes(g: &mut Game, source: Uid) -> Result<()> {
    let passed = run::passed_count(g);
    let menu = definition(g.piece(source).ok_or(INVALID)?.id)
        .and_then(|d| d.modes)
        .ok_or(INVALID)?;
    if menu.limit(passed) == 0 {
        return Ok(());
    }
    after(
        g,
        After::Modes(Modes {
            source,
            passed: u16::try_from(passed).map_err(|_| INVALID)?,
            picked: 0,
        }),
    )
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
    if !g.rig.iter().any(|p| p.uid == uid && p.power > 0) {
        return Err(INVALID);
    }
    g.add_power(uid, 1)
}

/// Resolve all optional counter spends before checking any abilities
/// conditional on the *final* access quota, even if R&D has fewer cards.
pub fn rd_access(g: &mut Game) -> Result<()> {
    g.queue.push(Task::RunnerAfter(After::CountAccess));
    notify(g, Event::RdAccessCount)?;
    notify(g, Event::RdBreach)
}

fn numbered_access(g: &Game, uid: Uid) -> bool {
    g.piece(uid)
        .and_then(|p| definition(p.id)?.access_amounts)
        .is_some()
}

pub(super) fn access(g: &mut Game, source: Uid, limit: u8) -> Result<()> {
    let Some(p) = g.piece(source) else {
        return Ok(());
    };
    let cost = p.power.clamp(0, i16::from(limit)) as u8;
    if cost > 0 || limit == 0 {
        interrupt(g, Pending::AccessPower { source, cost })?;
    }
    Ok(())
}

fn eligible_program(g: &Game, p: &Piece) -> bool {
    p.id.card().kind == Kind::Program
        && install::eligible(g, p)
        && install::cost(g, p) <= pay::install(g, p.id)
}

pub fn programs(g: &Game) -> impl Iterator<Item = &Piece> {
    g.runner.deck.iter().filter(|p| eligible_program(g, p))
}

pub(crate) fn heap_programs(g: &Game) -> impl Iterator<Item = &Piece> {
    g.runner.discard.iter().filter(|p| eligible_program(g, p))
}

fn matching_copies(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    let print = g.piece(source).map(|p| p.id);
    g.runner.discard.iter().filter(move |p| Some(p.id) == print)
}

pub(super) fn shuffle_copy(g: &mut Game, source: Uid) -> Result<()> {
    if matching_copies(g, source).next().is_none() {
        return Ok(());
    }
    interrupt(g, Pending::ShuffleCopy { source })
}

pub(crate) fn heap_installable(g: &Game, uid: Uid) -> bool {
    g.runner.clicks > 0
        && g.runner.discard.iter().any(|p| {
            p.uid == uid && install::eligible(g, p) && install::cost(g, p) <= pay::install(g, p.id)
        })
}

pub(crate) fn install_from_trash(
    g: &mut Game,
    source: Uid,
    mut candidates: Vec<Uid>,
    discount: i16,
) -> Result<()> {
    g.runner_state.install_discount = discount;
    candidates.retain(|uid| {
        g.runner.discard.iter().any(|p| {
            p.uid == *uid && install::eligible(g, p) && install::cost(g, p) <= pay::install(g, p.id)
        })
    });
    if candidates.is_empty() {
        g.runner_state.install_discount = 0;
        return Ok(());
    }
    interrupt(g, Pending::HeapBatch { source, candidates })
}

pub(super) fn install_from_heap(g: &mut Game, source: Uid) -> Result<()> {
    let terms = g
        .piece(source)
        .and_then(|p| crate::definition(p.id))
        .and_then(|d| d.heap_install)
        .ok_or(INVALID)?;
    g.runner_state.install_discount = terms.discount;
    // Costs and their reactions may have changed the public candidate pool.
    if heap_programs(g).next().is_none() {
        g.runner_state.install_discount = 0;
        return Ok(());
    }
    interrupt(g, Pending::HeapProgram { source })
}

pub(super) fn search(g: &mut Game, source: Uid) -> Result<()> {
    // Always offer the private decline, even if no eligible program exists.
    interrupt(g, Pending::ProgramSearch { source })
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
    match pending {
        Pending::TradeProgram { .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
                .map(pick),
        ),
        Pending::ShuffleCopy { source } => {
            out.extend(matching_copies(g, *source).map(pick));
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::InstallFromHeap { source } => {
            if heap_installable(g, *source) {
                out.push(Action::Runner(Choice::Confirm(true)));
            }
            out.push(Action::Runner(Choice::Confirm(false)));
        }
        Pending::HeapProgram { .. } => out.extend(heap_programs(g).map(pick)),
        Pending::HeapBatch { candidates, .. } => {
            out.extend(
                candidates
                    .iter()
                    .map(|uid| Action::Runner(Choice::Pick(*uid))),
            );
            out.push(Action::Runner(Choice::Pass));
        }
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
        Pending::AccessPower { source, cost } if *cost > 1 || numbered_access(g, *source) => {
            out.extend((0..=i16::from(*cost)).map(|n| Action::Runner(Choice::Amount(n))));
        }
        Pending::AccessPower { cost, .. } if *cost > 0 => {
            out.extend([false, true].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::ChargeInstalled { .. } | Pending::AccessPower { .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::Modes(progress) => {
            if let Some(menu) = progress.menu(g) {
                out.extend(
                    menu.available(progress.picked)
                        .map(|(_, option)| Action::Runner(Choice::Mode(option.reward.key()))),
                );
            }
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::TradeProgram { source, index }, Choice::Pick(uid)) => {
            finish(g)?;
            // The program is a cost of another card. Only that card's
            // subsequent self-trash counts for observers of self-trash costs.
            g.queue.push(Task::PayTrade { source, index });
            g.trash_by(Runner, *uid)
        }
        (Pending::ShuffleCopy { source }, Choice::Pick(uid)) => {
            if !matching_copies(g, source).any(|p| p.uid == *uid) {
                return Err(INVALID);
            }
            let mut piece = g.take(*uid)?;
            piece.faceup = false;
            g.runner.deck.push(piece);
            g.shuffle(Runner);
            finish(g)
        }
        (Pending::ShuffleCopy { .. }, Choice::Pass) => finish(g),
        (Pending::InstallFromHeap { .. }, Choice::Confirm(false)) => finish(g),
        (Pending::InstallFromHeap { source }, Choice::Confirm(true))
            if heap_installable(g, source) =>
        {
            let piece = g.take(source)?;
            g.runner.clicks -= 1;
            g.runner_state.heap_install = Some(source);
            install::begin(g, piece)
        }
        (Pending::HeapBatch { .. }, Choice::Pass) => {
            g.runner_state.install_discount = 0;
            finish(g)
        }
        (
            pending @ (Pending::HeapProgram { .. } | Pending::HeapBatch { .. }),
            Choice::Pick(uid),
        ) => {
            let valid = match pending {
                Pending::HeapBatch { candidates, .. } => {
                    candidates.contains(uid) && g.runner.discard.iter().any(|p| p.uid == *uid)
                }
                _ => heap_programs(g).any(|p| p.uid == *uid),
            };
            if !valid {
                return Err(INVALID);
            }
            let piece = g.take(*uid)?;
            g.runner_state.heap_install = Some(*uid);
            install::begin(g, piece)
        }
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
        (Pending::AccessPower { source, cost }, Choice::Amount(n))
            if (cost > 1 || numbered_access(g, source)) && (0..=i16::from(cost)).contains(n) =>
        {
            g.piece_mut(source).ok_or(INVALID)?.spend_power(*n as u8)?;
            run::extra_access(g, *n as usize)?;
            finish(g)
        }
        (Pending::AccessPower { source, cost }, Choice::Confirm(yes))
            if cost <= 1 && !numbered_access(g, source) =>
        {
            if *yes {
                let p = g.piece_mut(source).ok_or(INVALID)?;
                p.spend_power(cost)?;
                run::extra_access(g, 1)?;
            }
            finish(g)
        }
        (Pending::Modes(mut progress), Choice::Mode(key)) => {
            let (slot, option) = progress.option(g, *key).ok_or(INVALID)?;
            finish(g)?;
            progress.picked |= 1 << slot;
            if progress.menu(g).is_some() {
                // Stack the next choice below this benefit and its reactions.
                g.queue.push(Task::RunnerAfter(After::Modes(progress)));
            }
            resolve_mode(g, progress.source, option.reward)
        }
        _ => Err(INVALID),
    }
}
