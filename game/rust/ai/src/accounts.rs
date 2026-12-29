//! Public hosted and recurring money for a run. Pool credits and
//! expiring run credits are tracked by the caller. Each physical
//! balance belongs to at most one category.
use crate::*;
use std::sync::Arc;
use trace7_rules::cards::{
    CompanionSpend,
    bonuses::{Balance, CreditScope, Spend, TrashReason},
};
use trace7_rules::pay::refreshed_credits;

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

/// Keep the physical balances separate even for identical spending rules.
/// A surplus on one card cannot satisfy another card's refill target.
#[derive(Clone, PartialEq)]
struct RunAccount {
    /// A proposal has no live installation handle. It enters this
    /// branch once, at the install step, and never matches an old copy.
    holder: Option<Arc<str>>,
    scope: CreditScope,
    remaining: i64,
    target: Option<i64>,
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct RunFunds(Vec<RunAccount>);

fn run_spend(site: &str) -> Spend {
    Spend::Run {
        central: matches!(site, "hq" | "rd" | "archives"),
        hq: site == "hq",
    }
}

impl RunFunds {
    /// Spend from narrower accounts first. Expiring grants have already
    /// been applied by the route before this list is consulted.
    fn scopes(site: &str) -> impl Iterator<Item = CreditScope> {
        [
            (site == "hq").then_some(CreditScope::HqRun),
            matches!(site, "hq" | "rd" | "archives").then_some(CreditScope::CentralRun),
            Some(CreditScope::Run),
        ]
        .into_iter()
        .flatten()
    }

    /// The tactical quote combines expiring grants and hosted credits.
    /// Grants pay first, so the surviving portion of eligible accounts
    /// is capped by that quote's remaining non-pool money. Never add it.
    pub(crate) fn retain_unspent(&mut self, site: &str, left: i64) {
        let available: i64 = self
            .0
            .iter()
            .filter(|a| Self::scopes(site).any(|scope| scope == a.scope))
            .map(|a| a.remaining)
            .sum();
        self.pay(site, (available - left.max(0)).max(0));
    }

    fn ordered(mut accounts: Vec<RunAccount>) -> Self {
        // Within a scope spend a renewable credit before a finite one.
        accounts.sort_by_key(|p| p.target.is_none());
        Self(accounts)
    }

    pub(crate) fn scope(d: &Definition) -> Option<CreditScope> {
        if d.modifiers.contains(&Modifier::RunCredits) {
            return Some(CreditScope::Run);
        }
        let accepts = d
            .bonuses
            .recurring
            .map(|r| r.accepts)
            .or(d.hosted_credits)?;
        let eligible = match d.credit_scope {
            CreditScope::HqRun => accepts(run_spend("hq")),
            CreditScope::CentralRun => accepts(run_spend("rd")) && accepts(run_spend("hq")),
            CreditScope::Run => {
                accepts(run_spend("remote")) && accepts(run_spend("rd")) && accepts(run_spend("hq"))
            }
            _ => false,
        };
        eligible.then_some(d.credit_scope)
    }

    pub(crate) fn refreshed(mut self) -> Self {
        for a in &mut self.0 {
            if let Some(target) = a.target {
                a.remaining = refreshed_credits(a.remaining, target);
            }
        }
        self
    }

    /// Take new holders and future targets from the proposed rig. Only
    /// a newly installed account receives its activation balance now.
    pub(crate) fn after_install(&self, projected: &Self) -> Self {
        let mut next = self.0.clone();
        next.retain_mut(|old| {
            if old.holder.as_deref().is_none_or(str::is_empty) {
                return true;
            }
            let Some(current) = projected.0.iter().find(|p| p.holder == old.holder) else {
                return false;
            };
            old.target = current.target;
            true
        });
        next.extend(projected.0.iter().filter(|p| p.holder.is_none()).cloned());
        Self::ordered(next)
    }

    /// Pass only a bill incurred during the run, after expiring grants.
    /// Return the remainder due from the permanent credit pool.
    pub(crate) fn pay(&mut self, site: &str, mut fee: i64) -> i64 {
        for scope in Self::scopes(site) {
            for a in self.0.iter_mut().filter(|a| a.scope == scope) {
                let paid = run_charge(fee, a.remaining);
                fee = paid.pool;
                a.remaining = paid.left;
            }
        }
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

    pub(crate) fn run_funds(&self) -> RunFunds {
        let accounts = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let d = account_text(p)?;
                let scope = RunFunds::scope(d)?;
                let target = d
                    .bonuses
                    .recurring
                    .map(|r| self.recurring_target(p, r.amount, self.rig()));
                if p.counters.credit == 0 && target.is_none() {
                    return None;
                }
                let proposed = self
                    .projected_install
                    .is_some_and(|tool| std::ptr::eq(tool, p));
                Some(RunAccount {
                    holder: (!proposed).then(|| Arc::from(p.uid.as_str())),
                    scope,
                    remaining: p.counters.credit,
                    target,
                })
            })
            .collect::<Vec<_>>();
        RunFunds::ordered(accounts)
    }
}

fn account_text(p: &Seen) -> Option<&'static Definition> {
    p.borrowed_print.or(p.id).and_then(definition)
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

    fn survivors<'a>(
        &'a self,
        retired: Option<&'a Seen>,
    ) -> impl Iterator<Item = &'a Seen> + Clone {
        self.rig()
            .filter(move |p| retired.is_none_or(|old| old.uid != p.uid))
    }

    fn install_window(&self, window: InstallWindow) -> InstallWindow {
        match (window, self.projected_install.and_then(|p| p.id)) {
            (InstallWindow::Current, Some(prior)) => InstallWindow::AfterInstall(prior),
            _ => window,
        }
    }

    /// Only the surviving rig can change the charge or supply credits.
    pub(crate) fn install_cost(
        &self,
        id: PrintId,
        from: InstallFrom,
        retired: Option<&Seen>,
        window: InstallWindow,
    ) -> Option<i64> {
        self.view.projected_install_cost(
            id,
            from,
            self.install_window(window),
            self.survivors(retired),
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
        self.install_price_on(id, from, previous, self.survivors(retired))
    }

    pub(crate) fn install_price_on<'a>(
        &self,
        id: PrintId,
        from: InstallFrom,
        previous: Option<i64>,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) -> Option<(i64, i64)> {
        let window = if previous.is_some() {
            InstallWindow::AfterProgram
        } else {
            self.install_window(InstallWindow::Current)
        };
        let due = self
            .view
            .projected_install_cost(id, from, window, rig.clone())?;
        Some(self.install_payment_on(id, due, window, Some(previous.unwrap_or_default()), rig))
    }

    /// Forecast an opening purchase or the program found by an opening
    /// tutor. Both consume the same turn's allowance and first-use rebates.
    pub(crate) fn opening_install_price(
        &self,
        id: PrintId,
        retired: Option<&Seen>,
        previous: Option<i64>,
    ) -> Option<(i64, i64)> {
        let window = if previous.is_some() {
            InstallWindow::NextTurnAfterProgram
        } else {
            InstallWindow::NextTurn
        };
        let due = self.install_cost(id, InstallFrom::Standard(0), retired, window)?;
        Some(self.install_payment_on(
            id,
            due,
            window,
            Some(previous.unwrap_or_default()),
            self.survivors(retired),
        ))
    }

    /// Portion of a live quoted purchase due from the pool and total
    /// installation funds committed so far.
    pub(crate) fn install_payment(
        &self,
        id: PrintId,
        due: i64,
        retired: Option<&Seen>,
        used: i64,
    ) -> (i64, i64) {
        self.install_payment_on(
            id,
            due,
            InstallWindow::Current,
            Some(used),
            self.survivors(retired),
        )
    }

    /// If the branch lacks an earlier purchase's debit, reserve all
    /// current balances. A later refresh can still supply new credits.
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
        let used = self.projected_install.is_none().then_some(0);
        Some(self.install_payment_on(id, fee, window, used, self.rig()).0)
    }

    /// Only dedicated installation accounts enter this sum. Shared run
    /// and breaker credits are already allocated to passage.
    fn install_payment_on<'a>(
        &self,
        id: PrintId,
        due: i64,
        window: InstallWindow,
        used: Option<i64>,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) -> (i64, i64) {
        let reserved = used.unwrap_or_default();
        if due <= 0 {
            return (0, reserved);
        }
        let funds = rig
            .clone()
            .filter(|p| !p.suppressed && (window.next_turn() || p.counters.credit > 0))
            .filter_map(|p| {
                let d = account_text(p)?;
                let accepts = if d.modifiers.iter().any(|m| {
                    matches!(
                        m,
                        Modifier::CompanionCredits {
                            spend: CompanionSpend::NonConnectionInstall,
                            ..
                        }
                    )
                }) {
                    !id.card().has_subtype("connection")
                } else {
                    (d.credit_scope == CreditScope::Install
                        || d.credit_scope.narrower_than(CreditScope::Install))
                        && d.bonuses
                            .recurring
                            .map(|r| r.accepts)
                            .or(d.hosted_credits)
                            .is_some_and(|accepts| accepts(Spend::Install(id)))
                };
                let remaining = if used.is_some() { p.counters.credit } else { 0 };
                accepts.then(|| {
                    self.available_balance(p, d, remaining, window.next_turn(), rig.clone())
                })
            })
            .sum::<i64>();
        let paid = (funds - reserved).clamp(0, due);
        (due - paid, reserved + paid)
    }

    fn available_balance<'a>(
        &self,
        p: &Seen,
        d: &Definition,
        remaining: i64,
        next_turn: bool,
        rig: impl Iterator<Item = &'a Seen>,
    ) -> i64 {
        if next_turn && let Some(r) = d.bonuses.recurring {
            refreshed_credits(remaining, self.recurring_target(p, r.amount, rig))
        } else {
            remaining
        }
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
    pub(crate) fn encounter_heap_breakers(&self) -> impl Iterator<Item = &Seen> + '_ {
        let enabled =
            self.level == ARCHITECT && !self.view.runner.discard.is_empty() && !self.heap_locked();
        self.remaining_heap()
            .take_while(move |_| enabled)
            .filter(move |p| {
                self.heap_install(p).is_some_and(|change| {
                    change.id.card().kind == Kind::Program
                        && enters_from_heap(change.id)
                        && change.space() >= 0
                })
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
            let Some(d) = account_text(p) else { continue };
            let recurring = d.bonuses.recurring;
            let balance =
                self.available_balance(p, d, p.counters.credit, next_turn, rig().chain(installed));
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
                    .chain(self.encounter_heap_breakers().filter_map(|p| p.id))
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
