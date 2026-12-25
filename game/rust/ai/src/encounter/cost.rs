use super::*;

/// A single layer has one entry payment. Restricted breaker accounts
/// cover activations only. Build alternatives without spending anything,
/// then commit the chosen quote. Live rows start with entry already paid.
#[derive(Clone, Copy)]
pub(crate) struct LayerCost {
    pool: i64,
    breakers: i64,
}

impl LayerCost {
    pub(crate) fn enter(ice: &Seen) -> Self {
        Self {
            pool: encounter_fee(ice),
            breakers: 0,
        }
    }

    pub(crate) fn bypass(fee: i64) -> Self {
        Self {
            pool: fee,
            breakers: 0,
        }
    }

    pub(crate) fn paid() -> Self {
        Self {
            pool: 0,
            breakers: 0,
        }
    }

    /// A follow-up ability on hardware uses ordinary funds even when
    /// the initial activation can spend program-only credits.
    pub(crate) fn activations(total: i64, ordinary: i64) -> Self {
        Self {
            pool: ordinary,
            breakers: total - ordinary,
        }
    }

    /// Include a late install and activation without converting one
    /// class of funds into another.
    pub(crate) fn plus(self, other: Self) -> Self {
        self.with_pool(other.pool).with_break(other.breakers)
    }

    pub(crate) fn with_break(mut self, price: i64) -> Self {
        self.breakers += price;
        self
    }

    pub(crate) fn with_pool(mut self, price: i64) -> Self {
        self.pool += price;
        self
    }

    /// Quote the default order: expiring money first, then restricted
    /// activations and finally the pool. A break cannot retroactively
    /// borrow restricted funds to pay for entry.
    pub(crate) fn quote(self, temporary: i64, held: i64) -> Payment {
        let cost = self.pool + self.breakers;
        let temporary = temporary.max(0).min(cost);
        let breaker = held.max(0).min(self.breakers).min(cost - temporary);
        Payment {
            temporary,
            breaker,
            pool: cost - temporary - breaker,
        }
    }

    pub(crate) fn restricted(self, held: i64) -> i64 {
        self.quote(0, held).breaker
    }

    pub(crate) fn ordinary(self, held: i64) -> i64 {
        self.quote(0, held).pool
    }

    /// Failure leaves every balance untouched for an alternative path.
    pub(crate) fn pay_from(
        self,
        cash: &mut i64,
        temporary: &mut i64,
        held: &mut i64,
    ) -> Option<i64> {
        let price = self.quote(*temporary, *held);
        if price.pool > *cash {
            return None;
        }
        *cash -= price.pool;
        *temporary -= price.temporary;
        *held -= price.breaker;
        Some(price.pool + price.temporary)
    }

    /// A caller with a combined ordinary budget can pay entry or a
    /// bypass directly. Preserve expiring money separately when known.
    pub(crate) fn pay(self, budget: &mut i64, held: &mut i64) -> Option<i64> {
        self.pay_from(budget, &mut 0, held)
    }
}

pub(crate) struct Payment {
    pub pool: i64,
    pub temporary: i64,
    pub breaker: i64,
}

/// Charged on encounter, before any subroutine can be broken. A forecast
/// can price unrezzed ice only when this seat knows its print.
fn encounter_fee(ice: &Seen) -> i64 {
    let Some(id) = ice.id.filter(|_| !ice.suppressed) else {
        return 0;
    };
    effects(id, Event::Encountered)
        .filter_map(|effect| match effect {
            Effect::PayIfAbleOrEndRun(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forecast_and_sequential_entry_and_break_pay_the_same_accounts() {
        let ice = Seen {
            id: trace7_rules::id("tollbooth").ok(),
            ..Default::default()
        };
        let entry = LayerCost::enter(&ice);
        for temporary in 0..=6 {
            for held in 0..=6 {
                let (mut pool, mut run, mut restricted) = (10, temporary, held);
                let complete = entry.with_break(2).quote(run, restricted);
                entry
                    .pay_from(&mut pool, &mut run, &mut restricted)
                    .unwrap();
                LayerCost::paid()
                    .with_break(2)
                    .pay_from(&mut pool, &mut run, &mut restricted)
                    .unwrap();
                assert_eq!(
                    (10 - pool, temporary - run, held - restricted),
                    (complete.pool, complete.temporary, complete.breaker)
                );
            }
        }
        // Breaker credits cannot pay a toll. Neither an unsuccessful
        // quote nor a subsequent bypass consumes those credits.
        let (mut cash, mut held) = (2, 10);
        assert!(entry.with_break(2).pay(&mut cash, &mut held).is_none());
        assert_eq!((cash, held), (2, 10));
        assert_eq!(LayerCost::bypass(1).pay(&mut cash, &mut held), Some(1));
        assert_eq!((cash, held), (1, 10));
    }
}
