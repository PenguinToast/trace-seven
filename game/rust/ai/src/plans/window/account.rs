//! Single-click withdrawals whose return depends on the schedule.
use super::*;

pub(in crate::plans) const TRACKED: usize = 4;

#[derive(Clone, Copy)]
pub(in crate::plans) struct Account {
    pub stock: u16,
    pub used: bool,
    pub once: bool,
    pub successful: u16,
    pub payout: Payout,
}

impl Account {
    /// Prefer liquid balances when the schedule's inventory is
    /// bounded. Identical keys give identical future withdrawals.
    pub(super) fn priority(&self) -> impl Ord + use<> {
        (
            self.payout.amount(self.stock.into()),
            !self.used,
            self.once,
            self.stock,
            self.successful,
            self.payout.amount(i64::from(u16::MAX)),
        )
    }

    pub(super) fn read(p: &Seen) -> Option<Self> {
        let id = p.id?;
        let d = definition(id)?;
        let [a] = d.abilities else { return None };
        if !matches!(a.cost, Cost::Click(1))
            || a.extra.is_some()
            || a.requirement.is_some()
            || d.hosted_credits.is_some()
            || d.triggers
                .iter()
                .any(|t| matches!(t.on, Event::TurnStarted))
        {
            return None;
        }
        let payout = a.payout?;
        let successful = match payout {
            // Unrestricted, repeatable takes belong to the ordinary
            // income curve. A limited withdrawal needs a turn clock.
            Payout::FromCounters(_) if a.once && matches!(a.effects(), [Effect::Take(_)]) => 0,
            Payout::TakeAllPlus(0..=1)
                if matches!(
                    a.effects(),
                    [Effect::Load(_), Effect::TakeAll] | [Effect::TakeAll]
                ) && !effects(id, Event::Emptied).any(|e| matches!(e, Effect::TrashSelf)) =>
            {
                effects(id, Event::SuccessfulRun)
                    .filter_map(|e| match e {
                        Effect::Load(n) if n > 0 => Some(n as u16),
                        _ => None,
                    })
                    .sum()
            }
            _ => return None,
        };
        Some(Self {
            stock: u16::try_from(p.counters.credit).ok()?,
            used: a.once && p.used.first() == Some(&true),
            once: a.once,
            successful,
            payout,
        })
    }

    /// At a deadline, an unclaimed withdrawal may fit in each turn.
    /// No speculative run populates the balance.
    pub(super) fn forecast(self, periods: usize, current: bool, rate: i64, payout: &mut Vec<i64>) {
        let mut stock = i64::from(self.stock);
        let allowed = periods + usize::from(current && !self.used);
        for _ in 0..allowed {
            let gain = self.payout.amount(stock);
            if gain <= rate {
                break;
            }
            payout.push(gain - rate);
            stock = (stock - gain).max(0);
        }
    }
}
