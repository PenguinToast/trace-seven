//! A cost is quoted against live balances. If the player reviews the
//! split the original instruction waits, including any queued subroutines.
//! Rejecting a stale payment never partially spends a click or a credit.
mod accounts;
pub(crate) mod corp;
mod recovery;
use super::{Action, Game, Result, Side::Runner, Uid, definition, run::Choice};
use crate::runner::discount::EventPayment;
use crate::{PaymentReason, terms::same_offers};
pub(crate) use accounts::Account;
pub use accounts::{AccessFunding, CreditSource, Purpose, RedirectFunding, Source};
use accounts::{accounts, suggest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use trace7_cards::{Cost, Effect, behavior::Decision};

const INVALID: &str = "Invalid payment";

/// What the committed credit payment buys. Unlike account eligibility
/// (`Purpose`), this distinguishes Corp bills and ordinary steal costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FundingKind {
    Ability,
    Advance,
    Install,
    Ordinary,
    Play,
    RemoveTag,
    Rez,
    Steal,
    Stealth,
    Trace,
    Trash,
}

/// The physical copy and its destination while allocating an install cost.
/// A current storage host is separate from the destination of the install.
pub struct FundedPlacement<'a> {
    pub incoming: &'a crate::Piece,
    pub host: Option<Uid>,
    pub(crate) detached: bool,
}

impl Game {
    pub fn funded_placement(&self) -> Option<FundedPlacement<'_>> {
        self.funding.as_ref()?.placement(self)
    }

    /// Some events load at play time and others when the Runner chooses a
    /// server. The run sees the same reserve in either case. Only the actual
    /// increase belongs to its start, never a second copy of the deposit.
    pub(crate) fn fund_run_event(
        &mut self,
        source: Uid,
        budget: i16,
        started: Option<crate::EventRef>,
    ) -> Result<()> {
        let event = self.piece_mut(source).ok_or(INVALID)?;
        let increase = budget - event.credits;
        if increase > 0 {
            event.credits = budget;
            let card = crate::Source::from(&*event);
            self.record_counter_on(started, card, crate::CounterKind::Credits, increase, budget);
        }
        Ok(())
    }

    /// A balance removed with its bank is neither a payment nor a second
    /// ability. Keep the movement's original physical card and parent.
    pub(crate) fn retire_credits(&mut self, card: crate::Source, amount: i16, public: bool) {
        if amount > 0 {
            self.record_occurrence(crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Credits,
                delta: -amount,
                purpose: Some(if public {
                    crate::CounterPurpose::RetiredBalance
                } else {
                    crate::CounterPurpose::PrivateBalance
                }),
                remaining: 0,
            });
        }
    }

    /// Capture the exact copy and balance before a spent-credit reaction
    /// can empty, move, or trash the bank.
    fn debit_bank(&mut self, uid: Uid, n: i16) -> Result<(crate::Source, i16)> {
        let p = self.piece_mut(uid).ok_or(INVALID)?;
        p.spend_hosted_credits(n)?;
        Ok((crate::Source::from(&*p), p.credits))
    }

    pub(crate) fn clear_hosted_credits(&mut self, uid: Uid) -> Result<()> {
        let n = self.piece(uid).ok_or(INVALID)?.credits;
        if n > 0 {
            let (source, remaining) = self.debit_bank(uid, n)?;
            self.record_counter(source, crate::CounterKind::Credits, -n, remaining);
        }
        Ok(())
    }

    pub(crate) fn collect_credits(
        &mut self,
        side: crate::Side,
        uid: Uid,
        n: i16,
    ) -> Result<Option<crate::EventRef>> {
        let (card, remaining) = self.debit_bank(uid, n)?;
        self.card_income(uid, side, n, crate::Pool::Payout { card, remaining })
    }

    pub(crate) fn add_hosted_credits(&mut self, uid: Uid, n: i16) -> Result<()> {
        self.deposit_credits(uid, n, true)
    }

    /// The debit and the placement are two facts of the same transfer.
    /// A response to spending the last credit can run between them.
    pub(crate) fn deposit_from_pool(&mut self, side: crate::Side, uid: Uid, n: i16) -> Result<()> {
        let debit = self.pay_pool(side, n, crate::PaymentReason::Cost)?;
        self.during_event(debit, |g| g.add_hosted_credits(uid, n))
    }

    pub(crate) fn store_credits(&mut self, uid: Uid, n: i16) -> Result<()> {
        self.deposit_credits(uid, n, false)
    }

    fn deposit_credits(&mut self, uid: Uid, n: i16, loaded: bool) -> Result<()> {
        let p = self.piece_mut(uid).ok_or(INVALID)?;
        if n < 0 {
            return Err(INVALID);
        }
        if n > 0 {
            let remaining = p.credits.checked_add(n).ok_or("Hosted credit limit")?;
            p.credits = remaining;
            let source = crate::Source::from(&*p);
            self.record_credit_deposit(source, n, remaining, loaded);
        }
        Ok(())
    }

    /// Refresh only the shortfall. A larger existing balance is retained
    /// when the printed recurring amount falls between turns.
    pub(crate) fn refill_targets(&self) -> impl Iterator<Item = &crate::Piece> {
        super::runner::active(self)
            .chain(self.corp_sources().filter(|p| p.id.card().side.is_corp()))
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| p.rezzed),
            )
            .filter(|p| {
                let Some(amount) = crate::definition(p.id).and_then(|d| d.recurring_credits())
                else {
                    return false;
                };
                // A rising variable allowance (e.g. more virus counters) is
                // not itself a spend. Only a paid unit can be restored.
                !self.suppressed(p.uid)
                    && (matches!(amount, trace7_cards::bonuses::Balance::Fixed(_))
                        || p.credit_spent > 0)
                    && p.credits < crate::bonus::refill(self, p, amount)
            })
    }

    pub(crate) fn refill_hosted_credits(&mut self, uid: Uid, balance: i16) {
        if let Some(p) = self.piece_mut(uid) {
            p.credit_spent = 0;
            if p.credits >= balance {
                return;
            }
            let delta = balance - p.credits;
            p.credits = balance;
            let source = crate::Source::from(&*p);
            self.with_source(crate::Cause::CardOnly(source), |g| {
                g.record_counter(source, crate::CounterKind::Credits, delta, balance);
            });
        }
    }
}

impl Game {
    /// A credit limit lasts from the pre-run server choice through
    /// any continuation. Losing the last hosted credit cannot lift it.
    pub fn locked_pool_event(&self) -> Option<&crate::Piece> {
        self.runner.resolving.iter().find(|p| {
            p.faceup
                && crate::definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::LockRunnerPool)
                })
        })
    }
}

fn available(g: &Game, purpose: Purpose) -> i16 {
    accounts(g, purpose).fold(0i16, |n, a| n.saturating_add(a.total))
}

/// Same eligible balances as the actual debit. A lock on the Runner's
/// pool does not explain a shortfall for a Stealth-only expense.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shortfall {
    pub available: i16,
    pub pool_lock: Option<crate::PrintId>,
}

pub fn shortfall(g: &Game, purpose: Purpose, cost: i16) -> Option<Shortfall> {
    let available = available(g, purpose);
    (available < cost).then(|| {
        let pool_lock = if g.runner.credits > 0
            && !matches!(purpose, Purpose::Stealth(_))
            && !accounts::blocked(g)
        {
            g.locked_pool_event().map(|card| card.id)
        } else {
            None
        };
        Shortfall {
            available,
            pool_lock,
        }
    })
}

pub(crate) fn trace(g: &Game) -> i16 {
    available(g, Purpose::Trace)
}
pub(crate) fn pay_trace(g: &mut Game, n: i16) -> Result<Option<crate::EventRef>> {
    let receipt = settle_for(g, Purpose::Trace, n, PaymentReason::Trace)?.receipt;
    g.during_event(receipt, |g| g.corp_demand(n));
    Ok(receipt)
}
/// An activation followed by an install can share some but not all sources.
/// Only the activation amount unavailable from exclusive accounts competes
/// with the install. No balances or plans are changed by this quote.
pub(crate) fn shared_install_cost(
    g: &Game,
    source: Uid,
    id: crate::PrintId,
    activation: i16,
) -> i16 {
    shared_cost(
        g,
        Purpose::Ability(source),
        Purpose::Install(id),
        activation,
    )
    .0
}

/// Maximise the funds remaining for a second payment without committing
/// the player to an allocation. Track whether the first payment can earn
/// a Companion reward using an account exclusive to it.
fn shared_cost(g: &Game, first: Purpose, next: Purpose, cost: i16) -> (i16, bool) {
    if cost <= 0 {
        return (0, false);
    }
    let mut shared = cost;
    let mut companion = false;
    for a in accounts(g, first) {
        if !accounts(g, next).any(|b| b.source == a.source) {
            shared = shared.saturating_sub(a.total).max(0);
            companion |= a.companion && a.installed(g);
        }
    }
    (shared, companion)
}

/// Quote the toll before committing an event payment. Neither bad
/// publicity nor the credits provided by starting this run exist yet.
pub(crate) fn initiation_funds(g: &Game, action: &Action, cost: i16) -> i16 {
    let available = ordinary(g);
    let first = match *action {
        Action::Play { uid, .. } if cost > 0 => {
            let Some(p) = g.piece(uid) else { return 0 };
            event_purpose(p.id)
        }
        Action::Ability { uid, .. } if cost > 0 => Purpose::Ability(uid),
        _ => return available,
    };
    let (shared, companion) = shared_cost(g, first, Purpose::Ordinary, cost);
    let mut funds = available.saturating_sub(shared);
    if companion && g.runner_state.companion != Some(g.serial) && g.locked_pool_event().is_none() {
        for p in crate::runner::active(g) {
            if p.used != Some(g.serial)
                && definition(p.id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::CompanionReward)
                })
            {
                funds = funds.saturating_add(1);
            }
        }
    }
    funds.max(0)
}

pub fn ordinary(g: &Game) -> i16 {
    available(g, Purpose::Ordinary)
}
pub fn remove_tag(g: &Game) -> i16 {
    available(g, Purpose::RemoveTag)
}
pub(crate) fn pay_remove_tag(g: &mut Game, cost: i16) -> Result<()> {
    charge(g, Purpose::RemoveTag, cost, PaymentReason::RemoveTag)
}
pub fn trash(g: &Game) -> i16 {
    available(g, Purpose::Trash)
}
pub fn ability(g: &Game, uid: Uid) -> i16 {
    available(g, Purpose::Ability(uid))
}
pub fn stealth(g: &Game, uid: Uid) -> i16 {
    available(g, Purpose::Stealth(uid))
}
pub fn install(g: &Game, id: crate::PrintId) -> i16 {
    available(g, Purpose::Install(id))
}
pub(crate) fn install_credit(g: &Game, p: &crate::Piece, id: crate::PrintId) -> i16 {
    if accounts::blocked(g) {
        return 0;
    }
    Account::card(g, p, Purpose::Install(id), None, None).map_or(0, |a| a.total)
}

pub(crate) fn event_purpose(id: crate::PrintId) -> Purpose {
    if id.card().has_subtype("run") {
        Purpose::PlayRunEvent
    } else {
        Purpose::PlayEvent
    }
}

pub fn event(g: &Game, id: crate::PrintId) -> i16 {
    available(g, event_purpose(id))
}
/// Bind the charge to the actual operation or event before any additional
/// costs. A card played from a private zone may never be announced.
pub(crate) fn play(g: &mut Game, card: crate::Source, n: i16) -> Result<()> {
    let reason = PaymentReason::Play(card);
    match card.print.card().side {
        Runner => charge(g, event_purpose(card.print), n, reason),
        crate::Side::Corp => g.pay_pool(crate::Side::Corp, n, reason).map(|_| ()),
    }
}

/// Payment demanded by a Corp instruction or the additional cost to steal.
pub(crate) fn demand(g: &mut Game, n: i16) -> Result<()> {
    demand_for(g, n, PaymentReason::Cost)
}

pub(crate) fn demand_for(g: &mut Game, n: i16, reason: PaymentReason) -> Result<()> {
    let payment = settle_for(g, Purpose::Ordinary, n, reason)?;
    g.during_event(payment.receipt, |g| g.corp_demand(n));
    Ok(())
}

pub fn debit(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::Ordinary, n, PaymentReason::Cost)
}

pub(crate) fn activation(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::Ordinary, n, PaymentReason::Activation)
}

pub(crate) fn run_toll(g: &mut Game, n: i16, sources: Vec<(crate::Source, u8)>) -> Result<()> {
    let payment = settle_for(g, Purpose::Ordinary, n, PaymentReason::RunToll)?;
    if let Some(debit) = payment.receipt {
        g.record_child(Some(debit), crate::Occurrence::RunToll { sources });
    }
    Ok(())
}

pub(crate) fn steal(
    g: &mut Game,
    fee: i16,
    reason: PaymentReason,
    printed: bool,
    sources: Vec<crate::Source>,
) -> Result<()> {
    let payment = settle_for(g, Purpose::Ordinary, fee, reason)?;
    if let Some(debit) = payment.receipt {
        g.record_child(
            Some(debit),
            crate::Occurrence::StealFees { printed, sources },
        );
    }
    g.during_event(payment.receipt, |g| g.corp_demand(fee));
    Ok(())
}

#[cfg(test)]
pub fn trash_pay(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::Trash, n, PaymentReason::Cost)
}

pub fn ability_pay(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    ability_payment(g, uid, n, false).map(drop)
}

fn ability_funds(source: Uid, stealth: bool) -> Purpose {
    if stealth {
        Purpose::Stealth(source)
    } else {
        Purpose::Ability(source)
    }
}

pub(crate) fn ability_payment(
    g: &mut Game,
    source: Uid,
    cost: i16,
    stealth: bool,
) -> Result<Option<crate::EventRef>> {
    let reason = PaymentReason::Ability { source, stealth };
    settle_for(g, ability_funds(source, stealth), cost, reason).map(|p| p.receipt)
}

pub(crate) fn ability_pay_for(g: &mut Game, uid: Uid, n: i16, reason: PaymentReason) -> Result<()> {
    charge(g, Purpose::Ability(uid), n, reason)
}

pub(crate) fn bypass(
    g: &mut Game,
    uid: Uid,
    amount: i16,
    stealth: bool,
) -> Result<Option<crate::run::BypassCharge>> {
    let purpose = ability_funds(uid, stealth);
    let paid = settle_for(g, purpose, amount, PaymentReason::Bypass)?;
    Ok(paid
        .receipt
        .map(|receipt| crate::run::BypassCharge::Credits {
            first: receipt.id,
            amount: amount.unsigned_abs(),
            stealth,
        }))
}

pub fn stealth_pay(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    ability_payment(g, uid, n, true).map(drop)
}

/// Restricted ability credits cannot necessarily pay for a steal. Quote
/// only the ordinary balances consumed by the default access payment.
pub(crate) fn after_access_payment(g: &Game, source: Uid, cost: i16, stealth: bool) -> i16 {
    let purpose = ability_funds(source, stealth);
    let sources = accounts(g, purpose).collect::<Vec<_>>();
    after_suggested_payment(g, purpose, &sources, cost, accounts(g, Purpose::Ordinary))
}

fn after_suggested_payment(
    g: &Game,
    purpose: Purpose,
    sources: &[Account],
    cost: i16,
    ordinary: impl Iterator<Item = Account>,
) -> i16 {
    let used = suggest(g, purpose, sources, &[], cost).0;
    ordinary.fold(0i16, |left, a| {
        let paid = sources
            .iter()
            .position(|s| s.source == a.source)
            .map_or(0, |i| used[i]);
        left.saturating_add(a.total - paid)
    })
}

pub(crate) fn extra_access(
    g: &mut Game,
    source: Uid,
    cost: i16,
    server: trace7_cards::Central,
    count: u8,
    stealth: bool,
) -> Result<Option<crate::EventRef>> {
    let purpose = ability_funds(source, stealth);
    let reason = PaymentReason::ExtraAccess {
        server,
        count,
        stealth,
    };
    settle_for(g, purpose, cost, reason).map(|p| p.receipt)
}

pub(crate) fn stealth_and_power(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    charge(
        g,
        Purpose::Stealth(uid),
        n,
        PaymentReason::PowerAndStealth(uid),
    )
}

pub(crate) fn install_pay(g: &mut Game, card: crate::Source, n: i16) -> Result<()> {
    charge(
        g,
        Purpose::Install(card.print),
        n,
        PaymentReason::Install(card.uid),
    )
}

pub(crate) fn offered_payment(g: &Game, action: &Action) -> impl Serialize + use<> {
    price(g, action)
}

fn price(g: &Game, action: &Action) -> Option<(Purpose, i16)> {
    quote(g, action, Collection::Full)
}

enum Collection {
    Full,
    Upfront,
}

fn quote(g: &Game, action: &Action, collection: Collection) -> Option<(Purpose, i16)> {
    if let Action::Play { uid, .. } = *action
        && g.side == Runner
        && g.piece(uid)
            .is_some_and(|p| crate::runner::discount::available(g, p).is_some())
    {
        return None;
    }
    if let Some(crate::runner::Pending::CombinedPump { source, fee, .. }) = g.runner_pending
        && let Action::Runner(crate::runner::Choice::Amount(n)) = *action
    {
        return Some((Purpose::Ability(source), n.saturating_add(fee)));
    }
    if let Some(pending) = &g.prevention {
        return pending
            .price(g, action)
            .map(|(uid, n)| (Purpose::Ability(uid), n));
    }
    if let Some(n) = super::run::fees::amount(g, action) {
        return Some((Purpose::Ordinary, n));
    }
    if *action == Action::Answer(true)
        && g.phase == crate::Phase::Run
        && let Some(crate::run::Window::RootFee { price, .. }) = g.run.as_ref().map(|r| r.phase)
    {
        return Some((Purpose::Ordinary, price));
    }
    if *action == Action::RemoveTag {
        return Some((Purpose::RemoveTag, g.remove_tag_price()));
    }
    if let Some((uid, n)) = super::run::stealth_cost(g, action) {
        return Some((Purpose::Stealth(uid), n));
    }
    if let Some(install) = super::runner::install_quote(g, action) {
        if matches!(collection, Collection::Upfront) && install.deferred {
            return None;
        }
        let (id, n) = install.price;
        return Some((Purpose::Install(id), n));
    }
    if let Some((uid, n)) =
        super::runner::ability_price(g, action).or_else(|| super::run::bypass_price(g, action))
    {
        return Some((Purpose::Ability(uid), n));
    }
    match *action {
        Action::Bid(_) if matches!(g.prompt.map(|p| p.effect), Some(Effect::Wager(_))) => None,
        Action::Bid(n) if matches!(g.prompt.map(|p| p.effect), Some(Effect::Psi(_))) => {
            Some((Purpose::Ordinary, n))
        }
        Action::Bid(n) => Some((Purpose::Trace, n)),
        Action::Play { uid, cost } if g.side == Runner => {
            let print = g.piece(uid)?.id;
            if crate::definition(print).is_some_and(|d| d.variable_play_cost()) {
                return None;
            }
            Some((event_purpose(print), cost))
        }
        Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(n)) if g.side == Runner => {
            crate::corp_extra::orders::runner_payment(g, n)
        }
        Action::Encounter(
            Choice::FullBreak { uid, cost, .. }
            | Choice::Pump { uid, cost, .. }
            | Choice::Break { uid, cost, .. }
            | Choice::HostAccess { uid, cost }
            | Choice::RemoveAccess { uid, cost }
            | Choice::Alternate { uid, cost }
            | Choice::PerRow { uid, cost, .. },
        ) => Some((Purpose::Ability(uid), cost)),
        Action::Encounter(Choice::Granted { uid, from, grant }) => {
            let (cost, stealth) = grant.payment(g, uid, from)?;
            Some((
                if stealth {
                    Purpose::Stealth(uid)
                } else {
                    Purpose::Ability(uid)
                },
                cost,
            ))
        }
        Action::Encounter(Choice::Interface(uid)) => {
            let price = g.manual_interface(uid, false)?;
            if !matches!(price.cost, trace7_cards::ice::InterfaceCost::Credits(_)) {
                return None;
            }
            Some((Purpose::Ability(uid), g.interface_fee(price, false)))
        }
        Action::Encounter(Choice::CreditBreak(cost) | Choice::Pay(cost)) => {
            Some((Purpose::Ordinary, cost))
        }
        Action::Encounter(Choice::Trash(cost)) => Some((Purpose::Trash, cost)),
        Action::Encounter(Choice::Steal) => {
            let agenda = g.piece(g.accessed_card()?)?;
            Some((Purpose::Ordinary, g.steal_fee(agenda)))
        }
        Action::Ability { uid, index } => {
            let ability = definition(g.piece(uid)?.id)?.ability(index)?;
            // Swaps commit their payment only after a physical target is chosen.
            if ability.swap_target().is_some() || ability.rehost_price().is_some() {
                return None;
            }
            match g.break_ability_cost(ability) {
                Cost::Pay(cost) | Cost::TrashAndPay(cost) => Some((Purpose::Ability(uid), cost)),
                Cost::ClickThenPay(cost) if g.side == Runner => Some((Purpose::Ability(uid), cost)),
                Cost::ClickAndPay(cost) => Some((Purpose::Ordinary, cost)),
                Cost::Stealth(cost) => Some((Purpose::Stealth(uid), cost)),
                _ => None,
            }
        }
        Action::Select(_) if g.side == Runner => {
            let Effect::Inspect(trace7_cards::selection::Inspection::Save { price, .. }) =
                g.prompt?.effect
            else {
                return None;
            };
            Some((Purpose::Ordinary, price))
        }
        Action::Answer(yes) => {
            let prompt = g.prompt?;
            if yes && let Effect::ExtraAccessForHost { cost, .. } = prompt.effect {
                return Some((Purpose::Ability(prompt.source), cost));
            }
            if yes && let Effect::OfferExtraBreak(price) = prompt.effect {
                return Some((Purpose::Ability(prompt.source), price));
            }
            let Effect::Resolve(event) = prompt.effect else {
                return None;
            };
            let Decision::Choose(choice) = g.decision_for(prompt.source, event).ok()? else {
                return None;
            };
            let branch = choice.branch(yes);
            let purpose = if branch.ability_payment() {
                Purpose::Ability(prompt.source)
            } else {
                Purpose::Ordinary
            };
            Some((purpose, branch.price.credits))
        }
        _ => None,
    }
}

/// An elected payment resumes its original command. For a mandatory
/// payment, the effect that requested it has already left the queue.
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Resume {
    Action(Action),
    Debit,
    Corp(Box<corp::Bill>, crate::Side),
    /// The original selection and any optional costs already resolved.
    /// Only the detached copy's final placement remains.
    Install(Box<crate::Piece>, crate::Side),
    BreakFee(Box<crate::run::BreakFee>),
    /// The Runner already chose a host and made room. Do not reopen
    /// either question or trash any program again when the split resumes.
    ReviewedInstall(Box<crate::Piece>, crate::Side),
    /// A search, granted play or contingent discount has already moved
    /// this event out of its original pile. Only the credit cost remains.
    Event(Box<EventPayment>, crate::Side),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    resume: Resume,
    purpose: Purpose,
    pub cost: i16,
    pub sources: Vec<Account>,
    pub assigned: Vec<i16>,
    /// A split psi bid starts after collection of the first payment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) paid_corp_bid: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) batch: Option<super::run::Batch>,
}

pub struct Advice {
    pub split: Vec<i16>,
    pub warning: Option<crate::PrintId>,
    needs_consent: bool,
}

/// A client's allocation in the committed account order. Forced debits
/// appear in playback but require no further decision from the player.
pub struct Split {
    pub contributions: Vec<(Source, i16)>,
    pub decisions: Vec<i16>,
}

impl Pending {
    pub(crate) fn installation_site(&self) -> Option<&str> {
        let Resume::Corp(bill, _) = &self.resume else {
            return None;
        };
        match bill.as_ref() {
            corp::Bill::Install(plan) => Some(&plan.server),
            _ => None,
        }
    }

    // Both seats present the same order and balances to the player and to
    // automation. A recommendation never bypasses validation or payment.
    fn offer(mut self, g: &mut Game, side: crate::Side) -> Result<()> {
        if g.automation().funding(side, false) {
            let advice = self.advice(g);
            if g.automation().funding(side, advice.needs_consent) {
                self.assigned = advice.split;
                return commit(g, Box::new(self));
            }
        }
        g.funding = Some(Box::new(self));
        Ok(())
    }

    /// A suspended activation must keep the rules the player agreed to
    /// before choosing a funding source. The live adapter authenticates
    /// these terms and checks them on resume without running the action.
    pub fn committed_action(&self) -> Option<&Action> {
        match &self.resume {
            Resume::Action(action) => Some(action),
            Resume::Corp(bill, _) => match &**bill {
                corp::Bill::Rez(_, Some(action)) => Some(action),
                _ => None,
            },
            Resume::Debit
            | Resume::Install(..)
            | Resume::ReviewedInstall(..)
            | Resume::Event(..)
            | Resume::BreakFee(_) => None,
        }
    }

    pub(crate) fn detached_install(&self) -> Option<&crate::Piece> {
        match &self.resume {
            Resume::Install(incoming, _) | Resume::ReviewedInstall(incoming, _) => Some(incoming),
            _ => None,
        }
    }

    pub(crate) fn detached_event(&self) -> Option<&crate::Piece> {
        match &self.resume {
            Resume::Event(payment, _) => Some(&payment.card),
            _ => None,
        }
    }

    /// A rez can collect a separate answer (forfeit, derez or take bad
    /// publicity) before funding. The copy being rezzed owns the bill
    /// even if that answer has its own target or no target at all.
    pub(crate) fn bill_owner(&self) -> Option<Uid> {
        match &self.resume {
            Resume::Corp(bill, _) => Some(bill.source()),
            _ => None,
        }
    }

    /// Only the active account has positional meaning. Bind earlier
    /// assignments to their physical sources even if a menu is reordered.
    pub(crate) fn terms<'a>(&'a self, g: &'a Game) -> impl Serialize + 'a {
        let active = self.sources.get(self.assigned.len()).map(|a| a.source);
        let mut sources: Vec<_> = self
            .sources
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let card = match a.source {
                    Source::Card(uid) => g.piece(uid).map(crate::Source::from),
                    _ => None,
                };
                (a, card, self.assigned.get(i))
            })
            .collect();
        sources.sort_unstable_by_key(|(a, _, _)| match a.source {
            Source::Run => (0, 0),
            Source::Card(uid) => (1, uid),
            Source::Pool => (2, 0),
        });
        (
            &self.resume,
            self.committed_action().map(|action| g.offer_terms(action)),
            self.purpose,
            self.cost,
            active,
            sources,
            &self.batch,
        )
    }

    pub fn is_steal(&self) -> bool {
        matches!(
            self.resume,
            Resume::Action(Action::Encounter(Choice::Steal))
        )
    }

    /// A payment decision focuses the current physical credit source.
    /// For a fungible pool the payer can instead see the authorized target.
    pub fn focus<'g>(&'g self, g: &'g Game) -> Option<&'g crate::Piece> {
        match self.sources.get(self.assigned.len())?.source {
            Source::Card(uid) => g.piece(uid),
            Source::Pool | Source::Run => self.target(g),
        }
    }

    /// A trash cost uses the access projection for its target. It cannot
    /// grant a permanent handle to a card accessed from a hidden zone.
    pub(crate) fn focuses_access(&self) -> bool {
        self.purpose == Purpose::Trash
            && matches!(
                self.sources.get(self.assigned.len()).map(|a| a.source),
                Some(Source::Pool | Source::Run)
            )
    }

    /// Resolve the same physical selection that produced the install price.
    /// A pile choice may already specify the next host while the card still
    /// occupies its old zone. A staged install has already left that zone.
    fn placement<'g>(&'g self, g: &'g Game) -> Option<FundedPlacement<'g>> {
        use crate::runner::{Choice, Pending};
        let Purpose::Install(print) = self.purpose else {
            return None;
        };
        if g.side != Runner {
            return None;
        }
        let (incoming, host, detached) = if let Some(incoming) = self.detached_install() {
            (incoming, incoming.host, true)
        } else if let Some(pick) = crate::runner::install_pick(g, self.committed_action()?) {
            (pick.original, pick.destination(), false)
        } else {
            let pending = g.runner_pending.as_ref()?;
            let incoming = pending.incoming()?;
            let (host, detached) = match (pending, self.committed_action()?) {
                (Pending::Host { .. }, Action::Runner(Choice::Host(uid))) => (Some(*uid), true),
                (
                    Pending::Host { .. } | Pending::Memory { .. } | Pending::VariableInstall { .. },
                    _,
                ) => (incoming.host, true),
                _ => (None, false),
            };
            (incoming, host, detached)
        };
        (incoming.id == print && print.card().side == Runner).then_some(FundedPlacement {
            incoming,
            host,
            detached,
        })
    }

    /// The payer can see the target of a cost as well as the account
    /// currently being allocated. Never link another seat's private card
    /// (e.g. a card accessed from HQ or R&D) through the payment panel.
    pub fn target<'g>(&'g self, g: &'g Game) -> Option<&'g crate::Piece> {
        if matches!(
            self.resume,
            Resume::Action(Action::Encounter(Choice::Pay(_)))
        ) {
            let uid = g.run.as_ref()?.focus?;
            return g
                .piece(uid)
                .filter(|p| p.rezzed && p.id.card().side.is_corp());
        }
        let uid = match (&self.resume, self.purpose) {
            (Resume::Event(payment, _), _) => payment.card.uid,
            (Resume::Corp(bill, _), _) => bill.source(),
            (_, Purpose::Ability(uid) | Purpose::Stealth(uid)) => uid,
            (
                Resume::Action(Action::Play { uid, .. }),
                Purpose::PlayEvent | Purpose::PlayRunEvent,
            ) => *uid,
            (
                Resume::Action(Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(_))),
                Purpose::PlayEvent | Purpose::PlayRunEvent,
            ) => g.prompt?.source,
            (_, Purpose::Install(_)) => return Some(self.placement(g)?.incoming),
            _ => return None,
        };
        g.piece(uid).filter(|p| p.id.card().side == g.side)
    }

    pub fn kind(&self) -> FundingKind {
        if let Resume::Corp(bill, _) = &self.resume {
            return bill.kind();
        }
        if self.is_steal() {
            return FundingKind::Steal;
        }
        match self.purpose {
            Purpose::Ability(_) => FundingKind::Ability,
            Purpose::Stealth(_) => FundingKind::Stealth,
            Purpose::Install(_) => FundingKind::Install,
            Purpose::PlayEvent | Purpose::PlayRunEvent => FundingKind::Play,
            Purpose::Trash => FundingKind::Trash,
            Purpose::Trace => FundingKind::Trace,
            Purpose::Ordinary => FundingKind::Ordinary,
            Purpose::RemoveTag => FundingKind::RemoveTag,
        }
    }
    pub fn owed(&self) -> i16 {
        self.cost - self.assigned.iter().sum::<i16>()
    }
    pub fn suggested(&self, g: &Game) -> Vec<i16> {
        self.advice(g).split
    }
    pub fn advice(&self, g: &Game) -> Advice {
        let remaining = &self.sources[self.assigned.len()..];
        let owed = self.owed();
        // Only a live, rezzed reaction can justify a warning. Once a
        // non-pool credit is committed the payment can no longer avoid it.
        if !matches!(self.resume, Resume::Corp(..))
            && self.assigned.iter().all(|n| *n == 0)
            && g.active_run().is_some()
            && remaining
                .last()
                .is_some_and(|a| a.source == Source::Pool && a.total >= owed)
            && let Some(card) = g.attacked_root_observers(crate::Event::OutsideSpent).next()
        {
            let mut split = vec![0; remaining.len()];
            split[remaining.len() - 1] = owed;
            return Advice {
                split,
                warning: Some(card.id),
                needs_consent: true,
            };
        }
        let (split, needs_consent) = suggest(g, self.purpose, &self.sources, &self.assigned, owed);
        Advice {
            split,
            warning: None,
            needs_consent,
        }
    }
    pub fn rewards(&self, g: &Game, account: Account, suggested: &[i16]) -> Vec<crate::PrintId> {
        if matches!(self.resume, Resume::Corp(..)) {
            return Vec::new();
        }
        let split = self.assigned.iter().chain(suggested).copied();
        let mut rewards = Vec::new();
        for id in accounts::missed_rewards(g, account, &self.sources, split) {
            if !rewards.contains(&id) {
                rewards.push(id);
            }
        }
        rewards
    }

    fn bounds(&self) -> std::ops::RangeInclusive<i16> {
        let row = &self.sources[self.assigned.len()..];
        let Some((a, rest)) = row.split_first() else {
            return 0..=0;
        };
        let min = rest.iter().fold(self.owed(), |n, b| (n - b.total).max(0));
        min..=self.owed().min(a.total)
    }
    pub(crate) fn actions(&self) -> Vec<Action> {
        self.bounds().rev().map(Action::Funding).collect()
    }

    /// Stable source identities, including zero commitments, remain bound to
    /// the quoted prompt. The first unresolved amount must match its MAC.
    pub fn plan(&self, g: &Game, chosen: i16, parts: &[(String, i16)]) -> Result<Split> {
        let remaining = self.sources.get(self.assigned.len()..).ok_or(INVALID)?;
        if parts.len() != remaining.len() {
            return Err(INVALID);
        }
        let mut entries = parts
            .iter()
            .map(|(k, n)| (k.as_str(), *n))
            .collect::<HashMap<_, _>>();
        let mut owed = self.owed();
        let mut decisions = Vec::new();
        let mut contributions = Vec::with_capacity(remaining.len());
        let mut available = remaining.iter().map(|a| i32::from(a.total)).sum::<i32>();
        for (i, a) in remaining.iter().enumerate() {
            let used = entries.remove(a.name(g).as_str()).ok_or(INVALID)?;
            if !(0..=a.total.min(owed)).contains(&used) {
                return Err(INVALID);
            }
            if owed > 0 && available > i32::from(owed) && i + 1 < remaining.len() {
                decisions.push(used);
            }
            contributions.push((a.source, used));
            available -= i32::from(a.total);
            owed -= used;
        }
        if owed != 0 || decisions.first() != Some(&chosen) {
            return Err(INVALID);
        }
        Ok(Split {
            contributions,
            decisions,
        })
    }
}

pub(crate) fn reserve(g: &mut Game, action: &Action) -> Result<bool> {
    if g.side != Runner || g.funding.is_some() {
        return Ok(false);
    }
    let Some((purpose, cost)) = quote(g, action, Collection::Upfront) else {
        return Ok(false);
    };
    let upfront = crate::run::BreakFee::upfront(g, action).unwrap_or(cost);
    review(g, purpose, upfront, Some(action))
}

pub(crate) fn break_fee(g: &mut Game, fee: Box<crate::run::BreakFee>) -> Result<()> {
    let purpose = Purpose::Ability(fee.source.uid);
    let cost = fee.cost;
    let Some(sources) = split_sources(g, purpose, cost, None) else {
        return fee.pay(g);
    };
    Pending {
        resume: Resume::BreakFee(fee),
        purpose,
        cost,
        sources,
        assigned: Vec::new(),
        paid_corp_bid: None,
        batch: None,
    }
    .offer(g, Runner)
}

/// A Corp instruction makes the Runner pay without a separate action.
pub(crate) fn mandatory(g: &mut Game, cost: i16) -> Result<()> {
    mandatory_for(g, Purpose::Ordinary, cost)
}

pub(crate) fn ability_balance(g: &mut Game, source: Uid, cost: i16) -> Result<()> {
    mandatory_for(g, Purpose::Ability(source), cost)
}

fn mandatory_for(g: &mut Game, purpose: Purpose, cost: i16) -> Result<()> {
    if g.side != Runner || g.funding.is_some() {
        return Err(INVALID);
    }
    if review(g, purpose, cost, None)? {
        return Ok(());
    }
    settle_mandatory(g, purpose, cost)
}

/// Both direct payments and accepted splits finish the same instruction.
/// Only a Corp demand earns income, once for the total actually paid.
fn settle_mandatory(g: &mut Game, purpose: Purpose, cost: i16) -> Result<()> {
    match purpose {
        Purpose::Ordinary => demand(g, cost),
        Purpose::Ability(uid) => ability_pay(g, uid, cost),
        _ => Err(INVALID),
    }
}

// Selection happens before programs are trashed. The same accounts must be
// quoted, restored and ultimately charged after the selected programs leave.
fn surviving_accounts<'a>(
    g: &'a Game,
    purpose: Purpose,
    action: Option<&Action>,
) -> impl Iterator<Item = Account> + 'a {
    use crate::runner::{Choice, Pending};
    let (removed, last) = match (&g.runner_pending, purpose) {
        (Some(Pending::Memory { replacing, .. }), Purpose::Install(_)) => {
            let last = match action {
                Some(Action::Runner(Choice::Replace(uid))) => Some(*uid),
                _ => None,
            };
            (replacing.as_slice(), last)
        }
        _ => (&[][..], None),
    };
    accounts(g, purpose).filter(move |a| {
        let Source::Card(uid) = a.source else {
            return true;
        };
        // Replacing a host also removes its entire program tree. Use the
        // same survivor set as the install quote for manual and saved splits.
        (removed.is_empty() && last.is_none())
            || g.piece(uid)
                .is_some_and(|p| !crate::runner::program_hosts::leaving(g, p, removed, last))
    })
}

fn split_sources(
    g: &Game,
    purpose: Purpose,
    cost: i16,
    action: Option<&Action>,
) -> Option<Vec<Account>> {
    if cost <= 0 {
        return None;
    }
    let mut offered = surviving_accounts(g, purpose, action);
    let (a, b) = (offered.next()?, offered.next()?);
    let sources = [a, b].into_iter().chain(offered).collect::<Vec<_>>();
    (sources.iter().map(|a| i32::from(a.total)).sum::<i32>() > i32::from(cost)).then_some(sources)
}

/// Sacrifices and replacement trash can change the available accounts.
/// A detached payment resumes at exactly the step that requested funding.
pub(crate) fn deferred_install(
    g: &mut Game,
    incoming: crate::Piece,
    stage: crate::runner::InstallStage,
) -> Result<()> {
    use crate::runner::InstallStage;
    let cost = crate::runner::cost(g, &incoming);
    let purpose = Purpose::Install(incoming.id);
    let Some(sources) = split_sources(g, purpose, cost, None) else {
        return stage.finish(g, incoming);
    };
    let prior = std::mem::replace(&mut g.side, Runner);
    Pending {
        resume: match stage {
            InstallStage::AfterDiscount => Resume::Install(Box::new(incoming), prior),
            InstallStage::AfterReplacements => Resume::ReviewedInstall(Box::new(incoming), prior),
        },
        purpose,
        cost,
        sources,
        assigned: Vec::new(),
        paid_corp_bid: None,
        batch: None,
    }
    .offer(g, Runner)
}

/// Direct plays can already have an authorized allocation. Search grants
/// and contingent discounts instead reach their first firm price here.
pub(crate) fn fund_event(g: &mut Game, event: EventPayment) -> Result<()> {
    if g.funding.is_some() {
        return event.finish(g);
    }
    let purpose = event_purpose(event.card.id);
    let cost = event.cost;
    let Some(sources) = split_sources(g, purpose, cost, None) else {
        return event.finish(g);
    };
    let prior = std::mem::replace(&mut g.side, Runner);
    Pending {
        resume: Resume::Event(Box::new(event), prior),
        purpose,
        cost,
        sources,
        assigned: Vec::new(),
        paid_corp_bid: None,
        batch: None,
    }
    .offer(g, Runner)
}

fn review(g: &mut Game, purpose: Purpose, cost: i16, action: Option<&Action>) -> Result<bool> {
    let Some(sources) = split_sources(g, purpose, cost, action) else {
        return Ok(false);
    };
    let paid_corp_bid = match (action, g.prompt.map(|p| p.effect)) {
        (Some(Action::Bid(_)), Some(Effect::Psi(Some(corp)))) => {
            crate::psi::collect_corp(g, corp)?;
            Some(corp)
        }
        _ => None,
    };
    Pending {
        paid_corp_bid,
        resume: action.map_or(Resume::Debit, |a| Resume::Action(a.clone())),
        purpose,
        cost,
        sources,
        assigned: Vec::new(),
        batch: None,
    }
    .offer(g, Runner)?;
    Ok(true)
}

/// Check untrusted lengths and assignments before any menu indexes or sums
/// them. The current source is the next entry in the *saved* quote. Live
/// cards can change traversal order without moving a single commitment.
fn validate_accounts(g: &Game, pending: &Pending) -> Result<std::ops::RangeInclusive<i16>> {
    if pending.cost <= 0 || pending.assigned.len() >= pending.sources.len() {
        return Err(INVALID);
    }
    if !pending.fixed_accounts(g) {
        return Err(INVALID);
    }
    let mut owed = pending.cost;
    for (&used, source) in pending.assigned.iter().zip(&pending.sources) {
        if used < 0 || used > source.total || used >= owed {
            return Err(INVALID);
        }
        owed -= used;
    }
    let paid = match (&pending.resume, g.prompt.map(|p| p.effect)) {
        (Resume::Action(Action::Bid(_)), Some(Effect::Psi(Some(n)))) => Some(n),
        _ => None,
    };
    if pending.paid_corp_bid != paid {
        return Err(INVALID);
    }
    let live = match &pending.resume {
        Resume::Corp(bill, _) => {
            pending.purpose == Purpose::Ordinary && bill.valid(g, &pending.sources)
        }
        _ => {
            g.side == Runner
                && same_offers(
                    &pending.sources,
                    surviving_accounts(g, pending.purpose, pending.committed_action()),
                )
        }
    };
    if !live {
        return Err(INVALID);
    }
    if let Resume::Action(action) = &pending.resume {
        let (purpose, total) = price(g, action).ok_or(INVALID)?;
        // A previously combined quote remains one authorized payment.
        if purpose != pending.purpose
            || (total != pending.cost
                && crate::run::BreakFee::upfront(g, action) != Some(pending.cost))
        {
            return Err(INVALID);
        }
    }
    if let Resume::BreakFee(fee) = &pending.resume
        && (pending.purpose != Purpose::Ability(fee.source.uid)
            || pending.cost != fee.cost
            || !fee.valid(g, pending.batch.as_ref()))
    {
        return Err(INVALID);
    }
    if let Some(incoming) = pending.detached_install()
        && (pending.purpose != Purpose::Install(incoming.id)
            || incoming.id.card().side != Runner
            || pending.cost != crate::runner::cost(g, incoming)
            || !pending
                .install_stage()
                .is_some_and(|stage| stage.ready(g, incoming))
            || g.piece_outside_payment(incoming.uid).is_some())
    {
        return Err(INVALID);
    }
    if let Resume::Event(payment, _) = &pending.resume
        && (pending.purpose != event_purpose(payment.card.id)
            || pending.cost != payment.cost
            || payment.card.id.card().side != Runner
            || payment.card.id.card().kind != crate::Kind::Event
            || g.piece_outside_payment(payment.card.uid).is_some())
    {
        return Err(INVALID);
    }
    let bounds = pending.bounds();
    if bounds.start() >= bounds.end() {
        return Err(INVALID);
    }
    Ok(bounds)
}

impl Pending {
    fn install_stage(&self) -> Option<crate::runner::InstallStage> {
        use crate::runner::InstallStage;
        match self.resume {
            Resume::Install(..) => Some(InstallStage::AfterDiscount),
            Resume::ReviewedInstall(..) => Some(InstallStage::AfterReplacements),
            _ => None,
        }
    }

    /// Physical accounts may change traversal order. The run, its funding
    /// event and the residual pool have fixed positions in every saved bill.
    /// Check these before accepting a choice and again at a deferred debit.
    fn fixed_accounts(&self, g: &Game) -> bool {
        let event_index = usize::from(
            self.sources
                .first()
                .is_some_and(|a| a.source == Source::Run),
        );
        self.sources
            .iter()
            .enumerate()
            .all(|(i, account)| match account.source {
                Source::Run => i == 0,
                // A pool-locking event can keep funding a follow-up run.
                // A Current also lives in the resolving zone but supplies
                // an ordinary recurring bank alongside installed cards.
                Source::Card(uid)
                    if g.runner.resolving.iter().any(|p| p.uid == uid)
                        && g.current(Runner).is_none_or(|p| p.uid != uid) =>
                {
                    i == event_index
                }
                Source::Pool => i + 1 == self.sources.len(),
                Source::Card(_) => true,
            })
    }

    fn matches_debit(&self, g: &Game, purpose: Purpose, cost: i16) -> bool {
        self.purpose == purpose
            && self.cost == cost
            && self.fixed_accounts(g)
            && same_offers(&self.sources, accounts(g, purpose))
    }
}

// When the Corp is choosing a replacement, the Runner has already
// allocated every credit. No account is open and the install action
// is no longer in the menu. Validate the same debit that will resume.
fn validate_install_split(g: &Game) -> Result<()> {
    let mut reserved = g.queue.iter().filter_map(|task| match task {
        crate::effects::Task::AfterProgramTrash {
            incoming,
            funding: Some(p),
        } => Some((incoming, p)),
        _ => None,
    });
    let Some((incoming, p)) = reserved.next() else {
        return Ok(());
    };
    if reserved.next().is_some()
        || g.funding.is_some()
        || !matches!(p.resume, Resume::Debit)
        || p.batch.is_some()
        || p.paid_corp_bid.is_some()
        || p.cost <= 0
        || p.sources.len() < 2
        || !p.matches_debit(
            g,
            Purpose::Install(incoming.id),
            crate::runner::cost(g, incoming),
        )
    {
        return Err(INVALID);
    }
    validate_split(&p.sources, &p.assigned, p.cost)
}

/// Refuse to authenticate corrupt account identities, balances, or
/// reservations. The live validation below also checks the parent action
/// after temporarily removing the funding question.
pub fn validate_commitment(g: &Game) -> Result<()> {
    if let Some(pending) = &g.funding {
        validate_accounts(g, pending)?;
    }
    validate_install_split(g)
}

fn validate_open(g: &Game, pending: &Pending) -> Result<std::ops::RangeInclusive<i16>> {
    let bounds = validate_accounts(g, pending)?;
    if let Resume::Action(action) = &pending.resume
        && !g.actions().contains(action)
    {
        return Err(INVALID);
    }
    if let Some(batch) = &pending.batch
        && !matches!(pending.resume, Resume::BreakFee(_))
    {
        let Resume::Action(action) = &pending.resume else {
            return Err(INVALID);
        };
        batch.validate(g, action)?;
    }
    Ok(bounds)
}

/// Price and menu checks require the underlying offer rather than the
/// nested funding question. Historical playback never enters this path.
pub(crate) fn validate_pending(g: &mut Game) -> Result<()> {
    validate_install_split(g)?;
    let Some(pending) = g.funding.take() else {
        return Ok(());
    };
    let valid = validate_open(g, &pending);
    g.funding = Some(pending);
    valid.map(|_| ())
}

pub(crate) fn resume(g: &mut Game, amount: i16) -> Result<()> {
    let mut pending = g.funding.take().ok_or(INVALID)?;
    if !validate_open(g, &pending).is_ok_and(|bounds| bounds.contains(&amount)) {
        g.funding = Some(pending);
        return Err(INVALID);
    }
    pending.assigned.push(amount);
    while pending.owed() > 0 {
        let bounds = pending.bounds();
        if bounds.start() != bounds.end() {
            g.funding = Some(pending);
            return Ok(());
        }
        if pending.assigned.len() == pending.sources.len() {
            return Err(INVALID);
        }
        pending.assigned.push(*bounds.end());
    }
    pending.assigned.resize(pending.sources.len(), 0);
    commit(g, pending)
}

fn validate_split(sources: &[Account], used: &[i16], cost: i16) -> Result<()> {
    if sources.len() != used.len()
        || used.iter().map(|n| i32::from(*n)).sum::<i32>() != i32::from(cost)
        || sources
            .iter()
            .zip(used)
            .any(|(a, n)| !(0..=a.total).contains(n))
    {
        return Err(INVALID);
    }
    Ok(())
}

fn commit(g: &mut Game, mut pending: Box<Pending>) -> Result<()> {
    let batch = pending.batch.take();
    let stage = pending.install_stage();
    let resume = std::mem::replace(&mut pending.resume, Resume::Debit);
    let cost = pending.cost;
    match resume {
        Resume::Corp(bill, side) => return bill.finish(g, &pending, side),
        Resume::Install(incoming, side) | Resume::ReviewedInstall(incoming, side) => {
            g.side = side;
            g.funding = Some(pending);
            stage.ok_or(INVALID)?.finish(g, *incoming)?;
        }
        Resume::Event(payment, side) => {
            g.side = side;
            g.funding = Some(pending);
            payment.finish(g)?;
        }
        Resume::Action(action) => {
            g.funding = Some(pending);
            g.advance(action)?;
        }
        Resume::BreakFee(fee) => {
            g.funding = Some(pending);
            fee.pay(g)?;
        }
        Resume::Debit => {
            let purpose = pending.purpose;
            g.funding = Some(pending);
            settle_mandatory(g, purpose, cost)?;
        }
    }
    if g.funding.is_some() {
        return Err("Payment did not settle");
    }
    if let Some(batch) = batch {
        batch.finish(g)?;
    }
    Ok(())
}

fn charge(g: &mut Game, purpose: Purpose, cost: i16, reason: PaymentReason) -> Result<()> {
    settle_for(g, purpose, cost, reason).map(|_| ())
}

pub(crate) fn pay_and_check_stealth(g: &mut Game, uid: Uid, price: i16) -> Result<bool> {
    settle_for(
        g,
        Purpose::Ability(uid),
        price,
        PaymentReason::Ability {
            source: uid,
            stealth: false,
        },
    )
    .map(|payment| payment.stealth)
}

pub(crate) fn pump(
    g: &mut Game,
    uid: Uid,
    price: i16,
    amount: i16,
) -> Result<Option<crate::EventRef>> {
    settle_for(g, Purpose::Ability(uid), price, PaymentReason::Pump(amount))
        .map(|payment| payment.receipt)
}

#[derive(Default)]
struct Payment {
    stealth: bool,
    // A single activation may draw on several accounts. Link its effect
    // to the first funded account in the authorized quote, never to a
    // reaction which spending that credit might itself trigger.
    receipt: Option<crate::EventRef>,
}

pub(crate) fn pay_receipt(g: &mut Game, cost: i16, reason: PaymentReason) -> Result<()> {
    if matches!(reason, PaymentReason::Trash { .. }) {
        charge(g, Purpose::Trash, cost, reason)
    } else {
        demand_for(g, cost, reason)
    }
}

/// One price may draw on several accounts. For a standalone payment all
/// shares reference its first debit. For a payment claimed by a subsequent
/// result every account retains that purpose and physical target instead.
/// Sharing a price does not make one debit the cause of the next.
struct Charge {
    reason: PaymentReason,
    first: Option<crate::EventRef>,
}

impl Charge {
    fn new(reason: PaymentReason) -> Self {
        Self {
            reason,
            first: None,
        }
    }

    fn purpose(&self) -> PaymentReason {
        if let Some(first) = self.first
            && (self.reason.standalone() || self.reason == PaymentReason::Bypass)
        {
            return PaymentReason::FundingShare(first.id);
        }
        self.reason
    }

    fn spend(
        &mut self,
        g: &mut Game,
        side: crate::Side,
        source: Source,
        n: i16,
    ) -> Result<Option<crate::EventRef>> {
        if n == 0 {
            return Ok(None);
        }
        let purpose = self.purpose();
        let debit = match source {
            Source::Pool => g.pay_pool(side, n, purpose)?,
            Source::Run => {
                let run = g
                    .active_run_mut()
                    .filter(|r| side == Runner && (1..=r.credits).contains(&n))
                    .ok_or(INVALID)?;
                run.credits -= n;
                g.record_payment(side, crate::Pool::Run, n, purpose)
            }
            Source::Card(uid) => {
                let (card, remaining) = g.debit_bank(uid, n)?;
                g.record_payment(side, crate::Pool::Hosted { card, remaining }, n, purpose)
            }
        };
        self.first = self.first.or(debit);
        Ok(debit)
    }
}

/// Each first-use reaction belongs to the specific account that earned
/// it. The receipt for the entire split may belong to an earlier debit,
/// e.g. temporary run credits before credits on an installed card.
fn observe_card_spend(
    g: &mut Game,
    account: Account,
    uid: Uid,
    debit: Option<crate::EventRef>,
    triggers: &mut Vec<crate::runner::Trigger>,
) {
    use crate::Event;
    let first_hardware = g.note_first_run_hardware_use(uid);
    let first_stealth = account.stealth
        && g.active_run_mut()
            .is_some_and(|run| !std::mem::replace(&mut run.spent_stealth, true));
    let installed = account.installed(g);
    let first_installed =
        installed && !std::mem::replace(&mut g.runner_state.installed_spend, true);
    let first_companion = installed
        && account.companion
        && g.runner_state.companion.replace(g.serial) != Some(g.serial);
    let events = [
        first_hardware.then_some(Event::FirstRunHardwareUse),
        first_stealth.then_some(Event::FirstStealthSpend),
        first_installed.then_some(Event::FirstInstalledSpend),
        first_companion.then_some(Event::FirstCompanion),
    ];
    if events.iter().any(Option::is_some) {
        crate::runner::collect_observers(g, &events, debit, triggers);
    }
}

fn settle_for(g: &mut Game, purpose: Purpose, cost: i16, reason: PaymentReason) -> Result<Payment> {
    if cost == 0 {
        return Ok(Payment::default());
    }
    if cost < 0 || accounts::blocked(g) {
        return Err(INVALID);
    }
    let mut charge = Charge::new(reason);
    if g.funding.is_none()
        && !matches!(purpose, Purpose::Stealth(_))
        && !g.runner.resolving.iter().any(|p| p.credits > 0)
        && g.locked_pool_event().is_none()
        && g.runner.identity.credits == 0
        && !g.rig.iter().any(|p| p.faceup && p.credits > 0)
    {
        let paid = g.active_run().map_or(0, |r| r.credits.min(cost));
        // Keep the same bank order and causal links as an explicit split.
        if cost - paid > g.runner.credits {
            return Err(INVALID);
        }
        let run = charge.spend(g, Runner, Source::Run, paid)?;
        charge.spend(g, Runner, Source::Pool, cost - paid)?;
        if paid > 0 {
            g.queue_outside_spend(run, Vec::new())?;
        }
        return Ok(Payment {
            stealth: false,
            receipt: charge.first,
        });
    }
    // Allocation positions belong to the frozen quote. Revalidate against
    // live accounts, then debit in exactly the order the player authorized.
    let (sources, used) = match g.funding.take() {
        Some(p) if p.matches_debit(g, purpose, cost) => (p.sources, p.assigned),
        Some(_) => return Err(INVALID),
        None => {
            let sources = accounts(g, purpose).collect::<Vec<_>>();
            let used = suggest(g, purpose, &sources, &[], cost).0;
            (sources, used)
        }
    };
    validate_split(&sources, &used, cost)?;
    let mut emptied = Vec::new();
    let mut triggers = Vec::new();
    let mut stealth = false;
    let mut outside = false;
    let mut outside_receipt = None;
    for (a, n) in sources.into_iter().zip(used) {
        if n == 0 {
            continue;
        }
        let debit = charge.spend(g, Runner, a.source, n)?;
        if let Source::Card(uid) = a.source {
            stealth |= a.stealth;
            g.record_program_use(uid);
            observe_card_spend(g, a, uid, debit, &mut triggers);
            if g.piece(uid)
                .is_some_and(|p| g.matches_trigger(p, crate::Event::CreditSpentTurnEnded))
            {
                g.piece_mut(uid).ok_or("Missing credit source")?.used = Some(g.serial);
            }
            if a.empty && n == a.total {
                emptied.push((uid, debit))
            }
        }
        if !outside && !matches!(a.source, Source::Pool) {
            outside = true;
            outside_receipt = debit;
        }
    }
    // Emptying a bank and spending from an installed card are
    // simultaneous payment reactions. Each retains the debit it saw.
    for (uid, parent) in emptied {
        if let Some(mut trigger) = g
            .piece(uid)
            .and_then(|p| crate::runner::Trigger::new(g, p, crate::Event::Emptied, None))
        {
            trigger.parent = parent;
            triggers.push(trigger);
        }
    }
    if outside {
        g.queue_outside_spend(outside_receipt, triggers)?;
    }
    Ok(Payment {
        stealth,
        receipt: charge.first,
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[test]
fn payment_authorization_keeps_unselected_sources_unordered_but_binds_the_next_debit() {
    use crate::test_support::{install, table};
    let mut g = table();
    let source = install(&mut g, "azimat");
    let mut pending = Pending {
        paid_corp_bid: None,
        resume: Resume::Debit,
        purpose: Purpose::Trash,
        cost: 3,
        sources: vec![
            Account::new(Source::Run, 2),
            Account::new(Source::Card(source), 2),
            Account::new(Source::Pool, 5),
        ],
        assigned: vec![],
        batch: None,
    };
    let quote = |p: &Pending| serde_json::to_vec(&p.terms(&g)).unwrap();
    let original = quote(&pending);
    pending.sources.swap(1, 2);
    assert_eq!(quote(&pending), original);
    pending.cost += 1;
    assert_ne!(quote(&pending), original);
    pending.cost -= 1;
    pending.sources.swap(0, 1);
    assert_ne!(quote(&pending), original);
    pending.sources.swap(0, 1);
    pending.assigned.push(0);
    assert_ne!(quote(&pending), original);
}
