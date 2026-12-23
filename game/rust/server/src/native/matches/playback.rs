//! Playback of one verified branch. Each checkpoint supplies the projection
//! authorized for this request and its visible log line.
//! The live menu and its signed credentials never belong to a recording.
pub(super) mod messages;
mod stream;
mod tape;
pub(super) use stream::Stream;

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use trace7_live::manual::{PrintId, Side, TriggerPlan};

#[derive(Clone)]
pub(super) struct Step {
    pub rev: i32,
    pub at: u64,
    pub label: String,
    pub message: Option<Value>,
    pub view: Value,
    pub kind: String,
    pub by: Option<Side>,
    pub group: Option<Group>,
}

#[derive(Clone, Serialize)]
struct CardRef {
    id: PrintId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    face: Option<u64>,
}

/// An ordered list of authenticated public references from the acting
/// seat's *previous* board. Cards may already be gone in the new position.
#[derive(Clone)]
pub(super) struct Group {
    targets: Vec<CardRef>,
    action: GroupAction,
}

#[derive(Clone)]
enum GroupAction {
    Collect(u32),
    Order,
    Select {
        verb: String,
        source: Option<CardRef>,
        purpose: Option<String>,
    },
}

impl Group {
    pub(super) fn capture(
        view: &Value,
        offers: impl Iterator<Item = Value>,
        plan: TriggerPlan,
    ) -> Result<Self, &'static str> {
        let mut offers = offers.peekable();
        if plan == TriggerPlan::Collect && offers.peek().is_some_and(|o| o["mode"] == "skip-faceup")
        {
            return Self::from_offers(
                view,
                offers.map(|mut row| {
                    if row["mode"] == "skip-faceup" {
                        row["id"] = row["accessSource"].take();
                    }
                    row
                }),
                GroupAction::Select {
                    verb: "Skip".into(),
                    source: None,
                    purpose: Some("access".into()),
                },
            );
        }
        let action = match plan {
            TriggerPlan::Collect => GroupAction::Collect(0),
            TriggerPlan::Order => GroupAction::Order,
        };
        Self::from_offers(view, offers, action)
    }

    pub(super) fn selection(
        view: &Value,
        offers: impl Iterator<Item = Value>,
    ) -> Result<Self, &'static str> {
        let mut offers = offers.peekable();
        let verb = view["pickGroup"]["commit"]
            .as_str()
            .ok_or(INVALID)?
            .to_owned();
        let purpose = offers.peek().ok_or(INVALID)?["pickPurpose"]
            .as_str()
            .map(str::to_owned);
        Self::from_offers(
            view,
            offers,
            GroupAction::Select {
                verb,
                source: None,
                purpose,
            },
        )
    }

    fn from_offers(
        view: &Value,
        offers: impl Iterator<Item = Value>,
        mut action: GroupAction,
    ) -> Result<Self, &'static str> {
        fn index<'a>(card: &'a Value, visible: &mut HashMap<&'a str, &'a Value>) {
            if let Some(pile) = card.as_array() {
                for entry in pile {
                    index(entry, visible);
                }
                return;
            }
            if let Some(uid) = card["uid"].as_str()
                && card["id"].is_string()
            {
                visible.insert(uid, card);
            }
            for hosted in card["hosted"].as_array().into_iter().flatten() {
                index(hosted, visible);
            }
        }
        let mut visible = HashMap::new();
        index(&view["run"]["temporaryIce"], &mut visible);
        for server in view["servers"].as_array().into_iter().flatten() {
            index(&server["ice"], &mut visible);
            index(&server["root"], &mut visible);
        }
        for side in ["corp", "runner"] {
            for zone in ["identity", "hand", "scored", "discard", "other"] {
                index(&view[side][zone], &mut visible);
            }
        }
        index(&view["rig"], &mut visible);
        // A search or a resolving operation can reveal a print without
        // making that particular copy trackable on the actor's board.
        let reference = |key: &Value, print: &Value| -> Result<CardRef, &'static str> {
            let face = key.as_str().and_then(|uid| visible.get(uid));
            let id = face
                .and_then(|p| p["id"].as_str())
                .or_else(|| print.as_str())
                .ok_or(INVALID)?
                .parse()
                .map_err(|_| INVALID)?;
            Ok(CardRef {
                id,
                uid: face.and_then(|p| p["uid"].as_str()).map(str::to_owned),
                face: face.and_then(|p| p["face"].as_u64()).filter(|n| *n != 0),
            })
        };
        if let GroupAction::Select { source, .. } = &mut action
            && let Some(focus) = view.get("focus").filter(|v| v.is_object())
        {
            *source = Some(reference(&focus["uid"], &focus["id"])?);
        }
        let mut targets = Vec::new();
        for offer in offers {
            targets.push(reference(&offer["card"], &offer["id"])?);
            if let GroupAction::Collect(total) = &mut action {
                let n = offer["triggerIncome"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or(INVALID)?;
                *total = total.checked_add(n).ok_or(INVALID)?;
            }
        }
        if targets.is_empty() {
            return Err(INVALID);
        }
        Ok(Self { targets, action })
    }

    pub(super) fn kind(&self) -> &'static str {
        match self.action {
            GroupAction::Collect(_) => "collect",
            GroupAction::Order => "order",
            GroupAction::Select { .. } => "select",
        }
    }

    pub(super) fn caption(&self) -> String {
        let (prefix, separator) = match &self.action {
            GroupAction::Collect(n) => (format!("Collect {n}₡"), ", "),
            GroupAction::Order => ("Resolve in order".to_owned(), " → "),
            GroupAction::Select { verb, .. } => (verb.clone(), ", "),
        };
        let titles = self
            .targets
            .iter()
            .map(|t| t.id.card().title.as_str())
            .collect::<Vec<_>>();
        format!("{prefix} · {}", titles.join(separator))
    }

    pub(super) fn message(&self) -> Value {
        let (prefix, separator) = match &self.action {
            GroupAction::Collect(n) => (json!({"key":"Collect {0}₡","args":{"0":n}}), ", "),
            GroupAction::Order => (json!({"key":"Resolve in order"}), " → "),
            GroupAction::Select { verb, .. } => (json!({"key":verb}), ", "),
        };
        let mut names = json!({"key":"@join","args":{"separator":separator}});
        for (i, target) in self.targets.iter().enumerate() {
            names["args"][i.to_string()] =
                json!({"key":"@card","args":{"0":target.id.card().title}});
        }
        json!({"key":"@join","args":{"separator":" · ","0":prefix,"1":names}})
    }

    fn movement(&self, actor: &str) -> Value {
        match &self.action {
            GroupAction::Collect(n) => {
                json!({"kind":"collect","actor":actor,"credits":n,"targets":self.targets})
            }
            GroupAction::Order => {
                json!({"kind":"order","actor":actor,"deck":false,"targets":self.targets})
            }
            GroupAction::Select {
                source, purpose, ..
            } => {
                let mut mov = json!({"kind":"select","actor":actor,"targets":self.targets});
                if let Some(s) = source {
                    mov["source"] = json!(s);
                }
                if let Some(p) = purpose {
                    mov["purpose"] = json!(p);
                }
                mov
            }
        }
    }
}

type Board = Map<String, Value>;

// Both the legacy verifier and the native checkpoint adapter emit compact,
// pre-authorized positions. This is deliberately separate from a live menu.
pub(super) struct Position {
    pub rev: i32,
    pub at: Option<u64>,
    pub view: Value,
    pub movement: Value,
    pub label: String,
}
const INVALID: &str = "Invalid request";
const INCOMPLETE: &str = "This recording is incomplete.";
const TOO_LARGE: &str = "Replay exceeds 32 MiB. Open the final board or match log instead.";
const MAX_BYTES: usize = 32 * 1024 * 1024;
const RECENT: usize = 64;
const PAGE_SIZE: usize = 1024;

#[derive(Copy, Clone, PartialEq, Eq)]
enum Format {
    Expanded = 1,
    Compact = 2,
    Playback = 3,
}

fn integer(value: &Value) -> Result<i64, String> {
    value
        .as_f64()
        .filter(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
        .map(|n| n as i64)
        .ok_or_else(|| INVALID.into())
}

fn seat(value: &Value) -> Result<&'static str, String> {
    match value.as_str() {
        Some("corp") => Ok("corp"),
        Some("runner") => Ok("runner"),
        _ => Err(INCOMPLETE.into()),
    }
}

// The requester owns brief.side. The requested perspective never selects
// the authenticated seat. Keep in sync with protocol.ts canViewReplay.
pub(super) fn perspective<'a>(frame: &'a Value, brief: &Value) -> Result<&'a str, String> {
    let selected = match frame["perspective"].as_str() {
        Some(p @ ("corp" | "runner" | "omni")) => p,
        _ => return Err(INVALID.into()),
    };
    if brief["winner"].is_null() {
        return Err("Complete the match first".into());
    }
    if brief["shared"] != true {
        if selected == "omni" {
            return Err("Both seats must share first".into());
        }
        if selected != brief["side"] && selected != brief["grantedView"] {
            return Err("Your opponent hasn’t shared that view.".into());
        }
    }
    Ok(selected)
}

pub(super) fn available(brief: &Value) -> Result<(), String> {
    if brief["winner"].is_null() {
        return Ok(());
    }
    check_deadline(
        brief["replayExpired"] == true,
        brief["replayExpiresAt"].as_u64(),
        crate::native::now(),
    )
}

pub(super) fn check_deadline(expired: bool, deadline: Option<u64>, at: u64) -> Result<(), String> {
    if expired || deadline.is_some_and(|t| t <= at) {
        return Err("The recording expired. The result is still in Match history.".into());
    }
    Ok(())
}

pub(super) fn log_through(frame: &Value, brief: &Value) -> Result<i64, String> {
    if integer(&frame["branch"]).ok() != Some(integer(&brief["branch"])?) {
        return Err("The match was rewound. Reopen the log.".into());
    }
    let through = integer(&frame["revision"])?;
    if !(0..=integer(&brief["revision"])?).contains(&through) {
        return Err(INVALID.into());
    }
    Ok(through)
}

fn detail_start<T>(frame: &Value, steps: &[T], rev: impl Fn(&T) -> i32) -> Result<usize, String> {
    let after = frame.get("after").map(integer).transpose()?;
    let start = match after {
        None => steps.len().saturating_sub(RECENT),
        Some(-1) => 0,
        Some(n) if n >= 0 && n < integer(&frame["revision"])? => {
            steps
                .binary_search_by_key(&n, |s| i64::from(rev(s)))
                .map_err(|_| INCOMPLETE)?
                + 1
        }
        _ => return Err(INVALID.into()),
    };
    if start == steps.len() {
        return Err(INCOMPLETE.into());
    }
    Ok(start)
}

/// Limit board construction to the requested log page. Include the previous
/// board as context for the first browser delta. Branch links are still
/// checked across the whole recording before any of the result is returned.
pub(super) fn projection_range(
    op: &str,
    frame: &Value,
    brief: &Value,
    path: &[(i32, i32)],
) -> Result<std::ops::Range<usize>, String> {
    if op != "log" {
        return Ok(0..path.len());
    }
    let through = log_through(frame, brief)?;
    let end = path.partition_point(|&(rev, _)| i64::from(rev) <= through);
    if frame["details"] != true {
        return Ok(0..end);
    }
    let start = detail_start(frame, &path[..end], |s| s.0)?;
    Ok(start.saturating_sub(1)..end.min(start + PAGE_SIZE))
}

#[cfg(test)]
fn reply(op: &str, frame: &Value, brief: &Value, steps: Vec<Step>) -> Result<Value, String> {
    let mut stream = Stream::new(op, frame, brief)?;
    for step in steps {
        stream.push(step)?;
    }
    stream.finish()
}

// Preserve assembled English literally, including braces in printed titles.
// The browser can localize the surrounding seat and standard move names.
pub(super) fn literal(text: &str) -> Value {
    if matches!(
        text,
        "Keep hand" | "Redraw hand" | "Gain 1 credit" | "End turn" | "Jack out" | "Pass priority"
    ) {
        return json!({"key":text});
    }
    json!({"key":"@legacy","args":{"0":text}})
}

fn face(value: &mut Value) {
    let Some(fields) = value.as_object_mut() else {
        return;
    };
    fields.remove("selected");
    fields.remove("overadvanceBenefit");
    if let Some(subs) = fields.get_mut("subs").and_then(Value::as_array_mut) {
        for sub in subs {
            if let Some(fields) = sub.as_object_mut() {
                if let Some(label) = fields.get("label").and_then(Value::as_str)
                    && !fields.contains_key("labelMessage")
                {
                    fields.insert("labelMessage".into(), literal(label));
                }
                fields.remove("label");
            }
        }
    }
    pile(fields.get_mut("hosted"));
}

fn pile(cards: Option<&mut Value>) {
    if let Some(cards) = cards.and_then(Value::as_array_mut) {
        for card in cards {
            face(card);
        }
    }
}

fn log_rows(view: &Value, expanded: bool) -> Result<Value, String> {
    let lines = view["log"].as_array().ok_or(INCOMPLETE)?;
    // Link captions to receipts by position, never by English text.
    // Public spectator views can contain plain redacted rows only.
    let typed = view["logMessages"]
        .as_array()
        .filter(|rows| rows.len() == lines.len());
    let mut rows = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let text = line.as_str().ok_or(INCOMPLETE)?;
        let mut entry = typed
            .and_then(|rows| rows.get(i))
            .filter(|row| row.get("raw") == Some(line))
            .cloned()
            .unwrap_or_else(|| json!({"kind":"other","message":literal(text)}));
        let fields = entry.as_object_mut().ok_or(INCOMPLETE)?;
        if expanded {
            fields.insert("raw".into(), line.clone());
        } else {
            fields.remove("raw");
            if messages::english(&entry["message"])? != text {
                entry["variant"] = if entry["turn"].is_number() {
                    "original"
                } else {
                    "lower"
                }
                .into();
            }
        }
        rows.push(entry);
    }
    Ok(Value::Array(rows))
}

// Expanded live boards and expanded recordings use the same message shape.
pub(super) fn populate_log(view: &mut Value) {
    if let Ok(messages) = log_rows(view, true) {
        view["logMessages"] = messages;
    }
}

// Match engine/playbackBoard.ts for native browser projections. Opt in to
// visible fields. A future live control cannot expand the archive by default.
pub(super) fn compact(mut view: Value) -> Result<Value, String> {
    let messages = log_rows(&view, false)?;
    let fields = view.as_object_mut().ok_or(INCOMPLETE)?;
    if let Some(label) = fields
        .get("winCondition")
        .and_then(Value::as_str)
        .and_then(trace7_live::manual::view::win_label)
        && fields.get("reason").and_then(Value::as_str) == Some(label)
    {
        fields.remove("reason");
    }

    fields.retain(|name, v| {
        !v.is_null()
            && matches!(
                name.as_str(),
                "side"
                    | "turn"
                    | "active"
                    | "decision"
                    | "phase"
                    | "corp"
                    | "runner"
                    | "rig"
                    | "servers"
                    | "centralRuns"
                    | "mission"
                    | "focus"
                    | "accessing"
                    | "run"
                    | "runSource"
                    | "incomingDamage"
                    | "winner"
                    | "winCondition"
                    | "reason"
                    | "failedDraw"
                    | "flatline"
                    | "agendaWin"
                    | "archivesRevealed"
                    | "advancements"
                    | "clickChanges"
                    | "statChanges"
                    | "eventCount"
                    | "events"
                    | "receipts"
                    | "boardReceipts"
                    | "resources"
                    | "resultAction"
                    | "resultCause"
                    | "logCount"
                    | "decklist"
            )
    });
    fields.insert("logMessages".into(), messages);
    if let Some(resources) = fields.get_mut("resources").and_then(Value::as_array_mut) {
        for resource in resources {
            let row = resource.as_object_mut().ok_or(INCOMPLETE)?;
            // The compact wire carries localizable messages. Expanded
            // labels are reconstructed by the reader for its locale.
            for (field, message) in [("source", "sourceMessage"), ("bank", "bankMessage")] {
                if row.contains_key(message) {
                    row.remove(field);
                }
            }
        }
    }
    for side in ["corp", "runner"] {
        let player = fields
            .get_mut(side)
            .and_then(Value::as_object_mut)
            .ok_or(INCOMPLETE)?;
        player.remove("identityAbility");
        if let Some(id) = player.get_mut("identity") {
            face(id);
        }
        for zone in ["hand", "discard", "scored", "other"] {
            pile(player.get_mut(zone));
        }
    }
    if let Some(focus) = fields.get_mut("focus") {
        face(focus);
    }
    pile(fields.get_mut("rig"));
    if let Some(sites) = fields.get_mut("servers").and_then(Value::as_array_mut) {
        for site in sites {
            for zone in ["ice", "root"] {
                pile(site.get_mut(zone));
            }
        }
    }
    Ok(view)
}

// Reuse a verified suffix only. Counts distinguish identical consecutive
// events, including native one-line windows. Older archives had no counts.
fn overlap(before: &[Value], next: &[Value], old: Option<u64>, new: Option<u64>) -> usize {
    if let (Some(old), Some(new)) = (old, new) {
        let Some(added) = new.checked_sub(old) else {
            return 0;
        };
        let keep = next.len().saturating_sub(added as usize);
        if keep <= before.len() && before[before.len() - keep..] == next[..keep] {
            return keep;
        }
        return 0;
    }
    let mut keep = before.len().min(next.len());
    while keep > 0 && before[before.len() - keep..] != next[..keep] {
        keep -= 1;
    }
    keep
}

// The wire protocol merges player fields, with null denoting removal.
// A changed server updates just its slot if no site appeared or moved.
fn changes(old: &Board, new: &Board, root: bool) -> Board {
    let mut delta = Board::new();
    for (k, v) in new {
        if root
            && matches!(k.as_str(), "logMessages" | "events")
            && let (Some(before), Some(next)) = (old.get(k).and_then(Value::as_array), v.as_array())
        {
            let log = k == "logMessages";
            let counter = if log { "logCount" } else { "eventCount" };
            let keep = overlap(
                before,
                next,
                old.get(counter).and_then(Value::as_u64),
                new.get(counter).and_then(Value::as_u64),
            );
            // playbackDelta.ts always replaces an event window with zero
            // overlap, even across consecutive steps with no events.
            if !log && keep == 0 {
                delta.insert(k.clone(), v.clone());
            } else if keep != before.len() || keep != next.len() {
                if !log || keep != before.len() {
                    delta.insert(
                        if log { "logDrop" } else { "eventDrop" }.into(),
                        json!(before.len() - keep),
                    );
                }
                if keep < next.len() {
                    delta.insert(k.clone(), Value::Array(next[keep..].to_vec()));
                }
            }
            continue;
        }
        if old.get(k) == Some(v) {
            continue;
        }
        if root && matches!(k.as_str(), "corp" | "runner") {
            let part = changes(old[k].as_object().unwrap(), v.as_object().unwrap(), false);
            delta.insert(k.clone(), Value::Object(part));
        } else if root
            && k == "servers"
            && let (Some(a), Some(b)) = (old.get(k).and_then(Value::as_array), v.as_array())
            && a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| x.is_object() && y.is_object() && x["id"] == y["id"])
        {
            let mut sites = Board::new();
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    sites.insert(
                        i.to_string(),
                        Value::Object(changes(
                            x.as_object().unwrap(),
                            y.as_object().unwrap(),
                            false,
                        )),
                    );
                }
            }
            delta.insert("serverChanges".into(), Value::Object(sites));
        } else {
            delta.insert(k.clone(), v.clone());
        }
    }
    for k in old.keys() {
        if !new.contains_key(k) {
            delta.insert(k.clone(), Value::Null);
        }
    }
    delta
}

fn append(
    previous: &mut Option<Board>,
    board: Board,
    mut entry: Value,
    at: Option<u64>,
    private: bool,
) -> Value {
    let patch = match previous.as_ref() {
        Some(old) => changes(old, &board, true),
        None => board.clone(),
    };
    // Re-emitting an unchanged empty window is a wire detail. It must
    // not reveal the time of an otherwise invisible private decision.
    let visible = || {
        patch.keys().any(|key| {
            key != "events" || previous.as_ref().and_then(|p| p.get(key)) != board.get(key)
        })
    };
    if let Some(at) = at
        && (!private || visible())
    {
        entry["recordedAt"] = json!(at);
    }
    entry["board"] = Value::Object(patch);
    *previous = Some(board);
    entry
}

pub(super) fn first_new_line(
    previous: &[Value],
    next: &[Value],
    count: Option<u64>,
    end: Option<u64>,
) -> usize {
    match (count, end) {
        (Some(before), Some(after)) => next
            .len()
            .saturating_sub(after.saturating_sub(before) as usize),
        _ => overlap(previous, next, count, end),
    }
}

fn log(frame: &Value, steps: Vec<Position>) -> Result<Value, String> {
    let after = frame.get("after");
    let start = detail_start(frame, &steps, |s| s.rev)?;
    let context = start.saturating_sub(1);
    let mut previous = None;
    let mut entries = Vec::new();
    let mut page = json!({});
    let mut bytes = 0;
    for (i, position) in steps
        .into_iter()
        .enumerate()
        .skip(context)
        .take(PAGE_SIZE + start - context)
    {
        let Position { rev, at, view, .. } = position;
        let Value::Object(mut current) = view else {
            return Err(INCOMPLETE.into());
        };
        current.remove("choices");
        current.remove("decklist");
        for seat in ["corp", "runner"] {
            current
                .get_mut(seat)
                .and_then(Value::as_object_mut)
                .ok_or(INCOMPLETE)?
                .remove("deckOrder");
        }
        if i < start {
            page["previous"] = json!({"step":rev,"board":current});
            previous = Some(current);
            continue;
        }
        let entry = append(&mut previous, current, json!({"step":rev}), at, true);
        if after.is_some() {
            bytes += serde_json::to_vec(&entry).unwrap().len() + 1;
        }
        entries.push(entry);
        if entries.len().is_multiple_of(RECENT) && bytes >= 1024 * 1024 {
            break;
        }
    }
    page["steps"] = Value::Array(entries);
    Ok(page)
}

fn playback_move(
    actor: &str,
    side: &str,
    kind: &str,
    label: &str,
    message: Option<Value>,
) -> Value {
    if actor != side && side != "omni" {
        return json!({"kind":"private","actor":actor});
    }
    match kind {
        "keep" | "mulligan" | "end-turn" | "jack-out" | "credit" | "draw" | "purge"
        | "remove-tag" | "concede" | "respond" | "cancel-order" | "pass" => {
            json!({"kind":kind,"actor":actor})
        }
        // A label doesn't prove the exact target, host, or price of a more
        // complex action. Retain its caption without inventing those facts.
        _ => {
            json!({"kind":"legacy","actor":actor,"message":message.unwrap_or_else(||literal(label))})
        }
    }
}

fn legacy_caption(actor: &str, side: &str, label: &str, opening: bool) -> (String, Value) {
    if opening {
        return ("Opening deal".into(), json!({"key":"Opening deal"}));
    }
    if actor != side && side != "omni" {
        let key = format!("{actor} decision");
        return (key.clone(), json!({"key":key}));
    }
    let message =
        json!({"key":"@join","args":{"0":{"key":actor},"1":literal(label),"separator":" · "}});
    (format!("{actor} · {label}"), message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording(side: &str) -> (Value, Vec<Step>) {
        // 2 and 3 were discarded by an earlier rewind. Both surviving
        // decisions have the same public caption, but distinct timestamps.
        let opening = json!({
            "side":side, "decision":"runner", "actions":[{"key":"private-capability"}],
            "corp":{}, "runner":{}, "log":[], "logCount":0, "servers":[{"id":"hq","ice":[]}],
        });
        let mut first = opening.clone();
        first["log"] = json!(["Opponent decision"]);
        first["logCount"] = 1.into();
        let mut last = first.clone();
        last["winner"] = "corp".into();
        last["logCount"] = 2.into();
        last["servers"][0]["ice"] = json!([{"uid":"a"}]);
        let brief = json!({"winner":"corp","side":side,"revision":4,"branch":1,"version":"test"});
        (
            brief,
            vec![
                Step {
                    rev: 0,
                    at: 100,
                    label: String::new(),
                    message: None,
                    view: opening,
                    kind: String::new(),
                    by: None,
                    group: None,
                },
                Step {
                    rev: 1,
                    at: 101,
                    label: "Draw".into(),
                    message: None,
                    view: first,
                    kind: "draw".into(),
                    by: Some(Side::Runner),
                    group: None,
                },
                Step {
                    rev: 4,
                    at: 104,
                    label: "hidden choice".into(),
                    message: None,
                    view: last,
                    kind: "select".into(),
                    by: Some(Side::Runner),
                    group: None,
                },
            ],
        )
    }

    #[test]
    fn grouped_payouts_keep_duplicate_copy_order_and_only_reveal_it_to_the_actor() {
        let prior = json!({"rig":[
            {"uid":"a", "id":"daily_casts"}, {"uid":"b", "id":"daily_casts"}
        ]});
        let offers = ["b", "a"].map(|uid| {
            json!({
                "id":"daily_casts","card":uid,"triggerIncome":2,"key":"private-capability"
            })
        });
        for side in ["runner", "corp"] {
            let (brief, mut steps) = recording(side);
            let group =
                Group::capture(&prior, offers.clone().into_iter(), TriggerPlan::Collect).unwrap();
            assert_eq!(group.caption(), "Collect 4₡ · Daily Casts, Daily Casts");
            steps[1].label = group.caption();
            steps[1].kind = group.kind().into();
            steps[1].group = Some(group);
            let tape = reply(
                "replay",
                &json!({"formatVersion":3,"perspective":side}),
                &brief,
                steps,
            )
            .unwrap();
            let expected = if side == "runner" {
                json!({"kind":"collect","actor":"runner","credits":4,"targets":[
                    {"id":"daily_casts","uid":"b"},{"id":"daily_casts","uid":"a"}
                ]})
            } else {
                assert!(!tape.to_string().contains("daily_casts"));
                json!({"kind":"private","actor":"runner"})
            };
            assert_eq!(tape["steps"][1]["move"], expected);
            assert!(!tape.to_string().contains("private-capability"));
        }
    }

    #[test]
    fn order_uses_visible_hosted_copies_and_cancellation_uses_the_recorded_actor() {
        let prior = json!({"servers":[{"ice":[{"uid":"hidden-slot",
            "hosted":[{"uid":"program","id":"botulus"}]
        }]}]});
        let offers = [
            json!({"id":"botulus","card":"program"}),
            json!({"id":"fermenter","card":"not-on-board"}),
        ];
        let order = Group::capture(&prior, offers.into_iter(), TriggerPlan::Order).unwrap();
        assert_eq!(order.caption(), "Resolve in order · Botulus → Fermenter");
        let (brief, mut steps) = recording("runner");
        steps[1].kind = order.kind().into();
        steps[1].group = Some(order);
        steps[1].view["decision"] = "corp".into();
        steps[2].kind = "cancel-order".into();
        let tape = reply(
            "replay",
            &json!({"formatVersion":3,"perspective":"runner"}),
            &brief,
            steps,
        )
        .unwrap();
        assert_eq!(
            tape["steps"][1]["move"],
            json!({
                "kind":"order","actor":"runner","deck":false,
                "targets":[{"id":"botulus","uid":"program"},{"id":"fermenter"}]
            })
        );
        assert_eq!(
            tape["steps"][2]["move"],
            json!({"kind":"cancel-order","actor":"runner"})
        );
    }

    #[test]
    fn empty_event_windows_round_trip_without_dating_hidden_moves() {
        let (brief, mut steps) = recording("corp");
        steps[0].view["events"] = json!([]);
        steps[0].view["eventCount"] = json!(0);
        steps[1].view = steps[0].view.clone();
        steps[2].view["events"] = json!([]);
        steps[2].view["eventCount"] = json!(0);
        let frame = json!({"formatVersion":3,"perspective":"corp"});
        let tape = reply("replay", &frame, &brief, steps).unwrap();
        let quiet = &tape["steps"][1];
        assert_eq!(quiet["board"], json!({"events":[]}));
        assert!(quiet.get("recordedAt").is_none());
        let last = &tape["steps"][2];
        assert_eq!(last["board"]["events"], json!([]));
        assert_eq!(last["recordedAt"], 104);
    }

    #[test]
    fn report_cursors_use_authorized_branch_and_skip_preferences() {
        let (mut brief, mut steps) = recording("runner");
        let frame =
            json!({"formatVersion":3,"admin":true,"perspective":"omni","reportedRevision":0});
        assert!(reply("replay", &frame, &brief, steps.clone()).is_err());
        brief["reportedRevision"] = 4.into();
        steps[1].kind = "preference".into();
        let tape = reply("adminReplay", &frame, &brief, steps.clone()).unwrap();
        assert_eq!(tape["reportedMove"], 1);
        assert_eq!(tape["steps"].as_array().unwrap().len(), 2);
        assert!(!tape.to_string().contains("private-capability"));
        brief["reportedRevision"] = 2.into();
        assert!(reply("adminReplay", &frame, &brief, steps).is_err());
    }

    #[test]
    fn repeated_lines_survive_paging_on_a_rewound_branch() {
        let (brief, steps) = recording("corp");
        let mut frame = json!({"details":true,"branch":1,"revision":4,"after":1});
        let page = reply("log", &frame, &brief, steps.clone()).unwrap();
        assert_eq!(page["previous"]["step"], 1);
        let row = &page["steps"][0];
        assert_eq!(row["step"], 4);
        assert_eq!(row["recordedAt"], 104);
        assert_eq!(row["board"]["logDrop"], 1);
        assert_eq!(row["board"]["logMessages"].as_array().unwrap().len(), 1);
        assert_eq!(row["board"]["serverChanges"]["0"]["ice"][0]["uid"], "a");
        frame["after"] = 2.into();
        assert_eq!(
            reply("log", &frame, &brief, steps.clone()).unwrap_err(),
            INCOMPLETE
        );
        frame["details"] = false.into();
        frame["revision"] = 1.into();
        assert_eq!(
            reply("log", &frame, &brief, steps.clone()).unwrap(),
            json!(["Opponent decision"])
        );
        frame["branch"] = 0.into();
        assert_eq!(
            reply("log", &frame, &brief, steps).unwrap_err(),
            "The match was rewound. Reopen the log."
        );
    }

    #[test]
    fn spectator_logs_never_include_draw_order_even_with_full_visibility() {
        let (mut brief, mut steps) = recording("runner");
        steps[0].view["corp"]["deckOrder"] = json!(["hidden"]);
        let frame = json!({"details":true,"branch":1,"revision":4,"spectatorPerspective":"omni"});
        assert!(reply("log", &frame, &brief, steps.clone()).is_err());
        brief["spectatorPerspective"] = "omni".into();
        let page = reply("log", &frame, &brief, steps).unwrap();
        assert!(!page.to_string().contains("deckOrder"));
        assert!(page.get("spectatorPerspective").is_none());
    }

    #[test]
    fn sharing_grants_only_the_selected_perspective() {
        let (mut brief, steps) = recording("corp");
        let mut frame = json!({"formatVersion":3,"perspective":"runner","stats":true});
        let (_, other) = recording("runner");
        assert!(reply("replay", &frame, &brief, other.clone()).is_err());
        brief["grantedView"] = "runner".into();
        assert!(reply("replay", &frame, &brief, steps.clone()).is_err());
        let tape = reply("replay", &frame, &brief, other).unwrap();
        assert_eq!(tape["steps"][1]["move"]["kind"], "draw");
        assert!(tape.get("opponentClicks").is_none());
        frame["perspective"] = "omni".into();
        assert!(reply("replay", &frame, &brief, steps.clone()).is_err());
        brief["shared"] = true.into();
        let tape = reply("replay", &frame, &brief, steps.clone()).unwrap();
        assert_eq!(tape["steps"][2]["move"]["actor"], "runner");
        assert!(tape.to_string().contains("hidden choice"));
        brief["replayExpiresAt"] = 0.into();
        assert!(reply("replay", &frame, &brief, steps).is_err());
    }

    #[test]
    fn older_files_and_compact_private_moves_hide_targets_and_capabilities() {
        let (mut brief, mut steps) = recording("corp");
        let mut quiet = steps[0].clone();
        quiet.rev = 2;
        quiet.kind = "preference".into();
        quiet.by = Some(Side::Runner);
        steps.insert(2, quiet);
        steps[1].view = steps[0].view.clone();
        for format in 1..=3 {
            let frame =
                json!({"formatVersion":format,"perspective":"corp","stats":true,"legacyMove":2});
            let data = reply("replay", &frame, &brief, steps.clone()).unwrap();
            assert!(!data.to_string().contains("hidden choice"));
            assert!(!data.to_string().contains("private-capability"));
            if format == 3 {
                assert_eq!(data["bookmark"], 1);
                let tape = &data["replay"];
                assert_eq!(
                    tape["opponentClicks"],
                    json!({"basicDraw":1,"basicCredit":0})
                );
                assert_eq!(
                    tape["steps"][1],
                    json!({"move":{"kind":"private","actor":"runner"},"board":{}})
                );
            } else {
                assert_eq!(data["decisionMessages"][1]["key"], "runner decision");
                assert_eq!(data["views"][0].get("log").is_some(), format == 1);
            }
        }
        brief["reportedRevision"] = 2.into();
        let frame = json!({"formatVersion":3,"perspective":"corp","legacyMove":999});
        let tail = reply("replay", &frame, &brief, steps).unwrap();
        assert_eq!(tail["bookmark"], 2);
        assert_eq!(tail["replay"]["reportedMove"], 1);
    }
}
