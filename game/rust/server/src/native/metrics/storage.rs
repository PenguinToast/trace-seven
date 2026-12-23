//! Relation sizes only. Sample after retention using its dedicated connection
//! and short lock timeout. Export never queues work on a player session.
use super::{Label, Metrics};
use std::time::{Duration, Instant};
use tokio_postgres::Client;

const TABLES: &[Label] = &[
    "steps",
    "decisions",
    "matches",
    "rooms",
    "receipts",
    "accounts",
    "sessions",
    "account_attempts",
    "email_verifications",
    "bug_reports",
    "release_bundles",
    "game_releases",
    "game_release_changes",
    "lobby_messages",
    "admin_accounts",
    "native_matches",
    "native_steps",
    "native_rooms",
];

const QUERY: &str = "SELECT pg_database_size(current_database()),
   ARRAY(SELECT pg_total_relation_size(to_regclass(name))
         FROM unnest($1::text[]) WITH ORDINALITY AS tables(name,i) ORDER BY i)";

#[derive(Clone)]
pub(super) struct Usage {
    at: Instant,
    pub(super) bytes: Vec<(Label, i64)>,
}

impl Usage {
    pub(super) fn fresh(&self) -> bool {
        self.at.elapsed() <= Duration::from_secs(600)
    }

    async fn read(db: &Client) -> Result<Self, tokio_postgres::Error> {
        let row = db.query_one(QUERY, &[&TABLES]).await?;
        let sizes: Vec<Option<i64>> = row.try_get(1)?;
        let mut bytes = vec![("database", row.try_get(0)?)];
        bytes.extend(
            TABLES
                .iter()
                .zip(sizes)
                .filter_map(|(&table, n)| n.map(|bytes| (table, bytes))),
        );
        Ok(Self {
            at: Instant::now(),
            bytes,
        })
    }
}

impl Metrics {
    pub(in crate::native) async fn sample_storage(&self, db: &Client) {
        if self.endpoint.is_none() {
            return;
        }
        if self
            .data
            .lock()
            .unwrap()
            .storage
            .as_ref()
            .is_some_and(|u| u.at.elapsed() < Duration::from_secs(300))
        {
            return;
        }
        // Absence of size permissions must not fail recording maintenance.
        if let Ok(sample) = Usage::read(db).await {
            self.data.lock().unwrap().storage = Some(sample);
        }
    }
}
