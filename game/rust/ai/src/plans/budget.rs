//! Carry one bank through ordered actions. Only unrestricted receipts
//! survive the step. The tactic settles eligible run/ability credits
//! before quoting the residual payment to the bank.
use super::window::{TRACKED, Window};
use crate::Seat;

/// Resources committed to a tactic. Run-only balances are settled
/// against the eligible charge before carrying a net spend forward.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Spend {
    pub credits: i64,
    pub clicks: i64,
    pub cards: i64,
}

impl Spend {
    pub(crate) fn covers(self, other: Self) -> bool {
        self.credits >= other.credits && self.clicks >= other.clicks && self.cards >= other.cards
    }

    /// Hold enough for either outcome of one unknown access.
    pub(crate) fn either(self, other: Self) -> Self {
        Self {
            credits: self.credits.max(other.credits),
            clicks: self.clicks.max(other.clicks),
            cards: self.cards.max(other.cards),
        }
    }

    pub(crate) fn purchases(self, cost: Self, limit: i64) -> i64 {
        [
            (self.credits, cost.credits),
            (self.clicks, cost.clicks),
            (self.cards, cost.cards),
        ]
        .into_iter()
        .filter(|(_, q)| *q > 0)
        .fold(limit, |n, (held, q)| n.min(held.max(0) / q))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Budget {
    pub(crate) turn: usize,
    pub(crate) clicks: i64,
    pub(crate) cash: i64,
    earned: i64,
    taken: u64,
    stock: [u16; TRACKED],
    rested: u8,
}

impl Budget {
    pub(crate) fn new(cash: i64, clicks: i64) -> Self {
        Self {
            turn: 0,
            clicks,
            cash,
            earned: 0,
            taken: 0,
            stock: [0; TRACKED],
            rested: 0,
        }
    }

    /// Index into the finite sequence of wage premiums.
    pub(crate) fn wages_taken(self) -> i64 {
        self.earned
    }

    /// In a paid-ability window only current cash is available. Never
    /// insert a basic action between committing a run and its payments.
    pub(crate) fn pay(self, clicks: i64, cost: i64) -> Option<Self> {
        if clicks < 0 || cost < 0 || self.clicks < clicks || self.cash < cost {
            return None;
        }
        Some(Self {
            clicks: self.clicks - clicks,
            cash: self.cash - cost,
            ..self
        })
    }

    pub(crate) fn gain(self, credits: i64) -> Self {
        debug_assert!(credits >= 0);
        Self {
            cash: self.cash + credits,
            ..self
        }
    }

    /// The caller numbers physical copies or mutually exclusive uses
    /// once when preparing quotes. The mark survives a turn boundary.
    pub(crate) fn used(self, slot: usize) -> bool {
        slot >= 64 || self.taken & (1 << slot) != 0
    }

    pub(crate) fn once(self, slot: usize) -> Option<Self> {
        if self.used(slot) {
            return None;
        }
        Some(Self {
            taken: self.taken | (1 << slot),
            ..self
        })
    }
}

/// Fixed visible income sources. Buying or removing a source needs an
/// explicit projected inventory. Held transactions are discrete steps:
/// changing the balance cannot reactivate a spent operation or event.
pub(crate) struct Timeline<'a> {
    windows: [Window<'a>; 4],
    start: Budget,
    refresh: i64,
}

impl Seat<'_> {
    pub(crate) fn runner_timeline(&self, cash: i64, clicks: i64) -> Timeline<'_> {
        let refresh = self.runner_turn_clicks();
        let windows =
            std::array::from_fn(|t| self.runner_window_at(cash, clicks + t as i64 * refresh, t));
        let mut start = Budget::new(windows[0].bank(0), clicks);
        for (i, account) in windows[0].accounts().iter().enumerate() {
            start.stock[i] = account.stock;
            start.rested |= u8::from(account.used) << i;
        }
        Timeline {
            start,
            windows,
            refresh,
        }
    }

    pub(crate) fn corp_timeline(&self, cash: i64, clicks: i64) -> Timeline<'_> {
        let refresh = 3;
        let wages = self.live_withdrawals();
        let windows = std::array::from_fn(|t| {
            self.corp_window_at(cash, clicks + t as i64 * refresh, t)
                .with_receipts(wages)
        });
        Timeline {
            start: Budget::new(cash, clicks),
            windows,
            refresh,
        }
    }
}

impl Timeline<'_> {
    pub(crate) fn start(&self) -> Budget {
        self.start
    }

    /// Finite payouts are sorted by marginal yield. Resume the
    /// sequence at the number of income actions already taken.
    pub(crate) fn earn(&self, b: Budget, clicks: i64) -> Option<Budget> {
        let mut paid = b.pay(clicks, 0)?;
        let quote = self.windows[b.turn];
        let sources = self.windows[0].accounts();
        if sources.is_empty() {
            paid.earned += clicks;
            return Some(paid.gain(quote.wages(paid.earned) - quote.wages(b.earned)));
        }
        for _ in 0..clicks {
            let mut best = quote.wages(paid.earned + 1) - quote.wages(paid.earned);
            let mut use_account: Option<usize> = None;
            // At the same price collect a limited installment
            // before emptying an account which grows on success.
            let priority = |i: usize| (sources[i].once, std::cmp::Reverse(sources[i].successful));
            for (i, a) in sources.iter().enumerate() {
                if paid.rested & (1 << i) != 0 {
                    continue;
                }
                let stock = i64::from(paid.stock[i]);
                let gain = a.payout.amount(stock);
                if gain > best
                    || gain == best && use_account.is_some_and(|j| priority(i) > priority(j))
                {
                    best = gain;
                    use_account = Some(i);
                }
            }
            paid.cash += best;
            if let Some(i) = use_account {
                paid.stock[i] = (i64::from(paid.stock[i]) - best).max(0) as u16;
                paid.rested |= u8::from(sources[i].once) << i;
            } else {
                paid.earned += 1;
            }
        }
        Some(paid)
    }

    /// Hosted proceeds arrive on the successful branch. They cannot
    /// pay this breach. A later withdrawal spends its own click.
    pub(crate) fn success(&self, mut b: Budget) -> Budget {
        for (i, a) in self.windows[0].accounts().iter().enumerate() {
            b.stock[i] = b.stock[i].saturating_add(a.successful);
        }
        b
    }

    /// A voluntary preparation can spend the minimum number of
    /// remaining actions to meet the up-front cost on this turn.
    pub(crate) fn pay(&self, b: Budget, clicks: i64, cost: i64) -> Option<Budget> {
        if b.cash >= cost || b.clicks <= clicks {
            return b.pay(clicks, cost);
        }
        (1..=b.clicks - clicks).find_map(|n| self.earn(b, n)?.pay(clicks, cost))
    }

    /// Unspent clicks lapse. Earn explicitly before ending the turn.
    /// Only automatic income increases on refresh. An old withdrawal
    /// cannot collect counters that were added after it resolved.
    pub(crate) fn next(&self, b: Budget) -> Option<Budget> {
        let turn = b.turn + 1;
        let gain = self.windows.get(turn)?.bank(0) - self.windows[b.turn].bank(0);
        Some(Budget {
            turn,
            clicks: self.refresh,
            rested: 0,
            cash: b.cash + gain,
            ..b
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{Context, Memory, Seat, Seen, tests::position};
    use trace7_rules::{Side, id};

    #[test]
    fn a_success_earns_a_deposit_not_money_for_that_access() {
        let mut v = position(Side::Runner, "action");
        let source = Seen {
            id: Some(id("pennyshaver").unwrap()),
            ..Default::default()
        };
        v.rig.push(source);
        let memory = Memory::default();
        let s = Seat::new(&v, &memory, Context::default());
        let t = s.runner_timeline(1, 4);
        let first = t.start().pay(1, 1).unwrap();
        let access = t.success(first);
        assert!(access.pay(0, 1).is_none());
        // Withdrawing the hosted deposit and a bonus funds round
        // two. Even a successful run hasn't replaced the spent bank.
        let second = t.pay(access, 1, 2).unwrap();
        assert_eq!((second.cash, second.clicks), (0, 1));
        assert!(t.pay(second, 0, 2).is_none());
        assert!(t.pay(t.success(second), 0, 2).is_some());
    }

    #[test]
    fn collect_a_limited_installment_before_the_run_grows_another_account() {
        let mut v = position(Side::Runner, "action");
        let memory = Memory::default();
        for (name, credits) in [("pennyshaver", 2), ("telework_contract", 9)] {
            let mut account = Seen {
                id: Some(id(name).unwrap()),
                ..Default::default()
            };
            account.counters.credit = credits;
            v.rig.push(account);
        }
        for _ in 0..2 {
            let s = Seat::new(&v, &memory, Context::default());
            let t = s.runner_timeline(0, 3);
            let b = t.pay(t.start(), 1, 3).unwrap();
            assert_eq!(t.earn(t.success(b), 1).unwrap().cash, 4);
            v.rig.reverse();
        }
    }

    #[test]
    fn a_contract_has_one_payout_per_turn_and_one_lifetime_balance() {
        let mut v = position(Side::Runner, "action");
        v.rig.push(Seen {
            id: Some(id("telework_contract").unwrap()),
            ..Default::default()
        });
        v.rig[0].counters.credit = 5;
        let memory = Memory::default();
        let s = Seat::new(&v, &memory, Context::default());
        let t = s.runner_timeline(0, 3);
        // Cannot use two installments on the same turn. On the
        // second turn only two credits remain for a final withdrawal.
        assert!(t.pay(t.start(), 1, 5).is_none());
        let spent = t.pay(t.start(), 1, 3).unwrap();
        assert_eq!(t.earn(spent, 1).unwrap().cash, 1);
        let next = t.next(spent).unwrap();
        assert_eq!(t.earn(next, 2).unwrap().cash, 3);
        v.rig[0].used = vec![true];
        let s = Seat::new(&v, &memory, Context::default());
        assert_eq!(s.contest_bank(2), 2);
    }
}
