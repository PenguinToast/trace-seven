//! A room chat ID is rotated whenever a seat leaves. The public lobby
//! transcript is shared, but the 'mine' bit is computed per recipient.
use super::{Result, Room, Seat, Side, Update, database, plain, reply};
use crate::native::spans::Span;
use serde_json::{Value, json};
use tokio_postgres::{GenericClient, Transaction};

pub(in crate::native) fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && plain(s, 500, true))
        .ok_or_else(|| "Enter a message of 1 to 500 characters".into())
}

/// The same projection is served to waiting seats, followers, and live
/// boards. A spectator has no side. Owner identifiers stay server-side.
pub(in crate::native) fn lines(messages: &[Value], owner: &str) -> Value {
    messages
        .iter()
        .map(|m| {
            let mut line = json!({"n":m["n"],"at":m["at"],"text":m["text"],"name":m["name"]});
            if let Some(side) = m["side"].as_str() {
                line["side"] = side.into();
            }
            if m["owner"] == owner {
                line["mine"] = true.into();
            }
            line
        })
        .collect()
}

pub(super) fn post_room(room: &mut Room, seat: &Seat, side: Side, frame: &Value) -> Result<Value> {
    if room.chat_id.is_none() || frame["chatId"].as_str() != room.chat_id.as_deref() {
        return Err("The seats changed. Check who joined before sending.".into());
    }
    append(
        &mut room.messages,
        &seat.owner,
        &seat.name,
        Some(side),
        &frame["text"],
        crate::native::now(),
    )
}

// The same transcript follows a table into its deal. Only viewers count
// against the audience quotas, so neither player's chat can be crowded out.
pub(in crate::native) fn append(
    lines: &mut Vec<Value>,
    owner: &str,
    name: &str,
    side: Option<Side>,
    raw: &Value,
    at: u64,
) -> Result<Value> {
    let text = text(raw)?;
    if side.is_none() {
        let recent = lines.iter().filter(|m| {
            m["side"].is_null()
                && m["at"]
                    .as_u64()
                    .is_some_and(|t| t > at.saturating_sub(10_000))
        });
        if recent.clone().count() >= 32 || recent.filter(|m| m["owner"] == owner).count() >= 6 {
            return Err("Spectator chat is busy. Try again in a few seconds.".into());
        }
    }
    let n = lines
        .last()
        .and_then(|m| m["n"].as_u64())
        .unwrap_or_default()
        + 1;
    let mut msg = json!({"n":n,"at":at,"text":text,"name":name,"owner":owner});
    if let Some(side) = side {
        msg["side"] = side.name().into();
    }
    lines.push(msg);
    if lines.len() > 64 {
        lines.remove(0);
    }
    Ok(n.into())
}

#[test]
fn a_busy_audience_cannot_prevent_the_players_from_chatting() {
    let mut lines = vec![];
    let now = 50_000;
    let text = json!("Hello");
    for i in 0..32 {
        append(&mut lines, &format!("fan{i}"), "Fan", None, &text, now).unwrap();
    }
    assert!(
        append(&mut lines, "new", "New", None, &text, now)
            .unwrap_err()
            .contains("few seconds")
    );
    assert_eq!(
        append(
            &mut lines,
            "host",
            "Host",
            Some(Side::Corp),
            &json!("Thanks"),
            now
        )
        .unwrap(),
        33
    );
    lines[0]["at"] = 0.into();
    assert_eq!(
        append(&mut lines, "new", "New", None, &text, now).unwrap(),
        34
    );
}

pub(super) async fn post_lobby(tx: &Transaction<'_>, owner: &str, value: &Value) -> Result<Update> {
    let text = text(value)?;
    Span::LOCK
        .run(tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtext('lobby-chat'), hashtext(current_schema()))",
            &[],
        ))
        .await
        .map_err(database)?;
    let allowed: bool = tx
        .query_one(
            "SELECT count(*) < 32 AND count(*) FILTER (WHERE owner=$1) < 6
         FROM lobby_messages WHERE created_at > clock_timestamp()-interval '10 seconds'",
            &[&owner],
        )
        .await
        .map_err(database)?
        .get(0);
    if !allowed {
        return Err("Lobby chat is busy. Try again in a few seconds.".into());
    }
    let n: i64 = tx
        .query_one(
            "INSERT INTO lobby_messages(owner,text) VALUES ($1,$2) RETURNING n",
            &[&owner, &text],
        )
        .await
        .map_err(database)?
        .get(0);
    tx.execute("DELETE FROM lobby_messages WHERE n IN (SELECT n FROM lobby_messages ORDER BY n DESC OFFSET 32)",&[]).await.map_err(database)?;
    let mut update = reply(n.into());
    update
        .notifications
        .push(crate::native::delivery::Notice::LobbyChat);
    Ok(update)
}

pub async fn chat(db: &(impl GenericClient + Sync), owner: &str) -> Result<Value> {
    let mut rows=db.query("SELECT m.n, (extract(epoch FROM m.created_at)*1000)::bigint, a.username, m.text, m.owner=$1
        FROM lobby_messages m JOIN accounts a ON a.owner=m.owner
        WHERE m.created_at>now()-interval '24 hours' ORDER BY m.n DESC LIMIT 32",&[&owner]).await.map_err(database)?;
    rows.reverse();
    let mut lines = Vec::with_capacity(rows.len());
    for row in rows {
        let mut line = json!({"n":row.get::<_,i64>(0),"at":row.get::<_,i64>(1),"name":row.get::<_,&str>(2),"text":row.get::<_,&str>(3)});
        if row.get::<_, bool>(4) {
            line["mine"] = true.into();
        }
        lines.push(line);
    }
    Ok(Value::Array(lines))
}
