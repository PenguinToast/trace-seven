//! Spending during an approach can expose another lane or give the
//! Runner an extra turn. Compare the surviving plans before paying.
use super::*;

impl Seat<'_> {
    pub(super) fn reserve_inner(&self, site: &Server, pos: usize, price: i64) -> Option<bool> {
        let next = site.ice.get(pos.checked_sub(1)?)?;
        let cost = fee(next);
        if next.rezzed || !stop(next) || cost > self.credits || cost <= self.credits - price {
            return None;
        }
        let outer = &site.ice[pos];
        let spend = self.route_price(outer)?;
        if spend > self.view.runner.credits + self.view.run.as_ref()?.credits
            || spend >= price && !site.root.iter().any(agenda)
        {
            return None;
        }
        // A later Runner may spend an installed search on the inner lane
        // instead of using it on the first encounter.
        Some(
            self.coverage_with(site, self.credits, Layer::Alone(next))
                .stop,
        )
    }

    pub(super) fn reserve_score(&self, site: &Server, ice: &Seen, after: i64) -> Option<bool> {
        let run = self.view.run.as_ref()?;
        let room = self
            .view
            .servers
            .iter()
            .find(|s| s.id != site.id && s.root.iter().any(agenda))?;
        let target = room.root.iter().find(|p| agenda(*p))?;
        let r = &self.view.runner;
        let diverted = run.source.and_then(definition).is_some_and(|d| {
            d.run_notes.redirect.is_some()
                || d.run_notes.instead.is_some()
                || d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::BreachInstead { .. }))
        });
        let risk = if diverted || run.no_access || run.no_steal {
            None
        } else {
            self.purchasable_breach(site)
        };
        let short = after < self.guard(room, i64::MAX / 2).paid;
        if short {
            // A last-click breach can take priority over saving the remote
            // reserve. Earlier, require a certain immediate win.
            if !stop(ice)
                || !risk.is_some_and(|(hit, win)| hit > 0. && (r.clicks == 0 || win >= 1.))
            {
                return Some(true);
            }
            let guard = self.coverage_with(site, self.credits, Layer::Alone(ice));
            if !guard.stop
                && guard.toll <= r.credits + run.credits
                && !(guard.click_required && guard.bioroid > r.clicks)
            {
                return Some(true);
            }
        }
        let released = short.then_some(false);
        if risk.is_none_or(|(_, win)| win >= 0.1) {
            return released;
        }
        let wins = near_win(
            &self.view.corp,
            i64::from(printed(target)?.points.unwrap_or_default()),
        );
        let c = &self.view.corp;
        if !wins && r.clicks > 0 && c.deck > 2 * (c.goal - c.points) {
            return released;
        }
        let advances = left(target);
        let income = self.start_income();
        let can_score = |cash: i64| advances <= 3 && cash + income + 3 - advances >= advances;
        (can_score(self.credits) && !can_score(after))
            .then_some(true)
            .or(released)
    }
}

impl Seat<'_> {
    /// A working economy asset can give up a defended root when a
    /// second active copy continues to produce its turn-start payout.
    pub(in crate::corp) fn redundant_income(&self, asset: &Seen) -> bool {
        use trace7_rules::cards::{CorpEffect, Orders};
        self.opponent.is_some()
            && asset.hosted.is_empty()
            && asset.id.is_some_and(|id| {
                effects(id, Event::TurnStarted).any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::Orders(Orders::Predict(1..))) | Effect::Gain(1..)
                    )
                })
            })
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.uid != asset.uid && p.id == asset.id && p.rezzed && !p.suppressed)
    }
}
