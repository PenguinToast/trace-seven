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
