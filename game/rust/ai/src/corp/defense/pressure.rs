//! Separate the cost of *access* from other reasons to buy a layer.
//! Trace income and tag cleanup improve the exchange but are neither
//! mandatory payments by the Runner nor funds available before rez.
use super::*;
use trace7_rules::cards::{
    CorpEffect,
    ice::{Penalty, Subroutine},
};
use trace7_rules::observation::Row;

pub(super) fn local_stop(ice: &Seen) -> bool {
    !ice.suppressed
        && rules(ice).is_some_and(|d| {
            d.abilities.iter().any(|a| {
                matches!(a.cost, Cost::TrashAndAdvance(0))
                    && matches!(a.requirement, Some(Requirement::DuringLocalRun))
                    && matches!(a.effects(), [Effect::Corp(CorpEffect::EndRun)])
            })
        })
}

pub(super) fn encounter_income(ice: &Seen) -> i64 {
    if ice.suppressed {
        return 0;
    }
    ice.id
        .into_iter()
        .flat_map(|id| effects(id, Event::Encountered))
        .filter_map(|e| {
            if let Effect::Gain(n) = e {
                Some(i64::from(n))
            } else {
                None
            }
        })
        .sum()
}

impl Seat<'_> {
    /// The refund requires a distinct ice in HQ. It arrives on pass,
    /// after rez, and swapping out the source prevents a second payout.
    pub(super) fn exchange_income(&self, ice: &Seen) -> i64 {
        use trace7_rules::cards::Orders;
        let Some(id) = ice.id.filter(|_| !ice.suppressed && self.corp()) else {
            return 0;
        };
        effects(id, Event::PassedIce)
            .find_map(|e| match e {
                Effect::Corp(CorpEffect::Orders(Orders::ExchangeSelfIce(n))) => self
                    .hand
                    .iter()
                    .any(|other| {
                        other.uid != ice.uid && printed(other).is_some_and(|p| p.kind == Kind::Ice)
                    })
                    .then_some(i64::from(n)),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub(in crate::corp) fn exchange_layer(&self, offer: &Offer) -> Option<i64> {
        let source = self.view.focus.as_ref()?;
        let site = self.server(&self.view.run.as_ref()?.server);
        let ice = site.ice.iter().find(|p| p.uid == source.uid)?;
        let gain = self.exchange_income(ice);
        if gain <= 0 {
            return None;
        }
        let next = self
            .hand
            .iter()
            .find(|p| Some(&p.uid) == offer.card.as_ref())?;
        if printed(next)?.kind != Kind::Ice {
            return None;
        }
        let before = self.install_threat(ice, site);
        let price = fee(next);
        let after = if price <= self.credits + gain {
            self.install_threat(next, site)
        } else {
            0.
        };
        // A spent bypass does not solve the wall on a retry. Keep an
        // existing lock if the replacement would expose the prize.
        if self.view.runner.clicks > 0 && self.theft_risk(site) && before >= 7. && after < 7. {
            return Some(-10);
        }
        Some(100 + (after * 4.) as i64 - price.min(20))
    }

    /// Unbroken economic traces. The Runner must tie a stopping trace.
    /// For an income trace they can instead concede the payout to the
    /// Corp. Price the worse reply and assume no discretionary Corp bid.
    /// Replenishing the Runner's trace accounts on each row understates
    /// rather than exaggerates this minimum.
    fn trace_exchange(&self, ice: &Seen, rows: &[Row]) -> Option<(i64, i64)> {
        let subs = rules(ice)?.ice?.subs;
        if ice.suppressed
            || subs.len() != rows.len()
            || !matches!(subs.first(), Some(Subroutine::Trace(_)))
        {
            return None;
        }
        let mut stop = None;
        let mut income = 0;
        let offset = self.trace_floor(0) - self.corp_trace_accounts();
        for (row, sub) in rows.iter().zip(subs) {
            if row.granted || !row.unresolved() {
                return None;
            }
            let Subroutine::Trace(bid) = sub else {
                return None;
            };
            if bid.ice_base.is_some()
                || bid.ice_success.is_some()
                || !bid.failure.is_empty()
                || bid.repeat_at.is_some()
            {
                return None;
            }
            let cost = (i64::from(bid.base) + offset).max(0);
            match bid.success {
                [Effect::Gain(n)] => income += cost.min(i64::from(*n)),
                [Effect::Corp(CorpEffect::EndRun)] => *stop.get_or_insert(0) += cost,
                _ => return None,
            }
        }
        Some((stop?, income))
    }

    pub(super) fn passage_fee(&self, ice: &Seen, rows: &[Row]) -> Option<i64> {
        if let Some(fee) = crate::tolls::row_tolls(rows) {
            return Some(fee);
        }
        if let Some((cost, _)) = self.trace_exchange(ice, rows) {
            return Some(cost);
        }
        // Even if an earlier program can be lost (or there is no
        // legal target), the final compulsory payment still stands.
        let mut required = None;
        for row in rows.iter().filter(|r| r.unresolved()) {
            match row.passage {
                Passage::PayOr {
                    credits,
                    penalty: Penalty::EndRun,
                } => *required.get_or_insert(0) += i64::from(credits),
                Passage::PayOr {
                    penalty: Penalty::TrashProgram,
                    ..
                }
                | Passage::Dormant => (),
                _ => return None,
            }
        }
        required
    }

    /// Value that survives an ordinary paid answer. Count the extra
    /// transfer on a trace only up to the cost of buying the rows.
    pub(super) fn investment_pressure(&self, ice: &Seen, site: &Server) -> (i64, i64) {
        let Some(id) = ice.id.filter(|_| !ice.suppressed) else {
            return (0, 0);
        };
        let mut recurring = encounter_income(ice);
        for effect in effects(id, Event::PassedIce) {
            if let Effect::Gain(n) = effect {
                recurring += i64::from(n);
            }
        }
        if rules(ice)
            .and_then(|d| d.ice)
            .is_some_and(|x| matches!(x.subs.first(), Some(Subroutine::Trace(_))))
            && let Some((tax, gain)) = self.trace_exchange(ice, &ice.forecast_rows(None))
        {
            let cheapest = self
                .rig()
                .filter_map(|p| self.install_break(p, ice, site))
                .map(|(cash, cards)| cash + cards)
                .min();
            recurring += gain.min(cheapest.map_or(gain, |p| (p - tax).max(0)));
        }
        let r = &self.view.runner;
        let mut once = i64::from(remote(site) && local_stop(ice)) + self.exchange_income(ice);
        if !ice.rezzed
            && !r.tagged()
            && effects(id, Event::RezzedAgainstThisServer).any(|e| matches!(e, Effect::Tag(1..)))
            && (self.tag_payoffs() || self.tags_cost_capital(1))
        {
            once += 1 + r.basic_remove_tag_cost();
        }
        (recurring, once)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Side::Corp, id};

    fn card(title: &str) -> Seen {
        let id = id(title).unwrap();
        Seen {
            id: Some(id),
            uid: title.into(),
            subs: trace7_rules::observation::row::printed_rows(id, None),
            ..Default::default()
        }
    }

    #[test]
    fn losing_one_run_after_the_final_toll_can_exhaust_the_scoring_window() {
        let mut v = crate::tests::position(Corp, "action");
        v.runner.credits = 0;
        let mem = Memory::default();
        let ctx = Context {
            level: ARCHITECT,
            ..Default::default()
        };
        let mut room = Server {
            id: "remote1".into(),
            ice: vec![card("event_horizon")],
            ..Default::default()
        };
        let prize = id("offworld_office").unwrap();
        for bank in 0..=1 {
            v.runner.credits = bank;
            let s = Seat::new(&v, &mem, ctx);
            let wall = s.coverage_with(&room, 12, Layer::Current);
            // No program to trash. The final toll is still three.
            // One credit short if a second launch is necessary.
            assert_eq!((wall.retries, wall.toll), (1, 3), "{wall:?}");
            assert_eq!(s.can_contest(&room, prize, wall), bank > 0);
        }
        // The other layer stays active and collects its toll twice.
        room.ice.push(card("pop_up_window"));
        v.runner.credits = 2;
        let s = Seat::new(&v, &mem, ctx);
        let wall = s.coverage_with(&room, 12, Layer::Current);
        assert_eq!((wall.retries, wall.toll), (1, 5), "{wall:?}");
        assert!(!s.can_contest(&room, prize, wall));
    }

    #[test]
    fn link_or_a_paid_breaker_can_erase_the_economic_advantage_of_a_trace() {
        let mut v = crate::tests::position(Corp, "action");
        let mem = Memory::default();
        let ctx = Context {
            level: ARCHITECT,
            ..Default::default()
        };
        let room = Server {
            id: "rd".into(),
            ice: vec![card("caduceus")],
            ..Default::default()
        };
        let ice = &room.ice[0];
        for (link, breaker, fee, extra) in [(3, false, 0, 0), (0, false, 2, 3), (0, true, 2, 0)] {
            v.runner.link = link;
            if breaker {
                v.rig.push(card("mimic"));
            }
            let s = Seat::new(&v, &mem, ctx);
            assert_eq!(s.coverage_with(&room, 6, Layer::Current).toll, fee);
            assert_eq!(s.investment_pressure(ice, &room).0, extra);
        }
    }
}
