//! Select a legal answer from the active menu, reserving single-use
//! removal for a live stop rather than an incidental encounter tax.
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

    pub(super) fn remove_encountered_ice(&self) -> Option<usize> {
        if self.level != ARCHITECT || self.view.phase != "encounter-ice" {
            return None;
        }
        let run = self.view.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        if !ice
            .subs
            .iter()
            .any(|r| !r.broken && !r.fired && (r.effect.end.is_some() || r.effect.no_steal))
        {
            return None;
        }
        if self
            .row_price(ice)
            .is_some_and(|price| price <= self.credits + run.credits)
        {
            return None;
        }
        let menu = &self.view.offers;
        let printed = |a: &Offer| {
            if a.kind != "ability" {
                return None;
            }
            let d = rules(a)?;
            let ability = d
                .abilities
                .iter()
                .find(|ability| ability.mode.and_then(|m| m.id) == a.ability_mode)?;
            Some((ability.encounter()?, ability.cost))
        };
        if let Some(i) = menu
            .iter()
            .position(|a| matches!(printed(a), Some((Encounter::TrashIce { .. }, _))))
        {
            return Some(i);
        }
        // A paid weakening is useful here only if the same source can
        // immediately finish the removal after the effect resolves.
        menu.iter().position(|a| {
            let Some((Encounter::Weaken(n), Cost::TakeTags(_))) = printed(a) else {
                return false;
            };
            rules(a)
                .and_then(|d| removal(d, ice.strength?, i64::from(n)))
                .is_some_and(|fee| fee <= self.credits + run.credits)
        })
    }
}

/// The strength reduction belongs to the activating copy. The trash
/// ability consumes that same copy, even when no reduction was needed.
fn removal(d: &Definition, strength: i64, reduction: i64) -> Option<i64> {
    d.abilities
        .iter()
        .find_map(|a| match (a.cost, a.encounter()) {
            (Cost::TrashAndPay(price), Some(Encounter::TrashIce { maximum }))
                if strength <= i64::from(maximum) + reduction =>
            {
                Some(i64::from(price))
            }
            _ => None,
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
                let d = rules(p)?;
                if let Some(fee) = removal(d, strength, 0) {
                    return Some((p.uid.as_str(), fee, 0));
                }
                d.abilities.iter().enumerate().find_map(|(i, a)| {
                    let (Cost::TakeTags(n), Some(Encounter::Weaken(drain))) =
                        (a.cost, a.encounter())
                    else {
                        return None;
                    };
                    if p.used.get(i) == Some(&true) {
                        return None;
                    }
                    Some((
                        p.uid.as_str(),
                        removal(d, strength, i64::from(drain))?,
                        i64::from(n),
                    ))
                })
            })
            .filter(|(_, fee, _)| *fee <= bank)
            .min_by_key(|(_, fee, tags)| (*tags, *fee))
    }
}
