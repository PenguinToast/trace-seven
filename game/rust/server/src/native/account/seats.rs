//! Seat updates run under the credential transaction's exclusive owner
//! lock. Retain the owner digest across signup, including archived games.
use super::*;

pub(super) async fn claim(tx: &Transaction<'_>, owner: &str, name: &str) -> Result<()> {
    // Claim only unexpired solo games, preserving solve credit even when
    // a puzzle has passed its play window. Lock games in key order. Once
    // migrated, the original rows stay frozen even when a seat changes.
    tx.execute(
            "WITH owned AS (
               SELECT id, data::jsonb - 'guestExpiresAt' AS updated,
                      CASE WHEN c=$1 THEN 'corp' ELSE 'runner' END AS side
               FROM matches m WHERE ((c=$1 AND r='AI') OR (r=$1 AND c='AI'))
                 AND NOT EXISTS (SELECT 1 FROM native_matches n WHERE n.id=m.id)
                 AND data::json->>'room' IS NULL
                 AND (summary).guest_expires > extract(epoch FROM now()) * 1000
                 AND ((summary).finished OR coalesce((summary).open_expires > extract(epoch FROM now()) * 1000, true)
                      OR data::json->>'solved'='true')
               ORDER BY id FOR UPDATE
             ) UPDATE matches m SET data=jsonb_set(jsonb_set(updated, ARRAY['seats',side,'account'], 'true'),
                       ARRAY['seats',side,'name'], to_jsonb($2::text))::text FROM owned WHERE m.id=owned.id",
            &[&owner,&name],
        ).await?;

    // Native games use an indexed list of owners in addition to each seat.
    // Require both representations to agree before promoting this guest.
    tx.execute(
        "WITH owned AS (
            SELECT id, data - 'guestExpiresAt' AS game,
                   CASE WHEN data#>>'{seats,corp,owner}'=$1 THEN 'corp' ELSE 'runner' END AS side
            FROM native_matches
            WHERE owners=ARRAY[$1::text] AND data->>'room' IS NULL
              AND ((data#>>'{seats,corp,owner}'=$1 AND data#>>'{seats,runner,owner}'='AI')
                OR (data#>>'{seats,runner,owner}'=$1 AND data#>>'{seats,corp,owner}'='AI'))
              AND (data->>'guestExpiresAt')::bigint > extract(epoch FROM now())*1000
              AND (data->>'winner' IS NOT NULL OR data->>'solved'='true'
                   OR coalesce((data->>'openExpiresAt')::bigint > extract(epoch FROM now())*1000,true))
            ORDER BY id FOR UPDATE
          ) UPDATE native_matches m SET data=jsonb_set(jsonb_set(game, ARRAY['seats',side,'account'], 'true'),
               ARRAY['seats',side,'name'], to_jsonb($2::text)) FROM owned WHERE m.id=owned.id",
        &[&owner,&name],
    ).await?;
    Ok(())
}

pub(super) async fn rename(tx: &Transaction<'_>, account: Account, name: &str) -> Result<Reply> {
    let row = tx
        .query_one(
            "UPDATE accounts SET username=$1 WHERE owner=$2 RETURNING *",
            &[&name, &account.owner],
        )
        .await
        .map_err(|e| {
            if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) {
                Failure(409, "That display name is taken.")
            } else {
                INTERNAL
            }
        })?;
    let mut response = reply(200, Account::read(&row)?.present()?);
    if name != account.name {
        rename_seats(tx, &account.owner, name, false, &mut response).await?;
        rename_seats(tx, &account.owner, name, true, &mut response).await?;
    }
    sessions_changed(tx, &account.owner).await?;
    response.changed = Some(account.owner);
    Ok(response)
}

async fn rename_seats(
    tx: &Transaction<'_>,
    owner: &str,
    name: &str,
    native: bool,
    response: &mut Reply,
) -> Result<()> {
    // Lock waiting rooms before matches. Ready votes and game commands take
    // the same order so a concurrent start cannot retain the old seat name.
    let (rooms, matches, cast) = if native {
        ("native_rooms", "native_matches", "::text::jsonb")
    } else {
        ("rooms", "matches", "")
    };
    let unshadowed = if native {
        ""
    } else {
        "AND NOT EXISTS (SELECT 1 FROM native_rooms n WHERE n.id=r.id)"
    };
    let waiting = tx
        .query(
            &format!(
                "SELECT id,data::text AS data FROM {rooms} r WHERE data::json->>'match' IS NULL {unshadowed} AND
        (data::json#>>'{{seats,corp,owner}}'=$1 OR data::json#>>'{{seats,runner,owner}}'=$1)
        ORDER BY id FOR UPDATE"
            ),
            &[&owner],
        )
        .await?;
    let active = tx
        .query(
            if native {
                "SELECT id,data::text AS data FROM native_matches WHERE owners @> ARRAY[$1::text]
                 AND data->>'winner' IS NULL AND data->>'room' IS NOT NULL
                 AND coalesce((data->>'openExpiresAt')::bigint > extract(epoch FROM now())*1000,true)
                 ORDER BY id FOR UPDATE"
            } else {
                "SELECT id,data FROM matches m WHERE (c=$1 OR r=$1)
                 AND NOT EXISTS (SELECT 1 FROM native_matches n WHERE n.id=m.id)
                 AND NOT (m.summary).finished AND (m.summary).has_room
                 AND coalesce((m.summary).open_expires > extract(epoch FROM now())*1000,true)
                 ORDER BY id FOR UPDATE"
            },
            &[&owner],
        )
        .await?;
    if waiting.is_empty() && active.is_empty() {
        return Ok(());
    }
    let change = |row: &Row| -> Result<Value> {
        let mut table: Value = serde_json::from_str(row.try_get("data")?).map_err(|_| INTERNAL)?;
        let side = ["corp", "runner"]
            .into_iter()
            .find(|s| table["seats"][*s]["owner"] == owner)
            .ok_or(INTERNAL)?;
        if table["seats"][side]["namesTable"] == true {
            table["title"] = json!(format!("{name}’s table"));
        }
        table["seats"][side]["name"] = json!(name);
        Ok(table)
    };
    for row in waiting {
        tx.execute(
            &format!("UPDATE {rooms} SET data=$2{cast} WHERE id=$1"),
            &[&row.try_get::<_, &str>("id")?, &change(&row)?.to_string()],
        )
        .await?;
    }
    for row in active {
        let game = change(&row)?;
        let id: &str = row.try_get("id")?;
        tx.execute(
            &format!("UPDATE {matches} SET data=$2{cast} WHERE id=$1"),
            &[&id, &game.to_string()],
        )
        .await?;
        let room = game["room"].as_str().ok_or(INTERNAL)?;
        if let Some(row) = tx
            .query_opt(
                &format!(
                    "SELECT data::text AS data FROM {rooms} r
                          WHERE id=$1 AND data::json->>'match'=$2 {unshadowed} FOR UPDATE"
                ),
                &[&room, &id],
            )
            .await?
        {
            tx.execute(
                &format!("UPDATE {rooms} SET data=$2{cast} WHERE id=$1"),
                &[&room, &change(&row)?.to_string()],
            )
            .await?;
        }
        game_change(tx, response, json!({
            "match":id, "seats":[game["seats"]["corp"]["owner"],game["seats"]["runner"]["owner"]], "renamed":true,
        })).await?;
    }
    game_change(tx, response, json!({"rooms":true})).await
}
