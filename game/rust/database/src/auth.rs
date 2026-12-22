//! Read-only account checks on the verified primary. Nothing about a
//! credential is cached between requests. Session renewal remains part of
//! the ordered account transaction and its socket-expiry notifications.
use super::{Connection, Database};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::time::timeout;
use tokio_postgres::{Error, types::Type};

pub enum Probe<'a> {
    Guest(&'a str),
    Identity { session: &'a str, passive: bool },
}

pub enum Snapshot {
    Guest { claimed: bool },
    SignedOut,
    SignedIn { user: String, account_id: String },
    Renew,
}

impl Database {
    // The game owns this connection. Don't queue an account read behind
    // gameplay or hold it on a slow database when the worker can take over.
    pub async fn account(&self, probe: Probe<'_>) -> Option<Snapshot> {
        let config = self.config.as_ref()?;
        let mut guard = self.connection.try_lock().ok()?;
        let read = async {
            let db = Connection::ready(&mut guard, config).await?;
            db.account(probe).await.ok()
        };
        match timeout(Duration::from_millis(300), read).await {
            Ok(Some(snapshot)) => Some(snapshot),
            _ => {
                *guard = None;
                None
            }
        }
    }
}

impl Connection {
    async fn account(&self, probe: Probe<'_>) -> Result<Snapshot, Error> {
        match probe {
            Probe::Guest(owner) => {
                let row = self
                    .client
                    .query_typed_opt(
                        "SELECT 1 FROM accounts WHERE owner=$1",
                        &[(&owner, Type::TEXT)],
                    )
                    .await?;
                Ok(Snapshot::Guest {
                    claimed: row.is_some(),
                })
            }
            Probe::Identity { session, passive } => {
                // As in auth.ts, renew after 24 hours of a 90-day lease.
                // Use elapsed hours even across daylight saving changes.
                let row = self
                    .client
                    .query_typed_opt(
                        "SELECT a.owner, a.username,
                        expires <= statement_timestamp() + interval '2136 hours' AS due
                     FROM sessions JOIN accounts a USING(owner)
                     WHERE token=$1 AND expires>statement_timestamp()",
                        &[(&session, Type::TEXT)],
                    )
                    .await?;
                let Some(row) = row else {
                    return Ok(Snapshot::SignedOut);
                };
                if !passive && row.try_get::<_, bool>("due")? {
                    return Ok(Snapshot::Renew);
                }
                let owner: &str = row.try_get("owner")?;
                let digest = Sha256::new().chain_update(b"storage\0").chain_update(owner);
                Ok(Snapshot::SignedIn {
                    user: row.try_get("username")?,
                    account_id: format!("{:x}", digest.finalize()),
                })
            }
        }
    }
}
