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

/// A legacy unsigned request ID cannot establish a socket relationship.
pub(super) fn predecessor<'a>(hello: &'a Value, who: &Identity) -> Option<&'a str> {
    let previous = &hello["resumeSocket"]["previous"];
    let raw = previous.as_str()?;
    (hello["socketTraces"] == true
        && raw.len() <= 128
        && raw.contains('.')
        && retry(previous, who, false))
    .then_some(raw)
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
    super::spans::Span::LOCK.run(tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || $1,0))",
        &[owner],
    ))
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
        let player = Identity::fixture("one".into(), None, None);
        let id = json!(connection_id(&player).unwrap());
        assert!(retry(&id, &player, true));
        let player = Identity::fixture("two".into(), None, None);
        assert!(!retry(&id, &player, true));
        let player = Identity::fixture("one".into(), None, Some("login".into()));
        assert!(!retry(&id, &player, true));
        let signed = json!(connection_id(&player).unwrap());
        assert!(retry(&signed, &player, true));
        let player = Identity::fixture("one".into(), None, Some("next".into()));
        assert!(!retry(&signed, &player, false));
        let legacy = json!(&id.as_str().unwrap()[..36]);
        assert!(retry(&legacy, &player, false));
        assert!(!retry(&legacy, &player, true));
    }

    // receipts:7
    #[test]
    fn a_signed_start_expires_but_can_still_identify_its_original_request() {
        let player = Identity::fixture("one".into(), Some("pilot".into()), Some("private".into()));
        let current = connection_id(&player).unwrap();
        assert!(retry(&json!(current), &player, true));
        let (uuid, rest) = current.split_once('.').unwrap();
        let issued = rest.split_once('.').unwrap().0;
        let yesterday = issued.parse::<u64>().unwrap() - 24 * 3_600_000;
        let nonce = format!("{uuid}.{yesterday}");
        let tag = signature(&player, &nonce).finalize().into_bytes();
        let old = format!("{nonce}.{}", URL_SAFE_NO_PAD.encode(tag));
        assert!(!retry(&json!(old), &player, true));
        assert!(!retry(
            &json!(old.replace(&yesterday.to_string(), issued)),
            &player,
            true
        ));
        assert!(retry(&json!(old), &player, false));
    }

    // receipts:19
    #[tokio::test]
    #[ignore = "requires checkout-local PostgreSQL"]
    async fn receipt_eviction_prunes_at_most_one_batch_and_respects_owner_boundaries() {
        crate::native::testdb::isolated(|mut db| async move {
            db.batch_execute(
                "INSERT INTO receipts(owner,id,hash,result,created_at)
                SELECT 'player', n::text, 'hash', '{}', now() - n * interval '1 second'
                FROM generate_series(1,1026) n
                UNION ALL SELECT 'other', '1', 'hash', '{}', now() - interval '30 minutes'",
            )
            .await
            .unwrap();
            for (id, count) in [("first", 1026 - 512 + 1), ("second", 512)] {
                let tx = db.transaction().await.unwrap();
                save(&tx, "player", id, "hash", &json!({"id":id}), None)
                    .await
                    .unwrap();
                tx.commit().await.unwrap();
                let retained: i32 = db
                    .query_one(
                        "SELECT count(*)::int FROM receipts WHERE owner='player'",
                        &[],
                    )
                    .await
                    .unwrap()
                    .get(0);
                assert_eq!(retained, count);
            }
            let rows = db
                .query(
                    "SELECT id FROM receipts WHERE owner='player' ORDER BY created_at DESC",
                    &[],
                )
                .await
                .unwrap();
            let expected = ["second".to_string(), "first".to_string()]
                .into_iter()
                .chain((1..=510).map(|n| n.to_string()));
            assert!(rows.iter().map(|r| r.get::<_, String>(0)).eq(expected));
            assert_eq!(
                db.query("SELECT id FROM receipts WHERE owner='other'", &[])
                    .await
                    .unwrap()
                    .len(),
                1
            );
        })
        .await;
    }
}

mod cleanup;
pub(super) use cleanup::sweep_transient;
