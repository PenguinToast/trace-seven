//! Waiting tables transfer once at startup. Occupied tables transfer only
//! with their verified game, locking match before room as for rematches.
use super::{Result, Room, Side, Transaction, WAITING_MS, database, deck, flag, now};
use crate::native::commands::valid_id;
use serde_json::Value;

pub(in crate::native) const INVALID: &str = "The active game and its saved table do not agree.";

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

fn decode(mut saved: Value, viewing_allowed: bool) -> Result<Room> {
    if !saved["seats"].is_object() {
        return Err(INVALID.into());
    }
    for side in [Side::Corp, Side::Runner] {
        if saved["seats"].get(side.name()).is_some() {
            owner(&saved, side)?;
            saved["seats"][side.name()]["account"] = true.into();
        }
    }
    // Older rooms omit false flags. An invite grants viewing only while it
    // has not been revoked by a server that saved spectators=false.
    let invite = saved["watchInvite"].as_str().is_some_and(|s| !s.is_empty());
    let watching = flag(&saved, "spectators", invite)?;
    if !watching || !viewing_allowed {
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
    let room: Room = serde_json::from_value(saved).map_err(|_| INVALID)?;
    let p = &room.policy;
    if !valid_id(&room.id)
        || room.seats.is_empty()
        || (p.public_full_info && (!p.full_info || p.viewing() != "public"))
        || (p.public_seats && p.viewing() == "invite" && p.watch_invite.is_none())
        || p.watch_invite
            .as_deref()
            .is_some_and(|key| !valid_id(key) || key == room.id || p.viewing() != "invite")
    {
        return Err(INVALID.into());
    }
    Ok(room)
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
    }
    if saved.get("lastActiveAt").is_none() {
        saved["lastActiveAt"] = game.get("lastActiveAt").unwrap_or(&game["at"]).clone();
    }
    let room = decode(saved, flag(game, "spectators", false)?)?;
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

// Room::visit resolves seat and watch addresses in the same namespace.
// Neither a legacy link nor a legacy seat may target an existing table.
async fn available(tx: &Transaction<'_>, room: &Room) -> Result<bool> {
    Ok(tx
        .query_opt(
            "SELECT FROM native_rooms WHERE id IN ($1,$2)
             OR data->>'watchInvite' IN ($1,$2) LIMIT 1",
            &[&room.id, &room.policy.watch_invite],
        )
        .await
        .map_err(database)?
        .is_none())
}

fn waiting(saved: Value, id: &str, at: i64) -> Result<Room> {
    let mut room = decode(saved, true)?;
    if room.id != id || room.game.is_some() || !trace7_formats::known_format(&room.format) {
        return Err(INVALID.into());
    }
    if room.last_active_at.is_none() && room.grace_started_at.is_none() {
        room.grace_started_at = Some(at);
    }
    // The ban list may have changed. A newly invalid deck, or a vote for
    // different visibility, must be reviewed before the next player deals.
    let consent = room.policy.required_consent();
    for (&side, seat) in &mut room.seats {
        seat.deck = seat
            .deck
            .as_ref()
            .and_then(|d| deck::clean(d, side, Some(&room.format)).ok());
        if !seat.ready || seat.viewing_consent != consent || seat.deck.is_none() {
            seat.unready();
        }
        if seat.deck.is_none() && trace7_formats::fixed_list(&room.format) {
            seat.deck = Some(deck::preset(&format!("{}-{}", room.format, side.name()), side)?.wire);
        }
    }
    Ok(room)
}

/// Called under the one-time startup marker. A closed native invitation
/// leaves no row, so scanning the originals again could resurrect a table.
pub(in crate::native) async fn import_waiting(tx: &Transaction<'_>) -> Result<()> {
    let at = now();
    let rows = tx.query(
        "SELECT id,data FROM rooms WHERE data::json->>'match' IS NULL
         AND coalesce((coalesce(data::json->>'lastActiveAt', data::json->>'graceStartedAt'))::bigint > $1, true)
         ORDER BY id FOR UPDATE",
        &[&(at - WAITING_MS)],
    ).await.map_err(database)?;
    let mut skipped = 0;
    for row in rows {
        let id = row.try_get("id").map_err(database)?;
        let saved =
            serde_json::from_str(row.try_get("data").map_err(database)?).map_err(|_| INVALID)?;
        let Ok(room) = waiting(saved, id, at) else {
            skipped += 1;
            continue;
        };
        let owners: Vec<_> = room.seats.values().map(|s| s.owner.as_str()).collect();
        let accounts = tx
            .query(
                "SELECT FROM accounts WHERE owner=ANY($1::text[]) ORDER BY owner FOR KEY SHARE",
                &[&owners],
            )
            .await
            .map_err(database)?;
        // Distinct live accounts only. An abandoned invitation cannot be
        // used to claim another player's deck or their private messages.
        if accounts.len() != owners.len() || !available(tx, &room).await? {
            skipped += 1;
            continue;
        }
        room.insert(tx).await?;
    }
    if skipped > 0 {
        println!("Skipped {skipped} invalid or already transferred waiting tables.");
    }
    Ok(())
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
    let corp = owner(game, Side::Corp).map_err(|_| INVALID)?;
    let runner = owner(game, Side::Runner).map_err(|_| INVALID)?;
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
    let room = validate(saved, game, now()).map_err(|_| INVALID)?;
    // The inventory also runs against TypeScript-only schemas before
    // native tables exist. Check collisions when they are present.
    let native: bool = write
        || tx
            .query_one("SELECT to_regclass('native_rooms') IS NOT NULL", &[])
            .await
            .map_err(database)?
            .try_get(0)
            .map_err(database)?;
    if native && !available(tx, &room).await? {
        return Err(INVALID.into());
    }
    if write {
        room.insert(tx).await?;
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

#[test]
fn waiting_invites_cannot_expand_a_saved_vote_or_revive_revoked_viewing() {
    use serde_json::json;

    let mut saved = json!({
        "id":"waiting", "format":"starter", "title":"Table", "private":true, "publicSeats":true,
        "watchInvite":"view_abcdefghijklmnopqrstuvwx", "livePointers":true,
        "seats":{"corp":{"name":"Host","owner":"host","ready":true,
            "deck":deck::preset("starter-corp", Side::Corp).unwrap().wire,
            "viewingConsent":"inviteBoard"}}
    });

    let room = waiting(saved.clone(), "waiting", 100).unwrap();
    assert_eq!(room.grace_started_at, Some(100));
    assert_eq!(room.last_active_at, None);
    assert_eq!(room.policy.viewing(), "invite");
    let host = &room.seats[&Side::Corp];
    assert!(host.account && !host.ready && host.deck.is_some());
    assert!(host.viewing_consent.is_none());
    // Losing the link must never turn a publicly listed seat address into a watch grant.
    let mut exposed = saved.clone();
    exposed.as_object_mut().unwrap().remove("watchInvite");
    exposed["spectators"] = true.into();
    assert!(waiting(exposed, "waiting", 100).is_err());

    saved["spectators"] = false.into();
    let room = waiting(saved, "waiting", 100).unwrap();
    assert_eq!(room.policy.viewing(), "off");
    assert!(room.policy.watch_invite.is_none());
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn waiting_bootstrap_preserves_the_host_vote_and_grants_without_overwriting_native_changes() {
    use serde_json::json;

    crate::native::testdb::replicas(|mut db, left, right| async move {
        let host = left.peer("host").await;
        let pilot = right.peer("pilot").await;
        let visitor = right.peer("viewer").await;
        let occupied = visitor.send("room", json!({
            "format":"starter","side":"corp","private":true,"spectators":"link"
        })).await;
        let existing = visitor.send("inspect", json!({"room":occupied})).await;
        let invite = "view_abcdefghijklmnopqrstuvwx";
        let saved = json!({
            "id":"open","title":"Table","format":"starter","private":true,"watchInvite":invite,
            "chatId":"talk","messages":[{"n":1,"at":42,"text":"Welcome","name":"host","owner":"host"}],
            "seats":{"corp":{"name":"host","owner":"host","ready":true,
                "deck":deck::preset("starter-corp", Side::Corp).unwrap().wire,
                "viewingConsent":"inviteBoard"}}
        });
        db.execute("INSERT INTO rooms(id,data) VALUES ('open',$1)", &[&saved.to_string()]).await.unwrap();
        for (id, key, value) in [
            ("old", "lastActiveAt", json!(now() - WAITING_MS)),
            ("stale", "graceStartedAt", json!(now() - WAITING_MS)),
            ("in_play", "match", json!("dealt")),
            ("orphan", "seats", json!({"corp":{"name":"Left","owner":"gone"}})),
            ("conflict", "watchInvite", existing["watchInvite"].clone()),
        ] {
            let mut other = saved.clone();
            other["id"] = id.into();
            other.as_object_mut().unwrap().remove("watchInvite");
            other[key] = value;
            db.execute("INSERT INTO rooms(id,data) VALUES ($1,$2)", &[&id, &other.to_string()]).await.unwrap();
        }
        let tx = db.transaction().await.unwrap();
        import_waiting(&tx).await.unwrap();
        let copied = tx.query_one("SELECT id FROM native_rooms WHERE id<>$1",
            &[&occupied.as_str().unwrap()]).await.unwrap();
        assert_eq!(copied.get::<_, &str>(0), "open");
        tx.commit().await.unwrap();

        let room = host.send("inspect", json!({"room":"open"})).await;
        assert_eq!(room["watchInvite"], invite);
        assert_eq!(room["chatId"], "talk");
        assert_eq!(room["chat"][0]["mine"], true);
        assert_eq!(room["seats"]["corp"]["ready"], true);
        let preview = visitor.send("inspect", json!({"room":invite})).await;
        assert_eq!(preview["watchOnly"], true);
        assert!(preview.get("deck").is_none() && preview.get("chatId").is_none());
        visitor.reject("join", json!({"room":invite,"side":"runner"}), "unavailable").await;
        pilot.send("join", json!({"room":"open","side":"runner"})).await;
        pilot.send("ready", json!({"room":"open","ready":true,"spectators":true})).await;
        let active = host.send("inspect", json!({"room":"open"})).await;
        assert!(active["match"].is_string());
        let viewer = visitor.send("inspect", json!({"room":invite})).await;
        assert_eq!(viewer["match"], active["match"]);
        assert!(viewer["watchKey"].is_string());
        assert_ne!(viewer["watchKey"], invite);

        let tx = db.transaction().await.unwrap();
        import_waiting(&tx).await.unwrap();
        let row = tx.query_one(
            "SELECT n.data, r.data::jsonb FROM native_rooms n JOIN rooms r USING(id) WHERE n.id='open'",
            &[],
        ).await.unwrap();
        assert_eq!(row.get::<_,Value>(0)["match"], active["match"]);
        assert_eq!(row.get::<_,Value>(1), saved);
        tx.rollback().await.unwrap();
    }).await;
}
