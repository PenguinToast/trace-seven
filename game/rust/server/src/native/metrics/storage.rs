//! Relation sizes only. Sample after retention using its dedicated connection
//! and short lock timeout. Export never queues work on a player session.
use super::{Label, Metrics};
use std::time::{Duration, Instant};
use tokio_postgres::Client;

pub(super) const TABLES: &[Label] = &[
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
    "native_bootstrap",
    "native_archives",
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
        self.fresh_at(Instant::now())
    }

    fn fresh_at(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) <= Duration::from_secs(600)
    }

    async fn read(db: &Client) -> Result<Self, tokio_postgres::Error> {
        let row = db.query_one(QUERY, &[&TABLES]).await?;
        let sizes: Vec<Option<i64>> = row.try_get(1)?;
        Ok(Self::sizes(row.try_get(0)?, sizes))
    }

    pub(super) fn sizes(total: i64, sizes: Vec<Option<i64>>) -> Self {
        let mut bytes = vec![("database", total)];
        bytes.extend(
            TABLES
                .iter()
                .zip(sizes)
                .filter_map(|(&table, n)| n.map(|bytes| (table, bytes))),
        );
        Self {
            at: Instant::now(),
            bytes,
        }
    }
}

impl Metrics {
    // Reserve the slot before I/O. Losing permission to sample must not
    // turn a five-minute measurement into a query on every retention tick.
    fn reserve_storage(&self, now: Instant) -> bool {
        if self.endpoint.is_none() {
            return false;
        }
        let mut snapshot = self.data.lock().unwrap();
        if snapshot
            .storage_attempt
            .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_secs(300))
        {
            return false;
        }
        snapshot.storage_attempt = Some(now);
        true
    }

    pub(in crate::native) async fn sample_storage(&self, db: &Client) {
        if !self.reserve_storage(Instant::now()) {
            return;
        }
        match Usage::read(db).await {
            Ok(sample) => self.data.lock().unwrap().storage = Some(sample),
            Err(_) => {
                // Keep the previous result only until its ten-minute expiry.
                // The recording scan succeeded and must retain its cursor.
                self.data
                    .lock()
                    .unwrap()
                    .queue
                    .failure(super::Work::Maintenance);
                crate::diagnostic::untraced(crate::diagnostic::Fault::Database);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_storage_probe_does_not_retry_every_tick_or_extend_old_file_sizes() {
        let m = Metrics::new("http://127.0.0.1:4318/v1/metrics").unwrap();
        let start = Instant::now();
        assert!(m.reserve_storage(start));
        assert!(!m.reserve_storage(start + Duration::from_secs(299)));
        assert!(m.reserve_storage(start + Duration::from_secs(300)));
        assert!(!m.reserve_storage(start + Duration::from_secs(360)));
        let old = Usage::sizes(42, vec![]);
        assert!(old.fresh_at(old.at + Duration::from_secs(600)));
        assert!(!old.fresh_at(old.at + Duration::from_secs(601)));
    }
}
