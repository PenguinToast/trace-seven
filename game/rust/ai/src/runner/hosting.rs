//! Re-evaluate the legal host handles at the activation and at the pick.
//! A free install trigger may name a different program than its source.
use super::*;
use trace7_rules::observation::Interaction;

pub(crate) fn alters_host(d: &Definition) -> bool {
    d.modifiers.contains(&Modifier::HostIce)
        && d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::HostGrantsSubtype(_) | Modifier::SuppressHost))
}

/// Both seats forecast the same public layer. Change only the chosen
/// guard and keep its printed subroutines when its text is blanked.
pub(crate) fn altered_host(ice: &Seen, program: PrintId, server: &str) -> Option<Seen> {
    let d = definition(program)?;
    if !alters_host(d) {
        return None;
    }
    let face = ice.print()?;
    let blank = d.modifiers.contains(&Modifier::SuppressHost);
    let resists = |m| !ice.suppressed && rules(ice).is_some_and(|d| d.modifiers.contains(&m));
    if resists(Modifier::CannotHost) || !blank && resists(Modifier::SuppressHosted) {
        return None;
    }
    let mut layer = ice.clone();
    if blank && !ice.suppressed {
        layer.suppressed = true;
        layer.subs = trace7_rules::observation::row::printed_rows(face, None);
        // Remove the host's own protection bonus, preserving external
        // strength changes that don't come from this ice's text.
        if let (Some(old), Some(new)) = (
            projected_strength(face, server, ice),
            projected_strength(face, server, &layer),
        ) {
            layer.strength = Some(ice.strength.unwrap_or(old) + new - old);
        }
    }
    for modifier in d.modifiers {
        if let Modifier::HostGrantsSubtype(class) = modifier
            && let Some(name) = class.subtype()
            && !layer.ice_has_type(name)
        {
            let primary = layer.ice_types.get_or_insert_with(|| {
                [Class::Barrier, Class::CodeGate, Class::Sentry]
                    .into_iter()
                    .filter(|&class| matches_class(ice, class))
                    .filter_map(|class| class.subtype())
                    .collect()
            });
            primary.push(name);
        }
    }
    Some(layer)
}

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
                || self.row_price(ice).is_some()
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
    /// Match a finite marked break to a live, otherwise uncovered
    /// layer. Bind that same ice handle at the subsequent mark prompt.
    pub(crate) fn break_mark(&self, id: PrintId) -> Option<(i64, &Seen)> {
        use trace7_rules::cards::ability::{Encounter, Requirement};
        let capacity = definition(id)?.abilities.iter().find_map(|a| {
            match (a.requirement, a.cost, a.encounter()) {
                (
                    Some(Requirement::MarkedIce(_)),
                    Cost::TrashAndPay(0),
                    Some(Encounter::Break { count, .. }),
                ) => Some(usize::from(count)),
                _ => None,
            }
        })?;
        self.view
            .servers
            .iter()
            .filter(|s| matches!(s.id.as_str(), "rd" | "hq") || !s.root.is_empty())
            .flat_map(|s| s.ice.iter().map(move |ice| (s, ice)))
            .filter(|(_, ice)| {
                !rules(*ice).is_some_and(|d| d.modifiers.contains(&Modifier::OnlyFracter))
            })
            .map(|(s, ice)| {
                let blocked = ice.rezzed
                    && (1..=capacity).contains(&self.breaks_needed(ice))
                    && self.row_price(ice).is_none();
                let score = if blocked { 75 } else { 32 };
                let contest = s
                    .root
                    .iter()
                    .any(|p| agenda(p) || p.counters.advancement > 0);
                ((score, contest, self.ice_threat(ice), ice.strength), ice)
            })
            .max_by_key(|(rank, _)| *rank)
            .map(|(rank, ice)| (rank.0, ice))
    }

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
        // A click refund wants the cheapest repeatable route, not the
        // hardest guard. Bind to the outermost layer so an inner stop
        // cannot prevent the rebate. Value only usable central piles.
        if let Some((gain, _)) = passage::click_refund(d) {
            return self
                .view
                .servers
                .iter()
                .filter_map(|s| {
                    let base = match s.id.as_str() {
                        "rd" if self.view.corp.deck > 0 => 72,
                        "hq" if self.view.corp.hand_size > 0 => 70,
                        _ => return None,
                    };
                    let outer = s.ice.last()?;
                    if s.ice
                        .iter()
                        .any(|ice| ice.hosted.iter().any(|p| p.id == Some(program)))
                    {
                        return None;
                    }
                    let grip = self.hand.len() as i64 - i64::from(self.view.phase == "action");
                    let route = self.approach_cost(&s.id, s.ice.iter(), bank, grip, 0, None)?;
                    let value = base * gain - route.risk / 30 - 3 * route.drained;
                    (value > 0).then_some((value, outer))
                })
                .max_by_key(|(bid, _)| *bid);
        }
        let breaks = self.host_break_capacity(program).is_some();
        let removes = d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::TrashHostAtStrength(_) | Modifier::TrashHostAtViruses(_)
            )
        });
        if !breaks && !removes && d.bypass.is_none() && !alters_host(d) {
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
                    || self.row_price(ice).is_some_and(|price| price < 2)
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
