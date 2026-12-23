//! Waiting-room activity is a seat lease. Browsing, watching, and spectator
//! messages never start or renew it. After a deal, the match owns its clock.
use super::{Result, Room, Transaction, WAITING_MS, database, now};
use crate::native::{State, Update, registry};
use tokio_postgres::Client;

impl Room {
    pub(super) fn touch(&mut self) {
        self.grace_started_at = None;
        self.last_active_at = self.game.is_none().then(now);
    }
    pub(super) fn visit_recently_recorded(&self) -> bool {
        self.last_active_at.is_some_and(|t| now() - t < 150_000)
    }
}

// Use the same lock as ready, join, and rematch. A missed lease can be swept
// on the next pass. Undated legacy rooms start a single grace period here.
pub(super) async fn due(tx: &Transaction<'_>, at: i64) -> Result<Vec<String>> {
    let rows = tx
        .query(
            "WITH due AS (
             SELECT id, coalesce(data->>'lastActiveAt',data->>'graceStartedAt') IS NULL AS undated
             FROM native_rooms
             WHERE data->>'match' IS NULL
                AND coalesce(data->>'lastActiveAt',data->>'graceStartedAt','0')::bigint <= $1
             LIMIT 32 FOR UPDATE SKIP LOCKED
         ), grace AS (
             UPDATE native_rooms SET data=jsonb_set(data,'{graceStartedAt}',to_jsonb($2::bigint))
             FROM due WHERE native_rooms.id=due.id AND due.undated
         )
         DELETE FROM native_rooms r USING due WHERE r.id=due.id AND NOT due.undated RETURNING r.id",
            &[&(at - WAITING_MS), &at],
        )
        .await
        .map_err(database)?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}

pub(in crate::native) async fn sweep(
    db: &mut Client,
    state: &State,
    at: i64,
) -> Result<Vec<String>> {
    let tx = db.transaction().await.map_err(database)?;
    let removed = due(&tx, at).await?;
    if !removed.is_empty()
        && let Some(cluster) = &state.cluster
    {
        cluster
            .publish(
                &tx,
                &Update {
                    refresh_lobby: true,
                    ..Default::default()
                },
            )
            .await
            .map_err(database)?;
    }
    tx.commit().await.map_err(database)?;
    if !removed.is_empty() {
        registry::refresh(state);
    }
    Ok(removed)
}
