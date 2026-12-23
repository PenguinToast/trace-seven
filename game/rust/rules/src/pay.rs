//! A cost is quoted against live balances. If the player reviews the
//! split the original instruction waits, including any queued subroutines.
//! Rejecting a stale payment never partially spends a click or a credit.
mod accounts;
pub(crate) mod corp;
use super::{Action, Game, Result, Side::Runner, Uid, definition, run::Choice};
pub(crate) use accounts::{Account, Source};
use accounts::{Purpose, accounts, suggest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use trace7_cards::{Cost, Effect, behavior::Decision};

const INVALID: &str = "Invalid payment";

impl Game {
    /// Capture the exact copy and balance before a spent-credit reaction
    /// can empty, move, or trash the bank.
    fn debit_bank(&mut self, uid: Uid, n: i16) -> Result<(crate::Source, i16)> {
        let p = self.piece_mut(uid).ok_or(INVALID)?;
        p.spend_hosted_credits(n)?;
        Ok((crate::Source::from(&*p), p.credits))
    }

    fn pay_hosted(&mut self, side: crate::Side, uid: Uid, n: i16) -> Result<()> {
        let (card, remaining) = self.debit_bank(uid, n)?;
        self.record_payment(side, crate::Pool::Hosted { card, remaining }, n);
        Ok(())
    }

    pub(crate) fn collect_credits(&mut self, side: crate::Side, uid: Uid, n: i16) -> Result<()> {
        let (card, remaining) = self.debit_bank(uid, n)?;
        self.card_income(uid, side, n, crate::Pool::Payout { card, remaining })
    }

    pub(crate) fn add_hosted_credits(&mut self, uid: Uid, n: i16) -> Result<()> {
        let p = self.piece_mut(uid).ok_or(INVALID)?;
        if n < 0 {
            return Err(INVALID);
        }
        if n > 0 {
            let remaining = p.credits.checked_add(n).ok_or("Hosted credit limit")?;
            p.credits = remaining;
            let source = crate::Source::from(&*p);
            self.record_counter(source, crate::CounterKind::Credits, n, remaining);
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
            self.record_counter(source, crate::CounterKind::Credits, delta, balance);
        }
    }
}

fn available(g: &Game, purpose: Purpose) -> i16 {
    accounts(g, purpose).fold(0i16, |n, a| n.saturating_add(a.total))
}
pub(crate) fn trace(g: &Game) -> i16 {
    available(g, Purpose::Trace)
}
pub(crate) fn pay_trace(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::Trace, n)
}
pub fn ordinary(g: &Game) -> i16 {
    available(g, Purpose::Ordinary)
}
pub fn remove_tag(g: &Game) -> i16 {
    available(g, Purpose::RemoveTag)
}
pub(crate) fn pay_remove_tag(g: &mut Game, cost: i16) -> Result<()> {
    charge(g, Purpose::RemoveTag, cost)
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
    Account::card(g, p, Purpose::Install(id), None).map_or(0, |a| a.total)
}

fn event_purpose(id: crate::PrintId) -> Purpose {
    if id.card().has_subtype("run") {
        Purpose::PlayRunEvent
    } else {
        Purpose::PlayEvent
    }
}

pub fn event(g: &Game, id: crate::PrintId) -> i16 {
    available(g, event_purpose(id))
}
pub fn event_pay(g: &mut Game, id: crate::PrintId, n: i16) -> Result<()> {
    charge(g, event_purpose(id), n)
}

/// Payment demanded by a Corp instruction or the additional cost to steal.
pub(crate) fn demand(g: &mut Game, n: i16) -> Result<()> {
    debit(g, n)?;
    g.corp_demand(n);
    Ok(())
}

pub fn debit(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::Ordinary, n)
}
pub fn trash_pay(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::Trash, n)
}
pub fn ability_pay(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    charge(g, Purpose::Ability(uid), n)
}
pub fn stealth_pay(g: &mut Game, uid: Uid, n: i16) -> Result<()> {
    charge(g, Purpose::Stealth(uid), n)
}
pub fn install_pay(g: &mut Game, id: crate::PrintId, n: i16) -> Result<()> {
    charge(g, Purpose::Install(id), n)
}

fn price(g: &Game, action: &Action) -> Option<(Purpose, i16)> {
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
    if let Some((id, n)) = super::runner::install_price(g, action) {
        return Some((Purpose::Install(id), n));
    }
    if let Some((uid, n)) =
        super::runner::ability_price(g, action).or_else(|| super::run::bypass_price(g, action))
    {
        return Some((Purpose::Ability(uid), n));
    }
    match *action {
        Action::Bid(n) if matches!(g.prompt.map(|p| p.effect), Some(Effect::Psi(_))) => {
            Some((Purpose::Ordinary, n))
        }
        Action::Bid(n) => Some((Purpose::Trace, n)),
        Action::Play { uid, cost } if g.side == Runner => {
            Some((event_purpose(g.piece(uid)?.id), cost))
        }
        Action::Encounter(
            Choice::FullBreak { uid, cost, .. }
            | Choice::Pump { uid, cost, .. }
            | Choice::Break { uid, cost, .. }
            | Choice::HostAccess { uid, cost }
            | Choice::Alternate { uid, cost }
            | Choice::PerRow { uid, cost, .. },
        ) => Some((Purpose::Ability(uid), cost)),
        Action::Encounter(Choice::Granted { uid, from, grant }) => {
            let (cost, stealth) = grant.payment(g, from)?;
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
            let agenda = g.piece(g.run.as_ref()?.access?)?;
            Some((Purpose::Ordinary, g.steal_fee(agenda)))
        }
        Action::Ability { uid, index } => {
            let ability = definition(g.piece(uid)?.id)?.abilities.get(index)?;
            // Swaps commit their payment only after a physical target is chosen.
            if ability.swap_target().is_some() || ability.rehost_price().is_some() {
                return None;
            }
            match ability.cost {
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
            let Effect::Resolve(event) = prompt.effect else {
                return None;
            };
            let Decision::Choose(choice) = g.decision_for(prompt.source, event).ok()? else {
                return None;
            };
            let branch = choice.branch(yes);
            let purpose = if branch.ability_payment {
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    resume: Resume,
    purpose: Purpose,
    pub(crate) cost: i16,
    pub(crate) sources: Vec<Account>,
    pub(crate) assigned: Vec<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) batch: Option<super::run::Batch>,
}

impl Pending {
    pub(crate) fn is_steal(&self) -> bool {
        matches!(
            self.resume,
            Resume::Action(Action::Encounter(Choice::Steal))
        )
    }

    pub(crate) fn corp_source(&self) -> Option<Uid> {
        match &self.resume {
            Resume::Corp(bill, _) => Some(bill.source()),
            _ => None,
        }
    }

    pub(crate) fn reason(&self) -> &'static str {
        if let Resume::Corp(bill, _) = &self.resume {
            return bill.reason();
        }
        if self.is_steal() {
            return "Steal cost";
        }
        match self.purpose {
            Purpose::Install(_) => "Install",
            Purpose::PlayEvent | Purpose::PlayRunEvent => "Play",
            Purpose::Trash => "Trash",
            _ => "Payment",
        }
    }
    pub(crate) fn owed(&self) -> i16 {
        self.cost - self.assigned.iter().sum::<i16>()
    }
    pub(crate) fn suggested(&self, g: &Game) -> Vec<i16> {
        suggest(g, &self.sources[self.assigned.len()..], self.owed()).0
    }
    pub(crate) fn rewards(
        &self,
        g: &Game,
        account: Account,
        suggested: &[i16],
    ) -> Vec<crate::PrintId> {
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
    pub fn plan(&self, g: &Game, chosen: i16, parts: &[(String, i16)]) -> Result<Vec<i16>> {
        let remaining = &self.sources[self.assigned.len()..];
        if parts.len() != remaining.len() {
            return Err(INVALID);
        }
        let mut entries = parts
            .iter()
            .map(|(k, n)| (k.as_str(), *n))
            .collect::<HashMap<_, _>>();
        let mut owed = self.owed();
        let mut decisions = Vec::new();
        let mut available = remaining.iter().map(|a| i32::from(a.total)).sum::<i32>();
        for (i, a) in remaining.iter().enumerate() {
            let used = entries.remove(a.name(g).as_str()).ok_or(INVALID)?;
            if !(0..=a.total.min(owed)).contains(&used) {
                return Err(INVALID);
            }
            if owed > 0 && available > i32::from(owed) && i + 1 < remaining.len() {
                decisions.push(used);
            }
            available -= i32::from(a.total);
            owed -= used;
        }
        if owed != 0 || decisions.first() != Some(&chosen) {
            return Err(INVALID);
        }
        Ok(decisions)
    }
}

pub(crate) fn reserve(g: &mut Game, action: &Action) -> bool {
    if g.side != Runner || g.funding.is_some() {
        return false;
    }
    let Some((purpose, cost)) = price(g, action) else {
        return false;
    };
    review(g, purpose, cost, Some(action))
}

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
    if review(g, purpose, cost, None) {
        return Ok(());
    }
    charge(g, purpose, cost)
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
        !matches!(a.source, Source::Card(uid)
        if last == Some(uid) || removed.contains(&uid))
    })
}

fn review(g: &mut Game, purpose: Purpose, cost: i16, action: Option<&Action>) -> bool {
    if cost <= 0 {
        return false;
    }
    let mut offered = surviving_accounts(g, purpose, action);
    let (Some(a), Some(b)) = (offered.next(), offered.next()) else {
        return false;
    };
    let sources = [a, b].into_iter().chain(offered).collect::<Vec<_>>();
    if sources.iter().map(|a| i32::from(a.total)).sum::<i32>() <= i32::from(cost)
        || (!g.manual_funding[Runner as usize] && !suggest(g, &sources, cost).1)
    {
        return false;
    }
    g.funding = Some(Box::new(Pending {
        resume: action.map_or(Resume::Debit, |a| Resume::Action(a.clone())),
        purpose,
        cost,
        sources,
        assigned: Vec::new(),
        batch: None,
    }));
    true
}

pub(crate) fn resume(g: &mut Game, amount: i16) -> Result<()> {
    let mut pending = g.funding.take().ok_or(INVALID)?;
    let live = match &pending.resume {
        Resume::Corp(bill, _) => bill.valid(g, &pending.sources),
        resume => {
            let action = match resume {
                Resume::Action(action) => Some(action),
                _ => None,
            };
            g.side == Runner
                && surviving_accounts(g, pending.purpose, action)
                    .eq(pending.sources.iter().copied())
        }
    };
    if !live || !pending.bounds().contains(&amount) {
        return Err(INVALID);
    }
    if let Resume::Action(action) = &pending.resume
        && (!g.actions().contains(action)
            || price(g, action) != Some((pending.purpose, pending.cost)))
    {
        return Err(INVALID);
    }
    if let Some(batch) = &pending.batch {
        let Resume::Action(action) = &pending.resume else {
            return Err(INVALID);
        };
        batch.validate(g, action)?;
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
    let batch = pending.batch.take();
    let resume = pending.resume.clone();
    let cost = pending.cost;
    pending.assigned.resize(pending.sources.len(), 0);
    match resume {
        Resume::Corp(bill, side) => return bill.finish(g, &pending, side),
        Resume::Action(action) => {
            g.funding = Some(pending);
            g.advance(action)?;
        }
        Resume::Debit => {
            let purpose = pending.purpose;
            g.funding = Some(pending);
            charge(g, purpose, cost)?;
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

fn charge(g: &mut Game, purpose: Purpose, cost: i16) -> Result<()> {
    paid_with_stealth(g, purpose, cost).map(|_| ())
}

pub(crate) fn pay_and_check_stealth(g: &mut Game, uid: Uid, price: i16) -> Result<bool> {
    paid_with_stealth(g, Purpose::Ability(uid), price)
}

fn paid_with_stealth(g: &mut Game, purpose: Purpose, cost: i16) -> Result<bool> {
    if cost == 0 {
        return Ok(false);
    }
    if cost < 0 || accounts::blocked(g) {
        return Err(INVALID);
    }
    if g.funding.is_none()
        && !matches!(purpose, Purpose::Stealth(_))
        && !g.runner.resolving.iter().any(|p| p.credits > 0)
        && g.runner.identity.credits == 0
        && !g.rig.iter().any(|p| p.faceup && p.credits > 0)
    {
        let paid = g.run.as_ref().map_or(0, |r| r.credits.min(cost));
        // Match the order of the full payment path: temporary credits are
        // spent before the personal credit pool, after checking both.
        if paid > 0
            && let Some(r) = &mut g.run
        {
            if cost - paid > g.runner.credits {
                return Err(INVALID);
            }
            r.credits -= paid;
            g.record_payment(Runner, crate::Pool::Run, paid);
        }
        g.pay(Runner, cost - paid)?;
        return Ok(false);
    }
    let sources = accounts(g, purpose).collect::<Vec<_>>();
    let used = match &g.funding {
        Some(p) if p.purpose == purpose && p.cost == cost && p.sources == sources => {
            p.assigned.clone()
        }
        Some(_) => return Err(INVALID),
        None => suggest(g, &sources, cost).0,
    };
    if sources.len() != used.len()
        || used.iter().map(|n| i32::from(*n)).sum::<i32>() != i32::from(cost)
        || sources
            .iter()
            .zip(&used)
            .any(|(a, n)| !(0..=a.total).contains(n))
    {
        return Err(INVALID);
    }
    g.funding = None;
    let mut emptied = Vec::new();
    let mut stealth = false;
    let mut companion = false;
    let mut installed = false;
    for (a, n) in sources.into_iter().zip(used) {
        if n == 0 {
            continue;
        }
        match a.source {
            Source::Run => {
                g.run.as_mut().ok_or(INVALID)?.credits -= n;
                g.record_payment(Runner, crate::Pool::Run, n);
            }
            Source::Pool => g.pay(Runner, n)?,
            Source::Card(uid) => {
                stealth |= a.stealth;
                companion |= a.companion;
                installed |= a.installed(g);
                g.pay_hosted(Runner, uid, n)?;
                if g.piece(uid)
                    .is_some_and(|p| g.matches_trigger(p, crate::Event::CreditSpentTurnEnded))
                {
                    g.piece_mut(uid).ok_or("Missing credit source")?.used = Some(g.serial);
                }
                if a.empty && n == a.total {
                    emptied.push(uid)
                }
            }
        }
    }
    let first_stealth = stealth
        && g.run
            .as_mut()
            .is_some_and(|run| !std::mem::replace(&mut run.spent_stealth, true));
    if installed || first_stealth {
        let first_installed =
            installed && !std::mem::replace(&mut g.runner_state.installed_spend, true);
        let first_companion =
            companion && g.runner_state.companion.replace(g.serial) != Some(g.serial);
        crate::runner::observe(
            g,
            &[
                first_stealth.then_some(crate::Event::FirstStealthSpend),
                first_installed.then_some(crate::Event::FirstInstalledSpend),
                first_companion.then_some(crate::Event::FirstCompanion),
            ],
        )?;
    }
    for uid in emptied {
        g.trash_by(Runner, uid)?;
    }
    Ok(stealth)
}

#[cfg(test)]
mod tests;
