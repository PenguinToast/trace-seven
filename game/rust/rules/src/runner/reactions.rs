//! Resolve one simultaneous Runner trigger at a time. An installation or
//! counter prompt can suspend an opponent's action or an access. Both the
//! interrupted window and any unchosen sources must survive a checkpoint.
use super::{Choice, INVALID, Pending, active, ask, finish, install};
use crate::{Action, Effect, Event, Game, Piece, Result, Side::Runner, Uid, effects::Task};
use serde::{Deserialize, Serialize};
use trace7_cards::{RunnerEffect, effects};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Trigger {
    pub source: Uid,
    event: Event,
    target: Option<Uid>,
}

impl Trigger {
    fn new(g: &Game, p: &Piece, event: Event, target: Option<Uid>) -> Option<Self> {
        let mut matched = effects(p.id, event);
        if !matched.any(|e| match e {
            Effect::CompanionUpkeep => p.credits >= 3,
            Effect::Take(_) => p.credits > 0,
            Effect::Runner(RunnerEffect::RefreshCredits(_)) => false,
            Effect::Runner(RunnerEffect::ExtraAccessForPower) => p.power > 0,
            Effect::Runner(RunnerEffect::Charge { .. }) => g.rig.iter().any(|p| p.power > 0),
            Effect::Runner(RunnerEffect::GainForUnusedMemory { minimum, .. }) => {
                install::max_memory(g) - install::memory(g) >= minimum
            }
            _ => true,
        }) {
            return None;
        }
        Some(Self {
            source: p.uid,
            event,
            target,
        })
    }

    fn automatic(self, g: &Game) -> bool {
        let Some(p) = g.piece(self.source) else {
            return false;
        };
        effects(p.id, self.event).all(|e| match e {
            Effect::AddVirus(_) | Effect::Take(_) | Effect::Load(_) => true,
            Effect::Runner(RunnerEffect::TakeAndTrashAt { minimum, .. }) => p.credits + 1 < minimum,
            Effect::Runner(RunnerEffect::DerezHostAt(n)) => {
                p.virus + 1 < i16::from(n)
                    || !p
                        .host
                        .and_then(|uid| g.piece(uid))
                        .is_some_and(|h| h.rezzed)
            }
            _ => false,
        })
    }
}

pub(super) fn run_start(g: &mut Game) -> Result<()> {
    let first_rd = g.run.as_ref().is_some_and(|r| r.server == "rd")
        && g.ran.iter().filter(|s| s.as_str() == "rd").count() == 1;
    let pending = active(g)
        .filter_map(|p| {
            Trigger::new(g, p, Event::RunStarted, None).or_else(|| {
                if first_rd {
                    Trigger::new(g, p, Event::FirstRdRun, None)
                } else {
                    None
                }
            })
        })
        .collect();
    queue(g, pending)
}

pub(super) fn end_triggers(g: &mut Game) -> Result<()> {
    let mut pending = Vec::new();
    for p in active(g) {
        let mut add = |event| pending.extend(Trigger::new(g, p, event, None));
        if g.active == Runner {
            add(Event::DiscardEnded);
            if g.runner.hand.len() == g.corp.hand.len() {
                add(Event::TurnEndsWithEqualHands);
            }
        }
        if p.installed == g.serial {
            add(Event::InstallationTurnEnded);
        }
    }
    queue(g, pending)
}

pub fn agenda(g: &mut Game, event: Event) -> Result<()> {
    let pending = active(g)
        .filter_map(|p| Trigger::new(g, p, event, None))
        .collect();
    queue(g, pending)
}

pub(super) fn installed(g: &mut Game, uid: Uid) -> Result<()> {
    let p = g.rig.last().filter(|p| p.uid == uid).ok_or(INVALID)?;
    if !p.id.card().has_subtype("virus") {
        return g.trigger(uid, Event::Installed);
    }
    let own = Trigger::new(g, p, Event::Installed, Some(uid));
    let observing = active(g).filter_map(|q| Trigger::new(g, q, Event::VirusInstalled, Some(uid)));
    let pending = own.into_iter().chain(observing).collect();
    queue(g, pending)
}

/// The whole damage or trash batch moves before any reaction can
/// interrupt it. Trigger order is the order the physical cards moved.
pub(crate) fn trashed(g: &mut Game, start: usize) -> Result<()> {
    let mut pending: Vec<_> = g.runner.discard[start..]
        .iter()
        .filter_map(|p| Trigger::new(g, p, Event::GripOrDeckTrash, None))
        .collect();
    if start < g.runner.discard.len()
        && g.runner_state
            .first_trash
            .as_ref()
            .is_none_or(|(turn, _)| *turn != g.serial)
    {
        g.runner_state.first_trash = Some((
            g.serial,
            g.runner.discard[start..].iter().map(|p| p.uid).collect(),
        ));
        pending.extend(
            active(g).filter_map(|p| Trigger::new(g, p, Event::FirstGripOrStackTrash, None)),
        );
    }
    queue(g, pending)
}

fn queue(g: &mut Game, pending: Vec<Trigger>) -> Result<()> {
    match pending.as_slice() {
        [] => Ok(()),
        [t] => g.trigger_on(t.source, t.event, t.target),
        _ => {
            g.queue.push(Task::RunnerTriggers(pending));
            Ok(())
        }
    }
}

pub(crate) fn interrupt(g: &mut Game, pending: Pending) -> Result<()> {
    if g.runner_state.return_to.is_some() {
        return Err("Runner reaction already in progress");
    }
    g.runner_state.return_to = Some((g.phase, g.side));
    ask(g, pending)
}

pub fn triggers(g: &mut Game, mut pending: Vec<Trigger>) -> Result<()> {
    pending.retain(|e| {
        if e.event == Event::GripOrDeckTrash {
            g.runner.discard.iter().any(|p| p.uid == e.source)
        } else {
            active(g).any(|p| p.uid == e.source)
        }
    });
    if pending.is_empty() {
        return Ok(());
    }
    if pending.len() > 1
        && (g.manual_windows[Runner as usize] || !pending.iter().all(|t| t.automatic(g)))
    {
        return interrupt(g, Pending::Order { remaining: pending });
    }
    take(g, pending, 0)
}

fn take(g: &mut Game, mut pending: Vec<Trigger>, index: usize) -> Result<()> {
    let chosen = pending.remove(index);
    if !pending.is_empty() {
        g.queue.push(Task::RunnerTriggers(pending));
    }
    g.trigger_on(chosen.source, chosen.event, chosen.target)
}

fn installable(g: &Game, p: &Piece, hardware_or_resource: bool) -> bool {
    (!hardware_or_resource
        || matches!(
            p.id.card().kind,
            crate::Kind::Hardware | crate::Kind::Resource
        ))
        && install::eligible(g, p)
        && install::cost(g, p) <= crate::pay::install(g)
}

pub(super) fn access_credits(g: &mut Game, source: Uid) -> Result<()> {
    let Some(run) = &g.run else { return Ok(()) };
    if run.index == 0
        || !matches!(run.server.as_str(), "hq" | "rd")
        || g.piece(source).is_none_or(|p| p.used == Some(g.serial))
    {
        return Ok(());
    }
    let amount = i16::try_from(run.index).map_err(|_| INVALID)?;
    interrupt(g, Pending::AccessCredits { source, amount })
}

pub(super) fn grip(g: &mut Game, source: Uid, hardware_or_resource: bool) -> Result<()> {
    if g.runner
        .hand
        .iter()
        .any(|p| installable(g, p, hardware_or_resource))
    {
        interrupt(
            g,
            Pending::Grip {
                source,
                hardware_or_resource,
            },
        )
    } else {
        Ok(())
    }
}

fn ice(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers.iter().flat_map(|s| &s.ice)
}

pub(super) fn swap(g: &mut Game, source: Uid) -> Result<()> {
    if ice(g).nth(1).is_some() {
        interrupt(
            g,
            Pending::Swap {
                source,
                first: None,
            },
        )
    } else {
        Ok(())
    }
}

fn slot(g: &Game, uid: Uid) -> Result<(usize, usize)> {
    g.servers
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.ice.iter().position(|p| p.uid == uid).map(|j| (i, j)))
        .ok_or(INVALID)
}

fn exchange(g: &mut Game, a: Uid, b: Uid) -> Result<()> {
    if a == b {
        return Err(INVALID);
    }
    let (s, i) = slot(g, a)?;
    let (t, j) = slot(g, b)?;
    if s == t {
        g.servers[s].ice.swap(i, j);
    } else {
        let [x, y] = g.servers.get_disjoint_mut([s, t]).map_err(|_| INVALID)?;
        std::mem::swap(&mut x.ice[i], &mut y.ice[j]);
    }
    // The permanent host reference remains the physical ice, even across
    // servers. A swap never detaches a Runner's installed program.
    finish(g)
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::Order { remaining } => out.extend(
            remaining
                .iter()
                .map(|t| Action::Runner(Choice::Order(t.source))),
        ),
        Pending::Mark { .. }
        | Pending::TrashReward { .. }
        | Pending::AccessCredits { .. }
        | Pending::Virus { .. } => {
            out.extend([true, false].map(|v| Action::Runner(Choice::Confirm(v))))
        }
        Pending::Grip {
            hardware_or_resource,
            ..
        } => {
            out.extend(
                g.runner
                    .hand
                    .iter()
                    .filter(|p| installable(g, p, *hardware_or_resource))
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::Swap { first, .. } => {
            out.extend(
                ice(g)
                    .filter(|p| Some(p.uid) != *first)
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            if first.is_none() {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::Mark { source }, Choice::Confirm(yes)) => {
            finish(g)?;
            if *yes {
                let mark = g.runner_state.mark.clone().ok_or(INVALID)?;
                crate::run::start(g, &mark, Some(source), trace7_cards::Run::ANY)?;
            }
            Ok(())
        }
        (Pending::TrashReward { source, reward }, Choice::Confirm(yes)) => {
            if *yes {
                g.effects(Runner, source, &[reward])?;
            }
            finish(g)
        }
        (Pending::Order { remaining }, Choice::Order(source)) => {
            let index = remaining
                .iter()
                .position(|t| t.source == *source)
                .ok_or(INVALID)?;
            finish(g)?;
            take(g, remaining, index)
        }
        (Pending::AccessCredits { source, amount }, Choice::Confirm(yes)) => {
            if *yes {
                let serial = g.serial;
                g.piece_mut(source).ok_or(INVALID)?.used = Some(serial);
                g.effects(Runner, source, &[Effect::Gain(amount)])?;
            }
            finish(g)
        }
        (Pending::Virus { target, count, .. }, Choice::Confirm(yes)) => {
            if *yes && g.rig.iter().any(|p| p.uid == target) {
                g.effects(Runner, target, &[Effect::AddVirus(count)])?;
            }
            finish(g)
        }
        (Pending::Grip { .. } | Pending::Swap { first: None, .. }, Choice::Pass) => finish(g),
        (
            Pending::Grip {
                hardware_or_resource,
                ..
            },
            Choice::Pick(uid),
        ) => {
            let index = g
                .runner
                .hand
                .iter()
                .position(|p| p.uid == *uid && installable(g, p, hardware_or_resource))
                .ok_or(INVALID)?;
            let mut incoming = g.runner.hand.remove(index);
            incoming.faceup = true;
            install::begin(g, incoming)
        }
        (
            Pending::Swap {
                source,
                first: None,
            },
            Choice::Pick(uid),
        ) if ice(g).any(|p| p.uid == *uid) => ask(
            g,
            Pending::Swap {
                source,
                first: Some(*uid),
            },
        ),
        (Pending::Swap { first: Some(a), .. }, Choice::Pick(b)) => exchange(g, a, *b),
        _ => Err(INVALID),
    }
}
