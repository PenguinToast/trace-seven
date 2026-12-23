//! One still-unanswered payment. Match the bill separately from the
//! assignment and verify the saved account order before offering amounts.
use super::{
    Action, FundingKind, Game, ManualMatch, Node, Resolution, Source, link, payment_target,
};

type Check<T> = Result<T, &'static str>;

fn array(n: &Node) -> Option<&[Node]> {
    n.get("$array").unwrap_or(n).as_array()
}

fn bill<'a>(g: &Game, payment: &'a Node, r: &Resolution<'a>) -> Check<()> {
    use FundingKind::*;
    let funding = g.funding.as_ref().ok_or("funding")?;
    if payment.get("side").and_then(Node::as_str) != Some(g.side.name())
        || payment.get("amount").and_then(Node::as_i64) != Some(i64::from(funding.cost))
    {
        return Err("funding-commitment");
    }
    let fees = funding.credit_fees(g);
    let purpose = match funding.kind() {
        Ability => "ability",
        Advance => "advance",
        Install => "install",
        Play => "play",
        Rez => "rez",
        Stealth => "stealth",
        Trash => "trash",
        Trace => "trace",
        Steal => "steal",
        RemoveTag => {
            if payment.get("reason").and_then(Node::as_str) != Some("removeTag") {
                return Err("funding-commitment");
            }
            "cost"
        }
        Ordinary => match funding.committed_action() {
            Some(Action::Bid(_)) => "psi",
            _ if fees.is_some() => "run",
            _ => "cost",
        },
    };
    // Ordinary unrestricted costs may omit the purpose, all others are
    // tagged on the wire. A Corp trace is owned by a card but the payment
    // itself has no target, just as for the Runner's answering bid.
    let recorded = match payment.get("purpose") {
        None => "cost",
        Some(raw) => raw.as_str().ok_or("funding-commitment")?,
    };
    let target = match funding.kind() {
        Ability | Advance | Install | Play | Rez | Stealth | Trash => {
            Some(g.handle(payment_target(g).ok_or("funding-commitment")?))
        }
        Ordinary | Steal | RemoveTag | Trace => None,
    };
    let recorded_target = payment
        .get("target")
        .map(|n| link(n).ok_or("funding-commitment"))
        .transpose()?;
    if purpose != recorded || target.as_deref() != recorded_target {
        return Err("funding-commitment");
    }
    if matches!(purpose, "steal" | "run") {
        let mut expected = fees.ok_or("funding-fees")?;
        let raw = r
            .resolve(payment.get("fees").ok_or("funding-fees")?)
            .map_err(|_| "funding-fees")?;
        let fees = array(raw).ok_or("funding-fees")?;
        if fees.len() != expected.len() || fees.is_empty() {
            return Err("funding-fees");
        }
        // Simultaneous price modifiers have no assignment order. Compare
        // the physical multiset so a repeated print cannot cover two fees.
        for n in fees {
            let handle = link(n).ok_or("funding-fees")?;
            let index = expected
                .iter()
                .position(|s| {
                    g.piece(s.uid)
                        .is_some_and(|p| p.id == s.print && g.handle(p) == handle)
                })
                .ok_or("funding-fees")?;
            expected.swap_remove(index);
        }
    } else if payment.get("fees").is_some() {
        return Err("funding-fees");
    }
    Ok(())
}

fn order(g: &Game, r: &Resolution<'_>) -> Check<Vec<Source>> {
    let funding = g.funding.as_ref().ok_or("funding")?;
    if r.choice.choose != "funding-source" {
        return Err("funding-commitment");
    }
    let read = |field| {
        r.resolve(r.selection.get(field).ok_or("funding")?)
            .map_err(|_| "funding")
    };
    bill(g, read("payment")?, r)?;
    let assigned = array(read("assigned")?).ok_or("funding-assigned")?;
    let remaining = array(read("remaining")?).ok_or("funding-remaining")?;
    if assigned.len() != funding.assigned.len()
        || assigned.len() + remaining.len() != funding.sources.len()
    {
        return Err("funding-sources");
    }
    let mut order = Vec::with_capacity(funding.sources.len());
    for (i, raw) in assigned.iter().chain(remaining).enumerate() {
        let raw = r.resolve(raw).map_err(|_| "funding-source")?;
        let source = if let Some(&amount) = funding.assigned.get(i) {
            if raw.get("used").and_then(Node::as_i64) != Some(i64::from(amount)) {
                return Err("funding-assigned");
            }
            r.resolve(raw.get("source").ok_or("funding-source")?)
                .map_err(|_| "funding-source")?
        } else {
            raw
        };
        let account = match source.as_str() {
            Some("pool") => Source::Pool,
            Some("run") => Source::Run,
            _ => {
                let id = link(source).ok_or("funding-source")?;
                let mut copies = funding.sources.iter().filter_map(|a| match a.source {
                    Source::Card(uid) if g.uid(uid) == id => Some(uid),
                    _ => None,
                });
                let uid = copies.next().ok_or("funding-source")?;
                if copies.next().is_some() {
                    return Err("funding-source");
                }
                Source::Card(uid)
            }
        };
        if order.contains(&account) {
            return Err("funding-source");
        }
        order.push(account);
    }
    Ok(order)
}

pub(super) fn check(g: &Game, r: &Resolution<'_>) -> Check<()> {
    let expected = order(g, r)?;
    let funding = g.funding.as_ref().ok_or("funding")?;
    if !funding.sources.iter().map(|a| a.source).eq(expected) {
        return Err("funding-source");
    }
    Ok(())
}

pub(super) fn align(game: &mut ManualMatch, r: &Resolution<'_>) {
    // A restored earlier answer already established the order. Do not
    // reorder a live bill again after even a zero commitment.
    let g = &mut game.game;
    let Some(pending) = &g.funding else { return };
    if pending.assigned.is_empty()
        && let Ok(expected) = order(g, r)
        && !pending
            .sources
            .iter()
            .map(|a| a.source)
            .eq(expected.iter().copied())
        && g.restore_funding_order(&expected).is_ok()
    {
        game.menu = g.actions();
    }
}
