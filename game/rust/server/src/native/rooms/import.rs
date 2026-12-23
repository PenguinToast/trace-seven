//! Read-only inventory and offline transfer share one occupied-table check.
//! Only a transfer holds the match lock and then locks the room, as for rematches.
use super::{Result, Room, Side, Transaction, database, flag, now};
use serde_json::Value;

const INVALID: &str = "The active game and its saved table do not agree.";

fn owner(game: &Value, side: Side) -> Result<&str> {
    let seat = &game["seats"][side.name()];
    // Early seat records omitted account. Both owners must still match
    // the match indexes and existing account rows in the same snapshot.
    if !flag(seat, "account", true)? {
        return Err(INVALID.into());
    }
    seat["owner"]
        .as_str()
        .filter(|s| !s.is_empty() && *s != "AI")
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
    for side in [Side::Corp, Side::Runner] {
        if owner(&saved, side)? != owner(game, side)? {
            return Err(INVALID.into());
        }
        saved["seats"][side.name()]["account"] = true.into();
    }
    // Older rooms omit false flags. An invite grants viewing only while it
    // has not been revoked by a server that saved spectators=false.
    let invite = saved["watchInvite"].as_str().is_some_and(|s| !s.is_empty());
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
    // Seat listing and board viewing are separate. A public table can
    // close viewing while the dealt match still has its original listed bit.
    let public_seats = flag(game, "publicSeats", false)?;
    let listed = flag(game, "listed", false)?;
    if p.spectators != flag(game, "spectators", false)?
        || p.public_seats != public_seats
        || (!p.private || p.public_seats) != (listed || public_seats)
        || p.allow_spectator_chat != flag(game, "allowSpectatorChat", true)?
        || p.open_decklists != flag(game, "openDecklists", false)?
        || p.live_pointers.unwrap_or(false) != flag(game, "livePointers", false)?
        || p.full_info != game["fullKey"].is_string()
        || p.public_full_info != flag(game, "publicFullInfo", false)?
        || p.public_spectators != flag(game, "publicSpectators", false)?
        || (p.public_full_info && (!p.full_info || p.viewing() != "public"))
        || (p.watch_invite.is_some() && (!invite || p.viewing() != "invite"))
        || (p.viewing() == "invite") != game["watchKey"].is_string()
        || (p.viewing() == "public") != (p.spectators && (listed || p.public_spectators))
    {
        return Err(INVALID.into());
    }
    for side in [Side::Corp, Side::Runner] {
        let seat = room.seats.get(&side).ok_or(INVALID)?;
        let dealt = &game["seats"][side.name()]["deck"];
        let deck = seat.deck.as_ref().ok_or(INVALID)?;
        if !seat.ready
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

pub(in crate::native) async fn import_room(
    tx: &Transaction<'_>,
    game: &Value,
    write: bool,
) -> Result<()> {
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
    let mut sql = String::from(
        "SELECT r.data FROM rooms r JOIN matches m ON m.id=$2
         JOIN accounts c ON c.owner=m.c JOIN accounts d ON d.owner=m.r
         WHERE r.id=$1 AND m.c=$3 AND m.r=$4 AND m.c<>m.r",
    );
    if write {
        sql.push_str(" FOR UPDATE OF r FOR KEY SHARE OF c,d");
    }
    let row = tx
        .query_opt(&sql, &[&id, &game_id, &corp, &runner])
        .await
        .map_err(database)?
        .ok_or(INVALID)?;
    let saved = serde_json::from_str(row.try_get(0).map_err(database)?).map_err(|_| INVALID)?;
    let room = validate(saved, game, now())?;
    // A concurrent conversion or an existing native invitation cannot be
    // replaced by an imported record. Leave source rows intact.
    if write {
        return room.insert(tx).await;
    }
    // The inventory also runs against TypeScript-only schemas before
    // native tables exist. Check collisions when they are present.
    let native: bool = tx
        .query_one("SELECT to_regclass('native_rooms') IS NOT NULL", &[])
        .await
        .map_err(database)?
        .try_get(0)
        .map_err(database)?;
    if native
        && tx
            .query_opt("SELECT FROM native_rooms WHERE id=$1", &[&id])
            .await
            .map_err(database)?
            .is_some()
    {
        return Err(INVALID.into());
    }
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
    assert_eq!(room.last_active_at, Some(42));
    assert_eq!(room.messages[0]["text"], "start");
    assert!(validate(saved.clone(), &game, 150).is_err());
    saved["spectators"] = false.into();
    assert!(validate(saved.clone(), &game, 99).is_err());
    // closeViewing(all) can leave a stale watch invitation on an old
    // replica and a listed bit on a game with public seats. Never reopen it.
    let mut closed = game.clone();
    closed["publicSeats"] = true.into();
    closed["listed"] = true.into();
    closed["spectators"] = false.into();
    closed.as_object_mut().unwrap().remove("watchKey");
    assert!(validate(saved.clone(), &closed, 99).is_err());
    saved["publicSeats"] = true.into();
    let room = validate(saved.clone(), &closed, 99).unwrap();
    assert_eq!(room.policy.viewing(), "off");
    assert!(room.policy.watch_invite.is_none());
    saved.as_object_mut().unwrap().remove("publicSeats");
    saved["spectators"] = true.into();
    saved["allowSpectatorChat"] = false.into();
    assert!(validate(saved.clone(), &game, 99).is_err());
    saved.as_object_mut().unwrap().remove("allowSpectatorChat");
    saved["match"] = "later".into();
    assert!(validate(saved.clone(), &game, 99).is_err());
    saved["match"] = "active".into();
    saved["seats"]["corp"]["owner"] = "other".into();
    assert!(validate(saved, &game, 99).is_err());
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn inventory_checks_early_room_owners_without_writing_or_locking() {
    use serde_json::json;
    crate::native::testdb::isolated(|mut db| async move {
        let seat = |side: &str| {
            json!({"owner":side,"name":side,"ready":true,
                   "deck":{"side":side,"format":"standard","identity":"name","cards":{"card":3}}})
        };
        let game = json!({"id":"active","room":"table","at":42,"listed":true,"spectators":true,
            "seats":{"corp":seat("corp"),"runner":seat("runner")}});
        let room = json!({"id":"table","match":"active","format":"standard","title":"A",
            "private":false,"spectators":true,"seats":game["seats"]});
        db.execute(
            "INSERT INTO matches(id,c,r,data) VALUES ('active','corp','runner',$1)",
            &[&game.to_string()],
        ).await.unwrap();
        db.execute(
            "INSERT INTO rooms(id,data) VALUES ('table',$1)",
            &[&room.to_string()],
        ).await.unwrap();
        db.batch_execute("INSERT INTO accounts(owner,username,recovery,profile)
                          VALUES ('corp','Corp','stub','{}')").await.unwrap();
        let tx = db.build_transaction().read_only(true).start().await.unwrap();
        assert_eq!(import_room(&tx, &game, false).await.unwrap_err(), INVALID);
        tx.commit().await.unwrap();
        db.batch_execute("INSERT INTO accounts(owner,username,recovery,profile)
                          VALUES ('runner','Runner','stub','{}')").await.unwrap();
        let tx = db.build_transaction().read_only(true).start().await.unwrap();
        import_room(&tx, &game, false).await.unwrap();
        let mut guest = game.clone();
        guest["seats"]["corp"]["account"] = false.into();
        assert!(import_room(&tx, &guest, false).await.is_err());
        tx.commit().await.unwrap();
        let tx = db.transaction().await.unwrap();
        import_room(&tx, &game, true).await.unwrap();
        tx.commit().await.unwrap();
        let tx = db.build_transaction().read_only(true).start().await.unwrap();
        assert_eq!(import_room(&tx, &game, false).await.unwrap_err(), INVALID);
        let row = tx.query_one(
            "SELECT n.data, r.data::jsonb FROM native_rooms n JOIN rooms r USING(id) WHERE n.id='table'",
            &[],
        ).await.unwrap();
        let converted: Value = row.get(0);
        assert_eq!(converted["seats"]["corp"]["account"], true);
        assert_eq!(converted["seats"]["runner"]["account"], true);
        assert_eq!(row.get::<_, Value>(1), room);
        tx.commit().await.unwrap();
    }).await;
}
