//! Read-only compatibility for TypeScript matches without a native successor.
//! Never deserialize an old save into the live interpreter or return its
//! private document. Only a completed game can authorize a replay grant.
//! Reads use the caller's authenticated snapshot. Starting a fresh solo
//! game holds a shared lock on its original registrations until commit.
use super::{
    ARCHIVE, Result, Side, UNAVAILABLE,
    grants::{Access, View},
    lifecycle::live_side,
    now, playback,
    store::database,
};
use crate::native::recordings;
use crate::native::rooms::deck::Seat;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_postgres::{GenericClient, Row, Transaction};
use trace7_archive::{MatchHistory, Position, Viewer};
use trace7_database::Recording;

#[derive(Deserialize)]
struct Header {
    head: i32,
    version: String,
}

// A seat grant and a full recording grant are distinct. Authorize before
// reading any steps, then use the same scope for the board and its move.
pub(super) struct Projection {
    actor: Side,
    view: View,
}

fn seat(side: &str) -> Result<Side> {
    match side {
        "corp" => Ok(Side::Corp),
        "runner" => Ok(Side::Runner),
        _ => Err(ARCHIVE.into()),
    }
}

pub(super) fn viewer(side: Side) -> Viewer {
    match side {
        Side::Corp => Viewer::Corp,
        Side::Runner => Viewer::Runner,
    }
}

impl Projection {
    pub(super) fn audience(&self) -> (Side, View) {
        (self.actor, self.view)
    }

    fn board(&self, step: &Position) -> Result<playback::Recorded> {
        playback::Recorded::archived(step, self)
    }

    fn movement(&self, step: &Position, actor: Option<&str>) -> Result<Value> {
        let viewer = match self.view {
            View::Seat(side) => viewer(side),
            View::Full => viewer(actor.map(seat).transpose()?.unwrap_or(self.actor)),
            View::Public => return Err(ARCHIVE.into()),
        };
        let movement = step.visible_move(viewer).map_err(|_| ARCHIVE)?;
        if movement["actor"].as_str() != actor {
            return Err(ARCHIVE.into());
        }
        Ok(movement)
    }
}

// protocol.ts rewindBlock. A recording may still be readable long after
// reopening closes. Disclosing a private view closes multiplayer rewinds
// even if the link that granted access has since been revoked.
fn check_history(brief: &Value) -> Result<()> {
    playback::available(brief)?;
    if !brief["heist"].is_null() || brief["heistAbandoned"] == true {
        return Err("Completed Heist raids are final.".into());
    }
    if !brief["room"].is_null() {
        if brief["rematched"] == true {
            return Err("Rewind is closed because both players agreed to a rematch.".into());
        }
        if brief["shared"] == true {
            return Err("Rewind is closed because both players shared the full replay.".into());
        }
        if !brief["grantedView"].is_null() || brief["replayRevealed"] == true {
            return Err("Rewind is closed because a private replay view was shared.".into());
        }
    }
    if brief["reopenExpiresAt"]
        .as_u64()
        .is_none_or(|end| end <= now())
    {
        return Err(
            "Rewind is closed. You can reopen a match for 30 minutes after it ends.".into(),
        );
    }
    Ok(())
}

fn recording(row: &Row, owner: &str, at: i64) -> Result<Option<Recording>> {
    let id: &str = row.try_get("id").map_err(database)?;
    let corp: &str = row.try_get("c").map_err(database)?;
    let runner: &str = row.try_get("r").map_err(database)?;
    if owner == "AI" || corp == runner || (owner != corp && owner != runner) {
        return Ok(None);
    }
    let data: &str = row.try_get("data").map_err(database)?;
    let Some(mut recording) = trace7_database::recording(data, id, corp, runner, owner, at) else {
        return Ok(None);
    };
    let game = &mut recording.brief;
    let finished: bool = row.try_get("finished").map_err(database)?;
    if finished != game["winner"].is_string() {
        return Ok(None);
    }
    if row.try_get("pruned").map_err(database)? {
        game[if finished {
            "replayExpired"
        } else {
            "openExpired"
        }] = true.into();
    }
    Ok(Some(recording))
}

// Recheck expiry after a potentially long reconstruction. Expired guest
// sessions do not get confirmation that the match still exists.
fn available(brief: &Value) -> Result<()> {
    let at = now();
    if brief["guestExpiresAt"]
        .as_u64()
        .is_some_and(|end| end <= at)
    {
        return Err(UNAVAILABLE.into());
    }
    if brief["winner"].is_null()
        && (brief["openExpired"] == true
            || brief["openExpiresAt"].as_u64().is_some_and(|end| end <= at))
    {
        return Err("This unfinished match expired. Start a new match to play again.".into());
    }
    playback::available(brief)
}

// The summary trigger filters stale guests and limits guest accounts to solo
// records. The document's id and both seat owners must also agree. A pruned
// match has a history result only, with no read of its step table.
pub(super) async fn games(
    db: &(impl GenericClient + Sync),
    owner: &str,
    through: u64,
    include_history: bool,
) -> Result<Vec<super::store::Entry>> {
    let at = now();
    let rows = db
        .query(
            "SELECT id,c,r,data,(m.summary).finished AS finished,(m.summary).pruned AS pruned
         FROM matches m
         WHERE (c=$1 OR r=$1)
           AND NOT EXISTS (SELECT 1 FROM native_matches n WHERE n.id=m.id)
           AND ($4 OR (NOT (m.summary).finished AND NOT (m.summary).pruned
                AND coalesce((m.summary).open_expires > $3,true)))
           AND (m.summary).at <= $2 AND coalesce((m.summary).guest_expires > $3,true)
           AND ((m.summary).kind='solo' OR EXISTS (SELECT 1 FROM accounts WHERE owner=$1))
         ORDER BY (m.summary).at DESC, id COLLATE \"C\" DESC",
            &[
                &owner,
                &(through.min(at) as i64),
                &(at as i64),
                &include_history,
            ],
        )
        .await
        .map_err(database)?;
    let mut games = Vec::with_capacity(rows.len());
    for row in rows {
        if let Some(Recording { brief: b, .. }) = recording(&row, owner, at as i64)? {
            let seat = if b["side"] == "corp" { "r" } else { "c" };
            games.push(super::store::Entry {
                brief: b,
                opponent: row.try_get(seat).map_err(database)?,
            });
        }
    }
    Ok(games)
}

pub(super) async fn for_player(
    tx: &Transaction<'_>,
    identity: &super::Identity,
    op: &str,
    p: &Value,
) -> Result<Value> {
    read(tx, &identity.owner, op, p).await
}

async fn owned(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
    lock: bool,
) -> Result<(Row, Recording)> {
    let at = now() as i64;
    let query = "SELECT id,c,r,data,(m.summary).finished AS finished,(m.summary).pruned AS pruned
          FROM matches m WHERE id=$1 AND (c=$2 OR r=$2)
          AND NOT EXISTS (SELECT 1 FROM native_matches n WHERE n.id=m.id)
          AND coalesce((m.summary).guest_expires > $3,true)
          AND ((m.summary).kind='solo' OR EXISTS (SELECT 1 FROM accounts WHERE owner=$2))";
    let locked;
    let sql = if lock {
        locked = format!("{query} FOR SHARE OF m");
        &locked[..]
    } else {
        query
    };
    let row = tx
        .query_opt(sql, &[&id, &owner, &at])
        .await
        .map_err(database)?
        .ok_or(UNAVAILABLE)?;
    let recording = recording(&row, owner, now() as i64)?.ok_or(UNAVAILABLE)?;
    Ok((row, recording))
}

/// A new solo deal may reuse the registrations, never the old board, seed,
/// bot memory or permissions. The caller must admit both decks again.
pub(in crate::native) struct SoloRegistration {
    pub side: trace7_command::Side,
    pub brief: Value,
    pub player: Seat,
    pub enemy: Value,
    pub pending: bool,
}

pub(in crate::native) async fn solo_registration(
    tx: &Transaction<'_>,
    player: &Seat,
    id: &str,
) -> Result<SoloRegistration> {
    let (row, recording) = owned(tx, &player.owner, id, true).await?;
    let brief = recording.brief;
    let side = recording.consent.actor();
    let data: &str = row.try_get("data").map_err(database)?;
    let saved: Value = serde_json::from_str(data).map_err(|_| ARCHIVE)?;
    let mut us = Seat::deserialize(&saved["seats"][side.name()]).map_err(|_| UNAVAILABLE)?;
    let other = &saved["seats"][side.other().name()];
    if !brief["room"].is_null()
        || brief["winner"].is_null()
        || other["owner"] != "AI"
        || other["account"] == true
        || us.account != player.account
        || us.account && !brief["guestExpiresAt"].is_null()
        || brief["openExpiresAt"]
            .as_i64()
            .is_some_and(|end| end <= now() as i64)
    {
        return Err(UNAVAILABLE.into());
    }
    available(&brief)?;
    let result = super::GameResult::deserialize(&brief["winner"]).map_err(|_| ARCHIVE)?;
    if (result == super::GameResult::Draw) != (brief["winCondition"] == "simultaneousPoints") {
        return Err(ARCHIVE.into());
    }
    if !saved["heistSeed"].is_null() || !saved["heist"].is_null() || saved["heistAbandoned"] == true
    {
        return Err("Continue from the heist briefing.".into());
    }
    // Original games kept the printing choices on the match. Style::select
    // checks them against today's catalog and the player's admitted deck.
    if let Some(pins) = saved.get("printings") {
        us.style.printings = Some(pins.clone());
    }
    Ok(SoloRegistration {
        side,
        brief,
        player: us,
        enemy: other["deck"].clone(),
        pending: !saved["rewind"].is_null(),
    })
}

async fn read(tx: &Transaction<'_>, owner: &str, op: &str, p: &Value) -> Result<Value> {
    let id = p["match"].as_str().ok_or(UNAVAILABLE)?;
    let (row, recording) = owned(tx, owner, id, false).await?;
    let brief = &recording.brief;
    if brief["winner"].is_null() && !matches!(op, "watch" | "log") {
        return Err(UNAVAILABLE.into());
    }
    available(brief)?;
    let actor = live_side(recording.consent.actor());
    let view = match op {
        "replay" => Access::archived(&recording).authorize(&p["perspective"])?,
        "watch" => View::Seat(actor),
        "history" => {
            check_history(brief)?;
            View::Seat(actor)
        }
        "log" => {
            playback::log_through(p, brief)?;
            View::Seat(actor)
        }
        _ => return Err(UNAVAILABLE.into()),
    };
    let data: &str = row.try_get("data").map_err(database)?;
    let header: Header = serde_json::from_str(data).map_err(|_| ARCHIVE)?;
    read_branch(
        tx,
        p,
        recording.brief,
        header,
        op,
        Projection { actor, view },
    )
    .await
}

// Only the privileged spectator path can request a full recording without
// a seat. The supplied metadata is a public allowlist, never the match row.
pub(super) async fn admin(
    _auth: crate::native::admin::BoardAccess,
    tx: &Transaction<'_>,
    p: &Value,
    brief: Value,
    head: i32,
    op: &str,
    version: &str,
) -> Result<Value> {
    let projection = Projection {
        actor: seat(brief["side"].as_str().ok_or(ARCHIVE)?)?,
        view: View::Full,
    };
    read_branch(
        tx,
        p,
        brief,
        Header {
            head,
            version: version.into(),
        },
        op,
        projection,
    )
    .await
}

async fn read_branch(
    tx: &Transaction<'_>,
    p: &Value,
    brief: Value,
    header: Header,
    op: &str,
    projection: Projection,
) -> Result<Value> {
    let id = p["match"].as_str().ok_or(UNAVAILABLE)?;
    if header.head < 0
        || header.version.len() > 8192
        || brief["revision"]
            .as_i64()
            .is_none_or(|n| n < i64::from(header.head))
    {
        return Err(ARCHIVE.into());
    }

    // Follow real parent pointers. Pinned positions from an abandoned fork
    // may still have bytes, and numeric revision order alone is insufficient.
    let retained = recordings::retained(tx, id).await.map_err(database)?;
    let rows = if retained.is_some() {
        Vec::new()
    } else {
        tx.query(
            "WITH RECURSIVE path(rev) AS (
           SELECT $2::int
           UNION ALL SELECT s.parent FROM steps s JOIN path p ON p.rev=s.rev
           WHERE s.id=$1 AND s.parent>=0 AND s.parent<s.rev
         )
         SELECT rev,s.parent,s.side,s.frame FROM path JOIN steps s USING(rev)
           WHERE s.id=$1 ORDER BY rev",
            &[&id, &header.head],
        )
        .await
        .map_err(database)?
    };
    let op = op.to_owned();
    let request = p.clone();
    // The verified state tree shares immutable nodes via Rc. Construct it
    // after all awaits, and keep decompression off the socket executor.
    tokio::task::spawn_blocking(move || {
        let frames = match retained {
            Some(row) => {
                recordings::branch(row, request["match"].as_str().ok_or(ARCHIVE)?, header.head)
                    .map_err(|_| ARCHIVE)?
            }
            None => rows
                .into_iter()
                .map(|row| {
                    Ok(recordings::Frame {
                        rev: row.try_get("rev").map_err(database)?,
                        parent: row.try_get("parent").map_err(database)?,
                        bytes: row.try_get("frame").map_err(database)?,
                        actor: row.try_get("side").map_err(database)?,
                    })
                })
                .collect::<Result<Vec<_>>>()?,
        };
        respond(&op, &request, brief, header, projection, frames)
    })
    .await
    .map_err(|_| ARCHIVE)?
}

fn respond(
    op: &str,
    p: &Value,
    mut brief: Value,
    header: Header,
    projection: Projection,
    rows: Vec<recordings::Frame>,
) -> Result<Value> {
    let mut history = MatchHistory::new();
    let mut actors = Vec::with_capacity(rows.len());
    for row in rows {
        history
            .push(row.rev, row.parent, &row.bytes)
            .map_err(|_| ARCHIVE)?;
        actors.push(row.actor);
    }
    let head = history.head().map_err(|_| ARCHIVE)?;
    if head.revision() != header.head {
        return Err(ARCHIVE.into());
    }
    let final_board = projection.board(head)?;
    if brief["archivedBranch"] != true && final_board.as_value()["winner"] != brief["winner"] {
        return Err(ARCHIVE.into());
    }
    available(&brief)?;
    if op == "watch" {
        let final_board = final_board.watch(projection.actor, projection.view)?;
        let mut snapshot = json!({"step":header.head,"undo":false});
        if brief["readOnly"] == true {
            snapshot["readOnly"] = true.into();
        }
        snapshot["brief"] = brief;
        snapshot["view"] = final_board;
        if let Some(at) = head.recorded_at() {
            snapshot["recordedAt"] = at.into();
        }
        let movement = projection.movement(head, actors.last().and_then(Option::as_deref))?;
        if let Some(side) = movement["actor"].as_str() {
            snapshot["lastDecisionBy"] = json!(side);
        }
        return Ok(snapshot);
    }
    let through = if op == "log" {
        playback::log_through(p, &brief)?
    } else {
        i64::from(header.head)
    };
    let clicks = if op == "replay"
        && p["stats"] == true
        && projection.view == View::Seat(projection.actor)
    {
        history.basic_clicks(viewer(projection.actor))
    } else {
        None
    };
    brief["version"] = header.version.into();
    brief["head"] = header.head.into();
    // Reuse the exact authorization that selected the board. Nothing
    // written into a browser-facing brief can broaden the tape's scope.
    let mut stream = if op == "history" {
        None
    } else {
        Some(playback::Stream::granted(
            op,
            p,
            &brief,
            projection.actor,
            projection.view,
        )?)
    };
    let mut previous: Option<playback::Recorded> = None;
    let mut final_board = Some(final_board);
    let mut points = Vec::new();
    for (position, actor) in history.positions().zip(actors) {
        let rev = position.revision();
        if i64::from(rev) > through {
            break;
        }
        let movement = projection.movement(position, actor.as_deref())?;
        let view = if rev == header.head {
            final_board.take().ok_or(ARCHIVE)?
        } else {
            projection.board(position)?
        };
        if op == "history" {
            if let Some(before) = &previous {
                points.push(point(
                    &brief,
                    position.parent(),
                    before.as_value(),
                    view.as_value(),
                    &movement,
                )?);
            }
            previous = Some(view);
            continue;
        }
        let label = if matches!(op, "replay" | "adminReplay") && p["formatVersion"] != 3 {
            caption(&movement)?
        } else {
            String::new()
        };
        stream
            .as_mut()
            .ok_or(ARCHIVE)?
            .position(playback::Position {
                rev,
                at: position.recorded_at().map(|t| t as u64),
                movement,
                label,
                view,
            })?;
    }
    available(&brief)?;
    if op == "history" {
        check_history(&brief)?;
        return Ok(json!({"history":points}));
    }
    stream.ok_or(ARCHIVE)?.finish_with(clicks)
}

// Rewind points describe the position before the decision. The actor's
// label is private. Only a newly visible event in this viewer's own log may
// accompany an opponent's decision, and never the start of the next turn.
fn point(
    brief: &Value,
    rev: i32,
    before: &Value,
    after: &Value,
    movement: &Value,
) -> Result<Value> {
    let actor = movement["actor"].as_str().ok_or(ARCHIVE)?;
    let turn = if brief["puzzle"].is_string() {
        super::puzzle_turn(before, brief["side"].as_str().ok_or(ARCHIVE)?)?
    } else {
        before["turn"].as_i64().ok_or(ARCHIVE)?
    };
    let own = brief["side"] == actor;
    let label = if !own {
        json!({"key": if actor == "corp" { "Corp decision" } else { "Runner decision" }})
    } else if movement["kind"] == "legacy" {
        // Historical text enters only through the archive decoder.
        playback::messages::english(&movement["message"])?;
        movement["message"].clone()
    } else {
        json!({"key": caption(movement)?})
    };
    let mut result = json!({"rev":rev,"side":actor,"turn":turn,"phase":before["phase"],
        "labelMessage":label});
    if !own {
        let previous = before["logMessages"].as_array().ok_or(ARCHIVE)?;
        let next = after["logMessages"].as_array().ok_or(ARCHIVE)?;
        let index = playback::first_new_line(
            previous,
            next,
            before["logCount"].as_u64(),
            after["logCount"].as_u64(),
        );
        if let Some(item) = next.get(index).filter(|event| event.get("turn").is_none()) {
            let event = playback::messages::line(item.clone())?;
            result["eventMessage"] = super::wire::history_event(event);
        }
    }
    Ok(result)
}

// Older readers display a plain action caption. Never recover a private
// target by inspecting a later board or reading an abandoned decision.
fn caption(movement: &Value) -> Result<String> {
    Ok(match movement["kind"].as_str().ok_or(ARCHIVE)? {
        "legacy" => return playback::messages::english(&movement["message"]),
        "keep" => "Keep hand",
        "mulligan" => "Redraw hand",
        "credit" => "Gain 1 credit",
        "draw" => "Draw",
        "pass" => "Pass priority",
        "end-turn" => "End turn",
        "concede" => "Concede",
        "preference" => "Change window preference",
        "purge" => "Purge virus counters · 3 clicks",
        "remove-tag" => "Remove a tag",
        "jack-out" => "Jack out",
        other => {
            let mut text = other.replace('-', " ");
            if let Some(first) = text.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            return Ok(text);
        }
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::{io::Write, path::Path};

    // A small logical v3 branch with a pinned fork at rev 1. The terminal
    // frame omits recordedAt, as many earlier archives did.
    fn frame(opening: bool) -> Vec<u8> {
        let own = json!({"identity":{"uid":"identity"},"deck":3,"hand":[],"discard":[],"scored":[],"other":[]});
        let mut view = json!({
            "side":{"$v":[5,"corp",2,"runner"]},"active":"corp","decision":"corp","turn":1,
            "phase":"action","rig":[],"servers":[],"corp":own,"runner":own,
            "logMessages":[{"kind":"other","message":{"key":"@join","args":{
                "0":{"key":"Gain 1 credit"},"1":{"key":"@legacy","args":{"0":"{1}"}},"separator":" · "
            }}}],"logCount":1,
        });
        view["corp"]["hand"] = json!([{"uid":"private-handle","id":{"$v":[5,"private-card"]}}]);
        view["decklist"] = json!({"$v":[4,["not-a-wire-field"]]});
        view["actions"] = json!({"$v":[4,[{"key":"not-a-wire-field"}]]});
        for side in ["corp", "runner"] {
            view[side]["deckOrder"] = json!({"$v":[4,["a","b","c"]]});
        }
        let mut row =
            json!({"formatVersion":3,"reversible":false,"playback":{"kind":"opening"},"rev":0});
        if !opening {
            view["winner"] = "runner".into();
            view["logCount"] = 2.into();
            view["logMessages"].as_array_mut().unwrap().push(json!({
                "kind":"other","message":{"key":{"$v":[5,"private-source",2,"Game over"]}}
            }));
            row["base"] = 0.into();
            row["rev"] = 2.into();
            row["playback"] = json!({"actor":"corp","kind":"concede"});
        }
        let state = json!({"facts":{"audience":7,"board":view}});
        row["state"] = state.clone();
        row["hash"] = trace7_archive::digest(&serde_json::to_vec(&row).unwrap()).into();
        row.as_object_mut().unwrap().remove("state");
        row.as_object_mut().unwrap().remove("rev");
        row["delta"] = if opening {
            json!([state])
        } else {
            json!({"facts":{"board":{"winner":["runner"],"logCount":[2],"logMessages":[1,0,view["logMessages"][1]]}}})
        };
        let mut bytes = ZlibEncoder::new(b"T7\x03".to_vec(), Compression::fast());
        bytes.write_all(&serde_json::to_vec(&row).unwrap()).unwrap();
        bytes.finish().unwrap()
    }

    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn an_unconverted_game_exposes_only_its_owners_recorded_seat_until_cutover() {
        use crate::native::{matches::store::listing, testdb};
        testdb::isolated(|mut db| async move {
            let tx = db.transaction().await.unwrap();
            let mut saved = json!({
                "id":"pending","branch":2,"head":0,"revision":5,"version":"earlier",
                "title":"Trial","at":1,"seed":"private-seed","votes":[],"shares":[],
                "seats":{"corp":{"owner":"AI","name":"Corp"},
                    "runner":{"owner":"player","name":"Runner"}}
            });
            tx.execute(
                "INSERT INTO matches(id,c,r,data) VALUES ('pending','AI','player',$1)",
                &[&saved.to_string()],
            )
            .await
            .unwrap();
            // The requested revision is deliberately not the saved head.
            // There are bytes at rev 5 on an abandoned fork.
            tx.execute(
                "INSERT INTO steps(id,rev,parent,side,frame) VALUES
                    ('pending',0,-1,NULL,$1), ('pending',5,0,'corp','abandoned')",
                &[&frame(true)],
            )
            .await
            .unwrap();
            let p = json!({"match":"pending","branch":2,"revision":5,"perspective":"omni"});
            let open = listing(&tx, "player", "openMatches", &Value::Null)
                .await
                .unwrap();
            assert_eq!(open[0]["id"], "pending");
            assert_eq!(open[0]["readOnly"], true);
            assert_eq!(open[0]["shared"], false);
            let watch = read(&tx, "player", "watch", &p).await.unwrap();
            assert_eq!(watch["brief"], open[0]);
            assert_eq!(watch["view"]["side"], "runner");
            assert_eq!(watch["step"], 0);
            assert_eq!(watch["readOnly"], true);
            assert_eq!(watch["undo"], false);
            assert_eq!(watch["view"]["actions"], json!([]));
            assert!(!watch.to_string().contains("private"));
            assert_eq!(
                read(&tx, "player", "log", &p).await.unwrap(),
                json!(["Gain 1 credit · {1}"])
            );
            for op in ["history", "replay"] {
                assert!(read(&tx, "player", op, &p).await.is_err());
            }
            for owner in ["AI", "outsider"] {
                assert!(read(&tx, owner, "watch", &p).await.is_err());
            }
            saved["openExpiresAt"] = 1.into();
            tx.execute("UPDATE matches SET data=$1", &[&saved.to_string()])
                .await
                .unwrap();
            assert!(games(&tx, "player", 10, false).await.unwrap().is_empty());
            assert_eq!(
                games(&tx, "player", 10, true).await.unwrap()[0].brief["openExpired"],
                true
            );
            assert!(read(&tx, "player", "log", &p).await.is_err());

            // A native game takes precedence even if the old seat lost
            // access. A lookup miss must never fall back to that seat.
            saved.as_object_mut().unwrap().remove("openExpiresAt");
            tx.execute("UPDATE matches SET data=$1", &[&saved.to_string()])
                .await
                .unwrap();
            tx.execute(
                "INSERT INTO native_matches(id,data,owners,updated)
                VALUES ('pending','{}', ARRAY['new-owner','AI'],8)",
                &[],
            )
            .await
            .unwrap();
            assert!(games(&tx, "player", 10, true).await.unwrap().is_empty());
            assert!(read(&tx, "player", "watch", &p).await.is_err());
            tx.rollback().await.unwrap();
        })
        .await;
    }

    // checkSaves:164
    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn playback_only_boards_are_watchable_but_never_a_live_rewind_target() {
        use crate::native::{matches::preflight, testdb};
        testdb::replicas(|mut db,left,_| async move {
            let player=left.peer("player").await;
            let data=json!({"id":"old","branch":1,"head":2,"revision":2,"winner":"runner",
                "at":8,"lastActiveAt":now(),"version":"old-build","title":"Earlier","votes":[],"shares":[],
                "seed":"private-seed","seats":{"corp":{"owner":"AI","name":"C"},"runner":{"owner":"player","name":"R"}}});
            db.execute("INSERT INTO matches(id,c,r,data) VALUES('old','AI','player',$1)",&[&data.to_string()]).await.unwrap();
            db.execute("INSERT INTO steps(id,rev,parent,side,frame) VALUES ('old',0,-1,NULL,$1),('old',2,0,'corp',$2)",
                &[&frame(true),&frame(false)]).await.unwrap();
            assert_eq!(preflight::check(&mut db,0).await.unwrap(),preflight::Counts::default());
            let snapshot=player.send("watch",json!({"match":"old"})).await;
            assert_eq!(snapshot["view"]["winner"],"runner");
            recordings::copy_test_match(&mut db,"old").await.unwrap();
            recordings::copy_test_match(&mut db,"old").await.unwrap();
            db.execute("UPDATE steps SET frame='corrupt' WHERE id='old' AND rev=2",&[]).await.unwrap();
            assert!(recordings::copy_test_match(&mut db,"old").await.is_err());
            assert_eq!(player.send("watch",json!({"match":"old"})).await, snapshot);
            db.execute("UPDATE native_archives SET payload=set_byte(payload,0,0) WHERE id='old'",&[]).await.unwrap();
            db.execute("UPDATE steps SET frame=$1 WHERE id='old' AND rev=2",&[&frame(false)]).await.unwrap();
            assert!(recordings::copy_test_match(&mut db,"old").await.is_err());
            assert!(player.request("watch",json!({"match":"old"}),"bad-seal").await.is_err());
            let args=json!({"match":"old","revision":2,"branch":1,"to":0});
            assert!(player.request("rewind",args,"legacy-undo").await.is_err());
            let after:Value=db.query_one("SELECT data::jsonb FROM matches WHERE id='old'",&[]).await.unwrap().get(0);
            assert_eq!(after,data);
            assert!(db.query("SELECT 1 FROM native_matches",&[]).await.unwrap().is_empty());
        }).await;
    }

    // Only temporary objects, on this checkout's private socket. No supplied
    // connection string or preexisting application table can be used here.
    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn legacy_branch_checks_seats_grants_parentage_integrity_and_expiry() {
        let socket = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.postgres")
            .canonicalize()
            .unwrap();
        let (mut db, connection) = tokio_postgres::Config::new()
            .host_path(socket)
            .port(55431)
            .user("nr_game")
            .dbname("netrunner")
            .connect(tokio_postgres::NoTls)
            .await
            .unwrap();
        tokio::spawn(async move { connection.await.unwrap() });
        let tx = db.transaction().await.unwrap();
        tx.batch_execute("SET LOCAL search_path=pg_temp;
            CREATE TEMP TABLE accounts(owner text);
            CREATE TYPE pg_temp.summary AS (finished bool,guest_expires bigint,at bigint,kind text,open_expires bigint,replay_expires bigint,pruned bool);
            CREATE TEMP TABLE native_matches(id text,data jsonb);
            CREATE TEMP TABLE admin_reports(id text, context jsonb);
            CREATE TEMP TABLE matches(id text,c text,r text,data text,summary summary,puzzle_id text);
            CREATE TEMP TABLE steps(id text,rev integer,parent integer,side text,frame bytea);
            CREATE TEMP TABLE native_archives(kind text,id text,metadata jsonb,payload bytea);
            INSERT INTO accounts VALUES ('player')").await.unwrap();
        let mut m = json!({"id":"old","branch":1,"head":2,"revision":2,"winner":"runner","title":"Past game",
            "at":8,"lastActiveAt":now(),"version":"old-build","room":"table","votes":[],"shares":[],"seed":"private-seed",
            "seats":{"corp":{"owner":"opponent","name":"C"},"runner":{"owner":"player","name":"R"}}});
        tx.execute(
            "INSERT INTO matches VALUES('old','opponent','player',$1,(true,NULL,8,'public',NULL,NULL,false),NULL)",
            &[&m.to_string()],
        )
        .await
        .unwrap();
        tx.execute("INSERT INTO steps VALUES ('old',0,-1,NULL,$1),('old',1,0,'runner','pinned'),('old',2,0,'corp',$2)",
            &[&frame(true),&frame(false)]).await.unwrap();
        let p =
            json!({"match":"old","branch":1,"revision":2,"formatVersion":3,"perspective":"runner"});
        let list = games(&tx, "player", 10, true).await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(!list[0].brief.to_string().contains("private"));
        assert!(read(&tx, "outsider", "watch", &p).await.is_err());
        assert!(read(&tx, "opponent", "watch", &p).await.is_err());
        let watch = read(&tx, "player", "watch", &p).await.unwrap();
        assert!(!watch.to_string().contains("private"));
        assert_eq!(watch["view"]["log"][0], "Gain 1 credit · {1}");
        let log = read(&tx, "player", "log", &p).await.unwrap();
        assert_eq!(log, json!(["Gain 1 credit · {1}", "Game over"]));
        let tape = read(&tx, "player", "replay", &p).await.unwrap();
        assert_eq!(
            tape["steps"][1]["move"],
            json!({"kind":"private","actor":"corp"})
        );
        assert!(tape["steps"][1].get("recordedAt").is_none());
        let other = json!({"match":"old","formatVersion":3,"perspective":"corp"});
        let omni = json!({"match":"old","formatVersion":3,"perspective":"omni","shared":true,"stats":true});
        assert!(read(&tx, "player", "replay", &omni).await.is_err());
        assert!(read(&tx, "player", "replay", &other).await.is_err());
        // A retained earlier branch belongs only to the report that pins it.
        // A caller-supplied revision cannot steer an admin replay.
        let report =
            json!({"position":{"match":"old","step":0,"revision":0,"branch":0,"side":"runner"}});
        tx.execute("INSERT INTO admin_reports VALUES('r',$1)", &[&report])
            .await
            .unwrap();
        let elevated = json!({"match":"old","formatVersion":3,"revision":1,"report":"r"});
        let archived = super::super::spectator::admin(&tx, "adminReplay", &elevated)
            .await
            .unwrap()
            .value;
        assert_eq!(archived["branch"], 0);
        assert_eq!(archived["reportedMove"], 0);
        assert_eq!(archived["steps"].as_array().unwrap().len(), 1);
        assert_eq!(archived["perspective"], "omni");
        assert!(!archived.to_string().contains("private-seed"));
        let live = super::super::spectator::admin(&tx, "adminReplay", &p)
            .await
            .unwrap()
            .value;
        assert_eq!(live["steps"].as_array().unwrap().len(), 2);
        assert!(
            super::super::spectator::admin(&tx, "adminSpectate", &p)
                .await
                .is_err()
        );
        tx.batch_execute("UPDATE matches SET summary.pruned=true")
            .await
            .unwrap();
        assert!(
            super::super::spectator::admin(&tx, "adminReplay", &p)
                .await
                .is_err()
        );
        tx.batch_execute("UPDATE matches SET summary.pruned=false")
            .await
            .unwrap();
        let points = read(&tx, "player", "history", &omni).await.unwrap();
        assert_eq!(points["history"].as_array().unwrap().len(), 1);
        let point = &points["history"][0];
        assert_eq!(point["rev"], 0);
        assert_eq!(point["side"], "corp");
        assert_eq!(point["labelMessage"], json!({"key":"Corp decision"}));
        assert_eq!(point["eventMessage"]["message"], json!({"key":"Game over"}));
        assert!(point.get("label").is_none() && point.get("event").is_none());
        assert!(point["eventMessage"].get("raw").is_none());
        assert!(!points.to_string().contains("private"));
        assert!(point.get("free").is_none());
        m["shares"] = json!(["runner"]);
        m["grantedView"] = "corp".into();
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        assert!(read(&tx, "player", "replay", &other).await.is_err());
        assert!(read(&tx, "player", "replay", &omni).await.is_err());
        assert!(read(&tx, "player", "replay", &p).await.is_ok());
        m["shares"] = json!(["corp"]);
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        let granted = read(&tx, "player", "replay", &other).await.unwrap();
        assert!(!granted.to_string().contains("deckOrder"));
        assert!(read(&tx, "player", "replay", &omni).await.is_err());
        assert!(read(&tx, "player", "history", &p).await.is_err());
        m["shares"] = json!(["runner", "corp"]);
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        let full = read(&tx, "player", "replay", &other).await.unwrap();
        assert_eq!(
            full["steps"][0]["board"]["corp"]["hand"][0]["id"],
            "private-card"
        );
        let full = read(&tx, "player", "replay", &omni).await.unwrap();
        let board = &full["steps"][0]["board"];
        assert_eq!(board["corp"]["deckOrder"], json!(["a", "b", "c"]));
        assert_eq!(board["corp"]["hand"][0]["uid"], "private-handle");
        assert_eq!(board["side"], "runner");
        assert_eq!(full["steps"][1]["move"]["kind"], "concede");
        assert!(!full.to_string().contains("not-a-wire-field"));
        assert!(!full.to_string().contains("private-seed"));
        assert!(full.get("opponentClicks").is_none());
        assert!(read(&tx, "outsider", "replay", &omni).await.is_err());
        assert!(read(&tx, "player", "history", &p).await.is_err());
        assert!(
            !read(&tx, "player", "watch", &omni)
                .await
                .unwrap()
                .to_string()
                .contains("deckOrder")
        );
        m["shares"] = json!([]);
        m.as_object_mut().unwrap().remove("grantedView");
        m["replayRevealed"] = true.into();
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        assert!(read(&tx, "player", "replay", &omni).await.is_err());
        assert!(read(&tx, "player", "replay", &other).await.is_err());
        assert!(read(&tx, "player", "history", &p).await.is_err());
        m["replayRevealed"] = false.into();
        m["lastActiveAt"] = 1.into();
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        assert!(
            read(&tx, "player", "history", &p)
                .await
                .unwrap_err()
                .contains("30 minutes")
        );
        assert!(read(&tx, "player", "replay", &p).await.is_ok());
        m["shares"] = json!(["corp", "runner"]);
        m["replayExpiresAt"] = 1.into();
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        assert!(
            read(&tx, "player", "watch", &p)
                .await
                .unwrap_err()
                .contains("expired")
        );
        assert!(
            read(&tx, "player", "replay", &omni)
                .await
                .unwrap_err()
                .contains("expired")
        );
        m.as_object_mut().unwrap().remove("replayExpiresAt");
        tx.execute("UPDATE matches SET data=$1", &[&m.to_string()])
            .await
            .unwrap();
        tx.execute("UPDATE steps SET frame='invalid' WHERE rev=0", &[])
            .await
            .unwrap();
        assert!(read(&tx, "player", "replay", &p).await.is_err());
        tx.rollback().await.unwrap();
    }
}
