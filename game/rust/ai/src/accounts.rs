//! Public hosted and recurring money for a run. Pool credits and
//! expiring run credits are tracked by the caller. Each physical
//! balance belongs to at most one category.
use crate::*;
use trace7_rules::cards::{
    CompanionSpend,
    bonuses::{Balance, CreditScope, Spend, TrashReason},
};

/// Dedicated money available immediately after installing a trash
/// sponsor. A finite load and a recurring allowance can each fund the
/// next purchase. Neither pays for the sponsor itself.
pub(crate) fn trash_endowment(id: PrintId, d: &Definition) -> i64 {
    if !trash_scope(d) {
        return 0;
    }
    match d.bonuses.recurring.map(|r| r.amount) {
        Some(Balance::Fixed(n)) => i64::from(n),
        None if d.hosted_credits.is_some() => {
            use trace7_rules::cards::{Event, effects};
            effects(id, Event::Installed)
                .filter_map(|e| match e {
                    Effect::Load(n) => Some(i64::from(n)),
                    _ => None,
                })
                .sum()
        }
        _ => 0,
    }
}

fn trash_scope(d: &Definition) -> bool {
    d.credit_scope == CreditScope::Trash || d.credit_scope.narrower_than(CreditScope::Trash)
}

/// The printed encounter can offer an installation straight from the
/// heap. Memory, the heap lock and payment still apply at use.
pub(crate) fn enters_from_heap(id: PrintId) -> bool {
    use trace7_rules::cards::{Event, RunnerEffect, effects};
    effects(id, Event::EncounterFromHeap)
        .any(|e| matches!(e, Effect::Runner(RunnerEffect::OfferHeapProgram)))
}

#[derive(Clone, Copy, Default)]
pub(crate) struct RunnerAccounts {
    /// May pay for entry, breaks, bids or a steal during this run.
    pub ordinary: i64,
    /// Discount only the breaker portion of a layer.
    pub program: i64,
}

/// Recurring accounts whose spending rules are nested. A credit
/// reserved for HQ can pay there before using a central or general
/// credit. Neither account can also pay a later visit this turn.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct RunFunds {
    hq: i64,
    central: i64,
    any: i64,
}

fn run_spend(site: &str) -> Spend {
    Spend::Run {
        central: matches!(site, "hq" | "rd" | "archives"),
        hq: site == "hq",
    }
}

impl RunFunds {
    fn bucket(&mut self, d: &Definition) -> Option<&mut i64> {
        let accepts = d.bonuses.recurring?.accepts;
        match d.credit_scope {
            CreditScope::HqRun if accepts(run_spend("hq")) => Some(&mut self.hq),
            CreditScope::CentralRun if accepts(run_spend("rd")) && accepts(run_spend("hq")) => {
                Some(&mut self.central)
            }
            CreditScope::Run
                if accepts(run_spend("remote"))
                    && accepts(run_spend("rd"))
                    && accepts(run_spend("hq")) =>
            {
                Some(&mut self.any)
            }
            _ => None,
        }
    }

    pub(crate) fn eligible(d: &Definition) -> bool {
        Self::default().bucket(d).is_some()
    }

    pub(crate) fn plus(self, other: Self) -> Self {
        Self {
            hq: self.hq + other.hq,
            central: self.central + other.central,
            any: self.any + other.any,
        }
    }

    /// Pass only a bill incurred during the run, after expiring grants.
    /// Return the remainder due from the permanent credit pool.
    pub(crate) fn pay(&mut self, site: &str, mut fee: i64) -> i64 {
        let mut charge = |slot: &mut i64| {
            let paid = run_charge(fee, *slot);
            fee = paid.pool;
            *slot = paid.left;
        };
        if site == "hq" {
            charge(&mut self.hq);
        }
        if matches!(site, "hq" | "rd" | "archives") {
            charge(&mut self.central);
        }
        charge(&mut self.any);
        fee
    }
}

impl Seat<'_> {
    /// Use the projected rig at activation or refresh. A shared counter
    /// contributes to a credit target without changing its physical owner.
    pub(crate) fn recurring_target<'a>(
        &self,
        source: &Seen,
        amount: Balance,
        rig: impl Iterator<Item = &'a Seen>,
    ) -> i64 {
        i64::from(
            amount.target(
                self.view.runner.points as i16,
                self.view
                    .servers
                    .iter()
                    .map(|s| (s.id.as_str(), s.ice.len())),
                || self.view.runner.link as i16,
                || {
                    self.counted_viruses_in(source, false, rig)
                        .min(i64::from(i16::MAX)) as i16
                },
            ),
        )
    }

    pub(crate) fn run_funds<'a>(
        &self,
        cards: impl Iterator<Item = &'a Seen>,
    ) -> (RunFunds, RunFunds) {
        let mut now = RunFunds::default();
        let mut next = RunFunds::default();
        for p in cards {
            if p.suppressed {
                continue;
            }
            let Some(d) = rules(p) else { continue };
            if let Some(recurrence) = d.bonuses.recurring
                && let Some(slot) = now.bucket(d)
                && let Some(renewal) = next.bucket(d)
            {
                *slot += p.counters.credit;
                *renewal += self.recurring_target(p, recurrence.amount, self.rig());
            }
        }
        (now, next)
    }
}

/// Split an eligible payment. Carry the unused grant forward only
/// inside this run. Entry fees and installations precede the grant.
pub(crate) struct RunCharge {
    pub pool: i64,
    pub left: i64,
}

pub(crate) fn run_charge(fee: i64, grant: i64) -> RunCharge {
    RunCharge {
        pool: (fee - grant).max(0),
        left: (grant - fee).max(0),
    }
}

impl Seat<'_> {
    /// Only dedicated accounts enter this sum. General run money
    /// belongs to the approach and must not pay twice at the breach.
    pub(crate) fn trash_credits(&self, target: PrintId, installed: bool) -> i64 {
        let spend = Spend::Trash {
            target: Some(target),
            reason: if installed {
                TrashReason::Installed
            } else {
                TrashReason::Other
            },
        };
        let r = &self.view.runner;
        let identity = r.active_identity.map(|id| (id, r.identity_counters.credit));
        let rig = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| Some((p.id?, p.counters.credit)));
        identity
            .into_iter()
            .chain(rig)
            .filter(|&(id, n)| {
                n > 0
                    && definition(id).is_some_and(|d| {
                        trash_scope(d)
                            && d.bonuses
                                .recurring
                                .map(|b| b.accepts)
                                .or(d.hosted_credits)
                                .is_some_and(|accepts| accepts(spend))
                    })
            })
            .map(|(_, n)| n)
            .sum()
    }

    /// Recurring event credits for valuation of another source.
    pub(crate) fn event_accounts(&self, run: bool, refreshed: bool) -> i64 {
        let funds = self.view.runner.prices.funds;
        if refreshed { funds.refreshed() } else { funds }.recurring(run)
    }

    /// Pay before the run starts using this turn's live balances.
    pub(crate) fn event_payment(&self, id: PrintId, charge: i64) -> trace7_rules::pay::EventDebit {
        let mut funds = self.view.runner.prices.funds;
        funds.pay(id, charge)
    }

    /// Separate the price from its funding. Only the surviving rig can
    /// change the charge or supply restricted installation credits.
    pub(crate) fn install_cost(
        &self,
        id: PrintId,
        from: InstallFrom,
        retired: Option<&Seen>,
        window: InstallWindow,
    ) -> Option<i64> {
        let window = match (window, self.projected_install.and_then(|p| p.id)) {
            (InstallWindow::Current, Some(prior)) => InstallWindow::AfterInstall(prior),
            _ => window,
        };
        self.view.projected_install_cost(
            id,
            from,
            window,
            self.rig()
                .filter(|p| retired.is_none_or(|old| old.uid != p.uid)),
        )
    }

    /// A previous program consumes first-use rebates even when free.
    /// Carry its restricted spend so two purchases cannot share a balance.
    pub(crate) fn install_price(
        &self,
        id: PrintId,
        from: InstallFrom,
        retired: Option<&Seen>,
        previous: Option<i64>,
    ) -> Option<(i64, i64)> {
        let window = if previous.is_some() {
            InstallWindow::AfterProgram
        } else {
            InstallWindow::Current
        };
        let due = self.install_cost(id, from, retired, window)?;
        Some(self.install_payment(id, due, retired, previous.unwrap_or_default()))
    }

    /// Portion of a quoted purchase due from the pool and total
    /// installation funds committed so far. Reserve earlier payments
    /// against every eligible source if we cannot identify which paid.
    pub(crate) fn install_payment(
        &self,
        id: PrintId,
        due: i64,
        retired: Option<&Seen>,
        used: i64,
    ) -> (i64, i64) {
        if due <= 0 {
            return (0, used);
        }
        let paid = (self.install_accounts(id, retired) - used).clamp(0, due);
        (due - paid, used + paid)
    }

    /// Without a record of an earlier projected purchase, reserve
    /// all its potential sponsor payments against the next one.
    pub(crate) fn uncommitted_install(
        &self,
        id: PrintId,
        window: InstallWindow,
        offer: Option<&Offer>,
    ) -> Option<i64> {
        let fee = match offer {
            Some(a) => cost(a),
            None => self.install_cost(id, InstallFrom::Standard(0), None, window)?,
        };
        Some(if self.projected_install.is_none() {
            self.install_payment(id, fee, None, 0).0
        } else {
            fee.max(0)
        })
    }

    /// Dedicated installation balances cannot also pay for the approach.
    /// The sponsor may fund a purchase only when its printed restriction
    /// allows this equipment. Exclude the source retired to pay for it.
    pub(crate) fn install_accounts(&self, id: PrintId, retired: Option<&Seen>) -> i64 {
        use trace7_rules::cards::bonuses::CreditScope;
        self.rig()
            .filter(|p| {
                !p.suppressed && p.counters.credit > 0 && retired.is_none_or(|old| p.uid != old.uid)
            })
            .filter(|p| {
                rules(p).is_some_and(|d| {
                    if d.modifiers.iter().any(|m| {
                        matches!(
                            m,
                            Modifier::CompanionCredits {
                                spend: CompanionSpend::NonConnectionInstall,
                                ..
                            }
                        )
                    }) {
                        return !id.card().has_subtype("connection");
                    }
                    matches!(
                        d.credit_scope,
                        CreditScope::Install
                            | CreditScope::NonConnectionInstall
                            | CreditScope::ResourceInstall
                            | CreditScope::ProgramOrHardwareInstall
                    ) && d
                        .bonuses
                        .recurring
                        .map(|r| r.accepts)
                        .or(d.hosted_credits)
                        .is_some_and(|accepts| accepts(Spend::Install(id)))
                })
            })
            .map(|p| p.counters.credit)
            .sum()
    }

    /// Credits actually available on the current run. Temporary credits
    /// replace the starting bad publicity allowance, which can be spent
    /// before the next layer. A spending prohibition also blocks accounts.
    pub(crate) fn runner_funds(&self, site: &Server) -> RunnerAccounts {
        let run = self.view.run.as_ref().filter(|r| r.server == site.id);
        if run.is_some_and(|r| r.no_spend) {
            return RunnerAccounts::default();
        }
        let mut funds = self.runner_accounts(site);
        funds.ordinary +=
            self.view.runner.credits + run.map_or(self.view.corp.bad_pub, |r| r.credits);
        funds
    }

    /// The same public fallback tools can receive a program payment
    /// immediately after installation by either side's forecast.
    pub(crate) fn encounter_heap_breakers(&self) -> impl Iterator<Item = PrintId> + '_ {
        let runner = &self.view.runner;
        let enabled = self.level == ARCHITECT && !runner.discard.is_empty() && !self.heap_locked();
        enabled
            .then_some(&runner.discard)
            .into_iter()
            .flatten()
            .filter_map(|p| p.id)
            .filter(move |&id| {
                id.card().kind == Kind::Program
                    && i64::from(id.card().memory.unwrap_or_default())
                        <= runner.max_memory - runner.memory
                    && enters_from_heap(id)
            })
    }

    pub(crate) fn runner_accounts(&self, site: &Server) -> RunnerAccounts {
        self.accounts_after(site, None, None, false)
    }

    pub(crate) fn accounts_after(
        &self,
        site: &Server,
        installed: Option<&Seen>,
        retired: Option<&Seen>,
        next_turn: bool,
    ) -> RunnerAccounts {
        let live = self
            .view
            .run
            .as_ref()
            .filter(|r| !next_turn && r.server == site.id);
        let mut bank = RunnerAccounts::default();
        if live.is_some_and(|r| r.no_spend) {
            return bank;
        }
        let run = run_spend(&site.id);
        let rig = || {
            self.rig()
                .filter(|p| !p.suppressed && retired.is_none_or(|old| old.uid != p.uid))
        };
        for p in rig().filter(|p| next_turn || p.counters.credit > 0) {
            let Some(d) = rules(p) else { continue };
            let recurring = d.bonuses.recurring;
            let balance = match recurring.map(|r| r.amount) {
                Some(amount) if next_turn => {
                    p.counters
                        .credit
                        .max(self.recurring_target(p, amount, rig().chain(installed)))
                }
                _ => p.counters.credit,
            };
            if balance <= 0 {
                continue;
            }
            if let Some(accepts) = recurring.map(|r| r.accepts).or(d.hosted_credits) {
                let issued = live.is_some_and(|r| r.source_handle.as_ref() == Some(&p.uid));
                if accepts(run) || issued && accepts(Spend::OwnRun) {
                    bank.ordinary += balance;
                    continue;
                }
                // Layer quotes retain a price, not a breaker handle. A
                // narrow account is safe to pool only if every possible
                // breaker accepts it. Mixed rigs can be underestimated.
                let mut tools = rig()
                    .chain(installed)
                    .filter_map(|tool| tool.id)
                    .chain(
                        rig()
                            .filter(|p| !p.used.first().copied().unwrap_or(false))
                            .flat_map(|p| p.stored.iter().map(|&(id, _)| id)),
                    )
                    .chain(self.encounter_heap_breakers())
                    .filter(|id| id.card().has_subtype("icebreaker"))
                    .peekable();
                if tools.peek().is_some() && tools.all(|id| accepts(Spend::Ability(id))) {
                    bank.program += balance;
                }
            } else if d.modifiers.contains(&Modifier::RunCredits) {
                bank.ordinary += balance;
            } else if d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::CompanionCredits {
                        spend: CompanionSpend::ProgramAbilityDuringRun,
                        ..
                    }
                )
            }) {
                bank.program += balance;
            }
        }
        bank
    }
}
