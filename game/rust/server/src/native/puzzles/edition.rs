//! A live seat grants access to its own pinned edition. It never grants
//! another deal, access to the author’s draft or permission to discuss it.
use super::{Transaction, Value, identifier, listing};
use crate::native::spans::Span;
use crate::native::{matches::REOPEN, now};

const FAILED: &str = "Could not load this puzzle.";
const MISSING: &str = "This puzzle is no longer available.";

// The solver and opponent must match the actual seats as well as the index.
// A finished result stays available for review past its rewind deadline.
const VISIBLE: &str = "
    data->>'puzzle'=$2 AND data->>'id'=id AND data->>'room' IS NULL
      AND ((data#>>'{seats,corp,owner}'=$1 AND data#>>'{seats,runner,owner}'='AI')
        OR (data#>>'{seats,runner,owner}'=$1 AND data#>>'{seats,corp,owner}'='AI'))
      AND coalesce((data->>'guestExpiresAt')::bigint > $3,true)
      AND coalesce((data->>'openExpiresAt')::bigint > $3,true)
      AND coalesce((data->>'replayExpiresAt')::bigint > $3,true)
      AND data->>'replayExpired' IS DISTINCT FROM 'true'";

fn native_attempt() -> String {
    format!(
        "FROM native_matches WHERE owners @> ARRAY[$1::text] AND {VISIBLE}
             ORDER BY data->>'winner' IS NOT NULL, (data->>'at')::bigint DESC, id DESC LIMIT 1"
    )
}

pub(in crate::native) struct Attempt {
    pub id: String,
    pub closed: bool,
    pub deck: Value,
}

pub(in crate::native) async fn lock_attempt(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
) -> Result<Option<Attempt>, &'static str> {
    Span::LOCK.run(tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle:' || $1),hashtext($2))",
        &[&owner, &id],
    ))
    .await
    .map_err(|_| FAILED)?;
    // Resolve the solver's exact edition before consulting today's catalog.
    // A private edition may already have been withdrawn. Completed recordings
    // stay on the archive reader, including their original restart deadline.
    let sql = format!(
        "SELECT id,archived,finished FROM (
            (SELECT id,false AS archived,data->>'winner' IS NOT NULL AS finished,
                    (data->>'at')::bigint AS created {native})
            UNION ALL
            SELECT m.id,true,(m.summary).finished,(m.summary).at
            FROM archived_matches m
            WHERE m.puzzle_id=$2 AND ((c=$1 AND r='AI') OR (r=$1 AND c='AI'))
              AND (m.summary).kind='solo' AND NOT (m.summary).pruned
              AND coalesce((m.summary).guest_expires > $3,true)
              AND coalesce((m.summary).open_expires > $3,true)
              AND coalesce((m.summary).replay_expires > $3,true)
              AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)
        ) attempts ORDER BY finished,created DESC,id DESC LIMIT 1",
        native = native_attempt()
    );
    let Some(row) = tx
        .query_opt(&sql, &[&owner, &id, &(now() as i64)])
        .await
        .map_err(|_| FAILED)?
    else {
        return Ok(None);
    };
    let selected: &str = row.try_get(0).map_err(|_| FAILED)?;
    let archived: bool = row.try_get(1).map_err(|_| FAILED)?;
    let source = if archived {
        // Only completed archived attempts can be reviewed. An unconverted
        // active attempt must never grant a replacement deal or another seat.
        if !row.try_get::<_, bool>(2).map_err(|_| FAILED)? {
            return Err(FAILED);
        }
        format!(
            "SELECT id,data::jsonb AS data,CASE WHEN data::json->>'playbackOnly'='true' THEN 0
                ELSE (data::json->>'lastActiveAt')::bigint + {REOPEN} END AS deadline
             FROM archived_matches WHERE id=$4 AND puzzle_id=$2
                AND ((c=$1 AND r='AI') OR (r=$1 AND c='AI')) AND (summary).finished
                AND c=data::json#>>'{{seats,corp,owner}}' AND r=data::json#>>'{{seats,runner,owner}}'"
        )
    } else {
        "SELECT id,data,(data->>'reopenExpiresAt')::bigint AS deadline
         FROM native_matches WHERE id=$4 AND owners @> ARRAY[$1::text] FOR UPDATE"
            .into()
    };
    let sql = format!(
        "SELECT data->>'winner' IS NOT NULL AND coalesce(deadline,0) <= $3,
            CASE WHEN data#>>'{{seats,corp,owner}}'=$1
                 THEN data#>'{{seats,corp,deck}}' ELSE data#>'{{seats,runner,deck}}' END
         FROM ({source}) selected WHERE {VISIBLE}"
    );
    let row = Span::LOCK
        .run(tx.query_one(&sql, &[&owner, &id, &(now() as i64), &selected]))
        .await
        .map_err(|_| FAILED)?;
    Ok(Some(Attempt {
        id: selected.to_owned(),
        closed: row.try_get(0).map_err(|_| FAILED)?,
        deck: row.try_get(1).map_err(|_| FAILED)?,
    }))
}

/// Serialize revocations and replacements with the first save. The key is
/// used exclusively in this query and never copied into the match.
pub(in crate::native) async fn grant(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
    request: &Value,
) -> Result<(Value, String), &'static str> {
    let key = request
        .get("puzzleKey")
        .map(|v| identifier(v).ok_or(MISSING))
        .transpose()?;
    let row = tx
        .query_opt(
            "SELECT d.published, a.username
         FROM puzzle_drafts d JOIN accounts a ON a.owner=d.owner
         WHERE d.edition=$1 AND d.published IS NOT NULL
           AND (d.owner=$2 OR d.link_key IS NULL OR d.link_key=$3)
         FOR SHARE OF d",
            &[&id, &owner, &key],
        )
        .await
        .map_err(|_| FAILED)?
        .ok_or(MISSING)?;
    Ok((
        row.try_get(0).map_err(|_| FAILED)?,
        row.try_get(1).map_err(|_| FAILED)?,
    ))
}

pub(super) async fn pinned(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
) -> Result<Option<Value>, &'static str> {
    let sql = format!("SELECT
         (data->'puzzleDefinition') - ARRAY['moves','replies','preferWhen','decisions','defense','alternatives'],
         jsonb_array_length(data#>'{{puzzleDefinition,alternatives}}'),
         data->>'puzzleAuthor',
         EXISTS(SELECT FROM puzzle_drafts WHERE edition=$2 AND link_key IS NULL)
         {}", native_attempt());
    let Some(row) = tx
        .query_opt(&sql, &[&owner, &id, &(now() as i64)])
        .await
        .map_err(|_| FAILED)?
    else {
        return Ok(None);
    };
    let definition: Value = row.try_get(0).map_err(|_| MISSING)?;
    let alternatives: Option<i32> = row.try_get(1).map_err(|_| FAILED)?;
    let author: String = row.try_get(2).map_err(|_| MISSING)?;
    let public: bool = row.try_get(3).map_err(|_| FAILED)?;
    let mut entry = listing::summary(&definition).ok_or(FAILED)?;
    listing::plans(&mut entry, alternatives);
    listing::edition(&mut entry, id, author, public);
    Ok(Some(entry))
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn legacy_attempt_respects_the_solver_edition_restart_and_shadow() {
    use serde_json::json;
    crate::native::testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let mut game = json!({
            "id":"old","at":1,"puzzle":"retired","winner":"corp","lastActiveAt":1,
            "seats":{"corp":{"owner":"AI"},"runner":{"owner":"solver","deck":{"format":"puzzle"}}}
        });
        let insert = "INSERT INTO native_archives(kind,id,metadata,payload)
           VALUES('match',$1,jsonb_build_object('c','AI','r','solver','data',$2::text,'puzzle',null),'')";
        tx.execute(insert,&[&"old",&game.to_string()]).await.unwrap();
        assert!(lock_attempt(&tx, "other", "retired").await.unwrap().is_none());
        assert!(lock_attempt(&tx, "solver", "other").await.unwrap().is_none());
        let prior = lock_attempt(&tx, "solver", "retired").await.unwrap().unwrap();
        assert_eq!(prior.id,"old");
        assert!(prior.closed);
        assert_eq!(prior.deck["format"],"puzzle");
        game["lastActiveAt"] = now().into();
        tx.execute("UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb($1::text))
           WHERE kind='match' AND id='old'", &[&game.to_string()]).await.unwrap();
        assert!(!lock_attempt(&tx,"solver","retired").await.unwrap().unwrap().closed);
        game.as_object_mut().unwrap().remove("winner");
        game["at"] = 2.into();
        game["id"] = "open".into();
        tx.execute(insert,&[&"open",&game.to_string()]).await.unwrap();
        // A broken live save must not fall back to an older finished deal.
        assert!(lock_attempt(&tx,"solver","retired").await.is_err());
        tx.execute("INSERT INTO native_matches(id,data,owners,updated) VALUES('open',$1,ARRAY['solver'],2)",&[&game]).await.unwrap();
        let current = lock_attempt(&tx, "solver", "retired").await.unwrap().unwrap();
        assert_eq!(current.id,"open");
        assert!(!current.closed);
        tx.execute("UPDATE native_matches SET data=data || '{\"openExpiresAt\":1}'::jsonb WHERE id='open'",&[]).await.unwrap();
        assert_eq!(lock_attempt(&tx, "solver", "retired").await.unwrap().unwrap().id,"old");
    }).await;
}
