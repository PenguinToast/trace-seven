//! Both bids use public, spendable balances. The sealed Corp amount is part
//! of the pending instruction only, never a debit, a log entry or a menu.
use crate::{
    Game, Kind, Result, Side,
    Side::{Corp, Runner},
    Uid, definition, pay, runner,
};
use trace7_cards::{Effect, Modifier};

/// Only a disclosed pair belongs in history. The sealed Corp amount
/// lives solely in the private question until the Runner confirms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Resolution {
    pub source: crate::Source,
    pub anonymous: bool,
    pub template: crate::PrintId,
    pub corp: u8,
    pub runner: u8,
}

pub fn limit(g: &Game) -> i16 {
    if runner::active(g)
        .any(|p| definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::NoSecretTwo)))
    {
        1
    } else {
        2
    }
}

pub fn available(g: &Game, side: Side) -> i16 {
    if side == Corp {
        g.corp.credits
    } else {
        pay::ordinary(g)
    }
}

pub(super) fn offer(g: &mut Game, source: Uid, bid: Option<i16>) -> Result<()> {
    let side = if bid.is_some() { Runner } else { Corp };
    let id = g.instruction_print(source).ok_or("Missing psi source")?;
    if definition(id).and_then(|d| d.psi).is_none() {
        return Err("Missing psi terms");
    }
    if id.card().kind == Kind::Operation && available(g, side) == 0 {
        commit(g, source, bid, side, 0, None)
    } else {
        g.ask(side, Corp, source, Effect::Psi(bid))
    }
}

/// The first bid remains private until both players commit. A Runner
/// funding choice can then interrupt the contest after the Corp has paid.
pub(super) fn collect_corp(g: &mut Game, bid: i16) -> Result<()> {
    if !(0..=limit(g).min(available(g, Corp))).contains(&bid) {
        return Err("Invalid sealed bid");
    }
    g.disclose();
    g.pay_for(crate::PaymentReason::Psi, |g| g.pay(Corp, bid))
}

pub(super) fn commit(
    g: &mut Game,
    source: Uid,
    bid: Option<i16>,
    side: Side,
    n: i16,
    event: Option<trace7_cards::Event>,
) -> Result<()> {
    let cap = limit(g);
    if (side == Corp) != bid.is_none() || !(0..=cap.min(available(g, side))).contains(&n) {
        return Err("Invalid psi bid");
    }
    let Some(corp) = bid else {
        offer(g, source, Some(n))?;
        if let Some(next) = g
            .prompt
            .as_mut()
            .filter(|p| p.source == source && matches!(p.effect, Effect::Psi(_)))
        {
            next.event = event;
        }
        return Ok(());
    };
    match g.funding.as_ref().and_then(|f| f.paid_corp_bid) {
        Some(paid) if paid != corp => return Err("Invalid paid bid"),
        Some(_) => (),
        None => collect_corp(g, corp)?,
    }
    let template = g.instruction_print(source).ok_or("Missing psi source")?;
    let rule = definition(template)
        .and_then(|d| d.psi)
        .ok_or("Missing psi terms")?;
    g.pay_for(crate::PaymentReason::Psi, |g| pay::demand(g, n))?;
    let p = g.piece(source).ok_or("Missing psi source")?;
    let reveal = Resolution {
        source: crate::Source::from(p),
        anonymous: g.anonymous_contest(p),
        template,
        corp: corp as u8,
        runner: n as u8,
    };
    g.record_occurrence(crate::Occurrence::Psi(reveal));
    let first = g
        .observed
        .reveal_psi(reveal.source.print, [reveal.corp, reveal.runner]);
    let income: Vec<_> = std::iter::once(&g.corp.identity)
        .chain(&g.corp.scored)
        .chain(g.installed().filter(|p| p.rezzed))
        .filter(|p| !g.suppressed(p.uid))
        .filter_map(|p| {
            definition(p.id)?.modifiers.iter().find_map(|m| match *m {
                Modifier::PsiIncome(n) => Some((p.uid, n)),
                Modifier::FirstPsiRefund if first => Some((p.uid, corp)),
                _ => None,
            })
        })
        .collect();
    for (source, gain) in income {
        g.income_from(source, gain)?;
    }
    g.enqueue(
        Corp,
        source,
        event,
        if corp == n {
            rule.on_same
        } else {
            rule.on_different
        },
    );
    // The secret-bid timing precedes the contest's printed consequence.
    if corp != n {
        g.trigger_rezzed_roots(trace7_cards::Event::DifferentSecretBids)?;
    }
    Ok(())
}
