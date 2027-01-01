//! Compare a trace and a scoring follow-up against the same click and
//! credit budget. Recurring trace credits cannot place advancements.
use super::*;
use trace7_rules::cards::{orders::Budget, tag_amount};

impl Seat<'_> {
    /// Only the tagged advancement and agenda recovery quotes use this
    /// projected budget. Both originate in HQ without waived costs.
    pub(super) fn tag_budget(&self, credits: i64, physical: i64) -> Budget {
        Budget {
            credits: credits.clamp(0, i64::from(i16::MAX)) as i16,
            removable_tags: tag_amount(card_tags(physical)),
            effective_tags: tag_amount(card_tags(self.view.runner.effective_tags_with(physical))),
            ..Default::default()
        }
    }

    pub(crate) fn trace_scoring_bid(
        &self,
        cash: i64,
        clicks: i64,
        margin: i64,
        recurring: i64,
        max: i64,
    ) -> Option<i64> {
        self.trace_score(cash, clicks, margin, recurring, max)
            .map(|(_, bid)| bid)
    }

    fn trace_score(
        &self,
        cash: i64,
        clicks: i64,
        margin: i64,
        recurring: i64,
        max: i64,
    ) -> Option<(i64, i64)> {
        if self.level != ARCHITECT {
            return None;
        }
        let placement = self.hand.iter().find_map(|p| rules(p)?.tag_placement())?;
        let runner = &self.view.runner;
        let installed = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .find(agenda);
        if clicks < if installed.is_some() { 1 } else { 2 } {
            return None;
        }
        let goal = self.view.corp.goal - self.view.corp.points;
        let mut best = None;
        for p in installed.into_iter().chain(
            self.hand
                .iter()
                .filter(|p| installed.is_none() && agenda(*p)),
        ) {
            if p.cannot_score
                || installed.is_none() && self.blocks_same_turn_score(p)
                || left(p) <= 0
            {
                continue;
            }
            let face = printed(p)?;
            let points = i64::from(face.points.unwrap_or_default());
            let bonus = BonusPoints::new(self.view, p);
            for extra in 0..=bonus.map_or(0, |b| b.needed) {
                let bonus_floor = bonus
                    .filter(|_| extra > 0)
                    .map_or(0, |b| b.base + b.each * extra - p.counters.advancement);
                let tokens = left(p).max(bonus_floor);
                let full = ((tokens - runner.effective_tags()).max(1) - margin).max(0);
                // With a tag-dependent requirement the same trace can
                // both reduce the score price and fund a larger placement.
                let first = if p.variable_requirement.is_some() {
                    (1 - margin).max(0)
                } else {
                    full
                };
                let Some(bid) = (first..=full.min(max)).find(|&bid| {
                    let funds = cash - (bid - recurring).max(0);
                    let physical = runner.tags + margin + bid;
                    let budget = self.tag_budget(funds, physical);
                    let Some(total) =
                        self.projected_requirement(p, self.stats_after_tags(physical))
                    else {
                        return false;
                    };
                    let need = (total - p.counters.advancement).max(bonus_floor).max(0);
                    if need == 0 {
                        return true;
                    }
                    i16::try_from(need)
                        .ok()
                        .and_then(|x| placement.quote_for(budget, x))
                        .is_some_and(|quote| {
                            i64::from(quote.tag_payment().credits) <= funds
                                && placement_count(&quote.then, installed.is_some())
                                    .is_some_and(|n| n >= need)
                        })
                }) else {
                    break;
                };
                let score = ((points + extra).min(goal), -bid);
                best = Some(best.map_or(score, |b| score.max(b)));
            }
        }
        best.map(|(points, neg)| (points, -neg))
    }

    pub(in crate::corp) fn trace_for_points(&self) -> Option<crate::corp::plans::Award> {
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if a.kind != OfferKind::Play || !legal(a) {
                return None;
            }
            let d = rules(a)?;
            if !d.trace?.tags_per_point() {
                return None;
            }
            let bank = self.credits - cost(a);
            let clicks = self.clicks - a.click_cost.max(1);
            let recurring = self.corp_trace_accounts();
            let r = &self.view.runner;
            let margin = i64::from(d.trace?.base) - r.link - r.credits - self.trace_accounts();
            self.trace_score(bank, clicks, margin, recurring, bank + recurring)
                .map(|(points, _)| {
                    crate::corp::plans::Award::score(i, points, near_win(&self.view.corp, points))
                })
        })
    }

    /// Include both sides of a transfer, using the tag count at the
    /// moment the operation becomes legal. Never count hosted money.
    fn tagged_debit(&self, d: &Definition, added: i64, fee: i64) -> Option<i64> {
        let r = &self.view.runner;
        if !d.requires_tagged() || !r.tagged_with(r.tags + added) {
            return None;
        }
        let tags = r.effective_tags_with(r.tags + added);
        let (loss, gain) = crate::income::debit(d)?.quote(r.credits, tags);
        Some(loss + gain - fee)
    }

    pub(super) fn tagged_follow_up(&self, target: &Seen, credits: i64, clicks: i64) -> i64 {
        let tags = rules(target)
            .and_then(|d| d.score_turn_tags())
            .unwrap_or_default();
        if clicks < 1 || self.view.runner.credits == 0 || tags == 0 {
            return 0;
        }
        self.hand
            .iter()
            .filter_map(|p| {
                let fee = i64::from(printed(p)?.cost.unwrap_or_default());
                if fee > credits || play_clicks(p.id?) > clicks {
                    return None;
                }
                self.tagged_debit(rules(p)?, i64::from(tags), fee)
            })
            .max()
            .unwrap_or_default()
            .max(0)
    }

    pub(in crate::corp) fn use_tags_before_expiry(&self) -> Option<(usize, i64)> {
        if self.view.runner.credits <= 0 {
            return None;
        }
        if !self.view.runner.tagged() {
            return self.stored_tags().find_map(|(first, _, count)| {
                self.hand
                    .iter()
                    .filter_map(|p| p.id)
                    .filter_map(|id| {
                        let fee = i64::from(id.card().cost.unwrap_or_default());
                        if play_clicks(id) > self.clicks || fee > self.credits {
                            return None;
                        }
                        self.tagged_debit(definition(id)?, count, fee)
                            .filter(|&net| net > 3)
                    })
                    .max()
                    .map(|net| (first, net))
            });
        }
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.kind != OfferKind::Play || !legal(a) {
                    return None;
                }
                let net = self.tagged_debit(rules(a)?, 0, cost(a))?;
                (net > 0).then_some((i, net))
            })
            .max_by_key(|(_, net)| *net)
    }
}
