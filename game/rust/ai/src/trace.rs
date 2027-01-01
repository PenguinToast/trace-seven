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

/// A tie evades, but does not waive the steal fee. In a first bid
/// the Corp only has to beat a Runner who can also pay at access.
pub(crate) fn lock_bid(resistance: i64, base: i64, fee: i64) -> i64 {
    (resistance + 1 - fee - base).max(0)
}

impl Seat<'_> {
    pub(crate) fn lock_fee(&self, site: &Server, target: &Seen) -> i64 {
        self.steal_taxes(site)
            .steal_cost(
                target.counters.advancement,
                rules(target).filter(|_| !target.suppressed),
            )
            .credits
    }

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
                .flat_map(|s| s.root_contents().chain(&s.ice))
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
            .runner_texts()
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
        if let Some(improves) = self.additional_trace_access(site, bid) {
            return within_budget && improves;
        }
        if matches!(run.server.as_str(), "hq" | "rd" | "archives") {
            return within_budget;
        }
        if !within_budget && run.no_spend
            || within_budget && self.prefer_removal_to_trace(site, cash)
        {
            return false;
        }
        // A disclosed prize is decisive even without a registered deck.
        // Never replace it with a cheaper hypothesis for another slot.
        let known = |slot: &Seen| {
            slot.print()
                .or_else(|| self.memory.knowledge.known_root(&slot.uid))
        };
        for slot in site.root_contents() {
            if let Some(id) = known(slot).filter(|p| p.card().kind == Kind::Agenda) {
                return self
                    .trace_steal_fee(site, slot, id, !within_budget)
                    .is_some_and(|fee| cash >= fee);
            }
        }
        if !within_budget {
            return false;
        }
        let Some(list) = self.opponent else {
            return true;
        };
        let mut priced = false;
        for slot in site
            .root_contents()
            .filter(|p| !p.rezzed && known(p).is_none())
        {
            for &id in list.keys() {
                if id.card().kind != Kind::Agenda
                    || self.memory.knowledge.possible(Some(list), id.name()) == 0
                {
                    continue;
                }
                priced = true;
                if self
                    .trace_steal_fee(site, slot, id, false)
                    .is_some_and(|fee| cash >= fee)
                {
                    return true;
                }
            }
        }
        !priced
    }

    pub(super) fn trace_limit(&self) -> i64 {
        match self.level {
            APPRENTICE => 2,
            ARCHITECT => 8,
            _ => 5,
        }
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
        let stake = self.trace_limit();
        if corp {
            let resistance = t.link
                + t.runner
                    .unwrap_or(v.runner.credits + purse + shared + restricted);
            let need = (resistance + 1 - t.base).max(0);
            if self.level == ARCHITECT
                && t.restrict_access
                && let Some(run) = &v.run
            {
                let site = self.server(&run.server);
                let deny_after =
                    |fee| lock_bid(resistance, t.base, if t.runner.is_none() { fee } else { 0 });
                if let Some(income) = self.trace_income_at_risk(site) {
                    // The source itself stays accessible either way. Bid only
                    // to exclude a funded removal of the other installation.
                    let deny = deny_after(income.removal);
                    let spent = (deny - corp_pool).max(0);
                    return if deny <= max
                        && spent < income.payout
                        && spent <= stake
                        && !self.spends_winning_score(self.credits - spent)
                    {
                        deny
                    } else {
                        0
                    };
                }
                if let Some((target, id)) = site
                    .root_contents()
                    .find_map(|p| Some((p, p.print().filter(|id| id.card().kind == Kind::Agenda)?)))
                {
                    let fee = self.trace_steal_fee(site, target, id, false);
                    if fee.is_none()
                        && site.root_contents().count() == 2
                        && site.id.starts_with("remote")
                    {
                        // The trace source itself remains accessible even
                        // when the Runner loses. No other prize is at risk.
                        return 0;
                    }
                    let deny = deny_after(fee.unwrap_or_else(|| self.lock_fee(site, target)));
                    // The last click closes the removal-and-return line.
                    // Earlier, avoid an expensive lock that leaves no score.
                    if deny <= max
                        && (deny <= corp_pool + stake
                            || v.runner.clicks == 0
                            || !self.spends_winning_score(self.credits - (deny - corp_pool).max(0)))
                    {
                        return deny;
                    }
                }
            }
            // No stake ceiling is useful when a successful trace wins now.
            if need <= max
                && (self.lethal_trace_hit(need)
                    || v.focus.as_ref().and_then(|p| p.id).is_some_and(|id| {
                        self.exchange_after_trace(
                            id,
                            self.clicks,
                            self.credits - (need - corp_pool).max(0),
                        )
                    }))
            {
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
            if t.single_tag
                && t.repeat_at.is_none()
                && self.spends_winning_score(self.credits - (bid - corp_pool).max(0))
            {
                // Keep any trace-only pressure when the Runner bids second.
                return if t.runner.is_none() {
                    bid.min(corp_pool)
                } else {
                    0
                };
            }
            return bid;
        }
        let boost = t.corp.unwrap_or(v.corp.credits + corp_pool);
        let refund = |n: i64| {
            if t.runner_first {
                v.corp
                    .scored
                    .iter()
                    .filter_map(|p| p.live_text())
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
        if self.lethal_trace_hit(0) {
            return bid;
        }
        // A trace-only credit cannot pay to clear a tag. Compare just the
        // pool cost against the public price of removal plus one click.
        let r = &v.runner;
        let lethal = t.single_tag
            && (v.active.is_corp()
                || self.clicks_before_tag_reply(r.tags + 1, r.credits) > r.clicks)
            && (self.tag_damage_at(r.tags + 1, true) > r.hand_size as i64
                || !self.fatal_tag_swap(r.tags) && self.fatal_tag_swap(r.tags + 1));
        let paid = (bid - restricted - shared - purse).max(0);
        // Compare the permanent funding lost on each side. Keep the
        // tactical override for lethal hits and the access/steal ledger.
        let within_budget = if paid == 0 || lethal {
            true
        } else if self.level == ARCHITECT && !t.restrict_access {
            let grip = r.hand_size as i64;
            let spend = 2. * self.spending_race(r.credits, paid, i64::from(t.single_tag))
                + self.cash_price(r.credits, paid)
                + self.funded_followup(r.credits, paid, grip, r.clicks);
            if t.single_tag {
                spend <= self.tag_price(r.credits, r.clicks, grip, 1)
            } else {
                paid <= stake && spend <= stake as f64
            }
        } else if t.single_tag {
            paid <= r.basic_remove_tag_cost() + 1
        } else {
            paid <= stake
        };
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
