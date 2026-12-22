//! A waiting-room address can be a seat invite, a watch key, or an opaque
//! public directory ID. Echo only the submitted address. A deal exchanges it
//! for a match-scoped grant and ends this chat subscription.
use super::{
    Identity, Json, Result, Room, Transaction, Update, WAITING_MS, changed, database, now, reply,
    talk,
};
use serde_json::{Value, json};

const UNAVAILABLE: &str =
    "Table unavailable. The room may have closed or the match may have started.";

async fn room(
    tx: &Transaction<'_>,
    who: &Identity,
    address: &str,
    writing: bool,
) -> Result<Option<Room>> {
    if who.user.is_none() || address.contains('\0') || address.len() > 80 {
        return Ok(None);
    }
    let lookup = if address.starts_with("private:") {
        "SELECT data FROM native_rooms WHERE 'private:' ||
          translate(rtrim(encode(sha256(convert_to(id,'UTF8')),'base64'),'='),'+/','-_')=$1"
    } else {
        "SELECT data FROM native_rooms WHERE id=$1 OR data->>'watchInvite'=$1"
    };
    let sql = if writing {
        format!("{lookup} FOR UPDATE")
    } else {
        lookup.to_owned()
    };
    let Some(row) = tx.query_opt(&sql, &[&address]).await.map_err(database)? else {
        return Ok(None);
    };
    let Json(room): Json<Room> = row.try_get(0).map_err(database)?;
    let authorized = match room.policy.viewing() {
        "invite" => room.policy.watch_invite.as_deref().unwrap_or(&room.id) == address,
        "public" => room.id == address || (room.policy.private && address.starts_with("private:")),
        _ => false,
    };
    if !authorized
        || room.side(&who.owner).is_some()
        || (room.game.is_none() && room.last_active_at <= now() - WAITING_MS)
    {
        return Ok(None);
    }
    Ok(Some(room))
}

pub(in crate::native) async fn read(
    tx: &Transaction<'_>,
    who: &Identity,
    p: &Value,
) -> Result<Update> {
    let address = p["room"]
        .as_str()
        .filter(|s| s.encode_utf16().count() <= 80)
        .ok_or("Invalid request")?;
    match p["watch"].as_bool() {
        Some(false) => return Ok(Update::default()),
        None => return Err("Invalid request".into()),
        Some(true) => {}
    }
    let closed = || reply(json!({"id":address,"lines":[],"closed":true}));
    let Some(room) = room(tx, who, address, false).await? else {
        return Ok(closed());
    };
    let mut feed = json!({"id":address,"lines":[]});
    if let Some(game) = &room.game {
        let Some(row)=tx.query_opt(
            "SELECT data->>'watchKey',data->>'publicFullInfo'='true' AND data->>'fullKey' IS NOT NULL
             FROM native_matches WHERE id=$1 AND data->>'room'=$2 AND data->>'spectators'='true'
             AND coalesce((data->>'replayExpiresAt')::bigint>$3,true)
             AND coalesce((data->>'openExpiresAt')::bigint>$3,true)",
            &[game,&room.id,&now()]).await.map_err(database)? else{return Ok(closed())};
        feed["match"] = json!(game);
        if row.get::<_, Option<bool>>(1) == Some(true) {
            feed["publicFullInfo"] = true.into();
        }
        if room.policy.viewing() == "invite" {
            let Some(key) = row.get::<_, Option<String>>(0) else {
                return Ok(closed());
            };
            feed["watchKey"] = key.into();
        }
    } else {
        feed["lines"] = Value::Array(
            room.messages
                .iter()
                .map(|m| {
                    let mut line =
                        json!({"n":m["n"],"at":m["at"],"text":m["text"],"name":m["name"]});
                    if let Some(side) = m.get("side") {
                        line["side"] = side.clone();
                    }
                    if m["owner"] == who.owner {
                        line["mine"] = true.into();
                    }
                    line
                })
                .collect(),
        );
    }
    Ok(reply(feed))
}

pub(in crate::native) async fn post(
    tx: &Transaction<'_>,
    who: &Identity,
    address: &str,
    p: &Value,
) -> Result<Update> {
    let mut room = room(tx, who, address, true).await?.ok_or(UNAVAILABLE)?;
    if room.game.is_some() {
        return Err(UNAVAILABLE.into());
    }
    let text = talk::text(&p["text"])?;
    let at = now();
    let recent = room
        .messages
        .iter()
        .filter(|m| m["side"].is_null() && m["at"].as_i64().is_some_and(|t| t > at - 10_000));
    if recent.clone().count() >= 32 || recent.filter(|m| m["owner"] == who.owner).count() >= 6 {
        return Err("Spectator chat is busy. Try again in a few seconds.".into());
    }
    let n = 1 + room
        .messages
        .last()
        .and_then(|m| m["n"].as_i64())
        .unwrap_or_default();
    room.messages
        .push(json!({"n":n,"at":at,"owner":who.owner,"name":who.user,"text":text}));
    if room.messages.len() > 64 {
        room.messages.remove(0);
    }
    tx.execute(
        "UPDATE native_rooms SET data=$2 WHERE id=$1",
        &[&room.id, &Json(&room)],
    )
    .await
    .map_err(database)?;
    Ok(changed(n.into()))
}
