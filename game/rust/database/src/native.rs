//! The game session holds the PostgreSQL advisory lock until shutdown.
//! Auxiliary command connections share its lifetime, never its transaction.
use crate::config::{
    self,
    endpoint::{Endpoint, Scope},
};
use std::{env, time::Duration};
use tokio::{
    sync::mpsc,
    time::{Instant, sleep, timeout},
};
use tokio_postgres::{
    AsyncMessage, Client, Config, Error, NoTls, Notification, config::TargetSessionAttrs,
};

mod rewards;
pub use rewards::overdrive_rewards;
mod schema;

#[derive(Debug)]
enum Failure {
    Standby,
    Message(&'static str),
    Database(Error),
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self::Database(e)
    }
}

/// A socket loss or PostgreSQL startup/shutdown can interrupt a command
/// before its caller knows whether the transaction committed.
pub fn connection_lost(err: &Error) -> bool {
    err.is_closed()
        || err.code().is_some_and(|code| {
            code.code().starts_with("08") || matches!(code.code(), "57P01" | "57P02" | "57P03")
        })
}

impl Failure {
    // Server errors can quote credentials, puzzle definitions or save data.
    fn message(&self) -> String {
        match self {
            Self::Standby => "PostgreSQL is read-only".into(),
            Self::Message(text) => (*text).into(),
            Self::Database(e) => match e.code() {
                Some(code) => format!("PostgreSQL setup failed (SQLSTATE {})", code.code()),
                None => "PostgreSQL connection failed".into(),
            },
        }
    }

    fn retryable(&self) -> bool {
        match self {
            Self::Database(err) => err.code().is_none() || connection_lost(err),
            Self::Standby => true,
            Self::Message(_) => false,
        }
    }
}

type Setup<T> = Result<T, Failure>;

fn enabled(name: &str) -> bool {
    env::var_os(name).is_some_and(|value| !value.is_empty())
}

#[derive(Clone, Copy)]
enum Access {
    Primary,
    Inventory,
}

async fn primary(config: &Config, notices: Option<mpsc::Sender<Notification>>) -> Setup<Client> {
    session(config, notices, Access::Primary).await
}

async fn inventory(mut config: Config) -> Setup<Client> {
    // Preserve the selected schema and force read-only from the startup
    // packet, including when the endpoint happens to be a writable primary.
    let options = format!(
        "{} -cdefault_transaction_read_only=on",
        config.get_options().unwrap_or_default()
    );
    config
        .options(options)
        .target_session_attrs(TargetSessionAttrs::ReadOnly);
    session(&config, None, Access::Inventory).await
}

async fn session(
    config: &Config,
    notices: Option<mpsc::Sender<Notification>>,
    access: Access,
) -> Setup<Client> {
    let (db, mut connection) = config.connect(NoTls).await?;
    tokio::spawn(async move {
        let Some(tx) = notices else {
            let _ = connection.await;
            return;
        };
        // Never stall the socket driver waiting on a consumer that may
        // itself be awaiting a query. Overflow ends the listener session,
        // just like a dropped connection. No missing update is ignored.
        while let Some(Ok(message)) = std::future::poll_fn(|cx| connection.poll_message(cx)).await {
            if let AsyncMessage::Notification(notice) = message
                && tx.try_send(notice).is_err()
            {
                break;
            }
        }
    });
    let public = enabled("PUBLIC_ORIGIN");
    let row = db.query_one("
        SELECT pg_is_in_recovery(), current_setting('transaction_read_only')='on',
          NOT $1 OR NOT EXISTS (
            SELECT 1 FROM pg_roles WHERE pg_has_role(session_user, oid, 'MEMBER')
              AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolbypassrls OR rolreplication
                OR rolname IN ('pg_execute_server_program','pg_read_server_files','pg_write_server_files',
                               'pg_read_all_data','pg_write_all_data','pg_signal_backend')))",
        &[&public]).await?;
    let recovering: bool = row.try_get(0)?;
    let read_only: bool = row.try_get(1)?;
    match access {
        Access::Primary if recovering || read_only => return Err(Failure::Standby),
        Access::Inventory if !read_only => {
            return Err(Failure::Message(
                "Legacy inventory requires a read-only session.",
            ));
        }
        _ => {}
    }
    if !row.try_get::<_, bool>(2)? {
        return Err(Failure::Message(
            "Use a dedicated unprivileged PostgreSQL role for public hosting.",
        ));
    }
    if public {
        db.batch_execute("SET statement_timeout = '15s'; SET lock_timeout = '5s'")
            .await?;
    }
    Ok(db)
}

pub(super) async fn reader(config: &Config) -> Option<Client> {
    primary(config, None).await.ok()
}

fn endpoint(scope: Scope) -> Result<Endpoint, String> {
    let mut config = config::settings().ok_or("Unsupported PostgreSQL settings or TLS mode.")?;
    config.application_name("trace7-native");
    Endpoint::new(config, scope).ok_or_else(|| match scope {
        Scope::Local => {
            "Set DATABASE_URL to a local PostgreSQL socket or loopback address without TLS.".into()
        }
        Scope::Managed => {
            "Set DATABASE_URL to a local or private PostgreSQL service without TLS.".into()
        }
    })
}

async fn open(
    scope: Scope,
    wait: Duration,
    notices: Option<mpsc::Sender<Notification>>,
) -> Result<Client, String> {
    wait_for_session(Access::Primary, wait, endpoint(scope)?, |config| {
        let sender = notices.clone();
        async move { primary(&config, sender).await }
    })
    .await
}

// DNS, authentication and the session checks share a deadline.
// Each retry opens a fresh session against the same pinned endpoint.
async fn wait_for_session<F: Future<Output = Setup<Client>>>(
    access: Access,
    wait: Duration,
    mut endpoint: Endpoint,
    mut connect: impl FnMut(Config) -> F,
) -> Result<Client, String> {
    let deadline = Instant::now() + wait;
    let mut backoff = Duration::from_millis(250);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(match access {
                Access::Primary => "Timed out waiting for writable PostgreSQL",
                Access::Inventory => "Timed out opening a read-only PostgreSQL session",
            }
            .into());
        }
        let attempt = async {
            let Some(config) = endpoint.resolve().await.map_err(Failure::Message)? else {
                return Ok(None);
            };
            connect(config.clone()).await.map(Some)
        };
        match timeout(remaining.min(Duration::from_secs(3)), attempt).await {
            Ok(Ok(Some(db))) => return Ok(db),
            Ok(Err(e)) if !e.retryable() => return Err(e.message()),
            _ => {}
        }
        sleep(backoff.min(deadline.saturating_duration_since(Instant::now()))).await;
        backoff = (backoff * 2).min(Duration::from_secs(3));
    }
}

/// Open an independent command session after the game has its schema lease.
pub async fn connect() -> Result<Client, String> {
    auxiliary(Scope::runtime(enabled("PUBLIC_ORIGIN")), None).await
}

/// Read legacy games before schema initialization, including on a standby.
/// Acquire no service lease and require a read-only database session.
pub async fn legacy_inventory() -> Result<Client, String> {
    let scope = Scope::runtime(enabled("PUBLIC_ORIGIN"));
    let client = wait_for_session(
        Access::Inventory,
        Duration::from_secs(5),
        endpoint(scope)?,
        inventory,
    )
    .await?;
    pin(client).await
}

/// A LISTEN session shares command connections' primary, role and schema
/// checks. Its lifetime is coupled to the receiver of asynchronous messages.
pub async fn listener() -> Result<(Client, mpsc::Receiver<Notification>), String> {
    let (tx, rx) = mpsc::channel(1024);
    let client = auxiliary(Scope::runtime(enabled("PUBLIC_ORIGIN")), Some(tx)).await?;
    Ok((client, rx))
}

async fn auxiliary(
    scope: Scope,
    notices: Option<mpsc::Sender<Notification>>,
) -> Result<Client, String> {
    let client = open(scope, Duration::from_secs(5), notices).await?;
    pin(client).await
}

async fn pin(client: Client) -> Result<Client, String> {
    schema::pin(&client)
        .await
        .map_err(|error| error.message())?;
    Ok(client)
}

/// Reserve an existing database for offline inspection. Acquire exactly
/// the writer lock used by startup, without migrating any tables.
pub async fn offline() -> Result<Client, String> {
    let client = auxiliary(Scope::Local, None).await?;
    schema::lease(&client, false)
        .await
        .map_err(|e| e.message())?;
    Ok(client)
}

/// Install or upgrade the managed schema with an owner connection that is
/// never exposed to the serving process. Runtime startup only verifies it.
pub async fn initialize_owner() -> Result<(), String> {
    if enabled("DB") || enabled("GAME_WRITER_SOCKET") || enabled("PUBLIC_ORIGIN") {
        return Err("Run trace7-init separately with DATABASE_URL and GAME_RUNTIME_ROLE.".into());
    }
    let role = env::var("GAME_RUNTIME_ROLE")
        .ok()
        .filter(|role| !role.is_empty())
        .ok_or("Set GAME_RUNTIME_ROLE to an existing runtime login.")?;
    let client = open(Scope::Managed, Duration::from_secs(90), None).await?;
    schema::initialize_owner(client, &role)
        .await
        .map_err(|error| error.message())
}

/// Prepare an independent standalone schema or validate the installed
/// migration ledger and grants for a replica. Keep this client alive.
pub async fn initialize() -> Result<Client, String> {
    if enabled("DB") || enabled("GAME_WRITER_SOCKET") {
        return Err("Unset DB and GAME_WRITER_SOCKET and use DATABASE_URL".into());
    }
    let replica = env::var("GAME_MULTI_ACTIVE").as_deref() == Ok("1");
    let public = enabled("PUBLIC_ORIGIN");
    let mut client = open(Scope::runtime(public), Duration::from_secs(90), None).await?;
    if replica && !public {
        schema::local_replica(&mut client).await
    } else {
        schema::bootstrap(&mut client, public, replica).await
    }
    .map_err(|error| error.message())?;
    Ok(client)
}

/// A lost lease ends the process. Never reacquire it behind stale game state.
pub async fn closed(client: &Client) {
    while !client.is_closed() {
        sleep(Duration::from_millis(100)).await;
    }
}

/// Install the standalone schema for an isolated integration fixture.
/// This entry point accepts only a private test schema on a local socket.
#[doc(hidden)]
pub async fn initialize_test(client: &mut Client) -> Result<(), String> {
    let safe = client
        .query_one(
            "SELECT inet_server_addr() IS NULL AND current_database()='netrunner'
            AND session_user='nr_game' AND current_setting('port')='55431'
            AND current_schema() ~ '^nr_test_[0-9a-f]{32}$'",
            &[],
        )
        .await
        .and_then(|row| row.try_get::<_, bool>(0))
        .unwrap_or(false);
    if !safe {
        return Err("Expected an isolated PostgreSQL test schema.".into());
    }
    schema::bootstrap(client, false, false)
        .await
        .map_err(|e| e.message())
}
