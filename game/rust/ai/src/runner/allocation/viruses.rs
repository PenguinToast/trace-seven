//! Shared virus payments consume one common pool across all breakers and
//! printed costs. Evaluate each layer at its current or projected strength.
use super::*;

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
    strength: i64,
    rows: usize,
) -> Option<i64> {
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
    let base = tool
        .strength
        .or_else(|| printed(tool)?.strength.map(i64::from))?;
    let gap = (strength - base).max(0);
    Some((gap + boost - 1) / boost + rows.div_ceil(usize::from(count.max(1))) as i64)
}
