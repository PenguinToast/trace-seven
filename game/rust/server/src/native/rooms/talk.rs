//! A room chat ID is rotated whenever a seat leaves. The public lobby
//! transcript is shared, but the 'mine' bit is computed per recipient.
use super::{Result, Room, Seat, Side, Update, database, now, plain, reply};
use serde_json::{Value, json};
use tokio_postgres::{GenericClient, Transaction};

pub(in crate::native) fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && plain(s, 500, true))
        .ok_or_else(|| "Enter a message of 1 to 500 characters".into())
}

pub(super) fn post_room(room: &mut Room, seat: &Seat, side: Side, frame: &Value) -> Result<Value> {
    if room.chat_id.is_none() || frame["chatId"].as_str() != room.chat_id.as_deref() {
        return Err("The seats changed. Check who joined before sending.".into());
    }
    let n = 1 + room
        .messages
        .last()
        .and_then(|m| m["n"].as_u64())
        .unwrap_or_default();
    room.messages.push(json!({"n":n,"at":now(),"text":text(&frame["text"])?,"name":seat.name,"side":side,"owner":seat.owner}));
    if room.messages.len() > 64 {
        room.messages.remove(0);
    }
    Ok(n.into())
}

pub(super) async fn post_lobby(tx: &Transaction<'_>, owner: &str, value: &Value) -> Result<Update> {
    let text = text(value)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext('lobby-chat'), hashtext(current_schema()))",
        &[],
    )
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
