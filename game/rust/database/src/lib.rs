//! Database commands use the worker's ordered queue and schema lease.
//! Each read includes the credential check in its PostgreSQL snapshot.
//! Mutations hold one transaction from authorization through the receipt.
mod archive;
pub mod auth;
mod brief;
mod catalog;
mod comments;
mod config;
mod pace;
mod puzzles;
mod write;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::collections::HashMap;
use std::time::Duration;
use tokio::{sync::Mutex, time::timeout};
use tokio_postgres::{
    Client, Config, Error, NoTls, Row, Statement,
    types::{Json, ToSql},
};

type Document = Json<Box<RawValue>>;

#[derive(Deserialize)]
struct Player {
    owner: String,
    user: Option<String>,
    session: Option<String>,
}

#[derive(Deserialize)]
struct Request {
    player: Player,
    #[serde(rename = "responseId")]
    response_id: Option<String>,
    #[serde(flatten)]
    command: Command,
}

// A successful read can travel back through the worker as one completed
// socket message. The prefix distinguishes wire bytes from IPC status
// objects without making correctness depend on JSON field order.
#[derive(Serialize)]
struct Wire<'a> {
    id: &'a str,
    value: &'a Output,
}

fn encode(reply: &Reply, id: Option<&str>) -> serde_json::Result<Vec<u8>> {
    if let (Reply::Ok { value }, Some(id)) = (reply, id) {
        let mut bytes = vec![1];
        serde_json::to_writer(&mut bytes, &Wire { id, value })?;
        Ok(bytes)
    } else {
        serde_json::to_vec(reply)
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Command {
    Archive {
        now: i64,
        rules: brief::Rules,
        view: archive::View,
    },
    RoomDefaults,
    JoinPushStatus {
        device: Option<String>,
        #[serde(rename = "publicKey")]
        public_key: String,
    },
    PuzzleStats {
        puzzles: Vec<String>,
    },
    PuzzleComments {
        puzzle: String,
        before: Option<i64>,
    },
    ChangeComment {
        receipt: write::Receipt,
        change: comments::Change,
    },
    DeletePuzzleDraft {
        receipt: write::Receipt,
        draft: Option<String>,
        revision: Option<i64>,
    },
    OpponentSteps {
        receipt: write::Receipt,
        pace: pace::Pace,
    },
    PuzzleDrafts,
    PuzzleDraft {
        draft: String,
    },
    Puzzles {
        omit: Vec<String>,
    },
    CommunityPuzzles {
        before: Option<String>,
        limit: i64,
        omit: Vec<String>,
    },
    CommunityPuzzle {
        puzzle: String,
        key: Option<String>,
        now: i64,
        omit: Vec<String>,
    },
    Invalid,
}

// Only Ok is a complete browser reply. Listings still require the engine's
// clue projection. Drafts still require migration of legacy solution lines.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum Reply {
    Ok { value: Output },
    Listing { items: Vec<catalog::Listing> },
    Draft { value: catalog::Draft },
    Committed,
    Replayed,
    Disconnected,
    Conflict,
    Missing,
    MissingTable,
    ExpiredOpen,
    ExpiredHidden,
    ExpiredReplay,
    Session,
    Invalid { reason: &'static str },
    Error,
    Unsupported,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Output {
    Matches(Vec<serde_json::Value>),
    Page(archive::Page),
    Defaults(Option<Document>),
    PushStatus {
        #[serde(rename = "publicKey")]
        public_key: String,
        enabled: bool,
        stale: bool,
    },
    Stats(std::collections::BTreeMap<String, puzzles::Stats>),
    Discussion {
        comments: Vec<puzzles::Comment>,
        more: bool,
    },
    Drafts(Vec<catalog::Draft>),
}

const INVALID: Reply = Reply::Invalid {
    reason: "Invalid request",
};
const UNAVAILABLE: Reply = Reply::Invalid {
    reason: "This puzzle is no longer available.",
};

// This additional connection defaults to read-only, opened only on first use.
// A lost connection discards its statements. Never retry a failed command.
pub struct Database {
    config: Option<Config>,
    connection: Mutex<Option<Connection>>,
}

impl Default for Database {
    fn default() -> Self {
        Self::new()
    }
}

impl Database {
    pub fn new() -> Self {
        Self {
            config: config::settings(),
            connection: Mutex::default(),
        }
    }

    pub async fn execute<F: Future<Output = bool>>(
        &self,
        request: &[u8],
        active: impl Fn() -> F,
    ) -> Vec<u8> {
        let mut response_id = None;
        let reply = match (&self.config, serde_json::from_slice::<Request>(request)) {
            (None, _) => Reply::Unsupported,
            (_, Err(_)) => INVALID,
            (Some(config), Ok(mut request)) => {
                response_id = request.response_id.take();
                self.run(config, request, active).await
            }
        };
        // No raw database or decoder errors cross the pipe. Very large
        // libraries stay on the worker without crossing its 8 MiB limit.
        match encode(&reply, response_id.as_deref()) {
            Ok(bytes) if bytes.len() <= 8 * 1024 * 1024 => bytes,
            Ok(_)
                if matches!(
                    reply,
                    Reply::Listing { .. } | Reply::Draft { .. } | Reply::Ok { .. }
                ) =>
            {
                br#"{"status":"unsupported"}"#.to_vec()
            }
            _ => br#"{"status":"error"}"#.to_vec(),
        }
    }

    async fn run<F: Future<Output = bool>>(
        &self,
        config: &Config,
        request: Request,
        active: impl Fn() -> F,
    ) -> Reply {
        let mut guard = self.connection.lock().await;
        let Some(db) = Connection::ready(&mut guard, config).await else {
            return Reply::Error;
        };
        match timeout(Duration::from_secs(16), db.execute(request, active)).await {
            Ok(Ok(reply)) => reply,
            _ => {
                *guard = None;
                Reply::Error
            }
        }
    }
}

struct Connection {
    client: Client,
    statements: HashMap<&'static str, Statement>,
}

// Equivalent to sessionPredicate in server/session.ts. Compute it once
// for the same snapshot as the query, including for malformed commands.
const VIEWER: &str = "
    WITH viewer AS (
        SELECT CASE WHEN $2::text IS NULL THEN
            $3::text IS NULL AND NOT EXISTS (SELECT FROM accounts WHERE owner=$1)
          ELSE EXISTS (SELECT FROM sessions JOIN accounts USING(owner)
                       WHERE owner=$1 AND token=$2 AND username=$3 AND expires>now())
        END AS allowed
    )";

impl Connection {
    async fn ready<'a>(slot: &'a mut Option<Self>, config: &Config) -> Option<&'a mut Self> {
        if slot.as_ref().is_none_or(|db| db.client.is_closed()) {
            *slot = timeout(Duration::from_secs(5), Self::open(config))
                .await
                .ok()?;
        }
        slot.as_mut()
    }

    async fn open(config: &Config) -> Option<Self> {
        let (client, connection) = config.connect(NoTls).await.ok()?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        // Mirror server/storage.ts. A standby may have a stale revocation
        // even though it is otherwise capable of answering these reads.
        let public = std::env::var_os("PUBLIC_ORIGIN").is_some_and(|s| !s.is_empty());
        let probe = client.query_one("
            SELECT NOT pg_is_in_recovery() AND current_setting('transaction_read_only')='off'
              AND (NOT $1 OR NOT EXISTS (
                SELECT 1 FROM pg_roles WHERE pg_has_role(session_user, oid, 'MEMBER')
                  AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolbypassrls OR rolreplication
                    OR rolname IN ('pg_execute_server_program','pg_read_server_files','pg_write_server_files',
                                   'pg_read_all_data','pg_write_all_data','pg_signal_backend'))))", &[&public]).await.ok()?;
        if !probe.try_get::<_, bool>(0).ok()? {
            return None;
        }
        client
            .batch_execute(
                "
            SET default_transaction_read_only = on;
            SET idle_in_transaction_session_timeout = '5s';
            SET statement_timeout = '15s';
            SET lock_timeout = '5s'",
            )
            .await
            .ok()?;
        Some(Self {
            client,
            statements: HashMap::new(),
        })
    }

    // Only static SQL text becomes a statement key. Each statement retains
    // the viewer row on an empty result so revocation always wins.
    async fn query(
        &mut self,
        p: &Player,
        sql: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Vec<Row>, Error> {
        let statement = match self.statements.entry(sql) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(self.client.prepare(&format!("{VIEWER} {sql}")).await?)
            }
        };
        let mut all: Vec<&(dyn ToSql + Sync)> = vec![&p.owner, &p.session, &p.user];
        all.extend_from_slice(params);
        let rows = self.client.query(&*statement, &all).await?;
        if let Some(first) = rows.first()
            && first.try_get::<_, bool>("allowed")?
        {
            Ok(rows)
        } else {
            Ok(Vec::new())
        }
    }

    async fn execute<F: Future<Output = bool>>(
        &mut self,
        request: Request,
        active: impl Fn() -> F,
    ) -> Result<Reply, Error> {
        let Request {
            player, command, ..
        } = request;
        let p = &player;
        match command {
            Command::Archive { now, rules, view } => self.archive(p, now, &rules, view).await,
            Command::RoomDefaults => {
                let rows = self
                    .query(
                        p,
                        "SELECT allowed, room_defaults FROM viewer
                    LEFT JOIN accounts ON allowed AND $2 IS NOT NULL AND owner=$1",
                        &[],
                    )
                    .await?;
                let Some(row) = rows.first() else {
                    return Ok(Reply::Session);
                };
                Ok(Reply::Ok {
                    value: Output::Defaults(row.try_get("room_defaults")?),
                })
            }
            Command::JoinPushStatus { device, public_key } => {
                // A different device or an expired subscription is stale.
                // A different login must not see even that much information.
                let rows = self
                    .query(
                        p,
                        "SELECT allowed, session IS NOT NULL AS saved,
                                coalesce(fingerprint=$4 AND expires>now(),false) AS enabled
                         FROM viewer LEFT JOIN join_push_devices ON allowed AND session=$2",
                        &[&device],
                    )
                    .await?;
                let Some(row) = rows.first() else {
                    return Ok(Reply::Session);
                };
                let enabled = row.try_get("enabled")?;
                Ok(Reply::Ok {
                    value: Output::PushStatus {
                        public_key,
                        enabled,
                        stale: row.try_get::<_, bool>("saved")? && !enabled,
                    },
                })
            }
            Command::PuzzleStats { puzzles } => self.stats(p, &puzzles).await,
            Command::PuzzleComments { puzzle, before } => self.comments(p, puzzle, before).await,
            Command::ChangeComment { receipt, change } => {
                let change = write::Change::Comment(change);
                write::transact(&mut self.client, p, receipt, change, active).await
            }
            Command::OpponentSteps { receipt, pace } => {
                write::transact(
                    &mut self.client,
                    p,
                    receipt,
                    write::Change::Pace(pace),
                    active,
                )
                .await
            }
            Command::DeletePuzzleDraft {
                receipt,
                draft,
                revision,
            } => {
                let change = write::Change::DeleteDraft { draft, revision };
                write::transact(&mut self.client, p, receipt, change, active).await
            }
            Command::PuzzleDrafts => self.drafts(p, None).await,
            Command::PuzzleDraft { draft } => self.drafts(p, Some(draft)).await,
            Command::Puzzles { omit } => self.catalog(p, &omit).await,
            Command::CommunityPuzzles {
                before,
                limit,
                omit,
            } => self.community(p, before, limit, &omit).await,
            Command::CommunityPuzzle {
                puzzle,
                key,
                now,
                omit,
            } => self.edition(p, puzzle, key, now, &omit).await,
            Command::Invalid => {
                let rows = self.query(p, "SELECT allowed FROM viewer", &[]).await?;
                Ok(if rows.is_empty() {
                    Reply::Session
                } else {
                    INVALID
                })
            }
        }
    }
}
