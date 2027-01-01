//! A pump changes one installation. Only a retained increase can outlive
//! its original encounter. Any subsequent break belongs to that encounter.
mod profile;
use super::*;
use crate::installation::{BreakerVersion, CardVersion};
pub use profile::PumpProfile;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BoostOwner {
    #[serde(flatten, with = "BreakerVersion")]
    version: CardVersion,
    window: PaidWindow,
    // A granted instruction can be shorter than the recipient's own
    // printed pump. Bind that distinction before paying for the ability.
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
    pub(super) fn for_pump(g: &Game, uid: Uid, from: Uid) -> Result<Self> {
        Ok(Self {
            encounter_grant: from != uid && !printed_run_pump(g, from),
            ..Self::capture(g, uid)?
        })
    }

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BoostDuration {
    Immediate,
    Encounter,
    Run,
    Turn,
}

/// An instruction's own duration is independent of the recipient's printed
/// paid abilities. A continuous modifier or a stored counter is not a grant.
pub(crate) enum StrengthGrant {
    Encounter(i16),
    Run(i16),
    Turn(i16),
    Grip,
}

pub(super) fn printed_run_pump(g: &Game, from: Uid) -> bool {
    g.piece(from)
        .is_some_and(|p| PumpProfile::printed_run(p.id))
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
    // Both historical spellings have the same encounter ownership.
    #[serde(alias = "Bonus")]
    Pump(EncounterOwner),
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

    /// Earlier saves used the access window for a run-long base.
    /// Encounter-only bases must still return to that exact encounter.
    pub(in crate::run) fn bind_attack(&mut self, window: &Run) {
        let Some(original) = &mut self.original else {
            return;
        };
        let (Scope::Run(owner) | Scope::Retained(owner)) = &mut original.scope else {
            return;
        };
        if let Some(frame) = std::iter::successors(Some(window), |r| r.suspended.as_deref())
            .find(|r| r.owner == *owner)
        {
            *owner = frame.effect_owner().owner;
        }
    }

    /// Discard an expired base without reviving an extension which
    /// already ended, even if the same hardware was later reattached.
    fn expire_base(&mut self) -> bool {
        self.original.take().is_none_or(|base| !base.detached)
    }

    pub(in crate::run) fn duration(&self, g: &Game) -> Option<BoostDuration> {
        if self.original.is_none_or(|base| !base.detached)
            && g.attached_modifier(self.target, Modifier::HostTurnPump)
        {
            return Some(BoostDuration::Turn);
        }
        let window = g.run.as_ref()?;
        let run = window.effect_owner();
        match self.original?.scope {
            Scope::Run(owner) if owner == run.owner => Some(BoostDuration::Run),
            Scope::Retained(owner) | Scope::Pump(EncounterOwner { owner, .. })
                if window.shares_effects_with(owner)
                    && g.attached_modifier(self.target, Modifier::HostRetainsBoost) =>
            {
                Some(BoostDuration::Run)
            }
            Scope::Pump(owner) if owner == window.encounter_owner() => {
                Some(BoostDuration::Encounter)
            }
            _ => None,
        }
    }
}

impl Game {
    fn first_increase(&self, uid: Uid) -> bool {
        !self.runner_state.this_turn.increased_breaker
            && self.boost_targets(true).any(|p| p.uid == uid)
    }

    pub(crate) fn extends_first_increase(&self) -> bool {
        self.current_modifiers()
            .any(|m| m == Modifier::RetainFirstBoost)
    }

    fn count_increase(&mut self, uid: Uid, amount: i16) -> bool {
        if amount <= 0 || !self.first_increase(uid) {
            return false;
        }
        self.runner_state.this_turn.increased_breaker = true;
        true
    }

    /// CR 9.9.5a, 9.12.2a. Count the first positive instruction even when
    /// the current is absent. All recipients of one group gain together.
    fn note_increase(&mut self, targets: &[Uid], amount: i16) {
        let Some((&first, others)) = targets.split_first() else {
            return;
        };
        if self.count_increase(first, amount)
            && self.extends_first_increase()
            && let Some(r) = &mut self.run
        {
            let history = r.break_history_mut();
            history.first_boost = Some(first);
            history.simultaneous_boosts.extend_from_slice(others);
        }
    }

    pub(crate) fn grant_event_strength(&mut self, targets: &[Uid], amount: i16) -> Result<()> {
        let Some(owner) = self.run.as_ref().map(|r| r.effect_owner().owner) else {
            return Ok(());
        };
        self.note_increase(targets, amount);
        for &uid in targets {
            self.store_increase(uid, amount, Some(Scope::Run(owner)), true)?;
        }
        Ok(())
    }

    pub(crate) fn grant_strength(&mut self, uid: Uid, grant: StrengthGrant) -> Result<()> {
        use StrengthGrant::*;
        let amount = match grant {
            Encounter(n) | Run(n) | Turn(n) => n,
            Grip => i16::from(!self.runner.hand.is_empty()),
        };
        self.note_increase(&[uid], amount);
        match grant {
            Turn(n) => self.runner_state.turn_effects.strength.push((uid, n)),
            // Re-evaluate the grip continuously, never freeze it as a pump.
            Grip => {
                if let Some(r) = &mut self.run {
                    r.break_history_mut().strengthen_by_grip(uid)?;
                } else if self.attached_modifier(uid, Modifier::HostTurnPump) {
                    self.runner_state.turn_effects.grip.push((uid, 1));
                }
            }
            Encounter(n) | Run(n) => {
                let scope = self.boost_scope(uid, matches!(grant, Run(_)), None);
                self.store_increase(uid, n, scope, false)?;
            }
        }
        Ok(())
    }

    /// Record each increase once. A turn extension retains the original
    /// scope so detaching the hardware peels off just that extension.
    fn store_increase(
        &mut self,
        uid: Uid,
        n: i16,
        scope: Option<Scope>,
        event: bool,
    ) -> Result<()> {
        if n > 0 && self.attached_modifier(uid, Modifier::HostTurnPump) {
            self.runner_state
                .turn_effects
                .pumps
                .push(TurnPump::new(uid, n, scope));
            return Ok(());
        }
        match scope {
            Some(Scope::Run(_)) if event => current(self)?
                .break_history_mut()
                .strengthen_event(uid, n)?,
            Some(Scope::Run(_)) => {
                History::grant(&mut current(self)?.break_history_mut().bonuses, uid, n)?
            }
            Some(Scope::Retained(_)) => current(self)?
                .run_effects_mut()
                .retained_boosts
                .push((uid, n)),
            Some(Scope::Pump(_)) => current(self)?.allowances.grant(uid, n)?,
            None => {}
        }
        Ok(())
    }

    /// An older checkpoint reader could silently discard the installation
    /// that earned a break, a second beneficiary or a grant's own lifetime.
    /// Protect the exact data, including parked callers, only while present.
    pub fn has_encounter_terms(&self) -> bool {
        use crate::effects::Task;
        !self.runner_state.turn_effects.grip.is_empty()
            || std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref()).any(|r| {
                !r.break_history().simultaneous_boosts.is_empty()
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
            .turn_effects
            .pumps
            .iter()
            .any(|p| p.original.is_some())
    }

    pub(super) fn detach_pump(&mut self, uid: Uid, retains_run: bool) {
        if self.runner_state.turn_effects.pumps.is_empty()
            && self.runner_state.turn_effects.grip.is_empty()
        {
            return;
        }
        let retains_turn = self.attached_modifier(uid, Modifier::HostTurnPump);
        if !retains_turn {
            self.runner_state
                .turn_effects
                .grip
                .retain(|&(target, _)| target != uid);
        }
        self.runner_state.turn_effects.pumps.retain_mut(|p| {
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
        let Some(window) = &self.run else { return };
        let attack = window.effect_owner().owner;
        if self.runner_state.turn_effects.pumps.is_empty() {
            return;
        }
        let mut pumps = std::mem::take(&mut self.runner_state.turn_effects.pumps);
        pumps.retain_mut(|p| {
            let Some(base) = &mut p.original else {
                return true;
            };
            match base.scope {
                Scope::Pump(id)
                    if id == owner
                        && self.attached_modifier(p.target, Modifier::HostRetainsBoost) =>
                {
                    base.scope = Scope::Retained(attack);
                    true
                }
                Scope::Pump(id) if id == owner => p.expire_base(),
                _ => true,
            }
        });
        self.runner_state.turn_effects.pumps = pumps;
    }

    pub(in crate::run) fn end_pump_run(&mut self) {
        let Some(run) = &self.run else { return };
        // Transfer the live formula once as its run retires. Subsequent
        // changes to the grip still change the strength of its recipient.
        for &(uid, count) in run
            .active
            .owned()
            .into_iter()
            .flat_map(|e| &e.history.grip_boosts)
        {
            if self.attached_modifier(uid, Modifier::HostTurnPump) {
                self.runner_state.turn_effects.grip.push((uid, count));
            }
        }
        self.runner_state.turn_effects.pumps.retain_mut(|p| {
            let Some(base) = p.original else { return true };
            let owner = match base.scope {
                Scope::Run(owner) | Scope::Retained(owner) => owner,
                Scope::Pump(id) => id.owner,
            };
            owner != run.owner || p.expire_base()
        });
    }

    /// Retention of an existing pump. A future first-boost benefit cannot
    /// extend an earlier increase.
    pub(in crate::run) fn pump_retention(&self, uid: Uid) -> Option<Retention> {
        let r = self.run.as_ref()?;
        if r.break_history().retains_increases(uid) || printed_run_pump(self, uid) {
            Some(Retention::Independent)
        } else if self.attached_modifier(uid, Modifier::HostRetainsBoost) {
            Some(Retention::Attachment)
        } else {
            None
        }
    }

    pub fn pump_duration(&self, uid: Uid) -> BoostDuration {
        self.pump_duration_for(uid, uid)
    }

    pub(crate) fn pump_duration_for(&self, uid: Uid, from: Uid) -> BoostDuration {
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

    /// The activated text supplies the base duration. System Seizure can
    /// extend that instruction and all later increases on its recipients.
    /// Live attachments extend this scope without replacing it.
    fn boost_scope(&self, uid: Uid, run_long: bool, paid_in: Option<PaidWindow>) -> Option<Scope> {
        let run = self.run.as_ref()?;
        let profile = self.increase_profile(uid, run_long);
        // note_increase has already awarded first-use retention.
        if profile.independent(true, false) {
            Some(Scope::Run(run.effect_owner().owner))
        } else if self.pump_encounter(paid_in) {
            Some(Scope::Pump(run.encounter_owner()))
        } else if profile.run_attachment {
            Some(Scope::Retained(run.effect_owner().owner))
        } else {
            None
        }
    }

    fn boost_duration(&self, uid: Uid, run_long: bool) -> BoostDuration {
        let first = self.first_increase(uid) && self.extends_first_increase();
        match self
            .increase_profile(uid, run_long)
            .during_encounter(true, first)
        {
            BoostDuration::Run if self.run.is_none() => BoostDuration::Immediate,
            BoostDuration::Encounter if !self.pump_encounter(None) => BoostDuration::Immediate,
            duration => duration,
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
        let run_long = run_long
            || (!owner.is_some_and(|o| o.encounter_grant) && printed_run_pump(self, source));
        let apply = |g: &mut Game| {
            g.note_increase(&[source], amount);
            let scope = g.boost_scope(source, run_long, owner.map(|o| o.window));
            g.store_increase(source, amount, scope, false)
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
                let duration = self.boost_duration(source, run_long);
                if run.is_some_and(|id| id.is_live(self))
                    && matches!(duration, BoostDuration::Run | BoostDuration::Turn)
                {
                    apply(self)?;
                } else if turn == self.serial && amount > 0 && duration == BoostDuration::Turn {
                    // A surviving increase still counts for the turn.
                    // Its original run cannot give another run an extension.
                    self.count_increase(source, amount);
                    self.runner_state
                        .turn_effects
                        .pumps
                        .push(TurnPump::new(source, amount, None));
                }
                return Ok(false);
            }
        }
        measure_boost(self, source, amount, receipt, apply)?;
        Ok(true)
    }
}
