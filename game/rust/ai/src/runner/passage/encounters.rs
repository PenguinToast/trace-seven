//! Consequences which survive a successful break and tools that change
//! the path through the ice. The same visible rows drive both forecasts.
use super::*;
use trace7_rules::cards::{Subroutine, ability::Encounter};

fn subs(ice: &Seen) -> &'static [Subroutine] {
    if ice.suppressed {
        return &[];
    }
    rules(ice).and_then(|d| d.ice).map_or(&[], |x| x.subs)
}

pub(in crate::runner) fn payment_lock(ice: &Seen) -> bool {
    subs(ice).iter().any(
        |s| matches!(s,Subroutine::Resolve(rows) if rows.contains(&Effect::PreventRunSpending)),
    )
}

pub(in crate::runner) fn encounter_hit(ice: &Seen) -> i64 {
    if ice.suppressed || ice.counters.advancement == 0 {
        return 0;
    }
    rules(ice)
        .into_iter()
        .flat_map(|d| d.ai)
        .find_map(|hint| match hint {
            Hint::AdvancedEncounterDamage(n) => Some(i64::from(*n)),
            _ => None,
        })
        .unwrap_or(0)
}

impl Seat<'_> {
    pub(in crate::runner) fn borrows_stop(&self, ice: &Seen) -> bool {
        subs(ice).iter().any(|s| {
            let Subroutine::Copy(scope) = s else {
                return false;
            };
            self.layers().any(|other| {
                other.rezzed
                    && !other.suppressed
                    && (scope.allows_source() || other.uid != ice.uid)
                    && scope
                        .subtype()
                        .is_none_or(|kind| printed(other).is_some_and(|p| p.has_subtype(kind)))
                    && other
                        .subs
                        .iter()
                        .any(|row| row.effect.end.is_some() || row.effect.no_steal)
            })
        })
    }

    /// Swapping the encountered piece with the one just inside it
    /// leaves the previous inner piece outside the Runner.
    pub(crate) fn shift_past<'a>(&'a self, outer: &Seen, inner: &Seen) -> Option<(&'a str, i64)> {
        if !outer.rezzed || !inner.rezzed {
            return None;
        }
        let swap = self.rig().filter(|p| !p.suppressed).find_map(|p| {
            rules(p)?
                .abilities
                .iter()
                .find_map(|a| match (a.cost, a.encounter()) {
                    (Cost::Pay(cost), Some(Encounter::SwapAdjacent(class)))
                        if matches_class(outer, class) =>
                    {
                        Some((p.uid.as_str(), i64::from(cost)))
                    }
                    _ => None,
                })
        })?;
        (self.ice_threat(inner) > 0
            && self.route_price(outer).is_some()
            && self.route_price(inner).is_none())
        .then_some(swap)
    }

    pub(in crate::runner) fn prepare_break(&self) -> Option<usize> {
        let run = self.view.run.as_ref()?;
        let current = run.ice.as_ref()?;
        let menu = &self.view.offers;
        let site = self.server(&run.server);
        if let Some(previous) = site
            .ice
            .iter()
            .position(|p| p.uid == current.uid)
            .and_then(|n| n.checked_sub(1))
        {
            let next = &site.ice[previous];
            if let Some((source, cost)) = self.shift_past(current, next) {
                let choice = menu
                    .iter()
                    .position(|a| a.kind == "select" && a.card.as_ref() == Some(&next.uid))
                    .or_else(|| {
                        menu.iter().position(|a| {
                            a.kind == "ability"
                                && a.card.as_deref() == Some(source)
                                && a.credit_cost == cost
                        })
                    });
                if choice.is_some() {
                    return choice;
                }
            }
        }
        if run.phase != "encounter-ice" || self.breaks_needed(current) == 0 {
            return None;
        }
        menu.iter().position(|a| {
            a.kind == "ability"
                && a.pump_strength == 0
                && rules(a).and_then(|d| infection(d, current)) == Some(a.credit_cost)
        })
    }
}
