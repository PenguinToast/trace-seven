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

// The previous reader compares the opening event on these two tasks.
// Emit its fields for one rollout. Only the inner address governs play.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SavedOwner {
    #[serde(flatten)]
    pub(crate) owner: RunOwner,
    started: Option<crate::EventId>,
}

impl RunOwner {
    pub(super) fn saved(self, g: &Game) -> SavedOwner {
        SavedOwner {
            owner: self,
            started: g.run.as_ref().and_then(|r| r.started).map(|e| e.id),
        }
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
    pub(crate) fn bind_run_owners(&mut self) -> Result<()> {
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
            let base = r.interrupted.map_or(0, |i| i.pending);
            let index = r.active_encounter();
            frames.push((&mut r.owner, r.interrupted.is_some(), base, index));
            frame = r.suspended.as_deref_mut();
        }
        id.visit = id
            .visit
            .checked_sub(frames.iter().filter(|(_, inner, ..)| !inner).count())
            .ok_or("Missing run visit")?;
        let mut pending = self.queue.iter_mut().enumerate().peekable();
        while let Some((owner, inner, _, encounter)) = frames.pop() {
            if inner {
                id.window += 1;
            } else {
                id.visit += 1;
                id.window = 0;
            }
            *owner = id;
            let next = frames.last().map_or(usize::MAX, |(_, _, depth, _)| *depth);
            while let Some((_, task)) = pending.next_if(|(i, _)| *i < next) {
                task.bind_run_owner(id, encounter);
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

impl crate::effects::Task {
    fn bind_run_owner(&mut self, id: RunOwner, index: u16) {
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
                    encounter: index,
                });
            }
            Self::PaidActivation(paid) => paid.bind_run_owner(id),
            Self::SubroutineResolved { run, .. } if run.owner.same_attack(id.turn, id.visit) => {
                run.owner = id
            }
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
