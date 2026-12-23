//! A waiting-room address can be a seat invite, a watch key, or an opaque
//! public directory ID. Echo only the submitted address. A deal exchanges it
//! for a match-scoped grant and ends this chat subscription.
use super::{
    Identity, Result, Room, Transaction, Update, changed, database, now, reply, store::Visit, talk,
};
use serde_json::{Value, json};

const UNAVAILABLE: &str =
    "Table unavailable. The room may have closed or the match may have started.";

async fn room(
    tx: &Transaction<'_>,
    who: &Identity,
    address: &str,
    mode: Visit,
) -> Result<Option<Room>> {
    if who.user.is_none() || address.contains('\0') || address.len() > 80 {
        return Ok(None);
    }
    let Some(room) = Room::visit(tx, address, mode).await? else {
        return Ok(None);
    };
    let authorized = match room.policy.viewing() {
        "invite" => room.policy.watch_invite.as_deref().unwrap_or(&room.id) == address,
        "public" => room.id == address || (room.policy.private && address.starts_with("private:")),
        _ => false,
    };
    if !authorized || room.side(&who.owner).is_some() {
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
    let Some(room) = room(tx, who, address, Visit::Read).await? else {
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
    let mut result = reply(feed);
    if room.game.is_none() {
        result.waiting = Some(crate::native::delivery::Waiting {
            table: super::super::audience::Table::room(&room.id),
            address: address.to_owned(),
        });
    }
    Ok(result)
}

pub(in crate::native) async fn post(
    tx: &Transaction<'_>,
    who: &Identity,
    address: &str,
    p: &Value,
) -> Result<Update> {
    let mut room = room(tx, who, address, Visit::Post)
        .await?
        .ok_or(UNAVAILABLE)?;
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
    room.save(tx).await?;
    Ok(changed(n.into()))
}
