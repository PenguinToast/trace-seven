//! Both bids use public, spendable balances. The sealed Corp amount is part
//! of the pending instruction only, never a debit, a log entry or a menu.
use crate::{
    Game, Kind, Result, Side,
    Side::{Corp, Runner},
    Uid, definition, pay, runner,
};
use trace7_cards::{Effect, Modifier};

pub(super) fn limit(g: &Game) -> i16 {
    if runner::active(g)
        .any(|p| definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::NoSecretTwo)))
    {
        1
    } else {
        2
    }
}

pub(super) fn available(g: &Game, side: Side) -> i16 {
    if side == Corp {
        g.corp.credits
    } else {
        pay::ordinary(g)
    }
}

pub(super) fn offer(g: &mut Game, source: Uid, bid: Option<i16>) -> Result<()> {
    let side = if bid.is_some() { Runner } else { Corp };
    let id = g.piece(source).ok_or("Missing psi source")?.id;
    if definition(id).and_then(|d| d.psi).is_none() {
        return Err("Missing psi terms");
    }
    if id.card().kind == Kind::Operation && available(g, side) == 0 {
        commit(g, source, bid, side, 0, None)
    } else {
        g.ask(side, Corp, source, Effect::Psi(bid))
    }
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
    if !(0..=cap.min(available(g, Corp))).contains(&corp) {
        return Err("Invalid sealed bid");
    }
    let rule = definition(g.piece(source).ok_or("Missing psi source")?.id)
        .and_then(|d| d.psi)
        .ok_or("Missing psi terms")?;
    g.pay(Corp, corp)?;
    pay::demand(g, n)?;
    let first = !std::mem::replace(&mut g.psi_played, true);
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
