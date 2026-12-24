//! Authentication after the HTTP listener has bound Host, Origin and cookies.
//! Only the listener can populate access. Never read credentials from a game
//! command, apart from the local browser's long-lived anonymous seat token.
mod credentials;
mod google;
pub(in crate::native) mod heist;
pub(super) mod mail;
mod profile;
pub(in crate::native) use profile::heist_progress;
pub(super) use profile::visible_portrait;
mod seats;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(in crate::native) use tests::earned::GuestAward;
#[cfg(all(test, feature = "native-push"))]
pub(super) use tests::logout;

use super::{Reply, Request, outbound};
#[cfg(feature = "native-metrics")]
use crate::native::metrics::capture;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{ops::DerefMut, time::Duration};
use tokio_postgres::{Client, GenericClient, Row, Transaction, types::Type};
use trace7_database::auth::{Probe, Snapshot, snapshot};

/// Only a checked handshake can mint a socket identity. Claims can be
/// borrowed by dispatch, grants and routing, never replaced or serialized.
/// The transaction still needs to revalidate the session on every use.
#[derive(Clone)]
pub(super) struct Identity(Claims);

#[derive(Clone)]
pub(super) struct Claims {
    pub(super) owner: String,
    pub(super) user: Option<String>,
    pub(super) session: Option<String>,
}

impl std::ops::Deref for Identity {
    type Target = Claims;

    fn deref(&self) -> &Claims {
        &self.0
    }
}

#[cfg(test)]
impl Identity {
    pub(super) fn fixture(owner: String, user: Option<String>, session: Option<String>) -> Self {
        Self(Claims {
            owner,
            user,
            session,
        })
    }
}

const SIGN_IN: Failure = Failure(401, "Your session changed. Sign in again.");
const INTERNAL: Failure = Failure(500, "Unable to update the account. Please retry.");
const GUEST: &str = "__Host-trace7-guest";
const SESSION_SECS: u32 = 90 * 86400;

#[derive(Debug, Clone, Copy)]
struct Failure(u16, &'static str);
type Result<T> = std::result::Result<T, Failure>;

impl From<tokio_postgres::Error> for Failure {
    #[track_caller]
    fn from(_error: tokio_postgres::Error) -> Self {
        #[cfg(feature = "native-metrics")]
        capture::database_failure(&_error);
        #[cfg(not(feature = "native-metrics"))]
        crate::diagnostic::untraced(crate::diagnostic::Fault::Database);
        // PostgreSQL details may contain private data, including password hashes.
        INTERNAL
    }
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value))
}

pub(in crate::native) fn storage_id(owner: &str) -> String {
    digest(&format!("storage\0{owner}"))
}

fn secret() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| INTERNAL)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub(super) fn token(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// Network::admit only emits HTTPS origins for configured public hosts and
// plain HTTP for loopback. A public request must never use a client token.
fn public(req: &Request) -> bool {
    req.client.origin.starts_with("https://")
}

fn guest_owner(req: &Request, body: &Value) -> Option<String> {
    if public(req) {
        req.client.access.guest.clone()
    } else {
        body.get("token")?.as_str().filter(|s| token(s)).map(digest)
    }
}

async fn claimed(db: &(impl GenericClient + Sync), owner: &str) -> Result<bool> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("db.guest");
    Ok(db
        .query_typed_opt(
            "SELECT 1 FROM accounts WHERE owner=$1",
            &[(&owner, Type::TEXT)],
        )
        .await?
        .is_some())
}

fn matches_identity(body: &Value, owner: &str, username: &str) -> bool {
    body.get("user").and_then(Value::as_str) == Some(username)
        && body
            .get("accountId")
            .is_none_or(|id| id == &storage_id(owner))
}

// One round trip. The caller needs neither a password hash nor the player's
// full profile just to verify the identity before an ownership lock.
async fn signed(db: &impl GenericClient, req: &Request) -> Result<Option<(String, String)>> {
    let Some(session) = &req.client.access.session else {
        return Ok(None);
    };
    db.query_typed_opt(
        "SELECT owner,username FROM sessions JOIN accounts USING(owner)
         WHERE token=$1 AND expires>statement_timestamp()",
        &[(session, Type::TEXT)],
    )
    .await?
    .map(|row| Ok((row.try_get("owner")?, row.try_get("username")?)))
    .transpose()
}

// A failed account lookup and a stale session intentionally have the same
// public response. Keep the cause typed for private service diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HelloError {
    Origin,
    Session,
    MissingGuest,
    InvalidGuest,
    Claimed,
    Database,
}

impl HelloError {
    pub(super) fn message(self) -> &'static str {
        match self {
            Self::Origin => "Invalid account connection.",
            Self::Session | Self::Database => "Session changed. Reconnect to continue.",
            Self::MissingGuest => "Reload the game to start a guest session.",
            Self::InvalidGuest => "Invalid guest",
            Self::Claimed => "Sign in to recover this seat.",
        }
    }
}

pub(super) async fn hello(
    db: &Client,
    req: &Request,
    frame: &Value,
) -> std::result::Result<Identity, HelloError> {
    if req.headers.get("origin") != Some(&req.client.origin) {
        return Err(HelloError::Origin);
    }
    if let Some((owner, username)) = signed(db, req).await.map_err(|_| HelloError::Database)? {
        if !matches_identity(frame, &owner, &username) {
            return Err(HelloError::Session);
        }
        return Ok(Identity(Claims {
            owner,
            user: Some(username),
            session: req.client.access.session.clone(),
        }));
    }
    if !frame["user"].is_null() || frame.get("accountId").is_some() {
        return Err(HelloError::Session);
    }
    let owner = guest_owner(req, frame).ok_or(if public(req) {
        HelloError::MissingGuest
    } else {
        HelloError::InvalidGuest
    })?;
    if claimed(db, &owner)
        .await
        .map_err(|_| HelloError::Database)?
    {
        return Err(HelloError::Claimed);
    }
    Ok(Identity(Claims {
        owner,
        user: None,
        session: None,
    }))
}

/// An unavailable credential store must fail closed without claiming the
/// login has expired. Its socket can reconnect and recover any receipts.
#[derive(Debug)]
pub(super) struct Unavailable;

/// Ask the primary for the remaining lease, keeping host clock skew out of
/// WebSocket deadlines. Renewal extends the timer on its next recheck.
pub(super) async fn lifetime(
    db: &(impl GenericClient + Sync),
    identity: &Identity,
) -> std::result::Result<Option<Duration>, Unavailable> {
    let (Some(session), Some(user)) = (&identity.session, &identity.user) else {
        return Ok(None);
    };
    let row = db
        .query_typed_opt(
            "SELECT ceil(extract(epoch FROM (expires-statement_timestamp())) * 1000)::bigint
         FROM sessions JOIN accounts USING(owner)
         WHERE owner=$1 AND token=$2 AND username=$3 AND expires>statement_timestamp()",
            &[
                (&identity.owner, Type::TEXT),
                (session, Type::TEXT),
                (user, Type::TEXT),
            ],
        )
        .await
        .map_err(|_| Unavailable)?;
    let Some(row) = row else { return Ok(None) };
    let millis: i64 = row.try_get(0).map_err(|_| Unavailable)?;
    Ok(Some(Duration::from_millis(
        millis.try_into().map_err(|_| Unavailable)?,
    )))
}

/// Recheck the owner captured at hello before private reads or game writes.
pub(super) async fn valid(
    db: &(impl GenericClient + Sync),
    identity: &Identity,
) -> std::result::Result<bool, Unavailable> {
    if identity.session.is_none() {
        Ok(identity.user.is_none()
            && !claimed(db, &identity.owner)
                .await
                .map_err(|_| Unavailable)?)
    } else {
        Ok(lifetime(db, identity).await?.is_some())
    }
}

pub async fn guest_start(tx: &Transaction<'_>, network: &str) -> std::result::Result<(), String> {
    match credentials::attempt(tx, &format!("guest-start:{network}"), 60, true).await {
        Ok(true) => Ok(()),
        Ok(false) => Err("Guest game limit reached on this network. Resume an existing game, sign in, or try again in an hour.".into()),
        Err(_) => Err("Unable to start a game. Please retry.".into()),
    }
}

fn reply(status: u16, body: Value) -> Reply {
    Reply {
        status,
        changed: None,
        changes: Vec::new(),
        headers: vec![
            ("content-type".into(), "application/json".into()),
            ("cache-control".into(), "no-store".into()),
        ],
        body,
    }
}

fn session_name(req: &Request) -> &'static str {
    if public(req) {
        "__Host-netrunner"
    } else {
        "netrunner"
    }
}

// Only the raw cookies required for renewal, logout or a provider flow
// survive duplicate and syntax checks in http/account.rs.
fn raw_cookie<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    let mut values = req.headers.get("cookie")?.split(';').filter_map(|part| {
        let (key, value) = part.trim_start().split_once('=')?;
        (key == name).then_some(value)
    });
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn set_cookie(req: &Request, response: &mut Reply, name: &str, token: &str, seconds: u32) {
    let secure = if public(req) { "; Secure" } else { "" };
    response.headers.push((
        "set-cookie".into(),
        format!("{name}={token}; Path=/; SameSite=Strict; HttpOnly; Max-Age={seconds}{secure}"),
    ));
}

async fn signed_out(db: &Client, req: &Request) -> Result<Reply> {
    let mut response = reply(200, json!({"user": null}));
    providers(&mut response.body);
    if public(req) {
        response.body["registration"] = registration(req).into();
        let value = match (&req.client.access.guest, raw_cookie(req, GUEST)) {
            (Some(owner), Some(old)) if !claimed(db, owner).await? => old.to_owned(),
            _ => secret()?,
        };
        set_cookie(req, &mut response, GUEST, &value, 365 * 86400);
    }
    Ok(response)
}

struct Account {
    owner: String,
    name: String,
    email: Option<String>,
    password: Option<String>,
    recovery: String,
    google_subject: Option<String>,
    legacy_name: Option<String>,
    profile: String,
    auto_share: Option<bool>,
    version: i32,
}

impl Account {
    fn read(row: &Row) -> Result<Self> {
        Ok(Self {
            owner: row.try_get("owner")?,
            name: row.try_get("username")?,
            email: row.try_get("email")?,
            password: row.try_get("password")?,
            recovery: row.try_get("recovery")?,
            google_subject: row.try_get("google_subject")?,
            legacy_name: row.try_get("legacy_storage_name")?,
            profile: row.try_get("profile")?,
            auto_share: row.try_get("auto_share_replay")?,
            version: row.try_get("version")?,
        })
    }

    fn same_credentials(&self, prior: &Self) -> bool {
        self.owner == prior.owner
            && self.email == prior.email
            && self.password == prior.password
            && self.recovery == prior.recovery
            && self.google_subject == prior.google_subject
    }

    fn identity(&self) -> Value {
        json!({"user": self.name, "accountId": storage_id(&self.owner)})
    }

    fn present(&self) -> Result<Value> {
        let mut body = self.identity();
        providers(&mut body);
        let mut data: Value = serde_json::from_str(&self.profile).map_err(|_| INTERNAL)?;
        if !data.is_object() {
            return Err(INTERNAL);
        }
        if let Some(replay) = self.auto_share {
            data["autoShareReplay"] = json!(replay);
        }
        body["data"] = data;
        body["version"] = json!(self.version);
        body["hasPassword"] = json!(self.password.as_ref().is_some_and(|s| !s.is_empty()));
        if let Some(name) = &self.legacy_name {
            body["legacyStorageName"] = json!(name);
        }
        if let Some(email) = &self.email {
            body["email"] = json!(email);
        }
        Ok(body)
    }
}

async fn active(db: &impl GenericClient, req: &Request) -> Result<Option<(Account, bool)>> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("db.session");
    let Some(session) = &req.client.access.session else {
        return Ok(None);
    };
    db.query_typed_opt(
        "SELECT a.*, expires <= statement_timestamp() + interval '2136 hours' AS due
         FROM sessions JOIN accounts a USING(owner) WHERE token=$1 AND expires>statement_timestamp()",
        &[(session,Type::TEXT)]
    ).await?.map(|row| Ok((Account::read(&row)?, row.try_get("due")?))).transpose()
}

async fn require(db: &impl GenericClient, req: &Request, body: &Value) -> Result<Account> {
    let (account, _) = active(db, req).await?.ok_or(SIGN_IN)?;
    if !matches_identity(body, &account.owner, &account.name) {
        return Err(SIGN_IN);
    }
    Ok(account)
}

async fn lock(tx: &Transaction<'_>, owner: &str) -> Result<()> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("db.lock");
    tx.query_typed_one(
        "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account:' || $1, 0))",
        &[(&owner, Type::TEXT)],
    )
    .await?;
    Ok(())
}

// Match clusterEvents.ts. The digest keeps schema names out of identifiers.
// PostgreSQL only delivers the notification after the transaction commits.
async fn notify(tx: &Transaction<'_>, topic: &str, message: &str) -> Result<()> {
    #[cfg(feature = "native-metrics")]
    let _timing = capture::step("db.notify");
    tx.query_typed_one(
        "SELECT pg_notify('netrunner_' || $1 || '_' ||
          left(encode(sha256(convert_to(current_schema()::text,'UTF8')),'hex'),40), $2)",
        &[(&topic, Type::TEXT), (&message, Type::TEXT)],
    )
    .await?;
    Ok(())
}

// PostgreSQL dispatches committed changes to listeners. A standalone
// server has no listener, so carry the same validated hints alongside the
// response. Neither notices nor owner digests cross the HTTP boundary.
async fn game_change(tx: &Transaction<'_>, response: &mut Reply, change: Value) -> Result<()> {
    let payload = change.to_string();
    notify(tx, "game", &payload).await?;
    if let Some(change) = super::cluster::Change::from_payload(&payload) {
        response.changes.push(change);
    }
    Ok(())
}

async fn sessions_changed(tx: &Transaction<'_>, owner: &str) -> Result<()> {
    notify(tx, "account", &format!("sessions:{owner}")).await
}

fn parameter(url: &str, key: &[u8]) -> bool {
    url.split('?').nth(1).is_some_and(|query| {
        query.split('&').any(|pair| {
            let name = pair.split_once('=').map_or(pair, |(name, _)| name);
            percent_decode_str(name).eq(key.iter().copied())
        })
    })
}

async fn get(db: &mut Client, req: &Request) -> Result<Reply> {
    let refresh = parameter(&req.url, b"refresh");
    let passive = parameter(&req.url, b"passive");
    if refresh && let Some(session) = req.client.access.session.as_deref() {
        #[cfg(feature = "native-metrics")]
        let _timing = capture::step("db.refresh");
        match snapshot(db, Probe::Identity { session, passive }).await? {
            Snapshot::SignedIn { user, account_id } => {
                return Ok(reply(200, json!({"user":user,"accountId":account_id})));
            }
            Snapshot::SignedOut => return Ok(reply(200, json!({"user":null}))),
            Snapshot::Renew => {} // Recheck under the session owner's lock below.
            Snapshot::Guest { .. } => return Err(INTERNAL),
        }
    }
    let mut signed = active(db, req).await?;
    let mut renewed = false;
    if let Some((account, true)) = &signed
        && !passive
    {
        #[cfg(feature = "native-metrics")]
        let transaction = capture::step("db.transaction");
        let tx = db.transaction().await?;
        lock(&tx, &account.owner).await?;
        renewed = tx.execute(
            "UPDATE sessions SET signed_in_at=coalesce(signed_in_at,expires-interval '720 hours'),
             expires=statement_timestamp()+interval '2160 hours'
             WHERE token=$1 AND owner=$2 AND expires>clock_timestamp()
                AND expires<=statement_timestamp()+interval '2136 hours'",
            &[&req.client.access.session, &account.owner],
        ).await? == 1;
        if renewed {
            sessions_changed(&tx, &account.owner).await?;
        }
        // Another visit, logout or rename may have acquired the lock first.
        signed = active(&tx, req).await?;
        #[cfg(feature = "native-metrics")]
        let commit = transaction.child("db.commit");
        tx.commit().await?;
        #[cfg(feature = "native-metrics")]
        drop((commit, transaction));
    }
    let Some((account, _)) = signed else {
        if refresh {
            return Ok(reply(200, json!({"user":null})));
        }
        let mut response = signed_out(db, req).await?;
        if let Some(id) = google::identity(req) {
            id.present(db, &mut response.body).await?;
        }
        return Ok(response);
    };
    let mut response = reply(
        200,
        if refresh {
            account.identity()
        } else {
            account.present()?
        },
    );
    if renewed {
        response.changed = Some(account.owner);
        let name = session_name(req);
        set_cookie(
            req,
            &mut response,
            name,
            raw_cookie(req, name).ok_or(INTERNAL)?,
            SESSION_SECS,
        );
    }
    Ok(response)
}

async fn handle(
    mut lease: impl DerefMut<Target = Client>,
    req: &Request,
    body: &[u8],
) -> Result<Reply> {
    let db = &mut *lease;
    let operation = req
        .client
        .access
        .operation
        .as_deref()
        .ok_or(Failure(404, "Unknown operation."))?;
    if req.method == "GET" {
        return match operation {
            "account" => get(db, req).await,
            "google_start" | "google_callback" => google::route(lease, req, operation).await,
            _ => Err(Failure(404, "Unknown operation.")),
        };
    }
    if req.method != "POST" {
        return Err(Failure(404, "Unknown operation."));
    }
    if req.headers.get("origin") != Some(&req.client.origin) {
        return Err(Failure(403, "Use the same origin to access your account."));
    }
    if !req.headers.get("content-type").is_some_and(|s| {
        s.split(';')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("application/json"))
    }) {
        return Err(Failure(415, "Expected JSON."));
    }
    let data: Value = serde_json::from_slice(body).map_err(|_| Failure(400, "Invalid JSON."))?;
    if !data.is_object() {
        return Err(Failure(400, "Invalid JSON."));
    }
    if operation == "request-verification" {
        return mail::request(lease, req, &data).await;
    }
    if !matches!(
        operation,
        "profile" | "logout" | "logout-all" | "display-name"
    ) {
        return credentials::handle(db, req, operation, &data).await;
    }
    let rename = (operation == "display-name")
        .then(|| credentials::username(&data["username"]))
        .transpose()?;
    let (owner, username) = signed(db, req).await?.ok_or(SIGN_IN)?;
    if !matches_identity(&data, &owner, &username) {
        return Err(SIGN_IN);
    }
    if rename.is_some() {
        credentials::limit(db, &format!("rename:{owner}"), 10).await?;
    }
    #[cfg(feature = "native-metrics")]
    let transaction = capture::step("db.transaction");
    let tx = db.transaction().await?;
    lock(&tx, &owner).await?;
    let account = require(&tx, req, &data).await?;
    if account.owner != owner {
        return Err(SIGN_IN);
    }
    if operation == "profile" || rename.is_some() {
        let response = if let Some(name) = rename {
            seats::rename(&tx, account, name).await?
        } else {
            #[cfg(feature = "native-metrics")]
            let _timing = capture::step("auth.profile");
            profile::save(&tx, &account, &data, public(req)).await?
        };
        #[cfg(feature = "native-metrics")]
        let commit = transaction.child("db.commit");
        tx.commit().await?;
        #[cfg(feature = "native-metrics")]
        drop((commit, transaction));
        return Ok(response);
    }
    if operation == "logout-all" {
        tx.execute("DELETE FROM sessions WHERE owner=$1", &[&owner])
            .await?;
    } else {
        tx.execute(
            "DELETE FROM sessions WHERE token=$1",
            &[&req.client.access.session],
        )
        .await?;
    }
    sessions_changed(&tx, &owner).await?;
    #[cfg(feature = "native-metrics")]
    let commit = transaction.child("db.commit");
    tx.commit().await?;
    #[cfg(feature = "native-metrics")]
    drop((commit, transaction));
    let mut response = signed_out(db, req).await?;
    response.changed = Some(owner);
    set_cookie(req, &mut response, session_name(req), "", 0);
    if google::identity(req).is_some() {
        google::clear(&mut response);
    }
    Ok(response)
}

pub async fn http(db: impl DerefMut<Target = Client>, req: &Request, body: &[u8]) -> Reply {
    handle(db, req, body)
        .await
        .unwrap_or_else(|Failure(status, message)| reply(status, json!({"error": message})))
}

pub(in crate::native) fn profile_art(profile: &Value) -> Value {
    profile::art(profile)
}

fn registration(req: &Request) -> bool {
    #[cfg(test)]
    if let Ok(setting) = tests::REGISTRATION.try_with(|v| *v) {
        return !public(req) || setting;
    }
    !public(req) || std::env::var("PUBLIC_REGISTRATION").as_deref() == Ok("1")
}

fn providers(body: &mut Value) {
    if mail::enabled() {
        body["emailVerification"] = json!(true);
    }
    if google::enabled() {
        body["googleLogin"] = json!(true);
    }
}

pub(super) fn validate_config(public_origins: &[String]) -> std::io::Result<()> {
    google::configure(public_origins)?;
    mail::configure()
}
