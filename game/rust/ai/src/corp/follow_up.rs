//! Price repeated contests over one remote. Only the first offer is
//! committed. After each answer, use the next seat observation.
use super::*;
use defense::{Layer, Tools};

fn renewable(ice: &Seen) -> bool {
    !ice.suppressed
        && rules(ice)
            .and_then(|d| d.ice)
            .is_some_and(|text| text.break_clicks == 0)
        && !ice
            .subs
            .iter()
            .any(|row| row.effect.self_trash && row.effect.safe_to_fire)
}

impl Seat<'_> {
    /// Draws consume the same clicks needed to run and pay a steal cost.
    /// Quote the entire route with one budget for grip and finite counters.
    pub(super) fn can_draw_for_steal(
        &self,
        site: &Server,
        change: Layer<'_>,
        agenda: PrintId,
        funds: i64,
    ) -> bool {
        if self.level != ARCHITECT {
            return false;
        }
        let Some(text) = definition(agenda) else {
            return false;
        };
        if !self.has_grip_breaker()
            || !self.with_access_scope(AccessScope::NextRunnerTurn, |attack| {
                crate::prizes::SiteTax::installed(site).permits(attack, agenda, false, Some(text))
            })
        {
            return false;
        }
        let runner = &self.view.runner;
        let mut clicks = 3;
        let mut bonus = 0;
        for modifier in self
            .rig()
            .filter_map(|p| p.live_text())
            .flat_map(|d| d.modifiers)
        {
            match *modifier {
                Modifier::FirstDraw(n) => bonus += i64::from(n),
                Modifier::RunnerClicks(n) => clicks += i64::from(n),
                _ => (),
            }
        }
        // More cards can lower the crossing price. Assume a repeat
        // crossing is free and spend all layer fees before pricing the
        // roots, giving the Runner the cheaper credible removal path.
        let paid = change
            .layers(site)
            .map(|p| defense::fee(p))
            .sum::<i64>()
            .min(funds);
        let guard = self.scoring_guard(
            site,
            defense::Guard {
                paid,
                ..Default::default()
            },
            funds,
        );
        let extra = (guard.toll - self.successful_run_income(&site.id)).max(0);
        let counters = site
            .root
            .iter()
            .find(|p| p.id == Some(agenda))
            .map_or(0, |p| p.counters.advancement);
        let Some(due) = self.contest_quote(site, guard, agenda, funds - guard.paid, counters)
        else {
            return false;
        };
        let entry = self.projected_entry(site).visits(1, true, true);
        clicks -= entry.clicks + due.clicks;
        let reserve = due.grip.required(false);
        (1..=clicks).any(|draws| {
            let grip = runner.hand_size as i64 + (draws + bonus).min(runner.deck) - reserve;
            let mut clicks_left = clicks - draws;
            let cash = self.contest_bank(clicks_left) - entry.credits;
            if cash < 0 {
                return false;
            }
            let mut balances = crate::runner::RouteFunds::new(
                cash,
                self.run_funding(site),
                self.runner_accounts(site).program,
            );
            let Some(plan) = self.allocate_prepared(
                change.layers(site),
                grip,
                crate::runner::Bank::Passage(&balances),
                clicks_left,
                None,
                crate::encounter::BreakGoal::Access,
            ) else {
                return false;
            };
            let mut price = due.credits + extra;
            let mut paid_with_grip = false;
            for ice in change.layers(site).filter(|p| !p.suppressed) {
                let Some(Some(cost)) = plan.layer(ice) else {
                    return false;
                };
                clicks_left -= cost.clicks;
                let Some(paid) =
                    balances.pay(crate::encounter::LayerCost::enter(ice).plus(cost.bill(ice)))
                else {
                    return false;
                };
                price += paid;
                paid_with_grip |= cost.price.grip > 0;
            }
            paid_with_grip
                && clicks_left >= 0
                && self.contest_bank(clicks_left) >= entry.credits
                && price <= self.contest_bank(clicks_left) - entry.credits + self.run_funding(site)
        })
    }

    /// A first breach can exhaust a marked breaker or the credit pool.
    /// Do not count a sacrificial layer, a clickable bioroid, or a virus
    /// that refreshes between turns as a lasting stop.
    pub(super) fn successive_remote(&self) -> Option<usize> {
        self.opponent?;
        let c = &self.view.corp;
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || c.deck < 2
            || self.hand.iter().filter(agenda).take(2).count() != 2
            || self
                .view
                .servers
                .iter()
                .any(|site| site.root.iter().any(agenda))
        {
            return None;
        }
        let mut best = None;
        for (index, offer) in self.view.offers.iter().enumerate() {
            if offer.kind != OfferKind::Play || !legal(offer) || !agenda(offer) {
                continue;
            }
            let Some(site) = offer
                .server
                .as_deref()
                .and_then(|id| self.view.servers.iter().find(|s| s.id == id))
            else {
                continue;
            };
            if !remote(site) || site.ice.is_empty() || !site.ice.iter().all(renewable) {
                continue;
            }
            let Some(first) = self
                .hand
                .iter()
                .find(|p| Some(&p.uid) == offer.card.as_ref())
            else {
                continue;
            };
            let prize = crate::prizes::prize(first.id?, false)? as i64;
            let advances = (left(first) - 3).max(0);
            if near_win(r, prize) || advances + 1 > self.clicks {
                continue;
            }
            let budget = self.credits - cost(offer) - advances;
            let wall = self.guard(site, budget);
            if wall.stop || (advances > 0 && wall.tax <= 0.) {
                continue;
            }
            let cash = budget - wall.paid;
            if cash < left(first) - advances {
                continue;
            }
            let Some(due) = self.contest_quote(site, wall, first.id?, cash, advances) else {
                continue;
            };
            let entry = wall.entry.visits(1, true, true);
            let opening = entry.credits + (wall.toll - self.run_funding(site)).max(0) + due.credits;
            if entry.clicks + due.clicks > 3 {
                continue;
            }
            let available = self.contest_bank(3 - entry.clicks - due.clicks);
            if opening > available {
                continue;
            }
            let mut blocked = opening + (wall.toll - self.run_funding(site)).max(0) > available + 3;
            for tool in self.rig().filter(|p| !p.suppressed) {
                let Some(mark) = &tool.marked_ice else {
                    continue;
                };
                let Some(ice) = site.ice.iter().find(|p| &p.uid == mark) else {
                    continue;
                };
                if tool.id.and_then(defense::marked_break).is_none() {
                    continue;
                }
                let after =
                    self.prepared_defense(site, budget, Layer::Current, Tools::Without(tool), 0);
                if after.stop && self.grip_answer_risk(ice, site) < 0.2 {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                continue;
            }
            let need = c.goal - c.points;
            for second in self.hand.iter().filter(agenda) {
                if second.uid == first.uid
                    || left(second) > cash.min(5)
                    || schedule::mandatory_draw(second) > c.deck - 2
                {
                    continue;
                }
                let points = i64::from(second.id?.card().points?).min(need);
                if points < prize.min(need) {
                    continue;
                }
                let next = crate::prizes::prize(second.id?, false)? as i64;
                if near_win(r, prize + next) && !self.guard(self.server("hq"), cash).stop {
                    continue;
                }
                let value = points - prize;
                if best.is_none_or(|(v, _)| value > v) {
                    best = Some((value, index));
                }
            }
        }
        best.map(|(_, index)| index)
    }
}
