//! Session-bound room alerts. Validate on registration and delivery. Only
//! an explicitly enabled public server starts a network delivery worker.
#[cfg(test)]
mod tests;
mod wire;
mod worker;

use super::{Identity, Result, Room, Transaction, Update, database, hosted, now, reply};
use crate::native::account;
use crate::native::spans::Span;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde_json::{Value, json};
use std::{io, sync::OnceLock};
use tokio::task::JoinHandle;
use tokio_postgres::Client;
use wire::Device;

static KEY: OnceLock<wire::Identity> = OnceLock::new();
const INVALID: &str = "Invalid push subscription.";

pub(in crate::native) async fn start(db: &Client) -> io::Result<Option<JoinHandle<()>>> {
    let failed = || crate::diagnostic::configuration("Could not initialize room notifications.");
    let read = || db.query_opt("SELECT private_key FROM join_push_keys WHERE id", &[]);
    let stored = match read().await.map_err(|_| failed())? {
        Some(row) => row,
        None => {
            let mut secret = [0; 32];
            loop {
                getrandom::fill(&mut secret).map_err(|_| failed())?;
                if p256::SecretKey::from_slice(&secret).is_ok() {
                    break;
                }
            }
            db.execute("INSERT INTO join_push_keys (id,private_key) VALUES(true,$1) ON CONFLICT DO NOTHING",
                &[&B64.encode(secret)]).await.map_err(|_|failed())?;
            read().await.map_err(|_| failed())?.ok_or_else(failed)?
        }
    };
    let key = wire::Identity::load(stored.get(0)).ok_or_else(failed)?;
    KEY.set(key).map_err(|_| failed())?;
    if !hosted() {
        return Ok(None);
    }
    let origin = std::env::var("PUBLIC_ORIGIN").map_err(|_| failed())?;
    Ok(Some(worker::start(origin)?))
}

pub(super) async fn settings(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    p: &Value,
) -> Result<Update> {
    let session = identity
        .session
        .as_deref()
        .filter(|_| p["accountId"] == account::storage_id(&identity.owner))
        .ok_or("Your session changed. Sign in again.")?;
    if p.get("subscription").is_some_and(Value::is_null) {
        return Err("Invalid request".into());
    }
    let device = p
        .get("subscription")
        .map(|input| Device::parse(input).ok_or(INVALID))
        .transpose()?;
    let fingerprint = device.as_ref().map(Device::fingerprint);
    let key = KEY.get().ok_or("Room alerts are unavailable.")?;
    if op == "setJoinPush" {
        if p["enabled"].as_bool().ok_or(INVALID)? {
            if !hosted() {
                return Err("Room alerts require public hosting.".into());
            }
            let subscription = device.as_ref().ok_or(INVALID)?.subscription();
            let expires = match &p["subscription"]["expirationTime"] {
                Value::Null => None,
                v => Some(
                    v.as_f64()
                        .filter(|&t| t > now() as f64 && t <= 8.64e15)
                        .ok_or(INVALID)?,
                ),
            };
            let locale = p["locale"]
                .as_str()
                .filter(|s| worker::translated(s).is_some())
                .unwrap_or("en");
            // A browser can switch accounts. Transfer only an exact endpoint,
            // public key and authentication secret, under one transaction lock.
            Span::LOCK.run(tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':push-opt-in',0))",&[])).await.map_err(database)?;
            tx.execute(
                "DELETE FROM join_push_devices WHERE (fingerprint=$1 AND session<>$2)
                OR (session=$2 AND fingerprint<>$1)",
                &[&fingerprint, &session],
            )
            .await
            .map_err(database)?;
            tx.execute("INSERT INTO join_push_devices(fingerprint,session,subscription,locale,expires)
                VALUES($1,$2,$3,$4,coalesce(to_timestamp($5::float8/1000),'infinity'))
                ON CONFLICT (fingerprint) DO UPDATE SET locale=excluded.locale,expires=excluded.expires",
                &[&fingerprint,&session,&subscription,&locale,&expires]).await.map_err(database)?;
        } else {
            tx.execute("DELETE FROM join_push_devices WHERE session=$1 AND ($2::text IS NULL OR fingerprint=$2)",
                &[&session,&fingerprint]).await.map_err(database)?;
        }
    }
    let saved=tx.query_opt("SELECT coalesce(fingerprint=$2 AND expires>now(),false) FROM join_push_devices WHERE session=$1",
        &[&session,&fingerprint]).await.map_err(database)?;
    let enabled = saved.as_ref().is_some_and(|row| row.get::<_, bool>(0));
    Ok(reply(
        json!({"publicKey":key.public,"enabled":enabled,"stale":saved.is_some()&&!enabled}),
    ))
}

pub(super) async fn queue(tx: &Transaction<'_>, room: &Room, sender: &str) -> Result<()> {
    if !hosted() {
        return Ok(());
    }
    let Some(waiting) = room.seats.values().next() else {
        return Ok(());
    };
    tx.execute(
        "INSERT INTO join_push_deliveries AS q(device,room,sender)
         SELECT fingerprint,$1,$2 FROM join_push_devices d JOIN sessions s ON s.token=d.session
         WHERE s.owner=$3 AND s.expires>now() AND d.expires>now()
           AND (SELECT count(*) FROM join_push_deliveries j WHERE j.device=d.fingerprint AND j.room=$1 AND j.expires>now())<4
         FOR KEY SHARE OF d
         ON CONFLICT (device,room,sender) DO UPDATE SET id=excluded.id,due=excluded.due,attempts=0,expires=excluded.expires
         WHERE q.expires<=now()", &[&room.id,&sender,&waiting.owner]
    ).await.map_err(database)?;
    Ok(())
}
