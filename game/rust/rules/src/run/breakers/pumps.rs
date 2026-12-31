//! A pump changes one installation. Only a retained increase can outlive
//! its original encounter. Any subsequent break belongs to that encounter.
use super::*;
use crate::installation::{BreakerVersion, CardVersion};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BoostOwner {
    #[serde(flatten, with = "BreakerVersion")]
    version: CardVersion,
    window: PaidWindow,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    encounter_grant: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::run) enum PaidWindow {
    OutsideRun(u32),
    Run(RunOwner),
    Encounter(EncounterOwner, Uid),
}

impl BoostOwner {
    pub(crate) fn capture(g: &Game, uid: Uid) -> Result<Self> {
        let p = g.piece(uid).ok_or("Missing breaker")?;
        Ok(Self::new(p.version(), PaidWindow::capture(g)?))
    }

    pub(super) fn current(self, g: &Game, uid: Uid) -> bool {
        self.version.in_rig(g, uid).is_some_and(|p| p.faceup) && self.window.current(g)
    }

    pub(in crate::run) fn new(version: CardVersion, window: PaidWindow) -> Self {
        Self {
            version,
            window,
            encounter_grant: false,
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

/// Lifetime of a positive pump if resolved in the current rules window.
/// The quoted lifetime is re-evaluated after payment reactions. A copied
/// printed instruction remains committed even if its grantor leaves play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoostDuration {
    Immediate,
    Encounter,
    Run,
    Turn,
}

pub(super) fn printed_run_pump(g: &Game, from: Uid) -> bool {
    g.piece(from)
        .and_then(|p| definition(p.id))
        .is_some_and(|d| d.modifiers.contains(&Modifier::RunLongStrength))
}

/// Run extensions differ when hardware leaves play. An attachment
/// preserves a live encounter bonus without owning that original bonus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::run) enum Retention {
    Independent,
    Attachment,
}

/// One increase, with a turn extension over its original lifetime.
/// Pre-extension saves recorded only the target and amount. They retain
/// that meaning, as do new increases that have no underlying lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedPump", into = "SavedPump")]
pub(crate) struct TurnPump {
    pub(crate) target: Uid,
    pub(in crate::run) amount: i16,
    original: Option<Original>,
}

#[derive(Serialize, Deserialize)]
struct SavedPump(
    Uid,
    i16,
    #[serde(default, skip_serializing_if = "Option::is_none")] Option<Original>,
);

impl From<SavedPump> for TurnPump {
    fn from(SavedPump(target, amount, original): SavedPump) -> Self {
        Self {
            target,
            amount,
            original,
        }
    }
}

impl From<TurnPump> for SavedPump {
    fn from(p: TurnPump) -> Self {
        Self(p.target, p.amount, p.original)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Original {
    scope: Scope,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    detached: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Scope {
    Run(RunOwner),
    Retained(RunOwner),
    Pump(EncounterOwner),
    Bonus(EncounterOwner),
}

impl TurnPump {
    fn new(uid: Uid, amount: i16, scope: Option<Scope>) -> Self {
        Self {
            target: uid,
            amount,
            original: scope.map(|scope| Original {
                scope,
                detached: false,
            }),
        }
    }

    /// Discard an expired base without reviving an extension which
    /// already ended, even if the same hardware was later reattached.
    fn expire_base(&mut self) -> bool {
        self.original.take().is_none_or(|base| !base.detached)
    }

    pub(in crate::run) fn duration(&self, g: &Game, attack: Option<&Run>) -> Option<BoostDuration> {
        if self.original.is_none_or(|base| !base.detached)
            && g.attached_modifier(self.target, Modifier::HostTurnPump)
        {
            return Some(BoostDuration::Turn);
        }
        let run = attack?;
        match self.original?.scope {
            Scope::Run(owner) if owner == run.owner => Some(BoostDuration::Run),
            Scope::Retained(owner) | Scope::Pump(EncounterOwner { owner, .. })
                if owner == run.owner
                    && g.attached_modifier(self.target, Modifier::HostRetainsBoost) =>
            {
                Some(BoostDuration::Run)
            }
            Scope::Pump(owner) | Scope::Bonus(owner) if owner == run.encounter_owner() => {
                Some(BoostDuration::Encounter)
            }
            _ => None,
        }
    }
}

impl Game {
    /// An older checkpoint reader could silently discard the installation
    /// that earned a break, a second beneficiary or a grant's own lifetime.
    /// Protect the exact data, including parked callers, only while present.
    pub fn has_encounter_terms(&self) -> bool {
        use crate::effects::Task;
        !self.runner_state.turn_grip.is_empty()
            || std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref()).any(|r| {
                !r.active.history.simultaneous_boosts.is_empty()
                    || r.encounter_frames().any(|(_, frame)| {
                        frame.has_break_credit() || frame.subs.iter().any(|s| s.retired_breaker)
                    })
            })
            || self.queue.iter().any(|task| {
                let owner = match task {
                    Task::BoostAfterPayment { owner, .. } | Task::BoostAndBreak { owner, .. } => {
                        *owner
                    }
                    Task::PaidActivation(paid) => paid.boost,
                    _ => None,
                };
                owner.is_some_and(|o| o.encounter_grant)
            })
    }

    pub fn has_scoped_turn_pumps(&self) -> bool {
        self.runner_state
            .turn_pump
            .iter()
            .any(|p| p.original.is_some())
    }

    pub(super) fn extend_pump(
        &mut self,
        uid: Uid,
        n: i16,
        paid_in: Option<PaidWindow>,
        copied_run: bool,
    ) {
        let scope = self.run.as_ref().and_then(|run| {
            if copied_run || self.pump_retention(uid) == Some(Retention::Independent) {
                Some(Scope::Run(run.owner))
            } else if self.pump_encounter(paid_in) {
                Some(Scope::Pump(run.encounter_owner()))
            } else if self.attached_modifier(uid, Modifier::HostRetainsBoost) {
                Some(Scope::Retained(run.owner))
            } else {
                None
            }
        });
        self.runner_state
            .turn_pump
            .push(TurnPump::new(uid, n, scope));
    }

    pub(super) fn extend_bonus(&mut self, uid: Uid, n: i16, owner: EncounterOwner) {
        self.runner_state
            .turn_pump
            .push(TurnPump::new(uid, n, Some(Scope::Bonus(owner))));
    }

    pub(super) fn detach_pump(&mut self, uid: Uid, retains_run: bool) {
        if self.runner_state.turn_pump.is_empty() && self.runner_state.turn_grip.is_empty() {
            return;
        }
        let retains_turn = self.attached_modifier(uid, Modifier::HostTurnPump);
        if !retains_turn {
            self.runner_state
                .turn_grip
                .retain(|&(target, _)| target != uid);
        }
        self.runner_state.turn_pump.retain_mut(|p| {
            if p.target != uid {
                return true;
            }
            let Some(base) = &mut p.original else {
                return retains_turn;
            };
            base.detached |= !retains_turn;
            if !retains_run && matches!(base.scope, Scope::Retained(_)) {
                return p.expire_base();
            }
            true
        });
    }

    pub(super) fn end_pump_encounter(&mut self, owner: EncounterOwner) {
        if self.runner_state.turn_pump.is_empty() {
            return;
        }
        let mut pumps = std::mem::take(&mut self.runner_state.turn_pump);
        pumps.retain_mut(|p| {
            let Some(base) = &mut p.original else {
                return true;
            };
            match base.scope {
                Scope::Pump(id)
                    if id == owner
                        && self.attached_modifier(p.target, Modifier::HostRetainsBoost) =>
                {
                    base.scope = Scope::Retained(owner.owner);
                    true
                }
                Scope::Pump(id) | Scope::Bonus(id) if id == owner => p.expire_base(),
                _ => true,
            }
        });
        self.runner_state.turn_pump = pumps;
    }

    pub(in crate::run) fn end_pump_run(&mut self) {
        let Some(run) = &self.run else { return };
        self.runner_state.turn_pump.retain_mut(|p| {
            let Some(base) = p.original else { return true };
            let owner = match base.scope {
                Scope::Run(owner) | Scope::Retained(owner) => owner,
                Scope::Pump(id) | Scope::Bonus(id) => id.owner,
            };
            owner != run.owner || p.expire_base()
        });
    }

    /// Retention of an existing pump. A future first-boost benefit cannot
    /// extend an earlier increase.
    pub(in crate::run) fn pump_retention(&self, uid: Uid) -> Option<Retention> {
        let r = self.run.as_ref()?;
        if r.active.history.first_boost == Some(uid)
            || r.active.history.simultaneous_boosts.contains(&uid)
            || printed_run_pump(self, uid)
        {
            Some(Retention::Independent)
        } else if self.attached_modifier(uid, Modifier::HostRetainsBoost) {
            Some(Retention::Attachment)
        } else {
            None
        }
    }

    pub fn pump_duration(&self, uid: Uid) -> BoostDuration {
        self.boost_duration(uid, false)
    }

    pub(crate) fn granted_pump_duration(&self, uid: Uid, from: Uid) -> BoostDuration {
        self.boost_duration(uid, printed_run_pump(self, from))
    }

    /// Only the original live encounter can keep the ordinary bonus
    /// after an attachment leaves. A nested or displaced window cannot.
    pub(super) fn pump_encounter(&self, paid_in: Option<PaidWindow>) -> bool {
        self.run
            .as_ref()
            .and_then(|r| r.ice)
            .is_some_and(|ice| self.interaction_target(ice).is_some())
            && paid_in.is_none_or(|w| w.current(self))
    }

    fn boost_duration(&self, uid: Uid, copied_run_pump: bool) -> BoostDuration {
        if self.attached_modifier(uid, Modifier::HostTurnPump) {
            return BoostDuration::Turn;
        }
        if self.run.is_none() {
            return BoostDuration::Immediate;
        }
        if copied_run_pump || self.pump_retention(uid).is_some() || self.first_boost_available(uid)
        {
            BoostDuration::Run
        } else if self.pump_encounter(None) {
            BoostDuration::Encounter
        } else {
            BoostDuration::Immediate
        }
    }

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
        let encounter_only = owner.is_some_and(|o| o.encounter_grant)
            && !self.attached_modifier(source, Modifier::HostRetainsBoost)
            && !self.first_boost_available(source)
            && !self.run.as_ref().is_some_and(|r| {
                r.active.history.first_boost == Some(source)
                    || r.active.history.simultaneous_boosts.contains(&source)
            });
        let duration = if encounter_only && !self.attached_modifier(source, Modifier::HostTurnPump)
        {
            if self.pump_encounter(None) {
                BoostDuration::Encounter
            } else {
                BoostDuration::Immediate
            }
        } else {
            self.boost_duration(source, run_long)
        };
        let apply = |g: &mut Game| -> Result<()> {
            if encounter_only && duration == BoostDuration::Encounter {
                current(g)?.allowances.grant(source, amount)?;
            } else if encounter_only && duration == BoostDuration::Turn && g.pump_encounter(None) {
                g.extend_bonus(source, amount, active(g)?.encounter_owner());
            } else if run_long && duration == BoostDuration::Turn {
                g.note_boost(source);
                g.extend_pump(source, amount, owner.map(|o| o.window), true);
            } else if run_long && duration == BoostDuration::Run {
                g.note_boost(source);
                if let Some(r) = &mut g.run {
                    r.active.history.strengthen(source, amount)?;
                }
            } else {
                increase(g, source, amount, duration, owner.map(|o| o.window));
            }
            Ok(())
        };
        if let Some(owner) = owner {
            if !owner.version.in_rig(self, source).is_some_and(|p| p.faceup) {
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
                if run.is_some_and(|id| id.is_live(self))
                    && matches!(duration, BoostDuration::Run | BoostDuration::Turn)
                {
                    apply(self)?;
                } else if turn == self.serial && amount > 0 && duration == BoostDuration::Turn {
                    // A turn-long increase survives the run. It cannot
                    // consume the first-boost benefit of a newer run.
                    self.runner_state
                        .turn_pump
                        .push(TurnPump::new(source, amount, None));
                }
                return Ok(false);
            }
        }
        measure_boost(self, source, amount, receipt, apply)?;
        Ok(true)
    }
}
