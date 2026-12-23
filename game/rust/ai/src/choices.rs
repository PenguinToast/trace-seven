//! Settlement, access and paid choices. Never rely on the printed position
//! of an answer, or infer a hidden bid from the stored game.
use super::*;

impl Seat<'_> {
    pub(super) fn trash_payoff(&self) -> bool {
        let payoff = |id| {
            definition(id).is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::TrashPayoff)))
        };
        match self.own {
            Some(list) => list.iter().any(|(&id, &n)| n > 0 && payoff(id)),
            None => self
                .hand
                .iter()
                .chain(&self.view.rig)
                .filter_map(|p| p.id)
                .any(payoff),
        }
    }

    // paidTrash in the reference policy, in twentieths. A leave has value
    // 0.7. Apply the same offset to both answers to keep them comparable
    // with special, non-credit access options.
    fn paid_trash(&self, a: &Offer, accessed: &Seen) -> i64 {
        let site = self.view.focus.as_ref().is_some_and(|focus| {
            self.view
                .servers
                .iter()
                .any(|s| s.root.iter().any(|p| p.uid == focus.uid))
        });
        let fee = a
            .trash_pool_cost
            .unwrap_or_else(|| (cost(a) - self.view.run.as_ref().map_or(0, |r| r.credits)).max(0));
        self.trash_score(self.trash_value(accessed, site), fee, self.credits)
    }

    pub(super) fn trash_value(&self, accessed: &Seen, site: bool) -> i64 {
        let hints = rules(accessed).map_or(&[][..], |d| d.ai);
        if site && hints.iter().any(|h| matches!(h, Hint::AccessOnly)) {
            0
        } else if hints.iter().any(|h| matches!(h, Hint::TrashPriority)) {
            if printed(accessed).is_some_and(|c| c.kind == Kind::Upgrade) {
                140
            } else {
                160
            }
        } else if hints.iter().any(|h| matches!(h, Hint::UtilityAsset))
            || rules(accessed).is_some_and(income)
        {
            114
        } else {
            60
        }
    }

    pub(super) fn trash_score(&self, value: i64, fee: i64, cash: i64) -> i64 {
        let reserve = if self.opponent.is_some() {
            (fee - (cash - 6).max(0)).max(0)
        } else {
            0
        };
        let payoff = self.trash_payoff();
        61 + value + 60 * i64::from(payoff) + 60 * i64::from(fee == 0)
            - 20 * i64::from(cash < fee + 3)
            - fee * if payoff { 15 } else { 21 }
            - 25 * reserve
    }

    fn contest(&self, a: &Offer) -> Option<i64> {
        let bid = a.amount?;
        if let Some(trace) = &self.view.trace {
            let base = trace.base;
            let link = trace.link;
            let needed = if self.corp() {
                // The Corp must exceed link. On the first bid, guarantee
                // success against the visible bank if the stake warrants it.
                let bank =
                    self.view.runner.credits + self.view.run.as_ref().map_or(0, |r| r.credits);
                let defense = trace.runner.unwrap_or(bank);
                link + defense + 1 - base
            } else {
                let attack = trace.corp.unwrap_or(self.view.corp.credits);
                base + attack - link
            }
            .max(0);
            // If all bids lose, keep the bank. A tie evades the trace.
            let stake = if self.level == APPRENTICE {
                2
            } else if self.level == ARCHITECT {
                8
            } else {
                5
            };
            return Some(if bid == needed && bid <= stake {
                120
            } else {
                60 - bid
            });
        }
        if self.view.psi.is_some() {
            // Practice resolves the full bid matrix before per-option ranking.
            // Scripted play and hints prefer the least expensive legal bid.
            return Some(100 - bid);
        }
        let suggested = self.view.suggested_funding?;
        Some(100 - (bid - suggested).abs())
    }

    fn access(&self, a: &Offer) -> i64 {
        let accessed = self.view.accessing.as_ref();
        match a.access.unwrap_or("") {
            "steal" if self.lethal_steal(a) => -50,
            "steal" => 400,
            "leave" => 75,
            "trash" => {
                if !a.access_source
                    && let Some(card) = accessed
                {
                    return self.paid_trash(a, card);
                }
                let price = cost(a);
                let threat = accessed.and_then(rules).is_some_and(income)
                    || accessed
                        .and_then(printed)
                        .is_some_and(|c| c.kind == Kind::Upgrade);
                if a.access_source && !threat {
                    return 46;
                }
                if !threat && price >= self.credits && price > 0 {
                    return 45;
                }
                if threat { 118 - price } else { 95 - price * 4 }
            }
            _ => 0,
        }
    }

    pub(super) fn choice(&self, a: &Offer) -> Option<i64> {
        if a.access.is_some() {
            return Some(self.access(a));
        }
        if !matches!(a.kind, "choice" | "select" | "discard") {
            return None;
        }
        if let Some(toll) = a.toll {
            return Some(self.toll(a, toll));
        }
        if let Some(bid) = self.contest(a) {
            return Some(bid);
        }
        if let Some(score) = self.psi_follow_up(a) {
            return Some(score);
        }
        let purpose = a.pick_purpose.unwrap_or_default();
        let mode = a.mode.as_deref().unwrap_or_default();
        if self.corp()
            && !mode.is_empty()
            && let Some(focus) = &self.view.focus
            && let Some(d) = rules(focus)
            && d.ai
                .iter()
                .any(|h| matches!(h,Hint::DamagePerTag {mode:id,..} if mode==*id))
        {
            let hit = self.strike(focus, d, self.view.runner.tags);
            return Some(
                if hit.damage > self.view.runner.hand_size as i64 || hit.damage >= 3 {
                    133
                } else {
                    0
                },
            );
        }
        if self.corp() {
            if let Some(score) = self.corp_prompt(a) {
                return Some(score);
            }
        } else if let Some(score) = self.runner_prompt(a) {
            return Some(score);
        }
        if a.sub_index.is_some() {
            let danger = self.threat(&a.row);
            return Some(if danger > 0 { 102 + danger } else { 0 });
        }
        if purpose == "jackOut" && a.answer == Some(true) && self.escape_hit() {
            return Some(225);
        }
        if purpose == "preventDamage" {
            let amount = a
                .amount
                .unwrap_or_else(|| i64::from(a.answer == Some(true)));
            return Some(100 + amount);
        }
        if purpose == "discard" || a.kind == "discard" {
            return Some(if self.corp() {
                self.discard_from_hq(a)
            } else {
                self.discard_from_grip(a)
            });
        }
        if purpose == "run" && mode != "decline" && !mode.is_empty() {
            return Some(self.run(mode, 0));
        }
        if a.answer == Some(true) && matches!(purpose, "removeTags" | "preventTags") {
            return Some(124);
        }
        if a.answer == Some(false) || matches!(mode, "decline" | "done") {
            return Some(96);
        }
        if matches!(purpose, "advance" | "access") && agenda(a) {
            return Some(128);
        }
        if purpose == "install" && self.corp() && agenda(a) {
            return Some(117);
        }
        if matches!(purpose, "recover" | "install" | "search") && rules(a).is_some_and(income) {
            return Some(110);
        }
        if mode == "gain" || mode == "pay" {
            return Some(94);
        }
        if mode == "draw" && self.hand.len() < 3 {
            return Some(95);
        }
        Some(30)
    }
}
