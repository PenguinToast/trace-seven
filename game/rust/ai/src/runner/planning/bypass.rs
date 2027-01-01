//! Price each uncovered layer in encounter order. Alternative costs from
//! the same copy consume the same source, even across different layers.
use super::*;
use trace7_rules::cards::ice::{BypassContext, BypassCost, BypassSource};

impl Seat<'_> {
    pub(in crate::runner) fn power_bypass(&self, site: &Server, need: &[&Seen]) -> bool {
        if need.is_empty() {
            return true;
        }
        if self.can_stop_run(site) {
            return false;
        }
        let mut plan = self.bypass_plan(self.rig());
        need.iter().all(|ice| plan.pay(self, ice, site))
    }

    // A known guard with a payable bypass is a cheap route. If the
    // Corp can stop it, leave time for another run after it pays.
    pub(in crate::runner) fn covered_by_bypass(&self, site: &Server) -> bool {
        if site.ice.is_empty() || site.ice.iter().any(|p| !p.rezzed) {
            return false;
        }
        let mut plan = self.bypass_plan(self.rig());
        let accounts = self.runner_accounts(site);
        plan.available()
            && (self.clicks > 1 || !self.can_stop_run(site))
            && site.ice.iter().rev().all(|ice| {
                self.prefer_bypass(
                    &site.id,
                    ice,
                    1,
                    self.credits + self.view.corp.bad_pub + accounts.ordinary,
                    self.funded_rows(ice, &accounts.program),
                    &accounts.program,
                ) && plan.pay(self, ice, site)
            })
    }

    pub(crate) fn can_stop_run(&self, site: &Server) -> bool {
        let corp = &self.view.corp;
        corp.identity_used.first() != Some(&true)
            && corp.stop_payment().is_some_and(|cost| {
                site.ice
                    .iter()
                    .chain(&site.root)
                    .any(|p| p.id.is_some_and(|id| cost.accepts(id.card(), p.rezzed)))
            })
    }

    pub(crate) fn bypass_plan<'a>(&self, rig: impl Iterator<Item = &'a Seen>) -> BypassPlan {
        // When the Corp plans during its turn the next Runner turn will
        // refresh once-per-turn abilities, but never spent counters.
        let fresh = self.view.active.is_corp();
        let mut tools: Vec<_> = rig
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let BypassCost::Alternatives(_) = rules(p)?.bypass?.cost else {
                    return None;
                };
                Some((
                    p.id?,
                    BypassSource {
                        power: p.counters.power,
                        used: !fresh && p.used.first() == Some(&true),
                    },
                ))
            })
            .collect();
        tools.sort_unstable();
        BypassPlan {
            states: if tools.is_empty() {
                vec![]
            } else {
                vec![tools]
            },
            threat: self.view.corp.points.max(self.view.runner.points),
            project_rez: self.corp(),
        }
    }
}

/// Keep each copy, but merge paths that leave the same multiset of
/// usable sources. A strong outer gate can force early removal.
pub(crate) struct BypassPlan {
    states: Vec<Vec<(PrintId, BypassSource)>>,
    threat: i64,
    project_rez: bool,
}

impl BypassPlan {
    pub(crate) fn available(&self) -> bool {
        !self.states.is_empty()
    }

    /// Only commit if a source can cover this layer. A declined or
    /// unaffordable bypass leaves the same options for the next layer.
    pub(crate) fn pay(&mut self, seat: &Seat<'_>, ice: &Seen, site: &Server) -> bool {
        if self.states.is_empty() || central::bypass_blocked(ice, site) {
            return false;
        }
        // The Corp knows its planned rez. The Runner may not substitute
        // a printed estimate when the strength is hidden.
        let strength = if self.project_rez && !ice.rezzed {
            seat.guard_strength(ice, site)
        } else {
            ice.strength
        };
        let mut next = Vec::new();
        let mut paid = false;
        for state in &self.states {
            for (slot, &(id, source)) in state.iter().enumerate() {
                if slot > 0 && state[slot - 1] == (id, source) {
                    continue;
                }
                let context = BypassContext {
                    source,
                    threat: self.threat,
                    strength,
                };
                let Some(quote) = definition(id)
                    .and_then(|d| d.bypass)
                    .and_then(|rule| rule.route_quote(context))
                else {
                    continue;
                };
                for payment in quote.spend.into_iter().chain(quote.remove) {
                    paid = true;
                    if payment.after.is_none() && state.len() == 1 {
                        continue;
                    }
                    let mut remaining = state.clone();
                    if let Some(after) = payment.after {
                        remaining[slot].1 = after;
                        remaining.sort_unstable();
                    } else {
                        remaining.remove(slot);
                    }
                    next.push(remaining);
                }
            }
        }
        if paid {
            next.sort_unstable();
            next.dedup();
            self.states = next;
        }
        paid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{position, rezzed_ice};
    use trace7_rules::{
        Side::{Corp, Runner},
        id,
        observation::Orientation,
    };

    fn position_with_bypasses(
        copies: &[(i64, bool)],
        threat: i64,
        strengths: &[Option<i64>],
    ) -> Observation {
        let mut view = position(Runner, "action");
        view.runner.points = threat;
        for (index, &(power, used)) in copies.iter().enumerate() {
            let mut tool = Seen {
                id: Some(id("malandragem").unwrap()),
                uid: format!("tool{index}"),
                used: vec![used],
                ..Default::default()
            };
            tool.counters.power = power;
            view.rig.push(tool);
        }
        let mut site = Server {
            id: "hq".into(),
            ..Default::default()
        };
        for (index, &strength) in strengths.iter().rev().enumerate() {
            let mut ice = rezzed_ice("ice_wall", &format!("ice{index}"));
            ice.strength = strength;
            site.ice.push(ice);
        }
        view.servers.push(site);
        view
    }

    fn corp_expects_stop(view: &Observation) -> bool {
        let memory = Memory::default();
        let seat = Seat::new(
            view,
            &memory,
            Context {
                level: ARCHITECT,
                ..Default::default()
            },
        );
        seat.defense_at("hq", 10).1
    }

    fn can_cross(copies: &[(i64, bool)], threat: i64, strengths: &[Option<i64>]) -> bool {
        let mut view = position_with_bypasses(copies, threat, strengths);
        let memory = Memory::default();
        let seat = Seat::new(
            &view,
            &memory,
            Context {
                level: ARCHITECT,
                ..Default::default()
            },
        );
        let site = &view.servers[0];
        let crossed = seat.power_bypass(site, &site.ice.iter().rev().collect::<Vec<_>>());
        if strengths.iter().all(Option::is_some) {
            view.side = Corp;
            assert_eq!(
                !corp_expects_stop(&view),
                crossed,
                "visible copies {copies:?}, threat {threat}, encounter order {strengths:?}"
            );
        }
        crossed
    }

    #[test]
    fn bypass_sources_corp_refreshes_usage_only_for_next_turn_and_ignores_facedown_tools() {
        let mut view = position_with_bypasses(&[(2, true)], 4, &[Some(3), Some(4)]);
        view.side = Corp;
        assert!(corp_expects_stop(&view));
        view.active = Corp;
        assert!(!corp_expects_stop(&view));
        view.rig[0].orientation = Some(Orientation::Facedown);
        assert!(corp_expects_stop(&view));
        view.rig[0].orientation = None;
        view.rig[0].counters.power = 1;
        assert!(corp_expects_stop(&view));
    }

    #[test]
    fn bypass_sources_follow_encounter_order_and_consume_the_last_counter() {
        for threat in [3, 4] {
            for power in [1, 2] {
                let source = [(power, false)];
                assert_eq!(
                    can_cross(&source, threat, &[Some(3), Some(4)]),
                    threat == 4 && power == 2
                );
                assert!(!can_cross(&source, threat, &[Some(4), Some(3)]));
            }
        }
        assert!(!can_cross(&[(2, false)], 3, &[Some(3), Some(3)]));
        assert!(!can_cross(&[(2, false)], 3, &[None]));
        assert!(!can_cross(&[(2, true)], 3, &[Some(3)]));
        assert!(can_cross(&[(2, true)], 4, &[Some(4)]));
    }

    #[test]
    fn bypass_sources_allocate_independent_copies_without_reusing_removed_ones() {
        let pair = [(1, false), (1, false)];
        assert!(can_cross(&pair, 3, &[Some(3), Some(3)]));
        assert!(can_cross(&pair, 4, &[Some(4), Some(3)]));
        assert!(!can_cross(&pair, 4, &[Some(4), Some(3), Some(3)]));
        // Remove the last-power source at the outer gate to preserve both
        // uses of the other copy. Rig order must not affect that plan.
        for pair in [[(2, false), (1, false)], [(1, false), (2, false)]] {
            assert!(can_cross(&pair, 4, &[Some(4), Some(3), Some(4)]));
        }
    }
}
