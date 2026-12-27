//! A complete authored payment includes zero allocations. Keep it attached
//! to its first action and let the normal payment validator commit it once.
use super::{Print, menu::Menu};
#[cfg(test)]
use super::{location, slot_of};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::json;
use serde_json::{Map, Value};
use trace7_command::board_move;
use trace7_live::manual::{Action, FundingSource, Side};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Share {
    pub(super) account: String,
    pub(super) credits: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) source: Option<Print>,
}

fn account_handle(menu: &Menu<'_>, source: FundingSource) -> String {
    match source {
        FundingSource::Run => "run".to_owned(),
        FundingSource::Pool => "pool".to_owned(),
        FundingSource::Card(uid) => menu.game.trusted_game().uid(uid),
    }
}

/// The first account happens to be on the button and the rest in the
/// split. Both identify the same kind of portable account, even at zero.
pub(super) fn account(menu: &Menu<'_>, source: FundingSource) -> Option<(String, Option<Print>)> {
    let handle = account_handle(menu, source);
    Some(match source {
        FundingSource::Card(_) => ("card".to_owned(), Some(menu.visible_print(&handle)?)),
        FundingSource::Run | FundingSource::Pool => (handle, None),
    })
}

pub(super) fn selected(
    menu: &Menu<'_>,
    key: &str,
    index: usize,
    plan: &Map<String, Value>,
) -> Option<Vec<Share>> {
    let side = menu.seat.side;
    let board_move::Plan::Funding(parts) = board_move::detached(side == Side::Runner, key, plan)?
    else {
        return None;
    };
    let Action::Funding(amount) = menu.game.menu(side).get(index)? else {
        return None;
    };
    let parts = crate::native::matches::plan::funding_parts(parts).ok()?;
    let game = menu.game.trusted_game();
    let split = game.funding.as_ref()?.plan(game, *amount, &parts).ok()?;
    let mut rest = Vec::new();
    for (source, credits) in split.contributions.into_iter().skip(1) {
        let (account, source) = account(menu, source)?;
        rest.push(Share {
            account,
            credits,
            source,
        });
    }
    Some(rest)
}

#[cfg(test)]
pub(super) fn unassigned(v: &Value) -> impl Iterator<Item = &Value> {
    v["funding"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s.get("assigned").is_none())
}

#[cfg(test)]
fn handle(source: &Value) -> Option<&str> {
    source.get("uid").unwrap_or(&source["kind"]).as_str()
}

#[cfg(test)]
pub(super) fn matches(v: &Value, source: &Value, account: &str, card: Option<&Print>) -> bool {
    source["kind"] == account
        && match card {
            None => matches!(account, "run" | "pool"),
            Some(print) => account == "card" && print.visible(v, &source["uid"]),
        }
}

pub(super) fn resolve(
    menu: &super::menu::Menu<'_>,
    first: i16,
    rest: &[Share],
) -> Option<Vec<(String, i16)>> {
    let mut sources = menu.accounts();
    let head = account_handle(menu, sources.next()?);
    let mut parts = vec![(head, first)];
    for share in rest {
        let id = menu.account(sources.next()?, &share.account, share.source.as_ref())?;
        parts.push((id, share.credits));
    }
    (!rest.is_empty() && sources.next().is_none()).then_some(parts)
}

#[cfg(test)]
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
