//! Hosted limits are enforced in the same transaction as the deal or rewind.
//! Deadlines release capacity without waiting for the retention worker.
use super::{INVALID, Match, Result, SIDES, now, store::database};
use crate::native::hosted;
use crate::native::spans::Span;
use tokio_postgres::Transaction;

const FULL: &str = "You have 16 open matches. Finish or concede one to free a slot.";
const OPPONENT_FULL: &str =
    "Your opponent has 16 open matches. Ask them to finish or concede one, then try again.";
const RETAINED: &str = "A player has 2,000 unexpired matches. A slot opens when a replay expires.";

pub(super) enum Admission {
    New,
    Reopen,
}

pub(super) fn recording(revision: i32, reserve: u8) -> Result<()> {
    if hosted() && revision >= 4000 - i32::from(reserve) {
        return Err("This match has reached its recording limit. You can still concede.".into());
    }
    Ok(())
}

impl Match {
    pub(super) fn owners(&self) -> Result<Vec<&str>> {
        let mut owners: Vec<_> = SIDES
            .into_iter()
            .map(|s| self.owner(s))
            .filter(|&s| s != "AI")
            .collect();
        owners.sort_unstable();
        if owners.is_empty()
            || owners.iter().any(|s| s.is_empty())
            || owners.first() == owners.get(1)
        {
            return Err(INVALID.into());
        }
        Ok(owners)
    }

    pub(super) async fn admit(
        &self,
        tx: &Transaction<'_>,
        actor: Option<&str>,
        admission: Admission,
    ) -> Result<()> {
        if !hosted() {
            return Ok(());
        }
        let owners = self.owners()?;
        check(tx, &owners, actor.unwrap_or(owners[0]), admission).await
    }
}

async fn check(
    tx: &Transaction<'_>,
    owners: &[&str],
    actor: &str,
    admission: Admission,
) -> Result<()> {
    // Acquire all locks in owner order. Then prefer the caller's own full
    // queue error, unless either seat has run out of recording slots.
    for owner in owners {
        Span::LOCK.run(tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':match-quota'), hashtext($1))",
            &[owner],
        )).await.map_err(database)?;
    }
    let at = now() as i64;
    let mut full = None;
    for &owner in owners {
        let row = tx
            .query_one(
                "SELECT count(*), count(*) FILTER (WHERE active) FROM (
                SELECT data->>'winner' IS NULL AND (
                    data->>'level' IS DISTINCT FROM '4'
                    OR EXISTS (SELECT FROM admin_accounts WHERE owner=$1)
                ) AS active FROM native_matches
                WHERE owners @> ARRAY[$1::text]
                  AND COALESCE((data->>'guestExpiresAt')::bigint > $2, true)
                  AND CASE WHEN data->>'winner' IS NULL
                    THEN COALESCE((data->>'openExpiresAt')::bigint > $2, true)
                    ELSE COALESCE((data->>'replayExpiresAt')::bigint > $2, true)
                      AND NOT COALESCE((data->>'replayExpired')::boolean, false) END
                UNION ALL
                SELECT NOT (m.summary).finished FROM archived_matches m
                WHERE (m.c=$1 OR m.r=$1)
                  AND COALESCE((m.summary).guest_expires > $2, true)
                  AND COALESCE((m.summary).open_expires > $2, true)
                  AND (NOT (m.summary).finished OR
                      (NOT (m.summary).pruned AND COALESCE((m.summary).replay_expires > $2, true)))
                  AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)
            ) AS games",
                &[&owner, &at],
            )
            .await
            .map_err(database)?;
        if matches!(admission, Admission::New) && row.get::<_, i64>(0) >= 2000 {
            return Err(RETAINED.into());
        }
        if row.get::<_, i64>(1) >= 16 && (full.is_none() || owner == actor) {
            full = Some(if owner == actor { FULL } else { OPPONENT_FULL });
        }
    }
    full.map_or(Ok(()), |err| Err(err.into()))
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn expired_slots_and_reopens_are_counted_under_both_seat_locks() {
    crate::native::testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let players = ["left","right"];
        tx.batch_execute("INSERT INTO native_matches(id,data,owners,updated)
            SELECT 'open'||n,'{}',ARRAY['left'],1 FROM generate_series(1,16) n;
            INSERT INTO native_matches(id,data,owners,updated)
            SELECT 'done'||n,'{\"winner\":\"corp\"}',ARRAY['right'],1 FROM generate_series(1,1999) n;
            INSERT INTO native_matches(id,data,owners,updated) VALUES
                ('pruned','{\"winner\":\"corp\",\"replayExpired\":true}',ARRAY['right'],1),
                ('expired','{\"winner\":\"corp\",\"replayExpiresAt\":1}',ARRAY['right'],1),
                ('guest','{\"guestExpiresAt\":1}',ARRAY['right'],1)").await.unwrap();
        for (actor, expected) in [("right",OPPONENT_FULL), ("left",FULL)] {
            assert_eq!(check(&tx,&players,actor,Admission::New).await.unwrap_err(),expected);
        }
        // A former administrator can no longer open or concede this game.
        // It still counts toward storage, but no longer occupies an active slot.
        tx.batch_execute("UPDATE native_matches SET data='{\"level\":4}' WHERE id='open1'").await.unwrap();
        check(&tx,&players,"left",Admission::New).await.unwrap();
        tx.batch_execute("UPDATE native_matches SET data='{\"openExpiresAt\":1}' WHERE id='open1'").await.unwrap();
        check(&tx,&players,"left",Admission::New).await.unwrap();
        tx.batch_execute("UPDATE native_matches SET data='{\"winner\":\"runner\"}' WHERE id='pruned'").await.unwrap();
        assert_eq!(check(&tx,&players,"left",Admission::New).await.unwrap_err(),RETAINED);
        check(&tx,&players,"left",Admission::Reopen).await.unwrap();
    }).await;
}
