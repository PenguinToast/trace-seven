//! A complete authored payment includes zero allocations. Keep it attached
//! to its first action and let the normal payment validator commit it once.
use super::{Print, location, slot_of};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use trace7_command::board_move;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Share {
    account: String,
    credits: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<Print>,
}

pub(super) fn unassigned(v: &Value) -> impl Iterator<Item = &Value> {
    v["funding"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s.get("assigned").is_none())
}

fn handle(source: &Value) -> Option<&str> {
    source.get("uid").unwrap_or(&source["kind"]).as_str()
}

pub(super) fn matches(v: &Value, source: &Value, account: &str, card: Option<&Print>) -> bool {
    source["kind"] == account
        && match card {
            None => matches!(account, "run" | "pool"),
            Some(print) => account == "card" && print.visible(v, &source["uid"]),
        }
}

pub(super) fn resolve(v: &Value, first: i16, rest: &[Share]) -> Option<Vec<(String, i16)>> {
    let mut sources = unassigned(v);
    let mut parts = vec![(handle(sources.next()?)?.into(), first)];
    for share in rest {
        let source = sources.next()?;
        if !matches(v, source, &share.account, share.source.as_ref()) {
            return None;
        }
        parts.push((handle(source)?.into(), share.credits));
    }
    (!rest.is_empty() && sources.next().is_none()).then_some(parts)
}

pub(super) fn record(v: &Value, index: usize, plan: &Map<String, Value>) -> Option<Value> {
    let action = &v["actions"][index];
    let key = action["key"].as_str()?;
    let board_move::Plan::Funding(parts) = board_move::detached(v["side"] == "runner", key, plan)?
    else {
        return None;
    };
    let mut amounts = parts
        .iter()
        .copied()
        .collect::<std::collections::HashMap<_, _>>();
    let mut accounts = unassigned(v);
    if amounts.len() != parts.len()
        || amounts.remove(handle(accounts.next()?)?)? != action["mode"].as_i64()?
    {
        return None;
    }
    let mut rest = Vec::new();
    for account in accounts {
        let key = handle(account)?;
        let mut share = json!({"account":account["kind"],"credits":amounts.remove(key)?});
        if account["kind"] == "card" {
            let slot = slot_of(v, &account["uid"])?;
            share["source"] = json!({"id":location(v,&slot)?["id"],"uid":slot});
        }
        rest.push(share);
    }
    (amounts.is_empty() && !rest.is_empty()).then_some(Value::Array(rest))
}
