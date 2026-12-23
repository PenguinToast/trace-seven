//! A cost is quoted against live balances. If the player reviews the
//! split the original instruction waits, including any queued subroutines.
//! Rejecting a stale payment never partially spends a click or a credit.
mod accounts;
use super::{Action, Game, Result, Side::Runner, Uid, definition, run::Choice};
pub(crate) use accounts::{Account, Source};
use accounts::{Purpose, accounts, suggest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use trace7_cards::{Cost, Effect, behavior::Decision};

const INVALID: &str = "Invalid payment";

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
    Account::card(
        p,
        Purpose::Install(id),
        None,
        g.run.as_ref().map(|r| r.server.as_str()),
        g.run.as_ref().is_some_and(|r| r.successful),
    )
    .map_or(0, |a| a.total)
}

pub fn event(g: &Game) -> i16 {
    available(g, Purpose::PlayEvent)
}
pub fn event_pay(g: &mut Game, n: i16) -> Result<()> {
    charge(g, Purpose::PlayEvent, n)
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
    if let Some(pending) = &g.prevention {
        return pending
            .price(g, action)
            .map(|(uid, n)| (Purpose::Ability(uid), n));
    }
    if let Some(n) = super::run::fees::amount(g, action) {
        return Some((Purpose::Ordinary, n));
    }
    if *action == Action::RemoveTag {
        return Some((Purpose::RemoveTag, 2));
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
        Action::Bid(n) => Some((Purpose::Trace, n)),
        Action::Play { cost, .. } if g.side == Runner => Some((Purpose::PlayEvent, cost)),
        Action::Encounter(
            Choice::FullBreak { uid, cost, .. }
            | Choice::Pump { uid, cost, .. }
            | Choice::Break { uid, cost, .. }
            | Choice::Alternate { uid, cost },
        ) => Some((Purpose::Ability(uid), cost)),
        Action::Encounter(Choice::CreditBreak(cost) | Choice::Pay(cost)) => {
            Some((Purpose::Ordinary, cost))
        }
        Action::Encounter(Choice::Trash(cost)) => Some((Purpose::Trash, cost)),
        Action::Encounter(Choice::Steal) => {
            let agenda = g.piece(g.run.as_ref()?.access?)?;
            Some((Purpose::Ordinary, g.steal_fee(agenda)))
        }
        Action::Ability { uid, index } => {
            match definition(g.piece(uid)?.id)?.abilities.get(index)?.cost {
                Cost::Pay(cost) | Cost::TrashAndPay(cost) => Some((Purpose::Ability(uid), cost)),
                Cost::ClickAndPay(cost) => Some((Purpose::Ordinary, cost)),
                Cost::Stealth(cost) => Some((Purpose::Stealth(uid), cost)),
                _ => None,
            }
        }
        Action::Answer(yes) => {
            let prompt = g.prompt?;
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

    pub(crate) fn reason(&self) -> &'static str {
        if self.is_steal() {
            return "Steal cost";
        }
        match self.purpose {
            Purpose::Install(_) => "Install",
            Purpose::PlayEvent => "Play",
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
    if g.side != Runner || g.funding.is_some() {
        return Err(INVALID);
    }
    if review(g, Purpose::Ordinary, cost, None) {
        return Ok(());
    }
    debit(g, cost)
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
    let action = match &pending.resume {
        Resume::Action(action) => Some(action),
        Resume::Debit => None,
    };
    if g.side != Runner
        || !pending.bounds().contains(&amount)
        || !surviving_accounts(g, pending.purpose, action).eq(pending.sources.iter().copied())
    {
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
    g.funding = Some(pending);
    match resume {
        Resume::Action(action) => g.advance(action)?,
        Resume::Debit => debit(g, cost)?,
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
    if cost == 0 {
        return Ok(());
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
        return g.pay(Runner, cost - paid);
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
                companion |= a.companion;
                installed |= a.installed(g);
                g.piece_mut(uid).ok_or(INVALID)?.spend_hosted_credits(n)?;
                g.record_payment(Runner, crate::Pool::Hosted, n);
                if a.empty && n == a.total {
                    emptied.push(uid)
                }
            }
        }
    }
    if installed {
        let first_installed = !std::mem::replace(&mut g.runner_state.installed_spend, true);
        let first_companion =
            companion && g.runner_state.companion.replace(g.serial) != Some(g.serial);
        crate::runner::observe(
            g,
            &[
                first_installed.then_some(crate::Event::FirstInstalledSpend),
                first_companion.then_some(crate::Event::FirstCompanion),
            ],
        )?;
    }
    for uid in emptied {
        g.trash_by(Runner, uid)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
