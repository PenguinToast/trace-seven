//! Payment terms belong only to the side being prompted.
use super::*;
use crate::pay::{Pending, Source};

fn label(g: &Game, pending: &Pending) -> Message {
    match pending.sources[pending.assigned.len()].source {
        Source::Run => msg("Run credits"),
        Source::Pool => msg("Credit pool"),
        Source::Card(uid) => g.piece(uid).map_or_else(|| msg("card"), |p| printed(p.id)),
    }
}
pub(super) fn prompt(g: &Game, pending: &Pending, view: &mut Value) {
    let index = pending.assigned.len();
    let total = pending.sources[index].total;
    let cost = pending.owed();
    let credits = if cost == 1 {
        "{n} credit"
    } else {
        "{n} credits"
    };
    let source = label(g, pending);
    view["prompt"] = format!(
        "Pay {} · How many from {} ({total} available)?",
        credits.replace("{n}", &cost.to_string()),
        source.text
    )
    .into();
    view["promptMessage"] = json!({
        "key":"Pay {0} · How many from {1} ({2} available)?",
        "args":{"0":{"key":credits,"args":{"n":cost}},"1":source.fields,"2":total}
    });
    let suggestions = pending.suggested(g);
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
    let mut reason = msg(pending.reason());
    if let Some(card) = pending.corp_source().and_then(|uid| g.piece(uid)) {
        reason = if pending.reason() == "Advance" {
            printed(card.id)
        } else {
            reason.join(" · ", printed(card.id))
        };
    } else if pending.is_steal()
        && let Some(agenda) = run::viewed_access(g, Side::Runner)
    {
        reason = reason.join(" · ", printed(agenda.id));
    }
    view["funding"] = json!({"cost":pending.cost,"reason":reason.text,"reasonMessage":reason.fields,"sources":sources});
}

pub(super) fn offer(g: &Game, amount: i16) -> Value {
    let Some(pending) = &g.funding else {
        return Value::Null;
    };
    let source = label(g, pending);
    json!({"kind":"choice","mode":amount,"label":format!("{amount}₡ from {}",source.text),
        "labelMessage":{"key":"{0}₡ from {1}","args":{"0":amount,"1":source.fields}}})
}
