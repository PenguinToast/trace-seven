//! Compare a trace and a scoring follow-up against the same click and
//! credit budget. Recurring trace credits cannot place advancements.
use super::*;

impl Seat<'_> {
    pub(crate) fn trace_scoring_bid(
        &self,
        cash: i64,
        clicks: i64,
        margin: i64,
        recurring: i64,
        max: i64,
    ) -> Option<i64> {
        if self.level != ARCHITECT || !self.hand.iter().any(|p| rules(p).is_some_and(amount)) {
            return None;
        }
        let installed = self.view.servers.iter().flat_map(|s| &s.root).find(agenda);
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
            let each = rules(p)
                .and_then(|d| d.scoring)
                .and_then(|s| s.overadvance)
                .map(i64::from)
                .unwrap_or_default();
            let bonus = if each == 0 { 0 } else { (goal - points).max(0) };
            for extra in 0..=bonus {
                let tokens = if extra == 0 {
                    left(p)
                } else {
                    left(p).max(
                        i64::from(face.advancement.unwrap_or_default()) + each * extra
                            - p.counters.advancement,
                    )
                };
                let bid = ((tokens - self.view.runner.tags).max(1) - margin).max(0);
                if bid > max || cash - (bid - recurring).max(0) < tokens {
                    break;
                }
                let score = ((points + extra).min(goal), -bid);
                best = Some(best.map_or(score, |b| score.max(b)));
            }
        }
        best.map(|(_, neg)| -neg)
    }

    pub(in crate::corp) fn trace_for_points(&self) -> Option<usize> {
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if a.kind != "play" || !legal(a) {
                return None;
            }
            let d = rules(a)?;
            if !d.ai.iter().any(|h| matches!(h, Hint::TraceMarginTags)) {
                return None;
            }
            let bank = self.credits - cost(a);
            let clicks = self.clicks - a.click_cost.max(1);
            let recurring = self.corp_trace_accounts();
            let r = &self.view.runner;
            let margin = i64::from(d.trace?.base) - r.link - r.credits - self.trace_accounts();
            self.trace_scoring_bid(bank, clicks, margin, recurring, bank + recurring)
                .map(|_| i)
        })
    }

    pub(super) fn tagged_follow_up(&self, target: &Seen, credits: i64, clicks: i64) -> i64 {
        if clicks < 1
            || self.view.runner.credits == 0
            || !rules(target).is_some_and(|d| {
                d.ai.iter()
                    .any(|h| matches!(h, Hint::TemporaryScoreTags(1..)))
            })
        {
            return 0;
        }
        self.hand
            .iter()
            .filter_map(|p| {
                let price = i64::from(printed(p)?.cost.unwrap_or(0));
                (rules(p)?
                    .ai
                    .iter()
                    .any(|h| matches!(h, Hint::DrainTaggedCredits))
                    && price <= credits)
                    .then_some((self.view.runner.credits - price).max(0))
            })
            .max()
            .unwrap_or_default()
    }

    pub(in crate::corp) fn use_tags_before_expiry(&self) -> Option<usize> {
        if self.view.runner.tags == 0 || self.view.runner.credits <= 0 {
            return None;
        }
        self.view.offers.iter().position(|a| {
            a.kind == "play"
                && legal(a)
                && cost(a) < self.view.runner.credits
                && rules(a)
                    .is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::DrainTaggedCredits)))
        })
    }
}
