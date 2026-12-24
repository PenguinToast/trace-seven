//! Seat updates run under the credential transaction's exclusive owner
//! lock. Retain the owner digest across signup, including archived games.
use super::*;

pub(super) async fn claim(tx: &Transaction<'_>, owner: &str, name: &str) -> Result<()> {
    // Promote the guest without changing the signed recording. Keep solved
    // puzzles after their play window and let a native copy own its own seat.
    tx.execute(
        "WITH owned AS (
            SELECT a.id FROM native_archives a JOIN archived_matches m ON m.id=a.id
            WHERE a.kind='match' AND a.claimed_name IS NULL
              AND ((m.c=$1 AND m.r='AI') OR (m.r=$1 AND m.c='AI'))
              AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)
              AND m.data::json->>'id'=m.id AND m.data::json->>'room' IS NULL
              AND m.data::json#>>'{seats,corp,owner}'=m.c
              AND m.data::json#>>'{seats,runner,owner}'=m.r
              AND (m.summary).guest_expires > extract(epoch FROM now()) * 1000
              AND ((m.summary).finished OR m.data::json->>'solved'='true'
                   OR coalesce((m.summary).open_expires > extract(epoch FROM now()) * 1000,true))
            ORDER BY a.id FOR UPDATE OF a
          ) UPDATE native_archives a SET claimed_name=$2
            FROM owned WHERE a.kind='match' AND a.id=owned.id AND a.claimed_name IS NULL",
        &[&owner, &name],
    )
    .await?;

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
        rename_seats(tx, &account.owner, name, &mut response).await?;
    }
    sessions_changed(tx, &account.owner).await?;
    response.changed = Some(account.owner);
    Ok(response)
}

async fn rename_seats(
    tx: &Transaction<'_>,
    owner: &str,
    name: &str,
    response: &mut Reply,
) -> Result<()> {
    // Lock waiting rooms before matches. Ready votes and game commands take
    // the same order so a concurrent start cannot retain the old seat name.
    let waiting = tx
        .query(
            "SELECT id,data FROM native_rooms WHERE data->>'match' IS NULL
             AND (data#>>'{seats,corp,owner}'=$1 OR data#>>'{seats,runner,owner}'=$1)
             ORDER BY id FOR UPDATE",
            &[&owner],
        )
        .await?;
    let active = tx
        .query(
            "SELECT id,data FROM native_matches WHERE owners @> ARRAY[$1::text]
             AND data->>'winner' IS NULL AND data->>'room' IS NOT NULL
             AND coalesce((data->>'openExpiresAt')::bigint > extract(epoch FROM now())*1000,true)
             ORDER BY id FOR UPDATE",
            &[&owner],
        )
        .await?;
    if waiting.is_empty() && active.is_empty() {
        return Ok(());
    }
    let change = |row: &Row| -> Result<Value> {
        let mut table: Value = row.try_get("data")?;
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
            "UPDATE native_rooms SET data=$2 WHERE id=$1",
            &[&row.try_get::<_, &str>("id")?, &change(&row)?],
        )
        .await?;
    }
    for row in active {
        let game = change(&row)?;
        let id: &str = row.try_get("id")?;
        tx.execute(
            "UPDATE native_matches SET data=$2 WHERE id=$1",
            &[&id, &game],
        )
        .await?;
        let room = game["room"].as_str().ok_or(INTERNAL)?;
        if let Some(row) = tx
            .query_opt(
                "SELECT data FROM native_rooms WHERE id=$1 AND data->>'match'=$2 FOR UPDATE",
                &[&room, &id],
            )
            .await?
        {
            tx.execute(
                "UPDATE native_rooms SET data=$2 WHERE id=$1",
                &[&room, &change(&row)?],
            )
            .await?;
        }
        game_change(tx, response, json!({
            "match":id, "seats":[game["seats"]["corp"]["owner"],game["seats"]["runner"]["owner"]], "renamed":true,
        })).await?;
    }
    game_change(tx, response, json!({"rooms":true})).await
}
