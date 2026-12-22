//! Keep the ordering shared with auth.authorizeWrite and server/receipts.ts.
//! The worker owns the socket deadline, never the transaction or a SQL handle.
use super::{Player, Reply, VIEWER, catalog, comments};
use serde::Deserialize;
use tokio_postgres::{Client, Error, IsolationLevel, Transaction, types::Type};

#[derive(Deserialize)]
pub(super) struct Receipt {
    id: String,
    hash: String,
    recovering: bool,
    channel: String,
}

// These operations return null and do not broadcast any game state.
// A command returning a capability needs its own receipt replay policy.
pub(super) enum Change {
    Comment(comments::Change),
    DeleteDraft {
        draft: Option<String>,
        revision: Option<i64>,
    },
}

// Reserve one of the 512 slots for this result. Never publish an event
// before commit. An empty GameUpdates value sends only the empty object.
const SAVE: &str = "
    WITH excess AS (
        SELECT 1 FROM receipts WHERE owner=$1 OFFSET 511 LIMIT 512
    ), pruned AS (
        DELETE FROM receipts WHERE EXISTS (SELECT 1 FROM excess) AND ctid = ANY(ARRAY(
            SELECT ctid FROM receipts WHERE owner=$1 ORDER BY created_at LIMIT (SELECT count(*) FROM excess)
        ))
    ), saved AS (
        INSERT INTO receipts(owner,id,hash,result,created_at) VALUES ($1,$2,$3,$4,clock_timestamp())
    ) SELECT pg_notify($5, '{}')";

pub(super) async fn transact<F: Future<Output = bool>>(
    client: &mut Client,
    player: &Player,
    receipt: Receipt,
    change: Change,
    active: impl Fn() -> F,
) -> Result<Reply, Error> {
    if player.user.is_none() || player.session.is_none() {
        return Ok(Reply::Session);
    }
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .read_only(false)
        .start()
        .await?;
    let result = apply(&tx, player, &receipt, change, &active).await?;
    if !matches!(result, Reply::Committed | Reply::Replayed) {
        tx.rollback().await?;
        return Ok(result);
    }
    // Never send COMMIT after disconnect, expiry or a worker timeout.
    if !active().await {
        tx.rollback().await?;
        return Ok(Reply::Disconnected);
    }
    tx.commit().await?;
    Ok(result)
}

async fn apply<F: Future<Output = bool>>(
    tx: &Transaction<'_>,
    player: &Player,
    receipt: &Receipt,
    change: Change,
    active: impl Fn() -> F,
) -> Result<Reply, Error> {
    let owner = &player.owner;
    tx.query_typed_one(
        "SELECT pg_advisory_xact_lock_shared(hashtextextended(current_schema() || ':account:' || $1, 0))",
        &[(owner, Type::TEXT)],
    ).await?;
    let lock = format!(
        "{VIEWER} SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || $1,0)) FROM viewer WHERE allowed"
    );
    if tx
        .query_typed_opt(
            &lock,
            &[
                (owner, Type::TEXT),
                (&player.session, Type::TEXT),
                (&player.user, Type::TEXT),
            ],
        )
        .await?
        .is_none()
    {
        return Ok(Reply::Session);
    }
    // A new statement is essential. A concurrent replica may have committed
    // the original request while this one waited for the receipt lock.
    let prior = tx
        .query_typed_opt(
            "SELECT hash FROM receipts WHERE owner=$1 AND id=$2",
            &[(owner, Type::TEXT), (&receipt.id, Type::TEXT)],
        )
        .await?;
    if !active().await {
        return Ok(Reply::Disconnected);
    }
    if let Some(row) = prior {
        // All supported operations return null, including legacy receipts.
        return Ok(if row.try_get::<_, &str>(0)? == receipt.hash {
            Reply::Replayed
        } else {
            Reply::Conflict
        });
    }
    if receipt.recovering {
        return Ok(Reply::Missing);
    }
    let rejection = match change {
        Change::Comment(change) => change.apply(tx, owner).await?,
        Change::DeleteDraft { draft, revision } => {
            catalog::delete_draft(tx, owner, draft, revision).await?
        }
    };
    if let Some(rejection) = rejection {
        return Ok(rejection);
    }
    let result = serde_json::json!({"id":receipt.id, "value":null}).to_string();
    tx.query_typed_one(
        SAVE,
        &[
            (owner, Type::TEXT),
            (&receipt.id, Type::TEXT),
            (&receipt.hash, Type::TEXT),
            (&result, Type::TEXT),
            (&receipt.channel, Type::TEXT),
        ],
    )
    .await?;
    Ok(Reply::Committed)
}
