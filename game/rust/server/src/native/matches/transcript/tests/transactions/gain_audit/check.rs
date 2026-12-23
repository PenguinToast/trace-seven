//! Cross-check independently projected captions, visible balances and causal
//! identities. A row can't prove its own correctness by summing back to itself.
use super::*;
use std::collections::{BTreeMap, HashSet};

pub(super) fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

type Check = Result<(), &'static str>;
macro_rules! require {
    ($condition:expr,$reason:literal) => {
        if !($condition) {
            return Err($reason);
        }
    };
}

pub(super) fn causes<'a>(
    lines: &[Value],
    from: usize,
    events: &'a [Value],
    prior: &'a [Value],
) -> Check {
    let mut seen = prior
        .iter()
        .filter_map(|e| e["eventId"].as_str())
        .collect::<HashSet<_>>();
    for (i, line) in lines.iter().enumerate() {
        let cause = &line["cause"];
        match cause["kind"].as_str() {
            Some("entry") => require!(
                cause["at"]
                    .as_u64()
                    .is_some_and(|at| at <= (from + i) as u64),
                "forward display cause"
            ),
            Some("hidden") => require!(cause == &json!({"kind":"hidden"}), "hidden display handle"),
            Some("card") => require!(cause["id"].is_string(), "missing display print"),
            Some("event") => require!(cause["event"].is_string(), "missing display event"),
            Some("rule") => require!(cause["rule"].is_string(), "missing display rule"),
            _ => return Err("missing display cause"),
        }
    }
    for e in events {
        let id = e["eventId"].as_str().ok_or("missing event id")?;
        let at = e["at"].as_u64().ok_or("missing event ordinal")? as usize;
        require!(at <= from + lines.len(), "forward caption");
        let cause = &e["cause"];
        match cause["kind"].as_str() {
            Some("hidden") => require!(cause == &json!({"kind":"hidden"}), "exposed hidden cause"),
            Some("card") => require!(cause["id"].is_string(), "missing print"),
            Some("event") => require!(
                seen.contains(cause["event"].as_str().ok_or("invalid parent")?),
                "missing parent"
            ),
            Some("rule") => {}
            _ => return Err("missing event cause"),
        }
        if let Some(link) = cause["playEvent"].as_str() {
            require!(seen.contains(link), "missing play");
        }
        if e["offset"].is_null() && at > from {
            let line = &lines[at - 1 - from];
            require!(line["action"] == e["action"], "wrong action");
            require!(line["cause"] == *cause, "wrong cause");
        }
        require!(seen.insert(id), "duplicate event");
    }
    Ok(())
}

#[derive(Default)]
struct Balance {
    id: Option<String>,
    private: bool,
    delta: i64,
}

type Balances = BTreeMap<String, Balance>;

fn balances(view: &Value, sign: i64, slots: &mut Balances) {
    fn visit(face: &Value, sign: i64, slots: &mut Balances) {
        let Some(uid) = face["uid"].as_str() else {
            return;
        };
        let b = slots.entry(uid.into()).or_default();
        b.private |= face["facedown"] == true || face["id"].is_null();
        if let Some(id) = face["id"].as_str() {
            b.id = Some(id.into());
        }
        b.delta += sign * face["counters"]["credit"].as_i64().unwrap_or(0);
        for child in items(&face["hosted"]) {
            visit(child, sign, slots);
        }
    }
    for player in [&view["corp"], &view["runner"]] {
        visit(&player["identity"], sign, slots);
        for card in items(&player["scored"])
            .iter()
            .chain(items(&player["other"]))
        {
            visit(card, sign, slots);
        }
    }
    for server in items(&view["servers"]) {
        for card in items(&server["ice"]).iter().chain(items(&server["root"])) {
            visit(card, sign, slots);
        }
    }
    for card in items(&view["rig"]) {
        visit(card, sign, slots);
    }
}

fn stored(
    slots: &mut Balances,
    rows: &[Value],
    row: &Value,
    event: Option<&Value>,
    amount: i64,
) -> Check {
    require!(row["sourceUid"].is_null(), "duplicate bank handle");
    let Some(uid) = row["bankUid"].as_str() else {
        require!(
            amount < 0 && event.is_some_and(|e| e["kind"] == "trash"),
            "missing bank handle"
        );
        let slot = slots
            .values_mut()
            .find(|slot| slot.private && slot.delta == amount)
            .ok_or("missing public handle")?;
        slot.delta -= amount;
        return Ok(());
    };
    let b = slots.get_mut(uid).ok_or("unknown bank copy")?;
    require!(!b.private, "private bank handle");
    let print =
        b.id.as_deref()
            .and_then(|name| trace7_rules::id(name).ok())
            .ok_or("unknown bank print")?;
    let title = print.card().title.as_str();
    require!(
        row["bank"] == title && row["side"] == print.card().side.name(),
        "wrong bank label or side"
    );
    require!(
        row["bankMessage"] == json!({"key":"@card","args":{"0":title}}),
        "wrong bank message"
    );
    b.delta -= amount;
    if amount > 0 {
        require!(
            row["sourceId"] == print.name() && row["source"] == title,
            "wrong deposit source"
        );
        if let Some(e) = event {
            require!(
                e["kind"] == "run"
                    || (e["kind"] == "install" && e["uid"] == uid && e["id"] == print.name()),
                "detached load"
            );
        } else {
            require!(row["owner"] == "bank", "unclassified deposit");
        }
    } else if row["reason"] == "paid" {
        // A recurring account can pay a boost directly without first
        // moving the money to the pool. The payment still needs an owner.
        let e = event.ok_or("missing hosted payment owner")?;
        require!(
            e["type"] == "payment"
                && row["action"]["uid"] == e["cause"]["uid"]
                && row["sourceId"] == e["cause"]["id"]
                && row["action"] == e["action"]
                && row["action"]["uid"].is_string(),
            "incorrect hosted payment"
        );
    } else if !event.is_some_and(|e| e["kind"] == "trash") {
        let gain = rows
            .iter()
            .find(|r| r["kind"] == "credits" && r["owner"] == row["owner"])
            .ok_or("orphaned withdrawal")?;
        require!(
            gain["sourceUid"] == uid
                && gain["amount"] == -amount
                && gain["side"] == row["side"]
                && gain["source"] == row["bank"],
            "mismatched payout"
        );
    }
    Ok(())
}

fn pool(row: &Value, line: &Value, amount: i64) -> Check {
    let side = row["side"].as_str().ok_or("missing gain side")?;
    let system = row["activation"] == "system";
    let print = (if system {
        &line["cause"]["id"]
    } else {
        &row["sourceId"]
    })
    .as_str()
    .and_then(|name| trace7_rules::id(name).ok())
    .ok_or("missing gain source")?;
    let title = print.card().title.as_str();
    let mut name = json!({"key":"@card","args":{"0":title}});
    // All physical forms of a Heist system share a title.
    if system {
        name["args"]["id"] = print.name().into();
    }
    require!(
        row["source"] == title && line["side"] == side,
        "incorrect pool source or side"
    );
    if system {
        require!(
            row.get("sourceId").is_none()
                && row["sourceMessage"] == json!({"key":title})
                && line["kind"] == "other",
            "incorrect system source"
        );
    } else {
        require!(
            row["sourceMessage"] == name && line["kind"] == "economy",
            "incorrect pool source"
        );
    }
    let joined = &line["message"];
    let verb = if amount > 0 { "gains" } else { "loses" };
    let who = if side == "corp" { "Corp" } else { "Runner" };
    let unit = if amount.abs() == 1 {
        "{n} credit"
    } else {
        "{n} credits"
    };
    require!(
        joined["key"] == "@join" && joined["args"][if system { "0" } else { "1" }] == name,
        "incorrect pool caption"
    );
    require!(
        joined["args"][if system { "1" } else { "0" }]
            == json!({"key":format!("{who} {verb} {{credits}}"),"args":{"credits":{"key":unit,"args":{"n":amount.abs()}}}}),
        "incorrect pool amount"
    );
    Ok(())
}

pub(super) fn ledger(previous: &Value, view: &Value, viewer: &str, rows: &[Value]) -> Check {
    let lines = items(&view["logMessages"]);
    let events = items(&view["events"]);
    require!(
        view["receipts"] == true && lines.len() == items(&view["log"]).len(),
        "missing live structured log"
    );
    let start = view["logCount"]
        .as_u64()
        .and_then(|n| n.checked_sub(lines.len() as u64))
        .ok_or("invalid log count")?;
    causes(lines, start as usize, events, items(&previous["events"]))?;
    for receipt in items(&view["boardReceipts"]) {
        require!(
            events.iter().any(|e| e["eventId"].is_string()
                && e["eventId"] == receipt["event"]
                && e["at"] == receipt["at"]
                && e["offset"].is_null()),
            "wrong board receipt"
        );
    }
    let mut slots = Balances::new();
    balances(previous, -1, &mut slots);
    balances(view, 1, &mut slots);
    let mut changes = Vec::new();
    let mut gains = Vec::new();
    for row in rows {
        let amount = row["amount"].as_i64().ok_or("missing amount")?;
        let event = events.iter().find(|e| ledger::has_owner(row, e));
        if row["kind"] == "storedCredits" {
            stored(&mut slots, rows, row, event, amount)?;
            if row["owner"] == "bank" {
                require!(
                    !events
                        .iter()
                        .any(|e| e["kind"] == "install" && e["uid"] == row["bankUid"]
                            || e["kind"] == "run" && e["start"].is_object()),
                    "detached load"
                );
                continue;
            }
        }
        let e = event.ok_or("wrong event owner")?;
        let at = e["at"].as_u64().unwrap();
        require!(
            at > start && at <= start + lines.len() as u64 && e["offset"].is_null(),
            "owner outside current step"
        );
        let line = &lines[(at - start - 1) as usize];
        require!(
            e["kind"] != "draw" && line["turn"].is_null(),
            "attached to draw or turn"
        );
        match row["kind"].as_str() {
            Some("credits") if row["reason"].is_null() => {
                pool(row, line, amount)?;
                gains.push(at);
            }
            Some("credits") => require!(
                row["reason"] == "paid" && amount < 0 && e["type"] != "gain",
                "gain used as payment"
            ),
            Some("tags" | "badPub") => changes.push(json!([at, row["side"], row["kind"], amount])),
            Some("storedCredits") => {}
            _ => return Err("unclassified change"),
        }
    }
    require!(
        slots.values().all(|b| b.delta == 0),
        "incorrect held balance"
    );
    let mut expected = Vec::new();
    let mut income = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let at = start + i as u64 + 1;
        let m = &line["message"];
        let head = if m["key"] == "@join" {
            &m["args"]["0"]
        } else {
            m
        };
        if [head, &m["args"]["1"]].iter().any(|clause| {
            matches!(
                clause["key"].as_str(),
                Some(
                    "Corp gains {credits}"
                        | "Runner gains {credits}"
                        | "Corp loses {credits}"
                        | "Runner loses {credits}"
                )
            )
        }) {
            income.push(at);
        }
        if line["tagChange"] == "gain" {
            let n = head["args"]["tags"]["args"]["n"]
                .as_i64()
                .ok_or("tag amount")?;
            expected.push(json!([at, "runner", "tags", n]));
        }
        if head["key"] == "Corp takes {counter}"
            && head["args"]["counter"]["key"] == "{n} bad publicity"
        {
            let n = head["args"]["counter"]["args"]["n"]
                .as_i64()
                .ok_or("publicity amount")?;
            expected.push(json!([at, "corp", "badPub", n]));
        }
    }
    require!(changes == expected, "misplaced tag or publicity");
    require!(
        gains == income,
        "missing, duplicate or reordered pool change"
    );
    for event in events {
        if event["kind"] == "draw" && viewer != "omni" && event["side"] != viewer {
            require!(event.get("uids").is_none(), "private draw exposed");
        }
        if event["kind"] == "play" {
            require!(
                event["clickCost"].as_u64().is_some_and(|n| n > 0),
                "play click"
            );
        }
    }
    Ok(())
}
