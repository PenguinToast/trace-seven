//! A live seat grants access to its own pinned edition. It never grants
//! another deal, access to the author’s draft or permission to discuss it.
use super::{Transaction, Value, identifier, listing};
use crate::native::now;
use crate::native::spans::Span;

const FAILED: &str = "Could not load this puzzle.";
const MISSING: &str = "This puzzle is no longer available.";

// The solver and opponent must match the actual seats as well as the index.
// A finished result stays available for review past its rewind deadline.
const ATTEMPT: &str = "
    FROM native_matches
    WHERE owners @> ARRAY[$1::text] AND data->>'puzzle'=$2 AND data->>'id'=id
      AND data->>'room' IS NULL
      AND ((data#>>'{seats,corp,owner}'=$1 AND data#>>'{seats,runner,owner}'='AI')
        OR (data#>>'{seats,runner,owner}'=$1 AND data#>>'{seats,corp,owner}'='AI'))
      AND coalesce((data->>'guestExpiresAt')::bigint > $3,true)
      AND coalesce((data->>'openExpiresAt')::bigint > $3,true)
      AND coalesce((data->>'replayExpiresAt')::bigint > $3,true)
      AND data->>'replayExpired' IS DISTINCT FROM 'true'
    ORDER BY data->>'winner' IS NOT NULL, (data->>'at')::bigint DESC, id DESC
    LIMIT 1";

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
    let sql = format!(
        "SELECT id, data->>'winner' IS NOT NULL AND
            coalesce((data->>'reopenExpiresAt')::bigint,0) <= $3,
            CASE WHEN data#>>'{{seats,corp,owner}}'=$1
                 THEN data#>'{{seats,corp,deck}}' ELSE data#>'{{seats,runner,deck}}' END
        {ATTEMPT} FOR UPDATE"
    );
    Span::LOCK
        .run(tx.query_opt(&sql, &[&owner, &id, &(now() as i64)]))
        .await
        .map_err(|_| FAILED)?
        .map(|row| {
            Ok(Attempt {
                id: row.try_get(0).map_err(|_| FAILED)?,
                closed: row.try_get(1).map_err(|_| FAILED)?,
                deck: row.try_get(2).map_err(|_| FAILED)?,
            })
        })
        .transpose()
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
         {ATTEMPT}");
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
