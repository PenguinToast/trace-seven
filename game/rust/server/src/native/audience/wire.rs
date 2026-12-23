//! Notifications carry a checked membership change, never a display name,
//! viewing grant, room invitation or board. Only the originating process
//! can check a subscription, so authenticate this feed before counting it.
use super::{Event, Notice, apply};
use crate::native::{KEY, State};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use tokio_postgres::{Client, Error, GenericClient, Notification};

// PostgreSQL supplies the sender PID. Binding that PID to the tag prevents
// another listener replaying a valid message as one of its own leases.
fn signature(channel: &str, node: i32, body: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::new_from_slice(KEY.get().expect("choice signing key")).unwrap();
    mac.update(b"audience\0");
    mac.update(channel.as_bytes());
    mac.update(&node.to_be_bytes());
    mac.update(b"\0");
    mac.update(body.as_bytes());
    mac
}

fn encode(channel: &str, node: i32, n: &Notice) -> String {
    let body = serde_json::to_string(n).expect("viewer announcement");
    let mac = URL_SAFE_NO_PAD.encode(signature(channel, node, &body).finalize().into_bytes());
    format!("{mac}.{body}")
}

fn decode(channel: &str, node: i32, s: &str) -> Option<Notice> {
    let (mac, body) = s.split_once('.')?;
    signature(channel, node, body)
        .verify_slice(&URL_SAFE_NO_PAD.decode(mac).ok()?)
        .ok()?;
    serde_json::from_str(body).ok()
}

pub(in crate::native) async fn announce(
    db: &(impl GenericClient + Sync),
    channel: &str,
    node: i32,
    changes: &[Notice],
) -> Result<(), Error> {
    if changes.is_empty() {
        return Ok(());
    }
    let wire: Vec<_> = changes.iter().map(|n| encode(channel, node, n)).collect();
    db.execute(
        "SELECT pg_notify($1,payload) FROM unnest($2::text[]) AS payload",
        &[&channel, &wire],
    )
    .await?;
    Ok(())
}

pub(in crate::native) async fn receive(
    db: &Client,
    state: &State,
    notice: &Notification,
    self_pid: i32,
) -> Result<(), Error> {
    let channel = notice.channel();
    let node = notice.process_id();
    if notice.payload() == "?" {
        if node != self_pid {
            let tabs = state.audience.tabs.lock().await;
            let changes: Vec<_> = tabs
                .keys()
                .map(|(table, owner)| Notice {
                    table: table.clone(),
                    owner: owner.clone(),
                    joined: true,
                    side: None,
                    at: super::now(),
                    sync: true,
                })
                .collect();
            announce(db, channel, self_pid, &changes).await?;
        }
        return Ok(());
    }
    if let Some(change) = decode(channel, node, notice.payload()) {
        // Account names are resolved locally. A replayed notification must
        // never be able to introduce client-controlled text into the feed.
        let Some(account) = db
            .query_opt(
                "SELECT username FROM accounts WHERE owner=$1",
                &[&change.owner],
            )
            .await?
        else {
            return Ok(());
        };
        apply(
            state,
            node,
            Event {
                change,
                name: account.get(0),
            },
        );
    }
    Ok(())
}
