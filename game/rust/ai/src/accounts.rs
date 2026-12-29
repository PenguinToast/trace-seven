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

#[derive(Clone, Default)]
pub(crate) struct RunnerAccounts {
    /// May pay for entry, breaks, bids or a steal during this run.
    pub ordinary: i64,
    /// Discount only the breaker portion of a layer.
    pub program: AbilityFunds,
}

/// A projected activation uses the printed card's subtypes. An install
/// without an existing host can only spend unbound accounts.
#[derive(Clone, Copy)]
pub(crate) struct Payer<'a> {
    pub print: PrintId,
    pub uid: Option<&'a str>,
    pub ice: &'a str,
}

#[derive(Clone)]
struct AbilityAccount {
    holder: Arc<str>,
    scope: CreditScope,
    accepts: fn(Spend) -> bool,
    recurring: bool,
    stealth: bool,
    children: Vec<Arc<str>>,
    host: Option<Arc<str>>,
    remaining: i64,
}

impl AbilityAccount {
    fn allows(&self, user: Payer<'_>) -> bool {
        trace7_rules::pay::CreditSource::permits_ability(
            self.accepts,
            user.print,
            user.uid
                .is_some_and(|target| self.children.iter().any(|uid| uid.as_ref() == target)),
            self.host.as_deref() == Some(user.ice),
        )
    }
}

/// Every branch carries its own balances. Eligibility is queried at
/// activation time, including when a new program enters mid-run.
#[derive(Clone, Default)]
pub(crate) struct AbilityFunds {
    accounts: Vec<AbilityAccount>,
    // A run-wide Stealth account is already included in ordinary cash.
    // Keep just its unspent qualifier here, never add its value twice.
    ordinary_stealth: i64,
    pub(crate) preserve_stealth: bool,
}

impl AbilityFunds {
    /// An upper bound for search pruning and before/after accounting.
    /// Never use the sum as a quote for a particular activation.
    pub(crate) fn total(&self) -> i64 {
        self.accounts.iter().map(|a| a.remaining).sum()
    }

    /// Search compares balances only within one fixed set of holders.
    pub(crate) fn balances(&self) -> Vec<i64> {
        self.accounts
            .iter()
            .map(|a| a.remaining)
            .chain((self.ordinary_stealth > 0).then_some(self.ordinary_stealth))
            .collect()
    }

    /// The value of temporarily muting a resource depends on whether
    /// it can pay for any present tool, not every possible future one.
    pub(crate) fn usable_by<'a>(
        &self,
        tools: impl Iterator<Item = &'a Seen> + Clone,
        ice: &str,
    ) -> i64 {
        self.accounts
            .iter()
            .filter(|a| {
                tools.clone().any(|tool| {
                    !tool.suppressed
                        && tool.id.is_some_and(|print| {
                            a.allows(Payer {
                                print,
                                uid: Some(&tool.uid),
                                ice,
                            })
                        })
                })
            })
            .map(|a| a.remaining)
            .sum()
    }

    pub(crate) fn available(&self, user: Payer<'_>) -> i64 {
        self.accounts
            .iter()
            .filter(|a| a.allows(user))
            .map(|a| a.remaining)
            .sum()
    }

    pub(crate) fn stealth(&self, user: Payer<'_>) -> i64 {
        self.accounts
            .iter()
            .filter(|a| a.stealth && a.allows(user))
            .map(|a| a.remaining)
            .sum()
    }

    // Run-wide accounts share the ordinary budget. Prefer other
    // expiring money first, then cap the remaining qualifier at what
    // is physically left after an entry fee, bypass or ordinary debit.
    pub(crate) fn retain_ordinary(&mut self, left: i64) {
        self.ordinary_stealth = self.ordinary_stealth.min(left.max(0));
    }

    pub(crate) fn covers(&self, user: Payer<'_>, stealth: i64) -> bool {
        stealth <= self.ordinary_stealth || stealth <= self.ordinary_stealth + self.stealth(user)
    }

    pub(crate) fn spend(&mut self, user: Payer<'_>, amount: i64, stealth: i64) -> Option<()> {
        let required = if stealth > 0 {
            self.stealth(user).min(stealth)
        } else {
            0
        };
        if amount < required
            || stealth - required > self.ordinary_stealth
            || amount > 0 && amount > self.available(user)
        {
            return None;
        }
        self.ordinary_stealth -= stealth - required;
        self.consume(user, required, Some(true));
        let rest = amount - required;
        if rest > 0 && (self.preserve_stealth || stealth > 0) {
            let plain = rest.min(self.available(user) - self.stealth(user));
            self.consume(user, plain, Some(false));
            self.consume(user, rest - plain, Some(true));
        } else {
            self.consume(user, rest, None);
        }
        Some(())
    }

    fn consume(&mut self, user: Payer<'_>, mut amount: i64, stealth: Option<bool>) {
        if amount == 0 {
            return;
        }
        let mut eligible: Vec<_> = self
            .accounts
            .iter_mut()
            .filter(|a| {
                a.remaining > 0
                    && stealth.is_none_or(|needed| a.stealth == needed)
                    && a.allows(user)
            })
            .collect();
        let mut scopes: Vec<_> = eligible.iter().map(|a| a.scope).collect();
        while amount > 0 {
            let i = CreditScope::first_narrowest(&scopes).expect("debit exceeds quote");
            scopes.remove(i);
            let a = eligible.remove(i);
            let n = amount.min(a.remaining);
            amount -= n;
            a.remaining -= n;
        }
    }

    pub(crate) fn load(&mut self, id: PrintId, remaining: i64) {
        if let Some(d) = definition(id) {
            self.add(
                &Seen {
                    id: Some(id),
                    ..Default::default()
                },
                std::iter::empty(),
                d,
                remaining,
            );
        }
    }

    fn add<'a>(
        &mut self,
        p: &Seen,
        sites: impl Iterator<Item = &'a Server>,
        d: &Definition,
        remaining: i64,
    ) {
        use CreditScope::*;
        if remaining <= 0 {
            return;
        }
        let (scope, accepts) =
            if let Some(accepts) = d.bonuses.recurring.map(|r| r.accepts).or(d.hosted_credits) {
                // The print's spending predicate is authoritative. A
                // missing advice scope cannot hide an eligible account.
                (d.credit_scope, accepts)
            } else if d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::CompanionCredits {
                        spend: CompanionSpend::ProgramAbilityDuringRun,
                        ..
                    }
                )
            }) {
                (
                    ProgramDuringRun,
                    (|spend| matches!(spend, Spend::Ability(id) if id.card().kind == Kind::Program))
                        as fn(Spend) -> bool,
                )
            } else {
                return;
            };
        let account = AbilityAccount {
            holder: Arc::from(p.uid.as_str()),
            remaining,
            scope,
            accepts,
            recurring: d.bonuses.recurring.is_some(),
            stealth: p.id.is_some_and(|id| id.card().has_subtype("stealth")),
            children: p
                .hosted
                .iter()
                .filter(|c| !c.uid.is_empty())
                .map(|c| Arc::from(c.uid.as_str()))
                .collect(),
            host: sites
                .flat_map(|s| &s.ice)
                .find(|ice| {
                    !ice.uid.is_empty()
                        && !p.uid.is_empty()
                        && ice.hosted.iter().any(|c| c.uid == p.uid)
                })
                .map(|ice| Arc::from(ice.uid.as_str())),
        };
        // Match live advice for eligible scopes and recurring priority.
        // For incomparable uses the forecast only knows public facts.
        // Use the physical holder as the final, menu-independent tie.
        let at = self
            .accounts
            .partition_point(|a| (!a.recurring, &a.holder) < (!account.recurring, &account.holder));
        self.accounts.insert(at, account);
    }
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

    pub(crate) fn identity_account(&self) -> Option<Seen> {
        self.view.runner.active_identity.map(|id| {
            let mut face = Seen {
                id: Some(id),
                ..Default::default()
            };
            face.counters.credit = self.view.runner.identity_counters.credit;
            face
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
            self.rig_with(installed).filter(|p| {
                !p.suppressed
                    && retired.is_none_or(|old| {
                        old.uid != p.uid && !old.hosted.iter().any(|child| child.uid == p.uid)
                    })
            })
        };
        let identity = self.identity_account();
        for p in rig()
            .chain(identity.as_ref())
            .filter(|p| next_turn || p.counters.credit > 0)
        {
            let Some(d) = account_text(p) else { continue };
            let balance = self.available_balance(p, d, p.counters.credit, next_turn, rig());
            if balance <= 0 {
                continue;
            }
            let ordinary = if let Some(accepts) =
                d.bonuses.recurring.map(|r| r.accepts).or(d.hosted_credits)
            {
                let issued = live.is_some_and(|r| r.source_handle.as_ref() == Some(&p.uid));
                accepts(run) || issued && accepts(Spend::OwnRun)
            } else {
                d.modifiers.contains(&Modifier::RunCredits)
            };
            if ordinary {
                bank.ordinary += balance;
                if p.id.is_some_and(|id| id.card().has_subtype("stealth")) {
                    bank.program.ordinary_stealth += balance;
                }
            } else {
                // One balance can span several central visits. Bind it to
                // its physical host even when this route starts elsewhere.
                // A projected server replaces its observed counterpart.
                let sites = std::iter::once(site)
                    .chain(self.view.servers.iter().filter(|s| s.id != site.id));
                bank.program.add(p, sites, d, balance);
            }
        }
        // Only visible tools inform both seats' forecasts. The paying
        // player may also know of future uses in hidden zones.
        if bank.program.accounts.iter().any(|a| a.stealth) {
            bank.program.preserve_stealth = rig().filter_map(|p| p.id).any(Self::stealth_breaker);
        }
        bank
    }
}
