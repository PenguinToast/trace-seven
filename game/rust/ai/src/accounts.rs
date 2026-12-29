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
    holder: Holder,
    scope: CreditScope,
    accepts: fn(Spend) -> bool,
    recurring: bool,
    stealth: bool,
    children: Vec<Arc<str>>,
    host: Option<Arc<str>>,
    initial: i64,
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

/// The charge is independent of who pays. Keep the printed target
/// through settlement so the branch can query its actual balances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InstallCharge {
    pub print: PrintId,
    pub due: i64,
}

/// Holds the debits for a particular line of purchases. An empty debit
/// can still follow a free purchase and consume the first install rebate.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub(crate) struct InstallSpend {
    current: Debits,
    opening: Option<Debits>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Holder {
    Identity,
    Installed(Arc<str>),
    Projected(PrintId),
}

impl Holder {
    fn of(p: &Seen) -> Self {
        match p.id {
            Some(id) if p.uid.is_empty() && id.card().kind == Kind::Identity => Self::Identity,
            Some(id) if p.uid.is_empty() => Self::Projected(id),
            _ => Self::Installed(Arc::from(p.uid.as_str())),
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
struct Debits(Vec<(Holder, i64)>);

impl Debits {
    fn amount(&self, holder: &Holder) -> i64 {
        self.0
            .iter()
            .find(|(h, _)| h == holder)
            .map_or(0, |(_, n)| *n)
    }

    fn record(&mut self, holder: &Holder, amount: i64) {
        if let Some((_, n)) = self.0.iter_mut().find(|(uid, _)| uid == holder) {
            *n += amount;
        } else {
            self.0.push((holder.clone(), amount));
        }
    }
}

impl InstallSpend {
    pub(crate) fn opening() -> Self {
        Self {
            opening: Some(Debits::default()),
            ..Self::default()
        }
    }

    fn record(&mut self, holder: &Holder, amount: i64) {
        self.opening
            .as_mut()
            .unwrap_or(&mut self.current)
            .record(holder, amount);
    }

    pub(crate) fn extend(&mut self, paid: &Self) {
        for (holder, n) in &paid.current.0 {
            self.record(holder, *n);
        }
        if let Some(opening) = &paid.opening {
            let after = self.opening.get_or_insert_default();
            for (holder, n) in &opening.0 {
                after.record(holder, *n);
            }
        }
    }

    pub(crate) fn total(&self) -> i64 {
        self.current
            .0
            .iter()
            .chain(self.opening.iter().flat_map(|b| &b.0))
            .map(|(_, n)| n)
            .sum()
    }

    /// Reprice the next action against the surviving rig. A sponsor
    /// leaving play takes its debit with it, never another card's.
    fn apply(&self, funds: &mut AbilityFunds) {
        for (uid, n) in &self.opening.as_ref().unwrap_or(&self.current).0 {
            if let Some(account) = funds.accounts.iter_mut().find(|a| a.holder == *uid) {
                account.remaining = (account.remaining - n).max(0);
            }
        }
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

    /// Enter a follow-up projection with actual debits, including
    /// activations sharing an account with a later install.
    pub(crate) fn spent(&self) -> InstallSpend {
        let mut paid = InstallSpend::default();
        for account in &self.accounts {
            if account.remaining < account.initial {
                paid.record(&account.holder, account.initial - account.remaining);
            }
        }
        paid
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
    pub(crate) fn ordinary_stealth(&self) -> i64 {
        self.ordinary_stealth
    }

    pub(crate) fn set_ordinary_stealth(&mut self, amount: i64) {
        self.ordinary_stealth = amount;
    }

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

    fn consume(&mut self, user: Payer<'_>, amount: i64, stealth: Option<bool>) {
        let unpaid = self.charge(
            amount,
            |a| stealth.is_none_or(|needed| a.stealth == needed) && a.allows(user),
            |_, _| {},
        );
        debug_assert_eq!(unpaid, 0);
    }

    /// Install and activation may draw from the very same holder. A
    /// source's scope orders eligible accounts, it never grants permission.
    pub(crate) fn install(&mut self, charge: InstallCharge) -> i64 {
        self.fund_install(charge, |_, _| {})
    }

    fn fund_install(&mut self, charge: InstallCharge, paid: impl FnMut(&Holder, i64)) -> i64 {
        self.charge(
            charge.due,
            |a| (a.accepts)(Spend::Install(charge.print)),
            paid,
        )
    }

    fn charge(
        &mut self,
        mut amount: i64,
        accepts: impl Fn(&AbilityAccount) -> bool,
        mut paid: impl FnMut(&Holder, i64),
    ) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let mut eligible: Vec<_> = self
            .accounts
            .iter_mut()
            .filter(|a| a.remaining > 0 && accepts(a))
            .collect();
        let mut scopes: Vec<_> = eligible.iter().map(|a| a.scope).collect();
        while amount > 0
            && let Some(i) = CreditScope::first_narrowest(&scopes)
        {
            scopes.remove(i);
            let a = eligible.remove(i);
            let n = amount.min(a.remaining);
            amount -= n;
            a.remaining -= n;
            paid(&a.holder, n);
        }
        amount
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
            } else if d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::CompanionCredits {
                        spend: CompanionSpend::NonConnectionInstall,
                        ..
                    }
                )
            }) {
                (
                    NonConnectionInstall,
                    trace7_rules::pay::CreditSource::companion_install as fn(Spend) -> bool,
                )
            } else {
                return;
            };
        let account = AbilityAccount {
            holder: Holder::of(p),
            initial: remaining,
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
#[derive(Clone, PartialEq, Eq, Hash)]
struct RunAccount {
    /// A proposal has no live installation handle. It enters this
    /// branch once, at the install step, and never matches an old copy.
    holder: Option<Arc<str>>,
    scope: CreditScope,
    remaining: i64,
    target: Option<i64>,
    stealth: bool,
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct RunFunds(Vec<RunAccount>);

/// Open a tactical budget against the eligible holders and settle it
/// once before a retry, a different server, or the end of this plan.
#[derive(Clone, Default)]
pub(crate) struct Visits<'a> {
    pub(crate) accounts: RunFunds,
    site: Option<&'a str>,
}

impl<'a> Visits<'a> {
    pub(crate) fn new(accounts: RunFunds, live: Option<&'a str>) -> Self {
        Self {
            accounts,
            site: live,
        }
    }

    pub(crate) fn enter(&mut self, site: &'a str, held: &mut AbilityFunds) -> i64 {
        debug_assert!(self.site.is_none());
        self.site = Some(site);
        held.set_ordinary_stealth(self.accounts.stealth(site));
        self.accounts.available(site)
    }

    pub(crate) fn leave(&mut self, temporary: &mut i64, held: &mut AbilityFunds) {
        if let Some(site) = self.site.take() {
            self.accounts
                .retain_balances(site, *temporary, held.ordinary_stealth());
        }
        *temporary = 0;
        held.set_ordinary_stealth(0);
    }
}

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
            Some(CreditScope::Any),
        ]
        .into_iter()
        .flatten()
    }

    /// The tactical quote combines expiring grants and hosted credits.
    /// Grants pay first, so the surviving portion of eligible accounts
    /// is capped by that quote's remaining non-pool money. Never add it.
    pub(crate) fn retain_unspent(&mut self, site: &str, left: i64) {
        self.pay(site, (self.available(site) - left.max(0)).max(0));
    }

    /// A mandatory Stealth cost may have bypassed expiring grants.
    /// Carry that physical payment even when the grants still cover the fee.
    pub(crate) fn retain_balances(&mut self, site: &str, left: i64, stealth_left: i64) {
        let remaining = stealth_left.clamp(0, left.max(0));
        let spent = (self.stealth(site) - remaining).max(0);
        self.charge(site, spent, |a| a.stealth);
        self.charge(site, (self.available(site) - left.max(0)).max(0), |a| {
            !a.stealth
        });
    }

    fn eligible<'a>(&'a self, site: &'a str) -> impl Iterator<Item = &'a RunAccount> {
        self.0
            .iter()
            .filter(move |a| Self::scopes(site).any(|scope| scope == a.scope))
    }

    pub(crate) fn available(&self, site: &str) -> i64 {
        self.eligible(site).map(|a| a.remaining).sum()
    }

    pub(crate) fn stealth(&self, site: &str) -> i64 {
        self.eligible(site)
            .filter(|a| a.stealth)
            .map(|a| a.remaining)
            .sum()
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
        // The predicate grants permission. The advice scope is needed
        // only to spend a narrower run-only sponsor before a flexible one.
        match (
            accepts(run_spend("hq")),
            accepts(run_spend("rd")),
            accepts(run_spend("remote")),
        ) {
            (true, true, true) if d.credit_scope == CreditScope::Any => Some(CreditScope::Any),
            (true, true, true) => Some(CreditScope::Run),
            (true, true, false) => Some(CreditScope::CentralRun),
            (true, false, false) => Some(CreditScope::HqRun),
            _ => None,
        }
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
            if old.target.is_none() {
                old.remaining = old.remaining.min(current.remaining);
            }
            true
        });
        next.extend(projected.0.iter().filter(|p| p.holder.is_none()).cloned());
        Self::ordered(next)
    }

    /// Apply a planned purchase on the balances remaining after earlier
    /// visits. A spent flexible sponsor moves its unpaid share to the pool.
    pub(crate) fn purchase(&mut self, paid: &InstallSpend) -> i64 {
        let debits = paid.opening.as_ref().unwrap_or(&paid.current);
        let mut short = 0;
        for account in &mut self.0 {
            let Some(uid) = &account.holder else { continue };
            let holder = if uid.is_empty() {
                Holder::Identity
            } else {
                Holder::Installed(uid.clone())
            };
            let due = debits.amount(&holder);
            short += (due - account.remaining).max(0);
            account.remaining = (account.remaining - due).max(0);
        }
        short
    }

    /// Pass only a bill incurred during the run, after expiring grants.
    /// Return the remainder due from the permanent credit pool.
    pub(crate) fn pay(&mut self, site: &str, fee: i64) -> i64 {
        self.charge(site, fee, |_| true)
    }

    fn charge(&mut self, site: &str, mut fee: i64, accepts: impl Fn(&RunAccount) -> bool) -> i64 {
        for scope in Self::scopes(site) {
            for a in self.0.iter_mut().filter(|a| a.scope == scope && accepts(a)) {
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
        let identity = self.identity_account();
        let accounts = self
            .rig()
            .filter(|p| !p.suppressed)
            .chain(identity.as_ref())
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
                    remaining: self.available_balance(p, d, p.counters.credit, false, self.rig()),
                    target,
                    stealth: p.id.is_some_and(|id| id.card().has_subtype("stealth")),
                })
            })
            .collect::<Vec<_>>();
        RunFunds::ordered(accounts)
    }
}

fn account_text(p: &Seen) -> Option<&'static Definition> {
    p.id?;
    rules(p)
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
            .filter_map(|p| Some((p.ability_print()?, p.counters.credit)));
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
        if let Some(paid) = self.restricted_spend
            && paid.total() > 0
        {
            let used = self
                .rig()
                .filter_map(|p| {
                    let d = account_text(p)?;
                    let accepts = d
                        .bonuses
                        .recurring
                        .map(|r| r.accepts)
                        .or(d.hosted_credits)?;
                    if !accepts(Spend::Ordinary)
                        || !(accepts(Spend::PlayRunEvent) || accepts(Spend::PlayEvent))
                    {
                        return None;
                    }
                    let holder = Holder::of(p);
                    Some(
                        paid.current.amount(&holder)
                            + paid.opening.as_ref().map_or(0, |b| b.amount(&holder)),
                    )
                })
                .sum();
            funds.reserve_shared(used);
        }
        funds.pay(id, charge)
    }

    fn survivors<'a>(
        &'a self,
        retired: Option<&'a Seen>,
    ) -> impl Iterator<Item = &'a Seen> + Clone {
        self.rig()
            .filter(move |p| retired.is_none_or(|old| !crate::leaves_with(old, p)))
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
    pub(crate) fn install_price(
        &self,
        id: PrintId,
        from: InstallFrom,
        retired: Option<&Seen>,
        previous: Option<&InstallSpend>,
    ) -> Option<(i64, InstallSpend)> {
        self.install_price_on(id, from, previous, self.survivors(retired))
    }

    pub(crate) fn install_price_on<'a>(
        &self,
        id: PrintId,
        from: InstallFrom,
        previous: Option<&InstallSpend>,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) -> Option<(i64, InstallSpend)> {
        let charge = self.install_charge_on(id, from, previous.is_some(), rig.clone())?;
        Some(self.install_payment_on(charge, InstallWindow::Current, previous, rig))
    }

    pub(crate) fn install_charge_on<'a>(
        &self,
        id: PrintId,
        from: InstallFrom,
        after_program: bool,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) -> Option<InstallCharge> {
        let window = if after_program {
            InstallWindow::AfterProgram
        } else {
            self.install_window(InstallWindow::Current)
        };
        let due = self.view.projected_install_cost(id, from, window, rig)?;
        Some(InstallCharge { print: id, due })
    }

    /// Forecast an opening purchase or the program found by an opening
    /// tutor. Both consume the same turn's allowance and first-use rebates.
    pub(crate) fn opening_install_price(
        &self,
        id: PrintId,
        retired: Option<&Seen>,
        previous: Option<&InstallSpend>,
    ) -> Option<(i64, InstallSpend)> {
        let window = if previous.is_some() {
            InstallWindow::NextTurnAfterProgram
        } else {
            InstallWindow::NextTurn
        };
        let due = self.install_cost(id, InstallFrom::Standard(0), retired, window)?;
        Some(self.install_payment_on(
            InstallCharge { print: id, due },
            window,
            previous,
            self.survivors(retired),
        ))
    }

    /// A live quote has already applied its discounts and taxes.
    pub(crate) fn install_payment(
        &self,
        id: PrintId,
        due: i64,
        retired: Option<&Seen>,
    ) -> (i64, InstallSpend) {
        self.install_payment_on(
            InstallCharge { print: id, due },
            InstallWindow::Current,
            None,
            self.survivors(retired),
        )
    }

    pub(crate) fn uncommitted_install(
        &self,
        id: PrintId,
        window: InstallWindow,
        offer: Option<&Offer>,
    ) -> Option<i64> {
        let due = match offer {
            Some(a) => cost(a),
            None => self.install_cost(id, InstallFrom::Standard(0), None, window)?,
        };
        Some(
            self.install_payment_on(InstallCharge { print: id, due }, window, None, self.rig())
                .0,
        )
    }

    fn install_payment_on<'a>(
        &self,
        charge: InstallCharge,
        window: InstallWindow,
        previous: Option<&InstallSpend>,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) -> (i64, InstallSpend) {
        let mut spent = previous.cloned().unwrap_or_else(|| {
            if window.next_turn() {
                InstallSpend::opening()
            } else {
                InstallSpend::default()
            }
        });
        if charge.due <= 0 {
            return (0, spent);
        }
        let mut funds = self.purchase_accounts(window, rig);
        spent.apply(&mut funds);
        let due = funds.fund_install(charge, |holder, n| spent.record(holder, n));
        (due, spent)
    }

    fn purchase_accounts<'a>(
        &self,
        window: InstallWindow,
        rig: impl Iterator<Item = &'a Seen> + Clone,
    ) -> AbilityFunds {
        let mut funds = AbilityFunds::default();
        let mut add = |p: &Seen| {
            let Some(d) = account_text(p) else { return };
            // A bare hypothetical rig with no known prior payment must
            // keep unknown current funds reserved until the next refresh.
            let remaining = if self.projected_install.is_some() && self.restricted_spend.is_none() {
                0
            } else {
                p.counters.credit
            };
            let n = self.available_balance(p, d, remaining, window.next_turn(), rig.clone());
            funds.add(p, std::iter::empty(), d, n);
        };
        rig.clone().filter(|p| !p.suppressed).for_each(&mut add);
        if let Some(identity) = self.identity_account() {
            add(&identity);
        }
        funds
    }

    /// The event quote already charged event-only accounts. Its flexible
    /// share also leaves the rig before the next installation.
    pub(crate) fn event_sponsors(&self, shared: i64) -> InstallSpend {
        let mut spent = InstallSpend::default();
        if shared > 0 {
            self.purchase_accounts(InstallWindow::Current, self.rig())
                .charge(
                    shared,
                    |a| (a.accepts)(Spend::Ordinary) && (a.accepts)(Spend::PlayRunEvent),
                    |holder, n| spent.record(holder, n),
                );
        }
        spent
    }

    fn available_balance<'a>(
        &self,
        p: &Seen,
        d: &Definition,
        remaining: i64,
        next_turn: bool,
        rig: impl Iterator<Item = &'a Seen>,
    ) -> i64 {
        let opening = self.restricted_spend.and_then(|s| s.opening.as_ref());
        let holder = self.restricted_spend.map(|_| Holder::of(p));
        let debit = |charges: &Debits| holder.as_ref().map_or(0, |h| charges.amount(h));
        let spent = self.restricted_spend.map_or(0, |s| debit(&s.current));
        let mut available = (remaining - spent).max(0);
        // An opening install consumes the refill. A current install does
        // not. Finite hosted credits pass through this boundary unchanged.
        if (next_turn || opening.is_some())
            && let Some(r) = d.bonuses.recurring
        {
            available = refreshed_credits(available, self.recurring_target(p, r.amount, rig));
        }
        (available - opening.map_or(0, debit)).max(0)
    }

    pub(crate) fn with_payment<T>(
        &self,
        paid: &InstallSpend,
        evaluate: impl FnOnce(&Seat<'_>) -> T,
    ) -> T {
        let mut combined;
        let paid = if let Some(previous) = self.restricted_spend {
            combined = previous.clone();
            combined.extend(paid);
            &combined
        } else {
            paid
        };
        evaluate(&Seat {
            restricted_spend: Some(paid),
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        })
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

    /// Fund a purchase before categorizing the leftover accounts. The
    /// same holder may qualify for ordinary run costs and for an install.
    pub(crate) fn funded_accounts(
        &self,
        site: &Server,
        installed: Option<&Seen>,
        retired: Option<&Seen>,
        paid: &InstallSpend,
    ) -> RunnerAccounts {
        self.with_payment(paid, |s| s.accounts_after(site, installed, retired, false))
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
            self.rig_with(installed)
                .filter(|p| !p.suppressed && retired.is_none_or(|old| !crate::leaves_with(old, p)))
        };
        let identity = self.identity_account();
        for p in rig().chain(identity.as_ref()).filter(|p| {
            next_turn
                || self.restricted_spend.is_some_and(|s| s.opening.is_some())
                || p.counters.credit > 0
        }) {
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
        if bank.program.ordinary_stealth > 0 || bank.program.accounts.iter().any(|a| a.stealth) {
            bank.program.preserve_stealth = rig().filter_map(|p| p.id).any(Self::stealth_breaker);
        }
        bank
    }
}
