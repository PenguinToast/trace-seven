//! Ordered, post-commit hints between replicas. A notification identifies
//! work to repeat. A recipient still has to prove ownership or viewing rights.
use super::{State, Update, account, audience, commands, delivery::Notice, registry};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io, sync::OnceLock};
use tokio::sync::mpsc;
use tokio_postgres::{Client, Error, GenericClient, Notification, Transaction};

#[cfg(test)]
mod tests;

pub(super) struct Cluster {
    listener: Client,
    pid: i32,
    game: String,
    account: String,
    watch: String,
}

// Like the signing key, the channel is fixed for the lifetime of the
// process's schema lease. The directory also reads it on pooled sessions.
static GAME_CHANNEL: OnceLock<String> = OnceLock::new();

fn channel(schema: &str, topic: &str) -> String {
    let hash = format!("{:x}", Sha256::digest(schema.as_bytes()));
    format!("netrunner_{topic}_{}", &hash[..40])
}

fn presence_key(game: &str, owner: &str) -> i64 {
    let mut hash = Sha256::new();
    hash.update(game);
    hash.update(b"\0presence\0");
    hash.update(owner);
    hash.update([0, b'0']);
    i64::from_be_bytes(hash.finalize()[..8].try_into().unwrap())
}

/// This is the entire wire format. In particular the response value, deck,
/// chat content, subscription addresses and command receipt stay on the writer.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Change {
    #[serde(skip_serializing_if = "Option::is_none")]
    publisher: Option<i32>,
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expired_game: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_to: Option<String>,
    pub rooms: bool,
    pub lobby_chat: bool,
    #[serde(skip_serializing)]
    presence_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait_owner: Option<String>,
}

impl Change {
    fn update(u: &Update, publisher: i32) -> Option<Self> {
        if !u.refresh_lobby && u.notifications.is_empty() {
            return None;
        }
        let mut change = Self {
            publisher: Some(publisher),
            rooms: u.refresh_lobby,
            ..Self::default()
        };
        for notice in &u.notifications {
            match notice {
                Notice::LobbyChat => change.lobby_chat = true,
                Notice::Seat { owner, snapshot } if commands::valid_id(&snapshot.board.id) => {
                    change.game = Some(snapshot.board.id.clone());
                    change.seats.push(owner.clone());
                    if u.private {
                        change.private_to = Some(owner.clone());
                    }
                }
                Notice::Seat { .. } => {}
            }
        }
        Some(change)
    }

    pub(super) fn expired(id: &str) -> Self {
        Self {
            expired_game: Some(id.to_owned()),
            rooms: true,
            ..Self::default()
        }
    }

    fn parse(payload: &str, pid: i32) -> Option<Self> {
        Self::from_payload(payload).filter(|change| change.publisher != Some(pid))
    }

    /// Apply the same routing checks on a standalone server as a listener.
    pub(super) fn from_payload(payload: &str) -> Option<Self> {
        let mut change: Self = serde_json::from_str(payload).ok()?;
        if let Some(id) = &change.expired_game
            && (!commands::valid_id(id) || !change.rooms || change.game.is_some())
        {
            return None;
        }
        if let Some(id) = &change.game {
            if !commands::valid_id(id)
                || !(1..=2).contains(&change.seats.len())
                || change.seats.iter().any(|s| s != "AI" && !account::token(s))
                || change
                    .private_to
                    .as_ref()
                    .is_some_and(|owner| change.seats.len() != 1 || &change.seats[0] != owner)
            {
                return None;
            }
        } else if !change.seats.is_empty() || change.private_to.is_some() {
            return None;
        }
        if let Some(owner) = &change.portrait_owner {
            if !account::token(owner) {
                return None;
            }
            change.rooms = true;
        }
        (change.game.is_some() || change.rooms || change.lobby_chat).then_some(change)
    }
}

impl Cluster {
    pub(super) async fn open(lease: &Client) -> io::Result<(Self, mpsc::Receiver<Notification>)> {
        let (listener, rx) = trace7_database::native::listener()
            .await
            .map_err(io::Error::other)?;
        let cluster = Self::subscribe(lease, listener).await?;
        GAME_CHANNEL
            .set(cluster.game.clone())
            .map_err(|_| io::Error::other("Already listening."))?;
        Ok((cluster, rx))
    }

    pub(super) async fn subscribe(lease: &Client, listener: Client) -> io::Result<Self> {
        let failed = |_| io::Error::other("Cannot start game notifications.");
        let expected: String = lease
            .query_one("SELECT current_schema()", &[])
            .await
            .map_err(failed)?
            .get(0);
        let row = listener
            .query_one("SELECT current_schema(), pg_backend_pid()", &[])
            .await
            .map_err(failed)?;
        let schema: String = row.get(0);
        if schema != expected {
            return Err(io::Error::other("Game notification schema changed."));
        }
        let game = channel(&schema, "game");
        let account = channel(&schema, "account");
        let watch = format!("{game}_watch");
        // Empty is not a valid account. Reserve its key for identifying
        // listener sessions, including those with multiple tabs per seat.
        listener
            .query_one(
                "SELECT pg_advisory_lock_shared($1)",
                &[&presence_key(&game, "")],
            )
            .await
            .map_err(failed)?;
        // Both names consist solely of a fixed prefix and 40 hex digits.
        listener
            .batch_execute(&format!("LISTEN {game}; LISTEN {account}; LISTEN {watch}"))
            .await
            .map_err(failed)?;
        listener
            .query_one("SELECT pg_notify($1, '?')", &[&watch])
            .await
            .map_err(failed)?;
        Ok(Self {
            listener,
            game,
            account,
            watch,
            pid: row.get(1),
        })
    }

    pub(super) async fn publish(&self, tx: &Transaction<'_>, update: &Update) -> Result<(), Error> {
        if let Some(seat) = &update.seating {
            let writer = tx.query_one("SELECT pg_backend_pid()", &[]).await?.get(0);
            audience::announce(tx, &self.watch, writer, std::slice::from_ref(&seat.change)).await?;
            // The same roster event refreshes the room directory.
            if update.notifications.is_empty() {
                return Ok(());
            }
        }
        if let Some(change) = Change::update(update, self.pid) {
            self.publish_change(tx, &change).await?;
        }
        Ok(())
    }

    async fn publish_change(&self, tx: &Transaction<'_>, change: &Change) -> Result<(), Error> {
        let body = serde_json::to_string(change).expect("serializable routing hint");
        tx.query_one("SELECT pg_notify($1, $2)", &[&self.game, &body])
            .await?;
        Ok(())
    }

    pub(super) async fn expire(&self, tx: &Transaction<'_>, id: &str) -> Result<(), Error> {
        let mut change = Change::expired(id);
        change.publisher = Some(self.pid);
        self.publish_change(tx, &change).await
    }

    pub(super) async fn announce(&self, notices: &[audience::Notice]) -> Result<(), Error> {
        audience::announce(&self.listener, &self.watch, self.pid, notices).await
    }

    async fn receive(&self, state: &State, notice: Notification, listeners: &mut HashSet<i32>) {
        if notice.process_id() == self.pid {
            return;
        }
        if notice.channel() == self.game {
            if let Some(change) = Change::parse(notice.payload(), self.pid) {
                if change.presence_only {
                    listeners.insert(notice.process_id());
                }
                registry::remote(state, change).await;
            }
        } else if notice.channel() == self.account
            && let Some((topic @ ("profile" | "sessions"), owner)) =
                notice.payload().split_once(':')
            && account::token(owner)
        {
            registry::account(state, owner, topic == "profile");
        }
    }

    async fn listeners(&self) -> io::Result<HashSet<i32>> {
        let rows = self
            .listener
            .query(
                "SELECT pid FROM pg_locks
             WHERE locktype='advisory' AND mode='ShareLock' AND granted AND objsubid=1
               AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
               AND ((classid::bigint << 32) | objid::bigint)=$1",
                &[&presence_key(&self.game, "")],
            )
            .await
            .map_err(|_| io::Error::other("Game presence session lost"))?;
        Ok(rows.iter().map(|r| r.get(0)).collect())
    }

    /// A session lock is reference counted by PostgreSQL, so multiple tabs
    /// under the same account release exactly one lease per disconnect.
    pub(super) async fn presence(&self, owner: &str, join: bool) -> Result<bool, Error> {
        let key = presence_key(&self.game, owner);
        let sql = if join {
            "SELECT pg_try_advisory_lock_shared($1)"
        } else {
            "SELECT pg_advisory_unlock_shared($1)"
        };
        let acquired: bool = self.listener.query_one(sql, &[&key]).await?.get(0);
        if acquired {
            self.listener
                .query_one(
                    r#"SELECT pg_notify($1, '{"rooms":true,"presenceOnly":true}')"#,
                    &[&self.game],
                )
                .await?;
        }
        Ok(acquired)
    }
}

/// Dropping the listener can miss a permission change, so stop serving
/// its sockets and let clients reconnect. A crashed peer also loses its
/// locks, without sending the usual notification. Check membership once
/// per replica rather than reloading every user's lobby on every tick.
pub(super) async fn listen(
    state: &State,
    inbox: Option<mpsc::Receiver<Notification>>,
) -> io::Result<()> {
    let (Some(cluster), Some(mut inbox)) = (&state.cluster, inbox) else {
        return std::future::pending().await;
    };
    let mut listeners = HashSet::new();
    let mut presence = tokio::time::interval(std::time::Duration::from_secs(10));
    presence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            notice = inbox.recv() => {
                let Some(notice) = notice else {
                    return Err(io::Error::other("Game notification session lost"));
                };
                if notice.channel()==cluster.watch {
                    audience::receive(&cluster.listener,state,&notice,cluster.pid).await
                        .map_err(|_| io::Error::other("Spectator notification session lost"))?;
                } else {
                    cluster.receive(state, notice, &mut listeners).await;
                }
            }
            _ = presence.tick() => {
                let current = cluster.listeners().await?;
                audience::prune(state, &current);
                if !listeners.is_subset(&current) {
                    registry::refresh(state);
                }
                listeners = current;
            }
        }
    }
}

/// Query only keys for seats in this directory. Neither advisory key nor
/// account identifier appears in the published list.
pub(super) async fn present<'a>(
    db: &(impl GenericClient + Sync),
    owners: &[&'a str],
) -> Result<HashSet<&'a str>, Error> {
    present_on(db, owners, GAME_CHANNEL.get().map(String::as_str)).await
}

// The AI is a continuously available seat without a browser lease.
async fn present_on<'a>(
    db: &(impl GenericClient + Sync),
    owners: &[&'a str],
    channel: Option<&str>,
) -> Result<HashSet<&'a str>, Error> {
    if owners.is_empty() {
        return Ok(HashSet::from(["AI"]));
    }
    let Some(channel) = channel else {
        return Ok(owners
            .iter()
            .copied()
            .filter(|o| registry::online(o))
            .chain(["AI"])
            .collect());
    };
    let keys: Vec<_> = owners.iter().map(|o| presence_key(channel, o)).collect();
    let rows = db
        .query(
            "SELECT ((classid::bigint << 32) | objid::bigint) FROM pg_locks
         WHERE locktype='advisory' AND mode='ShareLock' AND granted AND objsubid=1
           AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
           AND ((classid::bigint << 32) | objid::bigint)=ANY($1::bigint[])",
            &[&keys],
        )
        .await?;
    let active: HashSet<i64> = rows.iter().map(|r| r.get(0)).collect();
    Ok(owners
        .iter()
        .zip(keys)
        .filter_map(|(&owner, key)| active.contains(&key).then_some(owner))
        .chain(["AI"])
        .collect())
}

#[cfg(test)]
impl Cluster {
    /// Tests use schema-specific listeners in a shared process.
    pub(super) async fn present<'a>(&self, db: &Client, owners: &[&'a str]) -> HashSet<&'a str> {
        present_on(db, owners, Some(&self.game)).await.unwrap()
    }
}
