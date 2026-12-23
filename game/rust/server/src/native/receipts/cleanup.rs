//! Retire transient records in independent short transactions. Never let
//! deleting a receipt shorten the lifetime of the signed start guard.
use tokio_postgres::{Client, Error};
const BATCH: i64 = 512;
const TTL: &str = "created_at <= now() - interval '1 hour'";
const EXPIRED: &str = "expires <= now()";

pub(in crate::native) async fn sweep_transient(db: &mut Client) -> Result<bool, Error> {
    let tx = db.transaction().await?;
    tx.execute(
        "DELETE FROM lobby_messages WHERE created_at <= now() - interval '24 hours'",
        &[],
    )
    .await?;
    // Start guards are immutable. Taking a row lock would require granting
    // UPDATE on the expiry; concurrent deletion by another worker is harmless.
    let guards = tx
        .execute(
            "DELETE FROM game_start_guards WHERE request IN (
        SELECT request FROM game_start_guards WHERE expires <= now() ORDER BY expires LIMIT $1
    )",
            &[&BATCH],
        )
        .await?;
    let mut more = guards == BATCH as u64;
    for (table, condition) in [
        ("receipts", TTL),
        ("sessions", EXPIRED),
        ("email_verifications", EXPIRED),
        ("account_attempts", EXPIRED),
        ("join_push_devices", EXPIRED),
        ("join_push_deliveries", EXPIRED),
    ] {
        let sql = format!(
            "DELETE FROM {table} WHERE ctid IN (
            SELECT ctid FROM {table} WHERE {condition} LIMIT $1 FOR UPDATE SKIP LOCKED
        )"
        );
        more |= tx.execute(&sql, &[&BATCH]).await? == BATCH as u64;
    }
    tx.commit().await?;
    Ok(more)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::testdb;
    use serde_json::json;
    async fn count(db: &Client, table: &str) -> i64 {
        db.query_one(&format!("SELECT count(*) FROM {table}"), &[])
            .await
            .unwrap()
            .get(0)
    }
    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn guards_outlive_evicted_receipts_and_expire_in_bounded_batches() {
        testdb::replicas(|mut db, left, right| Box::pin(async move {
            let player = left.member("player").await;
            let (mut host, hello) = player.connected().await;
            assert!(hello.is_string());
            let body = json!({"side":"corp","format":"starter","connectionId":hello});
            let first = host.request_id("room", body.clone(), "first-room").await;
            let id = &first["value"];
            assert!(id.is_string(), "{first}");
            let mut remote = right.resume(&player).socket().await;
            assert_eq!(
                remote.request_id("room", body.clone(), "first-room").await["value"],
                *id
            );
            db.execute("INSERT INTO receipts(owner,id,hash,result,created_at)
                        SELECT owner,'recent-'||n,hash,result,clock_timestamp() FROM receipts CROSS JOIN generate_series(1,511) n",&[]).await.unwrap();
            assert!(host.request_id("room", body.clone(), "last-room").await["value"].is_string());
            assert_eq!(count(&db, "receipts").await, 512);
            let lost = remote.request_id("room", body.clone(), "first-room").await;
            assert!(
                lost["error"]
                    .as_str()
                    .is_some_and(|s| s.contains("confirm the previous request")),
                "{lost}"
            );
            db.batch_execute(
                "UPDATE receipts SET created_at=now()-interval '2 hours';
                        INSERT INTO game_start_guards(request,expires)
                        SELECT 'old-'||n, now()-interval '1 hour' FROM generate_series(1,513) n",
            )
            .await
            .unwrap();
            assert!(sweep_transient(&mut db).await.unwrap());
            assert_eq!(count(&db, "game_start_guards").await, 3);
            assert!(!sweep_transient(&mut db).await.unwrap());
            assert_eq!(count(&db, "game_start_guards").await, 2);
            let lost = remote.request_id("room", body, "last-room").await;
            assert!(
                lost["error"]
                    .as_str()
                    .is_some_and(|s| s.contains("confirm the previous request")),
                "{lost}"
            );
            assert_eq!(count(&db, "receipts").await, 0);
            assert_eq!(count(&db, "native_rooms").await, 2);
        })).await
    }
}
