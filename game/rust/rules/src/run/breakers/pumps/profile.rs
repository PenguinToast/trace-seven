use super::*;

/// How a positive activation by this breaker would carry into a later
/// encounter. A live extension belongs to one attack, while an unclaimed
/// first increase is shared by every eligible installation for the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PumpProfile {
    run_long: bool,
    retained: bool,
    pub(super) run_attachment: bool,
    pub(super) turn_attachment: bool,
}

impl PumpProfile {
    pub(super) fn independent(self, same_run: bool, first_available: bool) -> bool {
        self.run_long || self.retained && same_run || first_available
    }

    /// Assume an actual encounter. A later run starts without the old
    /// award and can claim the first increase only if it is still unused.
    pub fn during_encounter(self, same_run: bool, first_available: bool) -> BoostDuration {
        if self.turn_attachment {
            BoostDuration::Turn
        } else if self.run_attachment || self.independent(same_run, first_available) {
            BoostDuration::Run
        } else {
            BoostDuration::Encounter
        }
    }

    pub fn printed(id: crate::PrintId) -> Self {
        Self {
            run_long: Self::printed_run(id),
            retained: false,
            run_attachment: false,
            turn_attachment: false,
        }
    }

    pub(super) fn printed_run(id: crate::PrintId) -> bool {
        definition(id).is_some_and(|d| d.modifiers.contains(&Modifier::RunLongStrength))
    }
}

impl Game {
    pub(crate) fn pump_profile(&self, p: &Piece) -> PumpProfile {
        self.increase_profile(p.uid, PumpProfile::printed_run(p.id))
    }

    pub(super) fn increase_profile(&self, uid: Uid, run_long: bool) -> PumpProfile {
        PumpProfile {
            run_long,
            run_attachment: self.attached_modifier(uid, Modifier::HostRetainsBoost),
            turn_attachment: self.attached_modifier(uid, Modifier::HostTurnPump),
            retained: self
                .run
                .as_ref()
                .is_some_and(|r| r.break_history().retains_increases(uid)),
        }
    }
}
