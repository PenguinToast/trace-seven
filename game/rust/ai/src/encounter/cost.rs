use super::*;
use crate::accounts::{AbilityFunds, InstallCharge, Payer};
use crate::runner::BreakCost;

#[derive(Clone, Copy)]
struct Activation<'a> {
    user: Payer<'a>,
    increase: i64,
    retire: bool,
    amount: i64,
    stealth: i64,
}

/// A single layer has one entry payment. Restricted breaker accounts
/// cover activations only. Build alternatives without spending anything,
/// then commit the chosen quote. Live rows start with entry already paid.
#[derive(Clone, Copy)]
pub(crate) struct LayerCost<'a> {
    install: Option<InstallCharge>,
    pool: i64,
    activation: Option<Activation<'a>>,
}

impl<'a> LayerCost<'a> {
    pub(crate) fn enter(ice: &Seen) -> Self {
        Self::bypass(encounter_fee(ice))
    }

    pub(crate) fn bypass(pool: i64) -> Self {
        Self {
            install: None,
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
            install: None,
            pool: price.ordinary,
            activation: Some(Activation {
                increase: price.increase,
                retire: price.retire,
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
        let mut price = BreakCost::paid(credits);
        price.increase = action
            .break_quote
            .as_ref()
            .and_then(|q| q.pump)
            .map_or(action.full_break_strength, |(n, ..)| {
                action.pump_strength * i64::from(n)
            });
        Self::activations(ice, action.id, action.card.as_deref(), price)
    }

    pub(crate) fn eligible(self, held: &AbilityFunds) -> bool {
        self.activation.is_none_or(|a| {
            if a.stealth == 0 {
                return true;
            }
            let installed = self.installed(held);
            installed
                .as_ref()
                .map_or(held, |(after, _)| after)
                .covers(a.user, a.stealth)
        })
    }

    /// Combine an ordinary entry or installation with one user's bill.
    pub(crate) fn plus(self, other: Self) -> Self {
        assert!(self.activation.is_none() || other.activation.is_none());
        assert!(self.install.is_none() || other.install.is_none());
        Self {
            install: self.install.or(other.install),
            pool: self.pool + other.pool,
            activation: self.activation.or(other.activation),
        }
    }

    pub(crate) fn breaker_print(self) -> Option<PrintId> {
        self.activation.map(|a| a.user.print)
    }

    pub(crate) fn increase(self) -> Option<(Payer<'a>, i64, bool)> {
        let activation = self.activation?;
        (activation.increase > 0).then_some((
            activation.user,
            activation.increase,
            activation.retire,
        ))
    }

    pub(crate) fn total(self) -> i64 {
        self.pool
            + self.activation.map_or(0, |a| a.amount)
            + self.install.map_or(0, |charge| charge.due)
    }

    pub(crate) fn with_pool(mut self, price: i64) -> Self {
        self.pool += price;
        self
    }

    pub(crate) fn with_install(mut self, charge: InstallCharge) -> Self {
        assert!(self.install.is_none());
        self.install = Some(charge);
        self
    }

    /// An install and the new breaker's first activation can draw
    /// from the same card. Stage the installation on a private branch.
    fn installed(self, held: &AbilityFunds) -> Option<(AbilityFunds, i64)> {
        let charge = self.install?;
        let mut after = held.clone();
        let pool = after.install(charge);
        Some((after, pool))
    }

    /// A lower bound for pruning when the available pool is unknown.
    /// It does not imply that this is the allocation we will choose.
    pub(crate) fn ordinary(self, held: &AbilityFunds) -> i64 {
        self.estimate(0, 0, held).pool
    }

    pub(crate) fn restricted(self, held: &AbilityFunds) -> i64 {
        self.estimate(0, 0, held).restricted
    }

    /// Rank choices against the actual bank where known. The pool
    /// requirement may exceed cash. The returned numbers cannot debit
    /// accounts, even if the caller keeps them beyond this decision.
    pub(crate) fn estimate(self, cash: i64, temporary: i64, held: &AbilityFunds) -> Estimate {
        self.prepare(cash, temporary, held).amounts
    }

    fn prepare(self, cash: i64, temporary: i64, held: &AbilityFunds) -> Payment<'a> {
        let installed = self.installed(held);
        let ordinary = self.pool + installed.as_ref().map_or(0, |(_, n)| *n);
        let held = installed.as_ref().map_or(held, |(after, _)| after);
        let cost = ordinary + self.activation.map_or(0, |a| a.amount);
        // Only actual Stealth credits can pay the mandatory part.
        // Ordinary run-wide Stealth is already in the ordinary budget.
        let reserved = self
            .activation
            .filter(|a| a.stealth > 0)
            .map_or(0, |a| held.stealth(a.user).min(a.stealth));
        let required = self.activation.map_or(0, |a| a.stealth - reserved);
        // A run-wide credit may be Stealth. Spend ordinary grants first,
        // then ordinary sponsors and the pool before dipping into spare
        // Stealth. A required pump always consumes a qualifying source.
        let preserve = held.preserve_stealth || required > 0 || reserved > 0;
        let ceiling = temporary.max(0).min(cost - reserved);
        let preferred = if preserve {
            ceiling.min((temporary - held.ordinary_stealth()).max(0) + required)
        } else {
            ceiling
        };
        let breaker = self.activation.map_or(0, |a| {
            let available = held.available(a.user);
            let maximum = available.min(a.amount - required).min(cost - preferred);
            if preserve {
                let plain = available - held.stealth(a.user);
                maximum.min((plain + reserved).max(cost - preferred - cash.max(0)))
            } else {
                maximum
            }
        });
        let temporary = ceiling.min(preferred.max(cost - breaker - cash.max(0)));
        Payment {
            amounts: Estimate {
                temporary,
                restricted: self.total() - cost + breaker,
                pool: cost - temporary - breaker,
            },
            activation: self.activation,
            installed: installed.map(|(after, _)| after),
            breaker,
            ordinary_stealth: required,
        }
    }

    /// Failure leaves every balance untouched for an alternative path.
    pub(crate) fn pay_from(
        self,
        cash: &mut i64,
        temporary: &mut i64,
        held: &mut AbilityFunds,
    ) -> Option<i64> {
        let payment = self.prepare(*cash, *temporary, held);
        if payment.amounts.pool > *cash {
            return None;
        }
        payment.apply(cash, temporary, held)
    }

    /// Only projections can record a deficit. No forecast can borrow
    /// from a physical or restricted source, even for a later layer.
    pub(crate) fn project_from(
        self,
        cash: &mut i64,
        temporary: &mut i64,
        held: &mut AbilityFunds,
    ) -> Option<i64> {
        self.prepare(*cash, *temporary, held)
            .apply(cash, temporary, held)
    }

    #[cfg(test)]
    pub(crate) fn pay(self, cash: &mut i64, held: &mut AbilityFunds) -> Option<i64> {
        self.pay_from(cash, &mut 0, held)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Estimate {
    pub pool: i64,
    pub temporary: i64,
    pub restricted: i64,
}

// Private to this decision, never a reusable authorization to debit.
struct Payment<'a> {
    amounts: Estimate,
    activation: Option<Activation<'a>>,
    installed: Option<AbilityFunds>,
    breaker: i64,
    ordinary_stealth: i64,
}

impl Payment<'_> {
    fn apply(
        mut self,
        cash: &mut i64,
        temporary: &mut i64,
        held: &mut AbilityFunds,
    ) -> Option<i64> {
        let amounts = self.amounts;
        if self.ordinary_stealth > amounts.temporary {
            return None;
        }
        if let Some(a) = self.activation {
            self.installed
                .as_mut()
                .unwrap_or(held)
                .spend(a.user, self.breaker, a.stealth)?;
        }
        if let Some(after) = self.installed {
            *held = after;
        }
        *cash -= amounts.pool;
        *temporary -= amounts.temporary;
        held.retain_ordinary(*temporary);
        Some(amounts.pool + amounts.temporary)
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
                let complete = entry.plus(ability).estimate(pool, run, &restricted);
                entry
                    .pay_from(&mut pool, &mut run, &mut restricted)
                    .unwrap();
                ability
                    .pay_from(&mut pool, &mut run, &mut restricted)
                    .unwrap();
                assert_eq!(
                    (10 - pool, temporary - run, held - restricted.total()),
                    (complete.pool, complete.temporary, complete.restricted)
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
    fn a_toll_and_a_stealth_pump_reserve_only_the_credits_they_need() {
        use trace7_rules::id;
        let ice = Seen {
            id: id("tollbooth").ok(),
            ..Default::default()
        };
        let breaker = Seen {
            id: id("refractor").ok(),
            ..Default::default()
        };
        let entry = LayerCost::enter(&ice);
        let mut cost = BreakCost::paid(2);
        cost.stealth = 1;
        let activation = LayerCost::ability(&ice, &breaker, cost);
        for cash in 0..=6 {
            for grant in 0..=6 {
                for ghost in 0..=3 {
                    for cloak in 0..=1 {
                        // One required pump, one ordinary break and three
                        // credits at entry. All spare Stealth stays hosted.
                        let stealth_due = (5_i64 - cash - grant).max(1);
                        let answer = (stealth_due <= ghost + cloak).then(|| {
                            let ordinary = 5 - stealth_due;
                            let left = ghost + cloak - stealth_due;
                            (
                                cash - (ordinary - grant).max(0),
                                (grant - ordinary).max(0) + left,
                                left,
                            )
                        });
                        for combined in [false, true] {
                            let mut held = AbilityFunds::default();
                            held.load(id("cloak").unwrap(), cloak);
                            held.set_ordinary_stealth(ghost);
                            held.preserve_stealth = true;
                            let mut pool = cash;
                            let mut temporary = grant + ghost;
                            let mut pay = |bill: LayerCost| {
                                bill.pay_from(&mut pool, &mut temporary, &mut held)
                            };
                            let paid = if combined {
                                pay(entry.plus(activation))
                            } else {
                                pay(entry).and_then(|_| pay(activation))
                            };
                            let actual = paid
                                .map(|_| (pool, temporary, held.ordinary_stealth() + held.total()));
                            assert_eq!(
                                actual, answer,
                                "pool={cash} grant={grant} ghost={ghost} cloak={cloak} combined={combined}"
                            );
                            if combined && paid.is_none() {
                                assert_eq!(
                                    (pool, temporary, held.ordinary_stealth(), held.total()),
                                    (cash, grant + ghost, ghost, cloak)
                                );
                            }
                        }
                    }
                }
            }
        }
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
        let mut pool = 2;
        assert_eq!(
            LayerCost::enter(&ice).plus(bill).pay_from(
                &mut pool,
                &mut accounts.ordinary,
                &mut accounts.program
            ),
            None
        );
        assert_eq!((pool, accounts.ordinary), (2, 1));
        assert!(bill.eligible(&accounts.program));
        // With only two pool credits the Ghost Runner credit must
        // actually be spent on entry. Later income cannot recreate it.
        assert_eq!(
            LayerCost::enter(&ice).pay_from(
                &mut pool,
                &mut accounts.ordinary,
                &mut accounts.program
            ),
            Some(3)
        );
        assert_eq!((pool, accounts.ordinary), (0, 0));
        pool += 2;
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
