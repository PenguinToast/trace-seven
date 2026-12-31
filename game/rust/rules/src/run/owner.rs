//! A run is a particular attack. A standalone breach, nested access or
//! off-run firing also needs its own window, even on the very same server.
//! Allocate identity when entering. Restoring a caller never allocates one.
use super::*;

/// Visit zero is reserved for windows before the first attack. Window zero
/// is the attack itself. Nested windows share its visit but not its work.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RunOwner {
    pub(super) turn: u32,
    pub(super) visit: usize,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    window: usize,
}

impl RunOwner {
    /// A shortcut must also stop if another window opened and finished
    /// before the same caller got priority back.
    pub fn last_opened(g: &Game) -> Option<Self> {
        g.run_clock
            .filter(|id| id.turn == g.serial && (id.visit != 0 || id.window != 0))
    }

    pub fn current(g: &Game) -> Option<Self> {
        let owner = g.run.as_ref()?.owner;
        (owner.turn == g.serial).then_some(owner)
    }

    pub(crate) fn live(g: &Game) -> Option<Self> {
        Self::current(g).filter(|_| g.run.as_ref().is_some_and(|r| r.phase != Window::RunEnd))
    }

    pub(crate) fn is_live(self, g: &Game) -> bool {
        Self::live(g) == Some(self)
    }

    pub(super) fn same_attack(self, turn: u32, visit: usize) -> bool {
        (self.turn, self.visit) == (turn, visit)
    }
}

impl Game {
    fn run_clock(&mut self) -> &mut RunOwner {
        let id = self.run_clock.get_or_insert_default();
        if id.turn != self.serial {
            *id = RunOwner {
                turn: self.serial,
                ..Default::default()
            };
        }
        id
    }

    pub(crate) fn open_attack(&mut self) -> Result<RunOwner> {
        let id = self.run_clock();
        id.visit = id.visit.checked_add(1).ok_or("Too many runs")?;
        id.window = 0;
        Ok(*id)
    }

    pub(super) fn open_interruption(&mut self) -> Result<RunOwner> {
        let id = self.run_clock();
        id.window = id.window.checked_add(1).ok_or("Too many accesses")?;
        Ok(*id)
    }

    /// Only pre-clock saves used the turn's visit count as a run address.
    /// Translate at live import, leaving playback and signed menus intact.
    pub(crate) fn bind_run_owners(&mut self, binding: crate::state::Binding) -> Result<()> {
        self.bind_legacy_run_owners(binding)?;
        if let Some(run) = &mut self.run {
            run.including_suspended(|run| run.bind_sources(&self.rig, &self.servers));
        }
        self.bind_full_breaks();
        for (slot, task) in binding.tasks(&mut self.queue).enumerate() {
            use crate::effects::{IceBonus, Task};
            let Some(run) = queued_run(self.run.as_ref(), slot) else {
                continue;
            };
            match task {
                Task::ForcedStop(stop) => stop.bind(run.owner),
                // Older paused trash costs named just the physical card.
                // Bind once at import, before another card can move.
                Task::StrengthenIce { source, bound, .. } if bound.is_none() => {
                    *bound = run
                        .attack()
                        .and_then(|r| IceBonus::bind(&self.servers, r, *source));
                }
                _ => {}
            }
        }
        self.bind_paid_exceptions(binding);
        Ok(())
    }

    /// Earlier saves added an ice to the run only on passing it. An
    /// unfinished encounter still has the explicit full-break fact, even
    /// when suspended by a forced encounter. Never infer from retained
    /// movement rows, which might already belong to a different slot.
    fn bind_full_breaks(&mut self) {
        let Some(run) = &mut self.run else { return };
        run.including_suspended(|r| {
            let earned: Vec<_> = r
                .encounter_frames()
                .filter(|(phase, frame)| phase.stage() == Stage::Encounter && frame.fully_broken())
                .filter_map(|(_, frame)| frame.ice)
                .filter(|uid| {
                    self.servers
                        .iter()
                        .any(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == *uid))
                })
                .collect();
            if !earned.is_empty()
                && let Some(attack) = r.attack_mut()
            {
                for ice in earned {
                    attack.record_full_break(ice);
                }
            }
        });
    }

    fn bind_legacy_run_owners(&mut self, binding: crate::state::Binding) -> Result<()> {
        if self.run_clock.is_some() {
            return Ok(());
        }
        let mut id = RunOwner {
            turn: self.serial,
            visit: self.ran.len(),
            window: 0,
        };
        let mut frame = self.run.as_mut();
        let mut frames = Vec::new();
        while let Some(r) = frame {
            frames.push((&mut r.owner, r.interrupted.is_some()));
            frame = r.suspended.as_deref_mut();
        }
        id.visit = id
            .visit
            .checked_sub(frames.iter().filter(|(_, inner)| !inner).count())
            .ok_or("Missing run visit")?;
        while let Some((owner, inner)) = frames.pop() {
            if inner {
                id.window += 1;
            } else {
                id.visit += 1;
                id.window = 0;
            }
            *owner = id;
        }
        for (index, task) in binding.tasks(&mut self.queue).enumerate() {
            if let Some(run) = queued_run(self.run.as_ref(), index) {
                task.bind_run_owner(run, index);
            }
        }
        self.run_clock = Some(id);
        if let Some(p) = &mut self.funding {
            p.bind_run_owner(id);
        }
        if let Some(crate::runner::Pending::SpendVirus(p)) = &mut self.runner_pending {
            p.bind_run_owner(id);
        }
        Ok(())
    }
}

impl Run {
    fn bind_sources(&mut self, rig: &[Piece], servers: &[crate::Server]) {
        for frame in self.encounter_states_mut() {
            frame.bind_full_break(rig);
        }
        self.bind_legacy_answers();
        // Earlier saves kept run-wide facts on the temporary access.
        // Move them once, only along a chain borrowing the same attack.
        if self.interrupted.is_some_and(|i| i.during_run)
            && let Some(attack) = self.suspended.as_deref_mut().and_then(Run::attack_mut)
        {
            attack.lingering.append(&mut self.lingering);
            attack.stolen |= std::mem::take(&mut self.stolen);
            attack.asset_trash_tax += std::mem::take(&mut self.asset_trash_tax);
        }
        // An older breach retained the exempt root and its consumed
        // slot separately. An unpaid slot alone is not an access.
        if self.interrupted.is_none()
            && self.actual_accesses == 1
            && self.only_accessed_upgrade.is_none()
            && let Some((uid, _)) = self.one_other
            && self.visited.contains(&(uid, breach::Area::Root))
        {
            self.only_accessed_upgrade = self
                .lingering
                .iter()
                .find_map(|(_, source)| (source.uid == uid).then_some(*source))
                .or_else(|| {
                    servers
                        .iter()
                        .flat_map(|s| &s.root)
                        .find(|p| p.uid == uid)
                        .map(Into::into)
                });
        }
        // Only the resolving run event can spend a use outside the rig.
        // Older saves kept departed tools. Retire those now, before
        // reinstalling the same copy can make a later load ambiguous.
        self.archive_uses.retain_mut(|owner| {
            let Some(tool) = rig.iter().find(|p| p.uid == owner.uid()) else {
                return self.source == Some(owner.uid());
            };
            *owner = tool.installation_id().into();
            true
        });
        // Earlier saves kept the mark reward among once-per-run uses.
        // The earned instruction belongs to the run from now on.
        self.activated.retain(|&uid| {
            if rig.iter().find(|p| p.uid == uid).is_some_and(|p| {
                trace7_cards::effects(p.id, Event::FirstMarkSuccess).any(|e| {
                    matches!(
                        e,
                        Effect::Runner(trace7_cards::RunnerEffect::BonusBreach(_))
                    )
                })
            }) {
                if self.phase != Window::RunEnd {
                    self.successful_end.push(uid);
                }
                false
            } else {
                true
            }
        });
    }
}

/// The first window whose queue includes this instruction owns it.
/// Within that window a forced encounter can suspend its caller again.
pub(crate) fn queued_run(run: Option<&Run>, task: usize) -> Option<&Run> {
    std::iter::successors(run, |r| r.suspended.as_deref())
        .find(|r| r.interrupted.is_none_or(|i| task >= i.pending.depth()))
}

impl crate::effects::Task {
    fn bind_run_owner(&mut self, run: &Run, task: usize) {
        let id = run.owner;
        match self {
            Self::AfterIceDamage { owner, .. }
            | Self::InstalledEffect { owner, .. }
            | Self::FireCaptured { owner, .. } => *owner = id,
            Self::FinishBypass { encounter, .. } | Self::ResolveBypass { encounter, .. } => {
                encounter.owner = id
            }
            Self::ResumeBypasses { encounter, .. } => {
                *encounter = Some(EncounterOwner {
                    owner: id,
                    encounter: run.queued_encounter(task),
                });
            }
            Self::PaidActivation(paid) => paid.bind_run_owner(id),
            Self::SubroutineResolved { run, .. } if run.same_attack(id.turn, id.visit) => *run = id,
            Self::Breach(breach) => breach.bind_run_owner(id),
            _ => {}
        }
    }
}

/// The same installation can be encountered again within one run.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EncounterOwner {
    #[serde(default)]
    pub(super) owner: RunOwner,
    pub(super) encounter: u16,
}

impl Run {
    pub(crate) fn encounter_owner(&self) -> EncounterOwner {
        EncounterOwner {
            owner: self.owner,
            encounter: self.active_encounter(),
        }
    }
}

impl EncounterOwner {
    pub(crate) fn is_current(self, g: &Game) -> bool {
        self.owner.is_live(g)
            && g.run
                .as_ref()
                .is_some_and(|r| r.active_encounter() == self.encounter)
    }

    pub(crate) fn current(g: &Game) -> Option<Self> {
        let run = g.run.as_ref()?;
        RunOwner::live(g)?;
        Some(run.encounter_owner())
    }
}
