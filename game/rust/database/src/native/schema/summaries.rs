//! The column and trigger become visible together. Fill existing records
//! only after releasing the table lock, including on a restarted upgrade.
use super::{Client, GenericClient, Message, Setup, Transaction, sql};

pub(super) async fn standalone(tx: &Transaction<'_>) -> Setup<()> {
    if !tx
        .query_one(
            "SELECT EXISTS (SELECT FROM pg_attribute WHERE attrelid='native_matches'::regclass
             AND attname='summary' AND NOT attisdropped)",
            &[],
        )
        .await?
        .get::<_, bool>(0)
    {
        tx.batch_execute(sql::NATIVE_SUMMARY).await?;
    }
    verify(tx).await
}

pub(super) async fn verify(db: &impl GenericClient) -> Setup<()> {
    // tgtype 23 = ROW | BEFORE | INSERT | UPDATE. A column list or WHEN
    // clause could silently bypass maintenance on an older writer.
    if db
        .query_opt(
            "SELECT 1 FROM pg_attribute a JOIN pg_trigger t ON t.tgrelid=a.attrelid
             WHERE a.attrelid='native_matches'::regclass AND a.attname='summary'
               AND NOT a.attisdropped AND a.atttypid='match_summary'::regtype
               AND NOT a.atthasdef AND NOT a.attnotnull
               AND t.tgname='native_match_summary' AND t.tgenabled IN ('O','A')
               AND t.tgfoid=to_regprocedure('summarize_native_match()')
               AND t.tgtype=23 AND t.tgqual IS NULL AND t.tgattr=''::int2vector",
            &[],
        )
        .await?
        .is_none()
    {
        return Err(Message(
            "Restore the native match summary column and write trigger.",
        ));
    }
    Ok(())
}

async fn missing(db: &Client) -> Setup<bool> {
    // A populated composite can have nullable fields such as open_expires.
    Ok(db
        .query_opt(
            "SELECT 1 FROM native_matches WHERE summary IS NOT DISTINCT FROM NULL LIMIT 1",
            &[],
        )
        .await?
        .is_some())
}

pub(super) async fn complete(db: &Client) -> Setup<()> {
    if missing(db).await? {
        return Err(Message(
            "Rerun initialization to finish the native match summaries.",
        ));
    }
    Ok(())
}

pub(super) async fn fill(db: &Client) -> Setup<()> {
    // Use the same trigger as gameplay. Never wait for a player transaction
    // while holding a batch of row locks. Revisit skipped rows on the next pass.
    for pass in 0..3 {
        if !missing(db).await? {
            return Ok(());
        }
        if pass > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let mut after: Option<String> = None;
        loop {
            after = db
                .query_one(
                    "WITH batch AS (
                   SELECT id FROM native_matches WHERE ($1::text IS NULL OR id>$1)
                     AND summary IS NOT DISTINCT FROM NULL
                   ORDER BY id LIMIT 128 FOR UPDATE SKIP LOCKED
                 ), filled AS (
                   UPDATE native_matches n SET summary=NULL FROM batch b
                   WHERE n.id=b.id RETURNING n.id
                 ) SELECT max(id) FROM filled",
                    &[&after],
                )
                .await?
                .get(0);
            if after.is_none() {
                break;
            }
        }
    }
    complete(db).await
}
