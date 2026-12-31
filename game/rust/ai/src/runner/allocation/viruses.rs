//! Shared virus payments consume one common pool across all breakers and
//! printed costs. Evaluate each layer at its current or projected strength.
use super::*;

/// One restricted account. The unique donor is available to every eligible
/// purchase. A negative local balance is a reservation on that donor.
#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) struct Supply {
    pub local: i64,
    pub donor: i64,
}

impl Supply {
    pub fn reserved(self) -> i64 {
        -self.local.min(0)
    }

    pub fn available(self, reserved: i64) -> i64 {
        self.local.max(0) + (self.donor - reserved).max(0)
    }

    pub fn reserve(self, due: i64, reserved: &mut i64) -> bool {
        if due > self.available(*reserved) {
            return false;
        }
        *reserved += (due - self.local.max(0)).max(0);
        true
    }
}

pub(super) fn is_break(a: &trace7_rules::cards::Ability) -> bool {
    matches!(a.cost, Cost::AnyInstalledVirus)
        && matches!(a.encounter(), Some(Encounter::BreakType { .. }))
}

pub(super) fn can_spend_shared(d: &Definition) -> bool {
    d.abilities.iter().any(is_break)
}

pub(super) fn boost(a: &trace7_rules::cards::Ability) -> Option<i64> {
    match (a.cost, a.effects()) {
        (Cost::AnyInstalledVirus, [Effect::Runner(RunnerEffect::Boost(n))]) if *n > 0 => {
            Some(i64::from(*n))
        }
        _ => None,
    }
}

pub(in crate::runner) fn shared_price(
    tool: &Seen,
    ice: &Seen,
    base: i64,
    strength: i64,
    rows: usize,
) -> Option<BreakCost> {
    let abilities = rules(tool)?.abilities;
    let count = abilities
        .iter()
        .filter(|a| matches!(a.cost, Cost::AnyInstalledVirus))
        .find_map(|a| match a.encounter()? {
            Encounter::BreakType { class, count }
                if class.accepts(None, |class| matches_class(ice, class)) =>
            {
                Some(count)
            }
            _ => None,
        })?;
    let boost = abilities.iter().find_map(boost)?;
    let gap = (strength - base).max(0);
    let pumps = (gap + boost - 1) / boost;
    Some(BreakCost {
        virus: pumps + rows.div_ceil(usize::from(count.max(1))) as i64,
        increase: pumps * boost,
        ..Default::default()
    })
}
