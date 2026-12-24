//! Visible trace budgets. Keep shared credits, the run purse and accounts
//! spendable only on traces separate when a contest may lead to a steal.
use super::*;
use trace7_rules::{cards::bonuses::Spend, observation::Trace};

fn accepts(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.bonuses
            .recurring
            .map(|r| r.accepts)
            .or(d.hosted_credits)
            .is_some_and(|accepts| accepts(Spend::Trace))
    })
}

fn trace_only(p: &Seen) -> i64 {
    if !p.suppressed && p.id.is_some_and(accepts) {
        p.counters.credit
    } else {
        0
    }
}

impl Seat<'_> {
    pub(super) fn corp_trace_accounts(&self) -> i64 {
        let v = self.view;
        let identity = if v.corp.active_identity.is_some_and(accepts) {
            v.corp.identity_counters.credit
        } else {
            0
        };
        identity
            + v.servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
                .filter(|c| c.rezzed)
                .map(trace_only)
                .sum::<i64>()
    }
    pub(super) fn trace_accounts(&self) -> i64 {
        self.rig().map(trace_only).sum()
    }

    /// Number of regular credits the Corp needs to win after exhausting
    /// both players' visible recurring accounts. A tie evades.
    pub(super) fn trace_boost_needed(&self, base: i64) -> i64 {
        (self.view.runner.credits + 1 - self.trace_floor(base)).max(0)
    }

    /// Real credits required to tie an unboosted trace, net of the
    /// Runner's link, both players' trace-only funds and on-trace income.
    pub(super) fn trace_floor(&self, base: i64) -> i64 {
        // Before-trace triggers have not paid out when the Corp is quoting an
        // operation. Once bidding starts, the gain is already in the bank.
        let income: i64 = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .flat_map(|id| trace7_rules::cards::effects(id, trace7_rules::Event::BeforeTrace))
            .filter_map(|e| {
                if let Effect::Gain(n) = e {
                    Some(i64::from(n))
                } else {
                    None
                }
            })
            .sum();
        base + self.corp_trace_accounts() - self.view.runner.link - income - self.trace_accounts()
    }

    fn can_access_after_bid(&self, borrowed: i64, bid: i64, within_budget: bool) -> bool {
        let Some(run) = &self.view.run else {
            return within_budget;
        };
        if run.no_access || run.no_steal {
            return false;
        }
        let purse = run.credits;
        let cash = self.view.runner.credits + purse - bid + borrowed.min((bid - purse).max(0));
        let Some(site) = self.view.servers.iter().find(|s| s.id == run.server) else {
            return false;
        };
        if !within_budget {
            return !run.no_spend && self.winning_trace_access(site, cash);
        }
        let Some(list) = self.opponent else {
            return true;
        };
        if matches!(run.server.as_str(), "hq" | "rd" | "archives") {
            return true;
        }
        if self.prefer_removal_to_trace(site, cash) {
            return false;
        }
        let fees = self.steal_taxes(site);
        let mut priced = false;
        for slot in site.root.iter().filter(|p| !p.rezzed) {
            let seen = slot
                .id
                .or(slot.seen_id)
                .or_else(|| self.memory.knowledge.known_root(&slot.uid));
            for &id in list.keys() {
                if id.card().kind != Kind::Agenda
                    || seen.is_some_and(|p| p != id)
                    || seen.is_none() && self.memory.knowledge.possible(Some(list), id.name()) == 0
                {
                    continue;
                }
                let Some(d) = definition(id) else {
                    continue;
                };
                priced = true;
                if cash
                    >= fees.pool
                        + slot.counters.advancement * fees.advancement
                        + i64::from(d.steal_fee)
                    && self.clicks >= fees.clicks + i64::from(d.steal_clicks)
                    && self.hand.len() as i64 >= fees.grip + i64::from(d.steal_net)
                {
                    return true;
                }
            }
        }
        !priced
    }

    pub(super) fn trace_price(&self, t: &Trace) -> i64 {
        if t.empty_stake {
            return 0;
        }
        let v = self.view;
        let corp = self.corp();
        let max = v.offers.iter().filter_map(|o| o.amount).max().unwrap_or(0);
        let purse = v.run.as_ref().map_or(0, |r| r.credits);
        let shared = v
            .run
            .as_ref()
            .and_then(|run| v.servers.iter().find(|s| s.id == run.server))
            .map_or(0, |site| self.runner_accounts(site).ordinary);
        let restricted = self.trace_accounts();
        let corp_pool = self.corp_trace_accounts();
        let stake = match self.level {
            APPRENTICE => 2,
            ARCHITECT => 8,
            _ => 5,
        };
        if corp {
            let resistance = t.link
                + t.runner
                    .unwrap_or(v.runner.credits + purse + shared + restricted);
            let need = (resistance + 1 - t.base).max(0);
            // No stake ceiling is useful when a successful trace wins now.
            if need <= max && self.lethal_trace_hit() {
                return need;
            }
            if v.focus
                .as_ref()
                .and_then(rules)
                .is_some_and(|d| d.trace.is_some_and(|trace| trace.tags_per_point()))
                && let Some(bid) = self.trace_scoring_bid(
                    self.credits,
                    self.clicks,
                    t.base - resistance,
                    corp_pool,
                    max,
                )
            {
                return bid;
            }
            let mut bid = if need <= max.min(corp_pool + stake) {
                need
            } else if t.runner.is_none() {
                max.min(corp_pool)
            } else {
                0
            };
            if let Some(threshold) = t.repeat_at {
                let extra = threshold - t.base;
                if extra <= max && extra <= corp_pool + 2 * stake {
                    bid = bid.max(extra);
                }
            }
            return bid;
        }
        let boost = t.corp.unwrap_or(v.corp.credits + corp_pool);
        let refund = |n: i64| {
            if t.runner_first {
                v.corp
                    .scored
                    .iter()
                    .filter(|p| !p.suppressed)
                    .filter_map(rules)
                    .flat_map(|d| d.modifiers)
                    .filter_map(|m| match *m {
                        Modifier::IncomePerTraceCredits(step) if step > 0 => {
                            Some(n / i64::from(step))
                        }
                        _ => None,
                    })
                    .sum::<i64>()
            } else {
                0
            }
        };
        let Some(bid) = v
            .offers
            .iter()
            .filter_map(|o| o.amount)
            .filter(|&n| t.link + n >= t.base + boost + refund(n))
            .min()
        else {
            return 0;
        };
        if self.lethal_trace_hit() {
            return bid;
        }
        // A trace-only credit cannot pay to clear a tag. Compare just the
        // pool cost against the public price of removal plus one click.
        let stake = if t.single_tag {
            if (v.active.is_corp() || v.runner.clicks == 0)
                && self.tag_damage_at(v.runner.tags + 1, true) > v.runner.hand_size as i64
            {
                max
            } else {
                v.runner.basic_remove_tag_cost() + 1
            }
        } else {
            stake
        };
        let within_budget = bid <= stake + restricted + shared + purse;
        let contest = if t.restrict_access {
            self.can_access_after_bid(restricted, bid, within_budget)
        } else {
            within_budget
        };
        if contest { bid } else { 0 }
    }
}

#[cfg(test)]
mod tests;
