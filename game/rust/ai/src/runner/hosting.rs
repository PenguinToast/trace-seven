//! Re-evaluate the legal host handles at the activation and at the pick.
//! A free install trigger may name a different program than its source.
use super::*;
use trace7_rules::observation::Interaction;

impl Seat<'_> {
    fn ice_host_value(&self, program: PrintId, server: &Server, ice: &Seen) -> Option<i64> {
        let rule = definition(program)?;
        if rule
            .ai
            .iter()
            .any(|h| matches!(h, Hint::MoveInwardOnSuccess))
        {
            // One successful run advances the program one layer. Prefer
            // the earliest promotion, including an already rezzed guard.
            return Some(70 / server.ice.len().max(1) as i64);
        }
        if let Some(change) = rule.modify_strength {
            let Some(id) = ice.print() else {
                return Some(1);
            };
            let reduction = change(trace7_rules::cards::ice::StrengthTarget {
                encountered: false,
                card: id.card(),
                host: true,
                hosted: false,
                protects_host_server: true,
                viruses: 0,
            });
            if reduction >= 0 {
                return Some(0);
            }
            let strength = ice.strength.or_else(|| id.card().strength.map(i64::from))?;
            let quote = |value| {
                self.rig()
                    .filter_map(|p| self.breaker_price_at(p, ice, value, self.breaks_needed(ice)))
                    .min()
            };
            let Some(after) = quote(strength + i64::from(reduction)) else {
                return Some(0);
            };
            let before = quote(strength);
            return Some(before.map_or(7, |n| (n - after).clamp(0, 7)));
        }
        if let Some(tax) = rule.modifiers.iter().find_map(|m| match m {
            Modifier::HostServerRezTax(n) => Some(i64::from(*n)),
            _ => None,
        }) {
            return Some(tax * server.ice.iter().filter(|ice| !ice.rezzed).count() as i64);
        }
        if let Some(breaker) = rule.breaker {
            if !ice.rezzed
                || !matches_class(ice, breaker.class)
                || self.route_price(ice).is_some()
                || self.ice_threat(ice) == 0
                || ice.strength? > i64::from(program.card().strength?)
            {
                return Some(0);
            }
            let contest = server
                .root
                .iter()
                .any(|p| agenda(p) || p.counters.advancement > 0);
            let central = matches!(server.id.as_str(), "rd" | "hq");
            return Some(if contest {
                20
            } else if central {
                10
            } else {
                1
            });
        }
        None
    }

    pub(super) fn move_program(&self) -> Option<usize> {
        if self.level == APPRENTICE {
            return None;
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let Interaction::MoveHost { program, targets } = a.interaction.as_ref()? else {
                    return None;
                };
                if a.kind == "ability"
                    && (self.clicks <= a.click_cost || a.play_warning || a.secondary)
                {
                    return None;
                }
                let best = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.ice.iter().map(move |ice| (s, ice)))
                    .filter(|(_, ice)| targets.contains(&ice.uid))
                    .filter_map(|(s, ice)| self.ice_host_value(*program, s, ice))
                    .max()?;
                (best > 0).then_some((best, i))
            })
            .max_by_key(|&(value, i)| (value, std::cmp::Reverse(i)))
            .map(|(_, i)| i)
    }
}

impl Seat<'_> {
    /// Buy a way through a visible guard only if the rest of that route
    /// is payable too. Reuse this choice at the subsequent host prompt.
    pub(in crate::runner) fn host_investment(
        &self,
        program: PrintId,
        bank: i64,
    ) -> Option<(i64, &Seen)> {
        self.opponent?;
        let d = definition(program)?;
        let r = &self.view.runner;
        if self.view.run.is_some()
            || !d.modifiers.contains(&Modifier::HostIce)
            || i64::from(program.card().memory.unwrap_or_default()) + r.memory > r.max_memory
        {
            return None;
        }
        let breaks = self.host_break_capacity(program).is_some();
        let removes = d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::TrashHostAtStrength(_) | Modifier::TrashHostAtViruses(_)
            )
        });
        if !breaks && !removes && d.bypass.is_none() {
            return None;
        }

        let mut best = None;
        for site in self
            .view
            .servers
            .iter()
            .filter(|site| site.id != "archives")
        {
            let central = matches!(site.id.as_str(), "rd" | "hq");
            for ice in site.ice.iter().filter(|ice| ice.rezzed) {
                if ice.hosted.iter().any(|p| p.id == Some(program))
                    || self.breaks_needed(ice) == 0
                    || self.route_price(ice).is_some_and(|price| price < 2)
                    || breaks
                        && rules(ice).is_some_and(|d| d.modifiers.contains(&Modifier::OnlyFracter))
                {
                    continue;
                }
                let reaches = |turn| self.improves_host(program, site, ice, turn, bank);
                // Give priority to denying a score now. Time for counters
                // to accumulate is useful mainly for later breaches.
                let value = if reaches(0) {
                    if !central && self.clicks >= 2 && self.score_window(site).points >= 0.6 {
                        198
                    } else {
                        128
                    }
                } else if reaches(if removes { 3 } else { 2 }) {
                    119
                } else {
                    continue;
                };
                let bid = value + 2 * i64::from(central);
                if best.is_none_or(|(old, _)| bid > old) {
                    best = Some((bid, ice));
                }
            }
        }
        best
    }
}

/// A Runner may pay a bypass on the host of an active trojan. Its
/// printed restriction and cost apply again at the next encounter.
pub(crate) fn hosted_bypass(ice: &Seen, rows: usize, extra: Option<&Seen>) -> Option<i64> {
    use trace7_rules::cards::ice::{BypassCost, BypassTarget};
    ice.hosted
        .iter()
        .chain(extra)
        .filter(|p| !p.suppressed)
        .filter_map(|p| {
            let bypass = rules(p)?.bypass?;
            match (bypass.target, bypass.cost) {
                (BypassTarget::HostExcept(class), BypassCost::PerSubroutine(n))
                    if !crate::runner::matches_class(ice, class) =>
                {
                    Some(i64::from(n) * rows as i64)
                }
                _ => None,
            }
        })
        .min()
}
