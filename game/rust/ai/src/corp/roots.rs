//! A rez is public and commits resources immediately. Prefer the last
//! window before its first useful effect. An install, agenda, or attacker
//! in the same server is not by itself a reason to expose a root.
use super::*;
use trace7_rules::cards::{Event, economy::rez_draws};

impl Seat<'_> {
    pub(super) fn root_rez(&self, action: &Offer) -> i64 {
        let Some(id) = action.id else { return 0 };
        let Some(d) = definition(id) else { return 0 };
        let Some(source) = self.view.servers.iter().find_map(|site| {
            site.root_contents()
                .find(|p| Some(&p.uid) == action.card.as_ref())
        }) else {
            return 0;
        };
        // The draw resolves before any paid ability could refill R&D.
        // An exact draw is safe and can unlock an immediate recovery.
        if source.suppressed || self.view.corp.deck < rez_draws(id) as i64 {
            return 0;
        }
        if self.unlock_campaign(source, d, action.rez_pool_cost()) {
            return 127;
        }
        let after = self.credits - action.rez_pool_cost();
        if let Some(total) = action.rez.with_ice
            && let Some(r) = self.view.run.as_ref()
            && let Some(ice) = r.ice.as_ref()
            && self.offer(OfferKind::Rez, ice).is_none()
            && self.theft_risk(self.server(&r.server))
            && !self.breaks_reserve(self.credits - total, Some(self.server(&r.server)))
        {
            // The discount can put an otherwise missing action on the
            // menu. A directly affordable ice uses upgrade_before instead.
            return 127;
        }
        if let Some(rank) = self
            .glacier_rez(action)
            .or_else(|| self.refill_bank(action))
            .or_else(|| self.support_action(action))
        {
            return rank;
        }
        if self.level == ARCHITECT
            && self.view.run.is_none()
            && let Some(rank) = self.alliance_plan(action, id)
        {
            return rank;
        }
        if printed(action).is_some_and(|f| f.kind == Kind::Asset)
            && let Some(rank) = self.turn_asset(action)
        {
            return rank;
        }
        if let Some((ability, payout)) = d.income_abilities().next() {
            // A combined click menu and an uncombined response window
            // can both prepare a click. Only count credits this copy has.
            let clicks = ability.cost.clicks().map_or(0, i64::from);
            let balance = source.counters.credit + d.credits_loaded_on_rez();
            let first = payout.amount(balance);
            if self.view.active.is_corp()
                && (self.view.phase == "action" || self.view.window == Some("response"))
                && self.clicks >= clicks.max(1)
                && first > clicks
                && !self.view.offers.iter().any(|a| a.kind == OfferKind::Score)
                && !self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.root_contents())
                    .any(|p| {
                        p.rezzed
                            && !p.suppressed
                            && p.id == action.id
                            && payout.amount(p.counters.credit) > clicks
                    })
                && !self.breaks_reserve(after + first, None)
            {
                return self.income_priority(action, d);
            }
            return 0;
        }
        // These sources must already be active when the first Runner
        // action starts. A run in progress is too late to collect them.
        // Smart timing may skip the Runner's start window. On the
        // Corp's last response use the next turn's printed income.
        let preparing = self.view.active.is_corp()
            && self.clicks == 0
            && self.view.window == Some("response")
            && (d.first_runner_click_income().is_some_and(|n| n > 0)
                || d.triggers.iter().any(|t| t.on == Event::RunnerCreditAction));
        if (preparing
            || action.rez.first_click_income > 0
            || action.rez.reaction == Some(Event::RunnerCreditAction))
            && !self.breaks_reserve(after, None)
        {
            return 85;
        }
        0
    }
}
