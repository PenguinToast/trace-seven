//! A pump changes one installation. Only a retained increase can outlive
//! its original encounter. Any subsequent break belongs to that encounter.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BoostOwner {
    installation: u64,
    window: PaidWindow,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::run) enum PaidWindow {
    OutsideRun(u32),
    Run(RunOwner),
    Encounter(EncounterOwner, Uid),
}

impl BoostOwner {
    pub(super) fn capture(g: &Game, uid: Uid) -> Result<Self> {
        let installation = g.piece(uid).ok_or("Missing breaker")?.handle;
        Ok(Self::new(installation, PaidWindow::capture(g)?))
    }

    pub(in crate::run) fn new(installation: u64, window: PaidWindow) -> Self {
        Self {
            installation,
            window,
        }
    }
}

impl PaidWindow {
    pub(in crate::run) fn capture(g: &Game) -> Result<Self> {
        Ok(match &g.run {
            None => PaidWindow::OutsideRun(g.serial),
            Some(r) if r.phase == Window::EncounterIce => {
                PaidWindow::Encounter(r.encounter_owner(), r.ice.ok_or("Missing ice")?)
            }
            Some(r) => PaidWindow::Run(r.owner),
        })
    }

    pub(in crate::run) fn current(self, g: &Game) -> bool {
        match self {
            PaidWindow::OutsideRun(turn) => g.run.is_none() && turn == g.serial,
            PaidWindow::Run(run) => {
                run.is_live(g)
                    && g.run
                        .as_ref()
                        .is_some_and(|r| r.phase != Window::EncounterIce)
            }
            PaidWindow::Encounter(owner, ice) => {
                owner.is_current(g) && g.interaction_target(ice).is_some()
            }
        }
    }
}

impl Game {
    /// Apply only the paid increase. A true result also authorizes checking
    /// the next requested break against this same window. Pre-owner saves
    /// can only describe the boost at their existing position.
    pub(crate) fn paid_boost(
        &mut self,
        source: Uid,
        amount: i16,
        receipt: Option<crate::EventRef>,
        owner: Option<BoostOwner>,
        run_long: bool,
    ) -> Result<bool> {
        let apply = |g: &mut Game| -> Result<()> {
            if run_long {
                g.note_boost(source);
                if let Some(r) = &mut g.run {
                    r.breaks.strengthen(source, amount)?;
                }
            } else {
                increase(g, source, amount);
            }
            Ok(())
        };
        if let Some(owner) = owner {
            if !self
                .rig
                .iter()
                .any(|p| p.uid == source && p.faceup && p.handle == owner.installation)
            {
                return Ok(false);
            }
            if !owner.window.current(self) {
                let (turn, run) = match owner.window {
                    PaidWindow::OutsideRun(turn) => (turn, None),
                    PaidWindow::Run(id) => (id.turn, Some(id)),
                    PaidWindow::Encounter(id, _) => (id.owner.turn, Some(id.owner)),
                };
                // A longer duration can preserve strength, never a row
                // shortcut or a receipt attributing it to a different ice.
                if run.is_some_and(|id| id.is_live(self)) && (run_long || self.pump_lasts(source)) {
                    apply(self)?;
                } else if !run_long
                    && turn == self.serial
                    && amount > 0
                    && self.attached_modifier(source, Modifier::HostTurnPump)
                {
                    // A turn-long increase survives the run. It cannot
                    // consume the first-boost benefit of a newer run.
                    self.runner_state.turn_pump.push((source, amount));
                }
                return Ok(false);
            }
        }
        measure_boost(self, source, amount, receipt, apply)?;
        Ok(true)
    }
}
