//! Conditional funding at an action deadline. Only unrestricted receipts
//! enter the bank. A longer window starts from the same observed inventory.
use crate::*;
use trace7_rules::cards::{Cost, Event, RunnerEffect, effects};

/// Turn income and the ordered net returns from spending spare clicks.
/// Independent of which site the Runner is considering.
pub(crate) struct Income {
    base: i64,
    rate: i64,
    payouts: Vec<i64>,
}

impl Income {
    fn available(&self, spare: i64) -> i64 {
        let n = (spare.max(0) as usize).min(self.payouts.len());
        self.base + spare * self.rate + if n == 0 { 0 } else { self.payouts[n - 1] }
    }
}

impl Seat<'_> {
    /// Ordinary future action budget after visible start-of-turn costs.
    pub(crate) fn runner_turn_clicks(&self) -> i64 {
        let lost = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(Visible::print)
            .flat_map(|id| effects(id, Event::TurnStarted))
            .filter(|e| matches!(e, Effect::LoseClick))
            .count();
        (4 - lost as i64).max(0)
    }

    fn contest_income(&self, purged: bool, periods: usize) -> Income {
        let mut bank = 0;
        let mut payouts = Vec::new();
        let rate = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id.map(crate::income::repeatable_rate))
            .max()
            .unwrap_or(1);
        for p in self.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id else { continue };
            let Some(d) = definition(id) else { continue };
            let mut viruses = if purged { 0 } else { p.counters.virus };
            let mut hosted = p.counters.credit;
            for _ in 0..periods {
                bank += crate::income::rig_income(
                    id,
                    self.view.runner.link,
                    self.view.runner.max_memory - self.view.runner.memory,
                );
                for effect in effects(id, Event::TurnStarted) {
                    match effect {
                        Effect::Take(n) => {
                            let paid = hosted.min(i64::from(n));
                            bank += paid;
                            hosted -= paid;
                        }
                        Effect::AddVirus(n) => viruses += i64::from(n),
                        _ => (),
                    }
                }
            }
            // Do not withdraw the same balance twice through two
            // different modes or a start-of-turn trigger.
            if let [a] = d.abilities
                && matches!(a.cost, Cost::Click(1))
                && a.extra.is_none()
                && !a.once
                && let [Effect::Take(amount)] = a.effects()
                && i64::from(*amount) > rate
                && !d.triggers.iter().any(|t| t.on == Event::TurnStarted)
            {
                let mut left = p.counters.credit;
                for _ in 0..16 {
                    if left <= rate {
                        break;
                    }
                    let drawn = left.min(i64::from(*amount));
                    payouts.push(drawn - rate);
                    left -= drawn;
                }
            }
            if p.counters.power > 0
                && let Some((cost, gain)) = runner::dedicated_power(d)
            {
                bank += (p.counters.power / cost) * gain;
            }
            if viruses > 0 {
                let gain = d
                    .abilities
                    .iter()
                    .filter_map(|ability| match ability.effects() {
                        [Effect::Runner(RunnerEffect::CashInVirus(amount))] => {
                            Some(viruses * i64::from(*amount))
                        }
                        _ => None,
                    })
                    .max();
                if let Some(gain) = gain.filter(|&n| n > rate) {
                    payouts.push(gain - rate);
                }
            }
        }
        payouts.sort_unstable_by(|a, b| b.cmp(a));
        for i in 1..payouts.len() {
            payouts[i] += payouts[i - 1];
        }
        Income {
            base: bank,
            rate,
            payouts,
        }
    }

    /// The ordinary quote from the Corp's side includes the intervening
    /// Runner turn start. During a Runner turn it has already resolved.
    pub(crate) fn contest_bank(&self, spare: i64) -> i64 {
        self.contest_funds(spare, false)
    }

    pub(crate) fn contest_funds(&self, spare: i64, purged: bool) -> i64 {
        let starts = usize::from(self.view.active.is_corp());
        let cash = self.view.runner.credits;
        if purged {
            return cash + self.contest_income(true, starts).available(spare);
        }
        cash + self.runner_receipts(starts).available(spare)
    }

    fn runner_receipts(&self, starts: usize) -> &Income {
        let starts = starts.min(3);
        let quote = if starts == usize::from(self.view.active.is_corp()) {
            &self.estimates.income
        } else {
            &self.estimates.later_income.get_or_init(Box::default)[starts]
        };
        quote.get_or_init(|| self.contest_income(false, starts))
    }

    pub(crate) fn runner_window_at(&self, cash: i64, clicks: i64, refreshes: usize) -> Window<'_> {
        Window {
            cash,
            clicks,
            operations: &[],
            receipts: Some(self.runner_receipts(refreshes)),
        }
    }

    pub(crate) fn corp_window_at(&self, cash: i64, clicks: i64, refreshes: usize) -> Window<'_> {
        let earned = if refreshes == 0 {
            0
        } else {
            self.estimates
                .corp_receipts
                .get_or_init(|| self.corp_receipts())[refreshes.min(3)]
        };
        Window {
            cash: cash + earned,
            clicks,
            operations: &[],
            receipts: None,
        }
    }

    /// A future reply may spend one known, profitable operation.
    /// Do not use this on a Corp line that has already played from HQ.
    pub(crate) fn corp_reply_at(&self, cash: i64, clicks: i64, refreshes: usize) -> Window<'_> {
        let mut budget = self.corp_window_at(cash, clicks, refreshes);
        if clicks > 0 {
            budget.operations = self
                .estimates
                .transactions
                .get_or_init(|| self.corp_transactions());
        }
        budget
    }

    fn corp_transactions(&self) -> Vec<Transaction> {
        let mut operations = Vec::new();
        for card in self
            .hand
            .iter()
            .filter(|_| self.corp())
            .filter_map(Visible::print)
            .chain(self.memory.knowledge.known_hq().filter(|_| !self.corp()))
        {
            let Some(d) = definition(card) else { continue };
            if card.card().kind != Kind::Operation
                || d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || card.card().has_subtype("terminal")
            {
                continue;
            }
            let t = d.play_economy();
            let fee = i64::from(card.card().cost.unwrap_or(0));
            let time = i64::from(trace7_rules::printed_play_clicks(card));
            if t.direct() && t.credits - fee > time && time <= 3 {
                operations.push(Transaction {
                    time,
                    fee,
                    gain: t.credits,
                });
            }
        }
        operations
    }

    /// Project active sources only. The first turn uses the live quote
    /// including optional triggers. Carry automatic payouts forward,
    /// reducing the remaining hosted balance before the next turn.
    fn corp_receipts(&self) -> [i64; 4] {
        let mut earned = [0; 4];
        earned[1] = self.start_income();
        for root in self.view.servers.iter().flat_map(|s| &s.root) {
            for card in std::iter::once(root)
                .chain(&root.hosted)
                .filter(|p| p.rezzed && !p.suppressed)
            {
                let Some(d) = rules(card) else { continue };
                let mut held = card.counters.credit;
                for (turn, value) in earned.iter_mut().enumerate().skip(1) {
                    let paid = self.next_payment(d, held);
                    if turn > 1 {
                        *value += paid;
                    }
                    held = (held - paid).max(0);
                }
            }
        }
        earned[2] += earned[1];
        earned[3] += earned[2];
        earned
    }
}

pub(crate) struct Transaction {
    time: i64,
    fee: i64,
    gain: i64,
}

/// The total actions left across the window. A draw and an income click
/// compete for the same slot. Commit setup, passage and theft first.
#[derive(Clone, Copy)]
pub(crate) struct Window<'a> {
    cash: i64,
    clicks: i64,
    receipts: Option<&'a Income>,
    operations: &'a [Transaction],
}

impl Window<'_> {
    pub(crate) fn bank(&self, spare: i64) -> i64 {
        let n = spare.clamp(0, self.clicks.max(0));
        let ordinary = self.cash + self.receipts.map_or(n, |p| p.available(n));
        self.operations.iter().fold(ordinary, |best, op| {
            let cash = ordinary - op.time;
            if n >= op.time && cash >= op.fee {
                best.max(cash - op.fee + op.gain)
            } else {
                best
            }
        })
    }

    pub(crate) fn draw_limit(&self, cost: i64, committed_clicks: i64) -> Option<usize> {
        let free = self.clicks - committed_clicks;
        if free < 0 || self.bank(free) < cost {
            return None;
        }
        let (mut low, mut high) = (0, free);
        while low < high {
            let mid = (low + high) / 2;
            if self.bank(mid) >= cost {
                high = mid
            } else {
                low = mid + 1
            }
        }
        Some((free - low) as usize)
    }
}

/// A hidden hand and future draws are a single sample without replacement.
/// An expensive out can have a shorter payable prefix than a cheap one.
pub(crate) struct Chances {
    pool: usize,
    expires: Vec<usize>,
}

impl Chances {
    pub(crate) fn new(pool: usize) -> Self {
        Self {
            pool,
            expires: Vec::new(),
        }
    }

    /// Add each physical copy only once, at its latest affordable draw.
    pub(crate) fn add(&mut self, copies: usize, last: usize) {
        let last = last.min(self.pool);
        if last == 0 || copies == 0 {
            return;
        }
        if self.expires.len() < last {
            self.expires.resize(last, 0);
        }
        self.expires[last - 1] += copies;
    }

    pub(crate) fn hit(&self) -> f64 {
        let mut active = self.expires.iter().sum::<usize>();
        if active > self.pool {
            return 0.;
        }
        let mut miss = 1.;
        for (seen, expired) in self.expires.iter().enumerate() {
            let left = self.pool - seen;
            // Conditional on every earlier draw missing, all copies
            // still payable here remain in the smaller sample.
            if active >= left {
                return 1.;
            }
            miss *= (left - active) as f64 / left as f64;
            active -= expired;
        }
        1. - miss
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_can_make_a_late_expensive_answer_unaffordable() {
        // Four actions before contact. One pays for installation.
        // The first income action yields two, later ones yield one.
        let income = Income {
            base: 0,
            rate: 1,
            payouts: vec![1],
        };
        let window = Window {
            cash: 1,
            clicks: 4,
            operations: &[],
            receipts: Some(&income),
        };
        let mut answers = Chances::new(4);
        assert_eq!(window.draw_limit(6, 1), None);
        answers.add(1, window.draw_limit(4, 1).unwrap());
        answers.add(1, window.draw_limit(1, 1).unwrap());
        // One expensive copy is playable on the first draw. One cheap
        // copy is playable on any of three draws. The two misses place
        // the cheap copy last and the expensive copy second or third.
        assert!((answers.hit() - 5. / 6.).abs() < 1e-12);
    }
}
