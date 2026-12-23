//! Retry tokens authorize recovery of a missing receipt, never the seat.
//! Serialize by authenticated owner, independently of other game writes.
use super::{
    Identity,
    commands::{Error, Result},
    now,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;

pub(super) const MISSING: &str =
    "Could not confirm the previous request. Check the table before trying again.";

fn signature(identity: &Identity, nonce: &str) -> Hmac<Sha256> {
    let secret = identity.session.as_ref().unwrap_or(&identity.owner);
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(b"game-start\0");
    mac.update(identity.owner.as_bytes());
    mac.update(b"\0");
    mac.update(nonce.as_bytes());
    mac
}

pub(super) fn connection_id(identity: &Identity) -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| Error::internal())?;
    bytes[6] = bytes[6] & 15 | 0x40;
    bytes[8] = bytes[8] & 63 | 0x80;
    let s = format!("{:032x}", u128::from_be_bytes(bytes));
    let nonce = format!(
        "{}-{}-{}-{}-{}.{}",
        &s[..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..],
        now()
    );
    let tag = signature(identity, &nonce).finalize().into_bytes();
    Ok(format!("{nonce}.{}", URL_SAFE_NO_PAD.encode(tag)))
}

fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            14 => c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
}

pub(super) fn retry(id: &Value, identity: &Identity, start: bool) -> bool {
    let Some(id) = id.as_str() else { return false };
    let Some((nonce, tag)) = id.rsplit_once('.') else {
        return !start && uuid(id);
    };
    let Some((random, time)) = nonce.split_once('.') else {
        return false;
    };
    if !uuid(random) || time.len() != 13 || tag.len() != 43 {
        return false;
    }
    let Ok(issued) = time.parse::<u64>() else {
        return false;
    };
    let n = now();
    if start && (issued > n + 60_000 || n > issued + 12 * 3_600_000) {
        return false;
    }
    let Ok(tag) = URL_SAFE_NO_PAD.decode(tag) else {
        return false;
    };
    signature(identity, nonce).verify_slice(&tag).is_ok()
}

pub(super) async fn claim(tx: &Transaction<'_>, owner: &str, id: &str) -> Result<()> {
    let key = format!("{:x}", Sha256::digest(format!("{owner}\0{id}")));
    if tx
        .execute(
            "INSERT INTO game_start_guards(request) VALUES ($1) ON CONFLICT DO NOTHING",
            &[&key],
        )
        .await?
        != 1
    {
        return Err(MISSING.into());
    }
    Ok(())
}

pub(super) async fn previous(
    tx: &Transaction<'_>,
    identity: &Identity,
    id: &str,
    hash: &str,
) -> Result<Option<Value>> {
    let owner = &identity.owner;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || $1,0))",
        &[owner],
    )
    .await?;
    // Read in a new statement to see the commit of the previous lock owner.
    let Some(row) = tx
        .query_opt(
            "SELECT hash,result FROM receipts WHERE owner=$1 AND id=$2",
            &[owner, &id],
        )
        .await?
    else {
        return Ok(None);
    };
    if row.try_get::<_, &str>("hash")? != hash {
        return Err("Request ID already used".into());
    }
    let mut previous: Value =
        serde_json::from_str(row.try_get("result")?).map_err(|_| Error::internal())?;
    // Never replay an opaque legacy receipt across the migration boundary.
    if previous["native"] != true {
        return Err(MISSING.into());
    }
    if let Some(board) = previous["guestMatch"].as_str() {
        let row = tx
            .query_opt(
                "SELECT 1 FROM native_matches WHERE id=$1 AND owners=ARRAY[$2::text]
                 AND COALESCE((data->>'guestExpiresAt')::bigint > $3, true)
                 AND COALESCE((data->>'openExpiresAt')::bigint > $3, true)",
                &[&board, owner, &(now() as i64)],
            )
            .await?;
        if row.is_none() {
            return Err("Table unavailable".into());
        }
    } else if identity.user.is_none() {
        return Err("Table unavailable".into());
    }
    Ok(Some(previous["value"].take()))
}

pub(super) async fn save(
    tx: &Transaction<'_>,
    owner: &str,
    id: &str,
    hash: &str,
    value: &Value,
    guest: Option<&str>,
) -> Result<()> {
    let mut reply = json!({"id":id,"value":value,"native":true});
    if let Some(board) = guest {
        reply["guestMatch"] = json!(board);
    }
    let result = reply.to_string();
    tx.execute("WITH excess AS (
        SELECT 1 FROM receipts WHERE owner=$1 OFFSET 511 LIMIT 512
      ), pruned AS (
        DELETE FROM receipts WHERE EXISTS (SELECT 1 FROM excess) AND ctid = ANY(ARRAY(
          SELECT ctid FROM receipts WHERE owner=$1 ORDER BY created_at LIMIT (SELECT count(*) FROM excess)
        ))
      ) INSERT INTO receipts(owner,id,hash,result,created_at) VALUES ($1,$2,$3,$4,clock_timestamp())",
      &[&owner,&id,&hash,&result]).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_is_bound_to_identity_and_login_and_cannot_start_from_a_legacy_id() {
        let mut player = Identity {
            owner: "one".into(),
            user: None,
            session: None,
        };
        let id = json!(connection_id(&player).unwrap());
        assert!(retry(&id, &player, true));
        player.owner = "two".into();
        assert!(!retry(&id, &player, true));
        player.owner = "one".into();
        player.session = Some("login".into());
        assert!(!retry(&id, &player, true));
        let signed = json!(connection_id(&player).unwrap());
        assert!(retry(&signed, &player, true));
        player.session = Some("next".into());
        assert!(!retry(&signed, &player, false));
        let legacy = json!(&id.as_str().unwrap()[..36]);
        assert!(retry(&legacy, &player, false));
        assert!(!retry(&legacy, &player, true));
    }
}
