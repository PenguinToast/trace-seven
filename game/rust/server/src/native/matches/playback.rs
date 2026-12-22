//! Playback of one verified branch. Each checkpoint supplies the projection
//! authorized for this request and its visible log line.
//! The live menu and its signed credentials never belong to a recording.
pub(super) mod messages;

use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, write::GzEncoder};
use serde_json::{Map, Value, json};
use std::io::Write;

type Step = (i32, u64, String, Value, String);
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

pub(super) fn reply(
    op: &str,
    frame: &Value,
    brief: &Value,
    mut steps: Vec<Step>,
) -> Result<Value, String> {
    available(brief)?;
    let side = seat(&brief["side"])?;
    let selected = match op {
        "log" => {
            let through = log_through(frame, brief)?;
            steps.truncate(steps.partition_point(|s| i64::from(s.0) <= through));
            side
        }
        "adminReplay" => "omni",
        "replay" => perspective(frame, brief)?,
        _ => return Err("Unknown request".into()),
    };
    let mut actor = side;
    let mut clicks = (frame["stats"] == true && selected == side).then_some((0usize, 0usize));
    let mut positions = Vec::with_capacity(steps.len());
    for (rev, at, label, view, kind) in steps {
        // A concession is legal even while the opponent has priority.
        if kind == "concede" {
            actor = if seat(&brief["winner"])? == "corp" {
                "runner"
            } else {
                "corp"
            };
        }
        if actor != side
            && let Some((draw, credit)) = &mut clicks
        {
            match kind.as_str() {
                "draw" => *draw += 1,
                "credit" => *credit += 1,
                "legacy" | "private" => clicks = None,
                _ => (),
            }
        }
        let movement = if rev == 0 {
            json!({"kind":"opening"})
        } else if kind == "preference" {
            json!({"kind":"preference","actor":actor})
        } else {
            playback_move(actor, selected, &kind, &label)
        };
        actor = seat(&view["decision"])?;
        positions.push(Position {
            rev,
            at: Some(at),
            view: compact(view)?,
            movement,
            label,
        });
    }
    recorded(op, frame, brief, positions, clicks)
}

pub(super) fn recorded(
    op: &str,
    frame: &Value,
    brief: &Value,
    steps: Vec<Position>,
    clicks: Option<(usize, usize)>,
) -> Result<Value, String> {
    available(brief)?;
    let side = seat(&brief["side"])?;
    // A full spectator log is granted by the connection subscription.
    // The request itself can neither add this grant nor choose a new seat.
    let selected = match op {
        "log" if brief["spectatorPerspective"] == "omni" => "omni",
        "log" => side,
        "adminReplay" => "omni",
        "replay" => perspective(frame, brief)?,
        _ => return Err(INVALID.into()),
    };
    let orientation = if selected == "omni" { side } else { selected };
    if steps.first().map(|s| s.rev) != Some(0) || steps.windows(2).any(|s| s[0].rev >= s[1].rev) {
        return Err(INCOMPLETE.into());
    }
    for position in &steps {
        let view = &position.view;
        if view["side"] != orientation
            || (selected != "omni"
                && ["corp", "runner"]
                    .iter()
                    .any(|seat| view[seat].get("deckOrder").is_some()))
        {
            return Err("Seat view unavailable".into());
        }
        if position.at.is_some_and(|at| at > 8_640_000_000_000_000)
            || !view["logMessages"].is_array()
        {
            return Err(INCOMPLETE.into());
        }
    }
    if op == "log" {
        return log(frame, steps);
    }
    replay(frame, brief, selected, steps, clicks)
}

// Preserve assembled English literally, including braces in printed titles.
// The browser can localize the surrounding seat and standard move names.
fn literal(text: &str) -> Value {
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

// Expanded live boards and expanded recordings use the same message shape.
pub(super) fn populate_log(view: &mut Value) {
    if let Some(lines) = view["log"].as_array() {
        let messages = lines
            .iter()
            .filter_map(Value::as_str)
            .map(|text| json!({"kind":"other","message":literal(text),"raw":text}))
            .collect();
        view["logMessages"] = Value::Array(messages);
    }
}

// Match engine/playbackBoard.ts for native browser projections. Opt in to
// visible fields. A future live control cannot expand the archive by default.
pub(super) fn compact(mut view: Value) -> Result<Value, String> {
    let fields = view.as_object_mut().ok_or(INCOMPLETE)?;
    if let Some(label) = fields
        .get("winCondition")
        .and_then(Value::as_str)
        .and_then(trace7_live::manual::view::win_label)
        && fields.get("reason").and_then(Value::as_str) == Some(label)
    {
        fields.remove("reason");
    }
    let lines = fields
        .get("log")
        .and_then(Value::as_array)
        .ok_or(INCOMPLETE)?;
    let mut messages = Vec::with_capacity(lines.len());
    for text in lines {
        messages.push(json!({"kind":"other","message":literal(text.as_str().ok_or(INCOMPLETE)?)}));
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
                    | "resources"
                    | "resultAction"
                    | "resultCause"
                    | "logCount"
                    | "decklist"
            )
    });
    fields.insert("logMessages".into(), Value::Array(messages));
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
    if frame["details"] != true {
        let mut lines = Vec::new();
        let mut previous: &[Value] = &[];
        let mut count = None;
        for position in &steps {
            let next = position.view["logMessages"].as_array().ok_or(INCOMPLETE)?;
            let end = position.view["logCount"].as_u64();
            let keep = first_new_line(previous, next, count, end);
            for item in &next[keep..] {
                let mut entry = messages::line(item.clone())?;
                lines.push(if frame["structured"] == true {
                    entry
                } else {
                    entry["raw"].take()
                });
            }
            count = end;
            previous = next;
        }
        return Ok(Value::Array(lines));
    }
    let after = frame.get("after").map(integer).transpose()?;
    let start = match after {
        None => steps.len().saturating_sub(RECENT),
        Some(-1) => 0,
        Some(n) if n >= 0 && n < integer(&frame["revision"])? => {
            steps
                .binary_search_by_key(&n, |s| i64::from(s.rev))
                .map_err(|_| INCOMPLETE)?
                + 1
        }
        _ => return Err(INVALID.into()),
    };
    if start == steps.len() {
        return Err(INCOMPLETE.into());
    }
    let context = start.saturating_sub(1);
    let mut previous = None;
    let mut entries = Vec::new();
    let mut page = json!({});
    let mut bytes = 0;
    for (i, position) in steps
        .into_iter()
        .enumerate()
        .skip(context)
        .take(1024 + start - context)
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

fn playback_move(actor: &str, side: &str, kind: &str, label: &str) -> Value {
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
        _ => json!({"kind":"legacy","actor":actor,"message":literal(label)}),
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

fn replay(
    frame: &Value,
    brief: &Value,
    side: &str,
    steps: Vec<Position>,
    clicks: Option<(usize, usize)>,
) -> Result<Value, String> {
    let format = match integer(&frame["formatVersion"]) {
        Ok(3) => Format::Playback,
        Ok(2) => Format::Compact,
        _ => Format::Expanded,
    };
    let target = if format == Format::Playback
        && let Some(m) = frame.get("legacyMove")
    {
        Some(
            usize::try_from(integer(m)?)
                .map_err(|_| INVALID)?
                .min(steps.len() - 1),
        )
    } else {
        None
    };
    let last = steps.last().ok_or(INCOMPLETE)?;
    if (brief["archivedBranch"] != true && last.view["winner"] != brief["winner"])
        || brief.get("head").is_some_and(|head| *head != last.rev)
    {
        return Err(INCOMPLETE.into());
    }
    let mut tape = json!({
        "formatVersion":format as u8, "perspective":side, "branch":brief["branch"],
        "version":brief["version"].as_str().unwrap_or("native"),
    });
    for name in ["deckFormats", "cardBacks", "cardAnimations"] {
        if !brief[name].is_null() {
            tape[name] = brief[name].clone();
        }
    }
    if let Some(reported) = brief.get("reportedRevision") {
        let rev = integer(reported)?;
        let before = steps
            .iter()
            .position(|s| i64::from(s.rev) == rev)
            .ok_or("The reported position is no longer available.")?;
        let cursor = if format == Format::Playback {
            steps[..=before]
                .iter()
                .filter(|s| s.movement["kind"] != "preference")
                .count()
                .saturating_sub(1)
        } else {
            before
        };
        tape["reportedMove"] = cursor.into();
    }
    let mut bookmark = None;
    let mut entries = Vec::with_capacity(steps.len());
    let mut messages = Vec::new();
    let mut labels = Vec::new();
    let mut previous = None;
    let mut expanded = 0;
    let mut scratch = Vec::new();
    for (i, position) in steps.into_iter().enumerate() {
        let Position {
            at,
            label,
            mut view,
            movement,
            ..
        } = position;
        let kind = movement["kind"].as_str().ok_or(INCOMPLETE)?;
        let actor = if i == 0 {
            side
        } else {
            seat(&movement["actor"])?
        };
        if (kind == "opening") != (i == 0)
            || (actor != side && side != "omni" && !matches!(kind, "private" | "preference"))
        {
            return Err(INCOMPLETE.into());
        }
        if format == Format::Playback && i != 0 && kind == "preference" {
            if target == Some(i) {
                bookmark = Some(entries.len() - 1);
            }
            continue;
        }
        if format == Format::Expanded {
            messages::expand(&mut view)?;
        }
        if format != Format::Playback {
            view["actions"] = json!([]);
        }
        let Value::Object(current) = view else {
            return Err(INCOMPLETE.into());
        };
        // Charge the restored board even for a tiny patch. The browser
        // reconstructs each v3 position with an empty actions array.
        scratch.clear();
        serde_json::to_writer(&mut scratch, &current).map_err(|_| INCOMPLETE)?;
        expanded += scratch.len()
            + if format == Format::Playback {
                b",\"actions\":[]".len()
            } else {
                0
            };
        if expanded > MAX_BYTES || entries.len() >= 30_000 {
            return Err(TOO_LARGE.into());
        }
        if format == Format::Playback {
            entries.push(append(
                &mut previous,
                current,
                json!({"move":movement}),
                at,
                kind == "private",
            ));
            if target == Some(i) {
                bookmark = Some(entries.len() - 1);
            }
        } else {
            let (caption, message) = legacy_caption(actor, side, &label, i == 0);
            expanded += serde_json::to_vec(&caption).unwrap().len()
                + serde_json::to_vec(&message).unwrap().len()
                + 3;
            if format == Format::Expanded {
                labels.push(Value::String(caption));
            }
            messages.push(message);
            entries.push(Value::Object(current));
        }
    }
    if format == Format::Playback {
        tape["steps"] = Value::Array(entries);
        if let Some((draw, credit)) = clicks
            && frame["stats"] == true
            && side == brief["side"]
        {
            tape["opponentClicks"] = json!({"basicDraw":draw,"basicCredit":credit});
        }
    } else {
        tape["views"] = Value::Array(entries);
        tape["decisionMessages"] = Value::Array(messages);
        if format == Format::Expanded {
            tape["decisions"] = Value::Array(labels);
        }
    }
    let bytes = serde_json::to_vec(&tape).map_err(|_| INCOMPLETE)?;
    if bytes.len() + 1024 > MAX_BYTES || expanded > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    if frame["compression"] == "gzip" {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(3));
        encoder.write_all(&bytes).map_err(|_| INCOMPLETE)?;
        let compressed = encoder.finish().map_err(|_| INCOMPLETE)?;
        if compressed.len().div_ceil(3) * 4 + 32 < bytes.len() {
            tape = json!({"encoding":"gzip","data":STANDARD.encode(compressed)});
        }
    }
    if let Some(bookmark) = bookmark {
        let mut wrapper = json!({"bookmark":bookmark});
        wrapper["replay"] = tape;
        return Ok(wrapper);
    }
    Ok(tape)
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
                (0, 100, String::new(), opening, String::new()),
                (1, 101, "Draw".into(), first, "draw".into()),
                (4, 104, "hidden choice".into(), last, "select".into()),
            ],
        )
    }

    #[test]
    fn empty_event_windows_round_trip_without_dating_hidden_moves() {
        let (brief, mut steps) = recording("corp");
        steps[0].3["events"] = json!([]);
        steps[0].3["eventCount"] = json!(0);
        steps[1].3 = steps[0].3.clone();
        steps[2].3["events"] = json!([]);
        steps[2].3["eventCount"] = json!(0);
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
        steps[1].4 = "preference".into();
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
        steps[0].3["corp"]["deckOrder"] = json!(["hidden"]);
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
        let (brief, mut steps) = recording("corp");
        let mut quiet = steps[0].clone();
        quiet.0 = 2;
        quiet.4 = "preference".into();
        steps.insert(2, quiet);
        steps[1].3 = steps[0].3.clone();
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
    }
}
