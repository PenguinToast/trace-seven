//! A paid bypass can substitute for a missing breaker on a later layer.
//! A power counter is usable only once per turn. Removing the source at
//! high threat can still provide a second bypass after spending a counter.
use super::*;
use trace7_rules::cards::ice::BypassCost;

impl Seat<'_> {
    pub(super) fn power_bypass(&self, site: &Server, need: &[&Seen]) -> bool {
        if need.is_empty() {
            return true;
        }
        if need.iter().any(|ice| central::bypass_blocked(ice, site)) {
            return false;
        }
        let corp = &self.view.corp;
        let threat = corp.points.max(self.view.runner.points);
        if corp.identity_used.first() != Some(&true)
            && let Some(cost) = corp.stop_payment()
            && site
                .ice
                .iter()
                .chain(&site.root)
                .any(|p| p.id.is_some_and(|id| cost.accepts(id.card(), p.rezzed)))
        {
            return false;
        }
        let mut limits = Vec::new();
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(BypassCost::PowerOrRemove {
                max_strength,
                remove_at_threat,
            }) = rules(p).and_then(|d| d.bypass).map(|b| b.cost)
            else {
                continue;
            };
            if p.counters.power > 0 && p.used.first() != Some(&true) {
                limits.push(i64::from(max_strength));
            }
            if threat >= i64::from(remove_at_threat) {
                limits.push(i64::MAX);
            }
        }
        // Price in encounter order. Use the smallest adequate allowance
        // first, including before taking a one-shot removal.
        limits.sort_unstable();
        for ice in need {
            let Some(i) = limits
                .iter()
                .position(|&s| s >= ice.strength.unwrap_or(i64::MAX))
            else {
                return false;
            };
            limits.remove(i);
        }
        true
    }
}
