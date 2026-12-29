use super::*;
use crate::accounts::{AbilityFunds, Payer};
use crate::runner::BreakCost;

#[derive(Clone, Copy)]
struct Activation<'a> {
    user: Payer<'a>,
    amount: i64,
    stealth: i64,
}

/// A single layer has one entry payment. Restricted breaker accounts
/// cover activations only. Build alternatives without spending anything,
/// then commit the chosen quote. Live rows start with entry already paid.
#[derive(Clone, Copy)]
pub(crate) struct LayerCost<'a> {
    pool: i64,
    activation: Option<Activation<'a>>,
}

impl<'a> LayerCost<'a> {
    pub(crate) fn enter(ice: &Seen) -> Self {
        Self::bypass(encounter_fee(ice))
    }

    pub(crate) fn bypass(pool: i64) -> Self {
        Self {
            pool,
            activation: None,
        }
    }

    pub(crate) fn paid() -> Self {
        Self::bypass(0)
    }

    /// A follow-up ability on hardware uses ordinary funds even when
    /// the initial activation can spend program-only credits.
    pub(crate) fn activations(
        ice: &'a Seen,
        print: Option<PrintId>,
        uid: Option<&'a str>,
        price: BreakCost,
    ) -> Self {
        let Some(print) = print else {
            return Self::bypass(price.credits);
        };
        Self {
            pool: price.ordinary,
            activation: Some(Activation {
                user: Payer {
                    print,
                    uid,
                    ice: &ice.uid,
                },
                amount: price.credits - price.ordinary,
                stealth: price.stealth,
            }),
        }
    }

    pub(crate) fn ability(ice: &'a Seen, tool: &'a Seen, price: BreakCost) -> Self {
        Self::activations(ice, tool.id, Some(&tool.uid), price)
    }

    pub(crate) fn offered(ice: &'a Seen, action: &'a Offer, credits: i64) -> Self {
        Self::activations(
            ice,
            action.id,
            action.card.as_deref(),
            BreakCost::paid(credits),
        )
    }

    pub(crate) fn eligible(self, held: &AbilityFunds) -> bool {
        self.activation
            .is_none_or(|a| held.covers(a.user, a.stealth))
    }

    /// Combine an ordinary entry or installation with one user's bill.
    pub(crate) fn plus(self, other: Self) -> Self {
        assert!(self.activation.is_none() || other.activation.is_none());
        Self {
            pool: self.pool + other.pool,
            activation: self.activation.or(other.activation),
        }
    }

    pub(crate) fn total(self) -> i64 {
        self.pool + self.activation.map_or(0, |a| a.amount)
    }

    pub(crate) fn with_pool(mut self, price: i64) -> Self {
        self.pool += price;
        self
    }

    /// Quote the default order: expiring money first, then restricted
    /// activations and finally the pool. A break cannot retroactively
    /// borrow restricted funds to pay for entry.
    pub(crate) fn quote(self, temporary: i64, held: &AbilityFunds) -> Payment<'a> {
        self.quote_with_pool(0, temporary, held)
    }

    /// When live advice would reserve Stealth, use spare cash for
    /// optional credits. An otherwise unfunded activation can still use
    /// every eligible source, including the last Stealth credit.
    pub(crate) fn quote_with_pool(
        self,
        cash: i64,
        temporary: i64,
        held: &AbilityFunds,
    ) -> Payment<'a> {
        let cost = self.total();
        // Only actual Stealth credits can pay the mandatory part.
        // Ordinary run-wide Stealth is already in the ordinary budget.
        let reserved = self
            .activation
            .filter(|a| a.stealth > 0)
            .map_or(0, |a| held.stealth(a.user).min(a.stealth));
        let temporary = temporary.max(0).min(cost - reserved);
        let breaker = self.activation.map_or(0, |a| {
            let ordinary_stealth = a.stealth - reserved;
            let available = held.available(a.user);
            let maximum = available
                .min(a.amount - ordinary_stealth)
                .min(cost - temporary);
            if cash > 0 && (a.stealth > 0 || held.preserve_stealth) {
                let preferred = available - held.stealth(a.user) + reserved;
                maximum.min(preferred.max(cost - temporary - cash))
            } else {
                maximum
            }
        });
        Payment {
            activation: self.activation,
            temporary,
            breaker,
            pool: cost - temporary - breaker,
        }
    }

    pub(crate) fn restricted(self, held: &AbilityFunds) -> i64 {
        self.quote(0, held).breaker
    }

    pub(crate) fn ordinary(self, held: &AbilityFunds) -> i64 {
        self.quote(0, held).pool
    }

    /// Failure leaves every balance untouched for an alternative path.
    pub(crate) fn pay_from(
        self,
        cash: &mut i64,
        temporary: &mut i64,
        held: &mut AbilityFunds,
    ) -> Option<i64> {
        let price = self.quote_with_pool(*cash, *temporary, held);
        if price.pool > *cash {
            return None;
        }
        price.debit(held)?;
        *cash -= price.pool;
        *temporary -= price.temporary;
        held.retain_ordinary(*temporary);
        Some(price.pool + price.temporary)
    }

    /// A caller with a combined ordinary budget can pay entry or a
    /// bypass directly. Preserve expiring money separately when known.
    pub(crate) fn pay(self, budget: &mut i64, held: &mut AbilityFunds) -> Option<i64> {
        let price = self.quote_with_pool(*budget, 0, held);
        if price.pool > *budget {
            return None;
        }
        price.debit(held)?;
        *budget -= price.pool;
        held.retain_ordinary(*budget);
        Some(price.pool)
    }
}

pub(crate) struct Payment<'a> {
    activation: Option<Activation<'a>>,
    pub pool: i64,
    pub temporary: i64,
    pub breaker: i64,
}

impl Payment<'_> {
    /// Search may compare several quotes on separate branches. A
    /// settlement always charges the user carried by this quote.
    pub(crate) fn debit(&self, held: &mut AbilityFunds) -> Option<()> {
        if let Some(a) = self.activation {
            held.spend(a.user, self.breaker, a.stealth)?;
        }
        Some(())
    }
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
        let mut breaker = Seen::default();
        breaker.id = trace7_rules::id("cleaver").ok();
        let ability = LayerCost::ability(&ice, &breaker, BreakCost::paid(2));
        let funds = |n| {
            let mut f = AbilityFunds::default();
            f.load(trace7_rules::id("dyson_fractal_generator").unwrap(), n);
            f
        };
        for temporary in 0..=6 {
            for held in 0..=6 {
                let (mut pool, mut run, mut restricted) = (10, temporary, funds(held));
                let complete = entry.plus(ability).quote(run, &restricted);
                entry
                    .pay_from(&mut pool, &mut run, &mut restricted)
                    .unwrap();
                ability
                    .pay_from(&mut pool, &mut run, &mut restricted)
                    .unwrap();
                assert_eq!(
                    (10 - pool, temporary - run, held - restricted.total()),
                    (complete.pool, complete.temporary, complete.breaker)
                );
            }
        }
        // Breaker credits cannot pay a toll. Neither an unsuccessful
        // quote nor a subsequent bypass consumes those credits.
        let (mut cash, mut held) = (2, funds(10));
        assert!(entry.plus(ability).pay(&mut cash, &mut held).is_none());
        assert_eq!((cash, held.total()), (2, 10));
        assert_eq!(LayerCost::bypass(1).pay(&mut cash, &mut held), Some(1));
        assert_eq!((cash, held.total()), (1, 10));
    }
    #[test]
    fn spending_a_run_wide_stealth_credit_on_entry_cannot_qualify_a_later_pump() {
        use crate::tests::position;
        use trace7_rules::{Side::Runner, id};
        let mut v = position(Runner, "action");
        let mut sponsor = Seen {
            id: id("ghost_runner").ok(),
            uid: "sponsor".into(),
            ..Default::default()
        };
        sponsor.counters.credit = 1;
        v.rig.push(sponsor);
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, Context::default());
        let mut accounts = seat.runner_accounts(seat.server("hq"));
        assert_eq!(accounts.ordinary, 1);
        let tool = Seen {
            id: id("refractor").ok(),
            ..Default::default()
        };
        let ice = Seen {
            id: id("tollbooth").ok(),
            ..Default::default()
        };
        let mut pump = BreakCost::paid(1);
        pump.stealth = 1;
        let bill = LayerCost::ability(&ice, &tool, pump);
        assert!(bill.eligible(&accounts.program));
        let mut pool = 4;
        assert_eq!(
            LayerCost::enter(&ice).pay_from(
                &mut pool,
                &mut accounts.ordinary,
                &mut accounts.program
            ),
            Some(3)
        );
        assert_eq!((pool, accounts.ordinary), (2, 0));
        assert_eq!(
            bill.pay_from(&mut pool, &mut accounts.ordinary, &mut accounts.program),
            None
        );
        assert_eq!((pool, accounts.ordinary), (2, 0));
    }

    #[test]
    fn host_credits_follow_the_exact_program_or_ice_and_survive_a_rejected_alternative() {
        use crate::tests::position;
        use trace7_rules::{Side::Runner, id};
        let face = |name: &str, uid: &str| Seen {
            id: Some(id(name).unwrap()),
            uid: uid.into(),
            ..Default::default()
        };
        let mut v = position(Runner, "action");
        let hosted = face("cleaver", "hosted");
        let other = face("cleaver", "other");
        let mut drive = face("omni_drive", "drive");
        drive.hosted.push(hosted.clone());
        drive.counters.credit = 1;
        let mut sponsor = face("reboot_blaze", "sponsor");
        sponsor.counters.credit = 1;
        let mut host = face("ice_wall", "host");
        host.hosted.push(sponsor);
        let wall = face("ice_wall", "other-wall");
        v.rig = vec![drive, other.clone()];
        v.servers.push(Server {
            id: "hq".into(),
            ice: vec![wall.clone()],
            ..Default::default()
        });
        v.servers.push(Server {
            id: "rd".into(),
            ice: vec![host.clone()],
            ..Default::default()
        });
        let memory = Memory::default();
        let seat = Seat::new(&v, &memory, Context::default());
        let mut held = seat.runner_accounts(seat.server("hq")).program;
        // Reserve both physical accounts on the first visit, but only
        // Blaze's host on the second visit can unlock its credit.
        assert_eq!(held.total(), 2);
        let mut cash = 0;
        assert_eq!(
            LayerCost::ability(&wall, &other, BreakCost::paid(1)).pay(&mut cash, &mut held),
            None
        );
        assert_eq!(
            LayerCost::activations(&wall, hosted.id, None, BreakCost::paid(1))
                .pay(&mut cash, &mut held),
            None
        );
        assert_eq!(
            LayerCost::ability(&host, &other, BreakCost::paid(1)).pay(&mut cash, &mut held),
            Some(0)
        );
        assert_eq!(
            LayerCost::ability(&host, &other, BreakCost::paid(1)).pay(&mut cash, &mut held),
            None
        );
        assert_eq!(
            LayerCost::ability(&wall, &hosted, BreakCost::paid(1)).pay(&mut cash, &mut held),
            Some(0)
        );
        assert_eq!(held.total(), 0);
    }
}
