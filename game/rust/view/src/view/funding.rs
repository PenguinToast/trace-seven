//! Payment terms belong only to the side being prompted.
use super::*;
use crate::pay::{FundingKind, Pending, Source};

fn label(g: &Game, pending: &Pending) -> Message {
    match pending.sources[pending.assigned.len()].source {
        Source::Run => msg("Run credits"),
        Source::Pool => msg("Credit pool"),
        Source::Card(uid) => g.piece(uid).map_or_else(|| msg("card"), |p| printed(p.id)),
    }
}
pub(super) fn prompt(board: &Board<'_>, pending: &Pending, view: &mut DecisionView) {
    let g = board.g;
    let index = pending.assigned.len();
    let total = pending.sources[index].total;
    let cost = pending.owed();
    let credits = if cost == 1 {
        "{n} credit"
    } else {
        "{n} credits"
    };
    let source = label(g, pending);
    let fields = json!({
        "key":"Pay {0} · How many from {1} ({2} available)?",
        "args":{"0":{"key":credits,"args":{"n":cost}},"1":source.fields,"2":total}
    });
    view.prompt = Some(Message { fields });
    let advice = pending.advice(g);
    let suggestions = advice.split;
    let sources = pending
        .sources
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let mut row = match a.source {
                Source::Card(uid) => {
                    let mut card = json!({"kind":"card","uid":g.uid(uid),"recurring":a.recurring});
                    if i >= index {
                        let rewards = pending.rewards(g, *a, &suggestions);
                        if !rewards.is_empty() {
                            card["rewards"] = json!(rewards);
                        }
                    }
                    if a.stealth {
                        card["stealth"] = true.into();
                    }
                    if a.empty {
                        card["trashOnEmpty"] = true.into();
                    }
                    card
                }
                _ => json!({"kind":a.name(g)}),
            };
            row["total"] = a.total.into();
            if let Some(n) = pending.assigned.get(i) {
                row["assigned"] = (*n).into();
            } else {
                row["suggested"] = suggestions[i - index].into();
            }
            row
        })
        .collect::<Vec<_>>();
    if let Some(p) = pending.focus(g) {
        let player = g.player(p.id.card().side);
        let zone = if p.uid == player.identity.uid {
            Zone::Identity
        } else if g.installed().any(|q| q.uid == p.uid) {
            Zone::Installed
        } else {
            Zone::Hand
        };
        view.focus = board.face(p, zone);
    }
    let cause = if pending.is_steal() {
        run::viewed_access(g, Side::Runner)
    } else {
        pending.target(g)
    };
    let verb = match pending.kind() {
        FundingKind::Install => Some("Install"),
        FundingKind::Play => Some("Play"),
        FundingKind::Rez => Some("Rez"),
        FundingKind::Steal => Some("Steal cost"),
        FundingKind::Trace => Some("Trace"),
        FundingKind::Trash => Some("Trash"),
        FundingKind::Ability
        | FundingKind::Stealth
        | FundingKind::Advance
        | FundingKind::Ordinary
        | FundingKind::RemoveTag => None,
    };
    let reason = match (verb, cause) {
        (Some(verb), Some(p)) => msg(verb).join(" · ", printed(p.id)),
        (Some(verb), None) => msg(verb),
        (None, Some(p)) => printed(p.id),
        (None, None) => msg("Payment"),
    };
    view.funding = json!({"cost":pending.cost,"reasonMessage":reason.fields,"sources":sources});
    if let Some(card) = advice.warning {
        view.funding["warning"] = card.name().into();
    }
}

pub(super) fn offer(g: &Game, amount: i16) -> Value {
    let Some(pending) = &g.funding else {
        return Value::Null;
    };
    let source = label(g, pending);
    json!({"kind":"choice","mode":amount,
        "labelMessage":{"key":"{0}₡ from {1}","args":{"0":amount,"1":source.fields}}})
}
