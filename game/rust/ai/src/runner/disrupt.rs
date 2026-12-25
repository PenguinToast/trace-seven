//! Disruption targets and executable removal costs.
use super::*;
use trace7_rules::cards::{ability::Encounter, selection::BoardAction};

impl Seat<'_> {
    pub(super) fn remove_or_open(&self) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT
            || v.phase != "choice"
            || !matches!(
                rules(v.focus.as_ref()?)?.board_target?.action,
                BoardAction::ReturnToHq
            )
        {
            return None;
        }
        let pick = |p: &Seen| {
            v.offers
                .iter()
                .position(|a| a.card.as_ref() == Some(&p.uid))
        };
        v.servers
            .iter()
            .filter(|s| !matches!(s.id.as_str(), "hq" | "rd" | "archives"))
            .filter_map(|site| {
                let forecast = self.remote_forecast(site)?;
                if forecast.agenda < 0.5 {
                    return None;
                }
                let (target, advance) = site
                    .root
                    .iter()
                    .filter_map(|p| Some((pick(p)?, p.counters.advancement)))
                    .max_by_key(|(_, n)| *n)?;
                // A reachable follow-up run turns disruption into a steal.
                // Otherwise return the advanced target to deny that score.
                let action = if self.clicks > 0
                    && site.ice.len() == 1
                    && let Some(wall) = pick(&site.ice[0])
                {
                    wall
                } else {
                    target
                };
                Some((action, forecast.agenda * (advance.max(0) + 1) as f64))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(choice, _)| choice)
    }
}

/// Quote one physical removal after any assistance already allocated
/// to this ice. The remover can supply its own unused reduction too.
pub(crate) fn removal(ice: &Seen, strength: i64, source: &Seen) -> Option<(i64, i64)> {
    let protected = |m| !ice.suppressed && rules(ice).is_some_and(|d| d.modifiers.contains(&m));
    if source.suppressed || protected(Modifier::ImmuneToTrash) {
        return None;
    }
    let d = rules(source)?;
    let (price, maximum) = d
        .abilities
        .iter()
        .find_map(|a| match (a.cost, a.encounter()) {
            (Cost::TrashAndPay(fee), Some(Encounter::TrashIce { maximum })) => {
                Some((i64::from(fee), i64::from(maximum)))
            }
            _ => None,
        })?;
    if strength <= maximum {
        return Some((price, 0));
    }
    if protected(Modifier::CannotLower) {
        return None;
    }
    d.abilities.iter().enumerate().find_map(|(i, a)| {
        let (Cost::TakeTags(n), Some(Encounter::Weaken(drain))) = (a.cost, a.encounter()) else {
            return None;
        };
        (source.used.get(i) != Some(&true) && strength - i64::from(drain) <= maximum)
            .then_some((price, i64::from(n)))
    })
}

pub(super) fn removes_ice(d: &Definition) -> bool {
    use trace7_rules::cards::eligibility::IceRemoval;
    d.timing
        .ice_removal
        .iter()
        .any(|m| matches!(m, IceRemoval::Trash { .. }))
}

impl Seat<'_> {
    pub(super) fn forecast_removal<'a>(
        &'a self,
        ice: &Seen,
        bank: i64,
        spent: &[&str],
        install: Option<&'a Seen>,
    ) -> Option<(&'a str, i64, i64)> {
        let strength = self.encounter_strength(ice);
        self.rig()
            .chain(install)
            .filter(|p| !p.suppressed && !spent.contains(&p.uid.as_str()))
            .filter_map(|p| {
                let (fee, tags) = removal(ice, strength, p)?;
                Some((p.uid.as_str(), fee, tags))
            })
            .filter(|(_, fee, _)| *fee <= bank)
            .min_by_key(|(_, fee, tags)| (*tags, *fee))
    }
}
