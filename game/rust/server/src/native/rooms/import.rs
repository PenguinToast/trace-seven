//! Offline compatibility for an occupied table. The caller already holds
//! the live match lock. Keep the same match-before-room order as a rematch.
use super::{Json, Result, Room, Side, Transaction, database, flag, now};
use serde_json::Value;

const INVALID: &str = "The active game and its saved table do not agree.";

fn owner(game: &Value, side: Side) -> Result<&str> {
    let seat = &game["seats"][side.name()];
    seat["owner"]
        .as_str()
        .filter(|s| !s.is_empty() && *s != "AI" && seat["account"] == true)
        .ok_or_else(|| INVALID.into())
}

fn validate(mut saved: Value, game: &Value, at: i64) -> Result<Room> {
    if !saved.is_object()
        || saved["id"] != game["room"]
        || saved["match"] != game["id"]
        || !game["winner"].is_null()
        || !game["guestExpiresAt"].is_null()
        || game
            .get("openExpiresAt")
            .is_some_and(|t| t.as_i64().is_none_or(|n| n <= at))
        || owner(game, Side::Corp)? == owner(game, Side::Runner)?
    {
        return Err(INVALID.into());
    }
    // Older rooms omit false flags. An invite grants viewing only while it
    // has not been revoked by a server that saved spectators=false.
    let invite = saved["watchInvite"].is_string();
    let watching = flag(&saved, "spectators", invite)?;
    if !watching || !flag(game, "spectators", false)? {
        saved["watchInvite"] = Value::Null;
        saved["spectators"] = false.into();
        for key in ["publicSpectators", "fullInfo", "publicFullInfo"] {
            saved[key] = false.into();
        }
    } else {
        saved["spectators"] = true.into();
    }
    for (k, default) in [
        ("publicSeats", false),
        ("openDecklists", false),
        ("publicSpectators", false),
        ("fullInfo", false),
        ("publicFullInfo", false),
        ("allowSpectatorChat", true),
    ] {
        saved[k] = flag(&saved, k, default)?.into();
    }
    if saved.get("lastActiveAt").is_none() {
        saved["lastActiveAt"] = game.get("lastActiveAt").unwrap_or(&game["at"]).clone();
    }
    let room: Room = serde_json::from_value(saved).map_err(|_| INVALID)?;
    let p = &room.policy;
    if p.spectators != flag(game, "spectators", false)?
        || p.open_decklists != flag(game, "openDecklists", false)?
        || p.live_pointers.unwrap_or(false) != flag(game, "livePointers", false)?
        || p.full_info != game["fullKey"].is_string()
        || p.public_full_info != flag(game, "publicFullInfo", false)?
        || p.public_spectators != flag(game, "publicSpectators", false)?
        || (p.public_full_info && (!p.full_info || p.viewing() != "public"))
        || (p.viewing() == "invite") != game["watchKey"].is_string()
        || (p.viewing() == "public"
            && !(game["listed"] == true || game["publicSpectators"] == true))
    {
        return Err(INVALID.into());
    }
    for side in [Side::Corp, Side::Runner] {
        let seat = room.seats.get(&side).ok_or(INVALID)?;
        let dealt = &game["seats"][side.name()]["deck"];
        let deck = seat.deck.as_ref().ok_or(INVALID)?;
        if !seat.account
            || !seat.ready
            || seat.owner != owner(game, side)?
            || deck["side"] != side.name()
            || deck["format"] != room.format
            || !deck["identity"].is_string()
            || !deck["cards"].is_object()
            || ["side", "format", "identity", "cards"]
                .iter()
                .any(|&k| deck[k] != dealt[k])
        {
            return Err(INVALID.into());
        }
    }
    Ok(room)
}

pub(in crate::native) async fn import_room(tx: &Transaction<'_>, game: &Value) -> Result<()> {
    let id = game["room"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?;
    let game_id = game["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?;
    let corp = owner(game, Side::Corp)?;
    let runner = owner(game, Side::Runner)?;
    let row = tx
        .query_opt(
            "SELECT r.data FROM rooms r JOIN matches m ON m.id=$2
         JOIN accounts c ON c.owner=m.c JOIN accounts d ON d.owner=m.r
         WHERE r.id=$1 AND m.c=$3 AND m.r=$4 AND m.c<>m.r
         FOR UPDATE OF r FOR KEY SHARE OF c,d",
            &[&id, &game_id, &corp, &runner],
        )
        .await
        .map_err(database)?
        .ok_or(INVALID)?;
    let saved = serde_json::from_str(row.try_get(0).map_err(database)?).map_err(|_| INVALID)?;
    let room = validate(saved, game, now())?;
    // A concurrent conversion or an existing native invitation cannot be
    // replaced by an imported record. Leave source rows intact.
    tx.execute(
        "INSERT INTO native_rooms(id,data) VALUES ($1,$2)",
        &[&id, &Json(room)],
    )
    .await
    .map_err(database)?;
    Ok(())
}

#[test]
fn active_legacy_room_preserves_invites_and_rejects_mismatched_or_expired_games() {
    use serde_json::json;
    let seat = |side: &str| {
        json!({"owner":side,"name":side,"account":true,"ready":true,
        "deck":{"side":side,"format":"starter","identity":"example","cards":{"card":3}}})
    };
    let game = json!({"id":"active","room":"table","seats":{"corp":seat("corp"),"runner":seat("runner")},
        "spectators":true,"watchKey":"viewer","at":42,"openExpiresAt":150});
    let mut saved = json!({"id":"table","match":"active","format":"starter","title":"A","seats":game["seats"],
        "private":true,"watchInvite":"view_abc","chatId":"conversation","messages":[{"text":"start"}]});
    let room = validate(saved.clone(), &game, 99).unwrap();
    assert_eq!(room.policy.viewing(), "invite");
    assert_eq!(room.policy.watch_invite.as_deref(), Some("view_abc"));
    assert_eq!(room.last_active_at, 42);
    assert_eq!(room.messages[0]["text"], "start");
    assert!(validate(saved.clone(), &game, 150).is_err());
    saved["spectators"] = false.into();
    assert!(validate(saved.clone(), &game, 99).is_err());
    saved["spectators"] = true.into();
    saved["match"] = "later".into();
    assert!(validate(saved.clone(), &game, 99).is_err());
    saved["match"] = "active".into();
    saved["seats"]["corp"]["owner"] = "other".into();
    assert!(validate(saved, &game, 99).is_err());
}
