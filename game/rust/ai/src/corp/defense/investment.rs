//! Estimate whether rezzing or giving up an existing layer materially
//! changes the Runner's options during this approach.
use super::*;

impl Seat<'_> {
    pub(in crate::corp) fn hold_wall(&self, site: &Server, ice: &Seen, price: i64) -> bool {
        if !remote(site)
            || price <= 0
            || self.view.run.as_ref().is_none_or(|r| r.source.is_some())
            || !self.view.offers.iter().any(|a| a.kind == "continue")
        {
            return false;
        }
        let Some(d) = rules(ice) else { return false };
        let rows = ice.forecast_rows(None);
        let mut live = rows.iter().filter(|r| r.unresolved()).peekable();
        if d.triggers
            .iter()
            .any(|t| matches!(t.on, Event::Rezzed | Event::RezzedAgainstThisServer))
            || live.peek().is_none()
            || !live.all(|row| row.passage == Passage::EndRun)
        {
            return false;
        }
        let [gate] = site.root.as_slice() else {
            return site.root.is_empty();
        };
        if gate.rezzed || gate.suppressed {
            return false;
        }
        let Some((toll, _)) = gate.id.and_then(crate::tolls::approach_toll) else {
            return false;
        };
        let Some(rez) = self.offer("rez", gate) else {
            return false;
        };
        let reserve = cost(&self.view.offers[rez]);
        let cash = self.view.runner.credits + self.run_funding(site);
        reserve > 0
            && reserve < price
            && self.credits - price < reserve
            && self.route_price(ice).is_some_and(|p| p <= cash.min(toll))
    }

    fn lock_matters(
        &self,
        site: &Server,
        ice: &Seen,
        target: &Seen,
        subtype: &str,
        current: bool,
    ) -> bool {
        if !ice.rezzed || ice.suppressed || ice.uid == target.uid || !ice.ice_has_type(subtype) {
            return false;
        }
        let Some(ability @ trace7_rules::cards::ice::PrintedBreak::Clicks { .. }) =
            ice.printed_break(&self.view.runner)
        else {
            return false;
        };
        if let Some(price) = self.route_price(ice) {
            return current && price > self.view.runner.credits + self.run_funding(site);
        }
        let stops = ice
            .forecast_rows(None)
            .iter()
            .filter(|row| {
                row.unresolved() && (row.effect.end == Some("run") || row.effect.no_steal)
            })
            .count();
        let bill = ability.price(stops).0;
        bill > 0
            && bill <= self.view.runner.clicks - i64::from(!current)
            && self.grip_answer_risk(ice, site) < 0.5
    }

    pub(in crate::corp) fn paid_lock(&self, action: &Offer) -> Option<i64> {
        self.opponent?;
        let run = self.view.run.as_ref()?;
        let lock = rules(self.view.focus.as_ref()?)?.ice?.paid_lock?;
        let Some(uid) = action.card.as_ref() else {
            return Some(0);
        };
        let (site, target) = self.view.servers.iter().find_map(|s| {
            s.ice
                .iter()
                .chain(&s.root)
                .find(|p| p.uid == *uid)
                .map(|p| (s, p))
        })?;
        if self.view.runner.clicks == 0 {
            return Some(-1);
        }
        let price = i64::from(printed(target)?.cost.unwrap_or_default());
        let threatened = self.view.servers.iter().any(|s| {
            let current = s.id == run.server;
            if !current && (self.view.runner.clicks < 2 || !s.root.iter().any(agenda)) {
                return false;
            }
            s.ice
                .iter()
                .take(if current { run.position } else { s.ice.len() })
                .any(|p| self.lock_matters(s, p, target, lock.subtype, current))
        });
        let exposed = price > self.credits && site.root.iter().any(agenda);
        if (!threatened && price > 0)
            || (exposed && site.id != run.server && self.hq_risk(None, 1).1 == 0.)
        {
            return Some(-1);
        }
        Some(100 / (1 + price + 5 * i64::from(exposed)))
    }
}
