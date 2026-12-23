//! Local owners install missing objects once. Running replicas consume the
//! owner's migration ledger and grants without attempting privileged DDL.
use super::{Failure::Message, Setup};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::time::sleep;
use tokio_postgres::{Client, GenericClient, SimpleQueryMessage, Transaction};

#[allow(non_upper_case_globals)]
mod sql {
    include!(concat!(env!("OUT_DIR"), "/schema.rs"));
}

const NATIVE: &str = include_str!("../../native.sql");
const PERMISSIONS: &str =
    "Run database/native.sql as the schema owner and grant game access to the native tables.";

async fn exists(db: &impl GenericClient, name: &str) -> Setup<bool> {
    Ok(db
        .query_one("SELECT to_regclass($1) IS NOT NULL", &[&name])
        .await?
        .try_get(0)?)
}

async fn column(db: &impl GenericClient, table: &str, field: &str) -> Setup<bool> {
    Ok(db
        .query_opt(
            "SELECT FROM pg_attribute WHERE attrelid=to_regclass($1)
        AND attname=$2 AND NOT attisdropped",
            &[&table, &field],
        )
        .await?
        .is_some())
}

pub(super) async fn pin(db: &Client) -> Setup<()> {
    // Resolve exactly one schema, including when DATABASE_URL specifies a
    // private search_path. Never upgrade a fallback table in another schema.
    if db
        .query_opt(
            "SELECT set_config('search_path', quote_ident(current_schema()), false)
            WHERE current_schema() IS NOT NULL AND current_schema() NOT IN ('pg_catalog','information_schema')",
            &[],
        )
        .await?
        .is_none()
    {
        return Err(Message("Select an existing PostgreSQL game schema."));
    }
    Ok(())
}

// The fourth field is the primary-key position, zero for non-key columns.
// Validate the entire key. A trailing column could permit duplicate IDs.
const LEGACY_COLUMNS: &str = "
        ('rooms','id','text',1), ('rooms','data','text',0),
        ('matches','id','text',1), ('matches','c','text',0),
        ('matches','r','text',0), ('matches','data','text',0),
        ('steps','id','text',1), ('steps','rev','integer',2),
        ('steps','parent','integer',0), ('steps','frame','bytea',0),
        ('decisions','id','text',1), ('decisions','rev','integer',2),
        ('receipts','owner','text',1), ('receipts','id','text',2),
        ('receipts','hash','text',0), ('receipts','result','text',0)";
const NATIVE_COLUMNS: &str = "
        ('native_matches','id','text',1), ('native_matches','data','jsonb',0),
        ('native_matches','owners','text[]',0), ('native_matches','updated','bigint',0),
        ('native_steps','id','text',1), ('native_steps','rev','integer',2),
        ('native_steps','parent','integer',0), ('native_steps','frame','bytea',0),
        ('native_rooms','id','text',1), ('native_rooms','data','jsonb',0)";

// Only an empty database or a complete, persistent store is safe to migrate.
// CREATE IF NOT EXISTS alone would silently replace one half of a restore.
async fn store_exists(db: &Client, columns: &'static str) -> Setup<bool> {
    let shape = format!(
        "WITH required(tab, col, ty, pk) AS (VALUES {columns}),
        expected AS (SELECT *, max(pk) OVER (PARTITION BY tab) AS arity FROM required)
      SELECT count(r.oid) > 0,
        bool_and(coalesce(r.relkind='r' AND r.relpersistence='p' AND a.attnotnull
            AND c.convalidated AND NOT c.condeferrable AND cardinality(c.conkey)=arity
            AND a.atttypid=ty::regtype AND coalesce(array_position(c.conkey,a.attnum),0)=pk,false))
        FROM expected
        LEFT JOIN pg_class r ON r.oid=to_regclass(tab)
        LEFT JOIN pg_attribute a ON a.attrelid=r.oid AND a.attname=col AND NOT a.attisdropped
        LEFT JOIN pg_constraint c ON c.conrelid=r.oid AND c.contype='p'"
    );
    let row = db.query_one(&shape, &[]).await?;
    let present: bool = row.try_get(0)?;
    if present && !row.try_get::<_, bool>(1)? {
        return Err(Message(
            "Incomplete or incompatible Netrunner save tables. Restore the original schema before upgrading.",
        ));
    }
    Ok(present)
}

pub(super) async fn lease(db: &Client, replica: bool) -> Setup<()> {
    let lock = if replica {
        "pg_try_advisory_lock_shared"
    } else {
        "pg_try_advisory_lock"
    };
    let sql = format!("SELECT {lock}(hashtext('netrunner'), hashtext(current_schema()))");
    if !db.query_one(&sql, &[]).await?.try_get::<_, bool>(0)? {
        return Err(Message(if replica {
            "An exclusive Netrunner writer or migration is still active"
        } else {
            "Another Netrunner writer holds the PostgreSQL lock"
        }));
    }
    Ok(())
}

/// Loopback testing may start both processes against the same brand-new
/// standalone schema. Only its first opener installs it. Hold the writer
/// lease until the shared lease is acquired, even during that first boot.
pub(super) async fn local_replica(db: &mut Client) -> Setup<()> {
    pin(db).await?;
    db.batch_execute(
        "SELECT pg_advisory_lock(hashtextextended('native-bootstrap:' || current_schema(), 0))",
    )
    .await?;
    if exists(db, "netrunner_migrations").await? {
        return Err(Message("Local replicas require a standalone game schema."));
    }
    let installed = exists(db, "native_matches").await?;
    bootstrap(db, false, installed).await?;
    if !installed {
        lease(db, true).await?;
        db.batch_execute(
            "SELECT pg_advisory_unlock(hashtext('netrunner'), hashtext(current_schema()))",
        )
        .await?;
    }
    db.batch_execute(
        "SELECT pg_advisory_unlock(hashtextextended('native-bootstrap:' || current_schema(), 0))",
    )
    .await?;
    Ok(())
}

pub(super) async fn bootstrap(db: &mut Client, public: bool, replica: bool) -> Setup<()> {
    pin(db).await?;
    lease(db, replica).await?;
    let legacy = store_exists(db, LEGACY_COLUMNS).await?;
    let matches = store_exists(db, NATIVE_COLUMNS).await?;
    if matches && !legacy {
        return Err(Message(
            "Restore native matches, steps and choice signing together.",
        ));
    }
    if matches {
        verify_native(db).await?;
    }
    if exists(db, "choice_signing").await? {
        verify_key(db).await?;
    } else if matches || (legacy && column(db, "matches", "summary").await?) {
        return Err(Message(
            "Restore the live choice signing key before starting the game.",
        ));
    }
    if legacy {
        summaries(db).await?;
    }
    let managed = exists(db, "netrunner_migrations").await?;
    if managed {
        verify_history(db).await?;
    } else if replica && (public || !matches) {
        return Err(Message(
            "Initialize the Netrunner schema before starting the game replica.",
        ));
    } else if !replica {
        let tx = db.transaction().await?;
        let initialized = public && legacy;
        install(&tx, initialized).await?;
        tx.commit().await?;
        if !initialized {
            upgrade_summaries(db).await?;
        }
    }
    verify_storage(db).await?;
    if !matches {
        if replica || managed {
            return Err(Message(PERMISSIONS));
        }
        db.batch_execute(NATIVE).await?;
        if !store_exists(db, NATIVE_COLUMNS).await? {
            return Err(Message(PERMISSIONS));
        }
        verify_native(db).await?;
    }
    Ok(())
}

async fn verify_history(db: &Client) -> Setup<()> {
    let rows = db
        .query(
            "SELECT version,minimum_runtime,checksum FROM netrunner_migrations ORDER BY version",
            &[],
        )
        .await?;
    if rows.len() < sql::MIGRATIONS.len() {
        return Err(Message(
            "Initialize the Netrunner schema before starting the game replica.",
        ));
    }
    let mut previous = 1;
    for (i, row) in rows.iter().enumerate() {
        let version: i32 = row.try_get(0)?;
        let minimum: i32 = row.try_get(1)?;
        if version != i as i32 + 1 || minimum < previous || minimum > version {
            return Err(Message("Invalid Netrunner schema migration history."));
        }
        if let Some(&(parts, expected)) = sql::MIGRATIONS.get(i) {
            let mut hash = Sha256::new();
            for part in parts {
                hash.update(part);
            }
            if expected != minimum || row.try_get::<_, &str>(2)? != format!("{:x}", hash.finalize())
            {
                return Err(Message(
                    "Installed Netrunner migration differs from this release.",
                ));
            }
        }
        previous = minimum;
    }
    if previous as usize > sql::MIGRATIONS.len() {
        return Err(Message(
            "The installed Netrunner schema requires a newer game release.",
        ));
    }
    let user: String = db.query_one("SELECT current_user", &[]).await?.try_get(0)?;
    let ready: bool = db
        .query_one(sql::GRANTS, &[&user, &sql::tables, &sql::permissions])
        .await?
        .try_get(0)?;
    if !ready {
        return Err(Message("Netrunner runtime database grants are incomplete."));
    }
    Ok(())
}

async fn install(db: &Transaction<'_>, initialized: bool) -> Setup<()> {
    if !initialized {
        db.batch_execute(sql::originalGameSchema).await?;
    }
    if !exists(db, "receipts_recent").await? {
        db.batch_execute(sql::storageUpgradeSchema).await?;
    }
    if !column(db, "steps", "reported").await? {
        db.batch_execute(sql::reportPathSchema).await?;
    }
    if !exists(db, "puzzle_catalog").await? {
        if initialized {
            return Err(Message("Install the puzzle catalog as the database owner."));
        }
        db.batch_execute(sql::puzzleCatalogSchema).await?;
        db.execute(
            "INSERT INTO puzzle_catalog(id, definition)
            SELECT value->>'id', value FROM jsonb_array_elements($1::text::jsonb || $2::text::jsonb)
            WITH ORDINALITY ORDER BY (value->>'difficulty')::numeric, ordinality
            ON CONFLICT (id) DO NOTHING",
            &[
                &include_str!("../../../../puzzles/catalog.json"),
                &include_str!("../../../../puzzles/expansion.json"),
            ],
        )
        .await?;
    }
    if !exists(db, "player_rewards").await? {
        if initialized {
            return Err(Message("Install player rewards as the database owner."));
        }
        db.batch_execute(sql::playerRewardsSchema).await?;
        super::rewards::seed(db).await?;
    }
    if !initialized || !column(db, "accounts", "email").await? || !exists(db, "sessions").await? {
        db.batch_execute(sql::accountSchema).await?;
    }
    for (name, ddl) in [
        ("bug_reports", sql::bugReportSchema),
        ("bug_report_mail", sql::bugReportMailSchema),
        ("lobby_messages", sql::lobbyChatSchema),
        ("choice_signing", sql::standaloneSigningSchema),
        ("puzzle_drafts", sql::puzzleAuthorSchema),
        ("puzzle_comments", sql::puzzleSocialSchema),
        ("puzzle_stats", sql::puzzleStatsSchema),
        ("player_cards", sql::playerCardSchema),
        ("game_start_guards", sql::startGuardSchema),
        ("account_attempts", sql::authClusterSchema),
        ("email_verifications", sql::emailSchema),
        ("join_push_deliveries", sql::joinPushSchema),
    ] {
        if !exists(db, name).await? {
            db.batch_execute(ddl).await?;
        }
    }
    for (table, field, ddl) in [
        ("account_attempts", "pool", sql::attemptSchema),
        ("accounts", "auto_share_replay", sql::replaySharingSchema),
        ("accounts", "timing_defaults", sql::timingDefaultsSchema),
        ("accounts", "room_defaults", sql::roomDefaultsSchema),
        ("sessions", "signed_in_at", sql::sessionSignInSchema),
    ] {
        if !column(db, table, field).await? {
            db.batch_execute(ddl).await?;
        }
    }
    if !exists(db, "admin_accounts").await? || !exists(db, "admin_reports").await? {
        db.batch_execute(sql::adminSchema).await?;
    }
    Ok(())
}

async fn summaries(db: &Client) -> Setup<Option<bool>> {
    let row = db
        .query_opt(
            "SELECT attgenerated='s',
        EXISTS(SELECT FROM pg_trigger WHERE tgrelid=attrelid AND tgname='record_match_summary'
          AND tgenabled IN ('O','A')) FROM pg_attribute
        WHERE attrelid='matches'::regclass AND attname='summary' AND NOT attisdropped",
            &[],
        )
        .await?;
    let Some(row) = row else { return Ok(None) };
    let generated: bool = row.try_get(0)?;
    if !generated && !row.try_get::<_, bool>(1)? {
        return Err(Message("Match summary trigger is missing or disabled."));
    }
    Ok(Some(generated))
}

// Keep the lock-bearing statement and COMMIT in the same message. A failed
// batch never loses the preceding batches or leaves schema changes unguarded.
async fn step(db: &Client, statement: &str) -> Setup<u64> {
    let sql = format!(
        "BEGIN; SET LOCAL lock_timeout='100ms';
        SET LOCAL statement_timeout='1s'; {statement} COMMIT;"
    );
    for attempt in 1.. {
        match db.simple_query(&sql).await {
            Ok(result) => {
                let Some(SimpleQueryMessage::CommandComplete(n)) = result.iter().rev().nth(1)
                else {
                    return Err(Message("Missing match summary migration result."));
                };
                return Ok(*n);
            }
            Err(error) => {
                db.batch_execute("ROLLBACK").await?;
                if attempt >= 8 || error.code().is_none_or(|code| code.code() != "55P03") {
                    return Err(error.into());
                }
                sleep(Duration::from_millis(100)).await;
            }
        }
    }
    unreachable!()
}

async fn upgrade_summaries(db: &Client) -> Setup<()> {
    match summaries(db).await? {
        Some(true) => return Ok(()),
        None => {
            step(db, sql::matchSummarySchema).await?;
        }
        _ => {}
    }
    while step(
        db,
        "WITH pending AS (
        SELECT id FROM matches WHERE summary IS NOT DISTINCT FROM NULL
        ORDER BY id LIMIT 64 FOR NO KEY UPDATE
    ) UPDATE matches m SET summary=NULL FROM pending p WHERE m.id=p.id;",
    )
    .await?
        > 0
    {}
    Ok(())
}

async fn verify_key(db: &Client) -> Setup<()> {
    if db
        .query_opt(
            "SELECT 1 FROM choice_signing WHERE id AND octet_length(secret)=32",
            &[],
        )
        .await?
        .is_none()
    {
        return Err(Message(
            "Restore the live choice signing key before starting the game.",
        ));
    }
    Ok(())
}

async fn verify_storage(db: &Client) -> Setup<()> {
    db.batch_execute("SELECT id FROM puzzle_catalog LIMIT 0")
        .await?;
    verify_key(db).await?;
    if summaries(db).await?.is_none()
        || db
            .query_opt(
                "SELECT 1 FROM matches WHERE summary IS NOT DISTINCT FROM NULL LIMIT 1",
                &[],
            )
            .await?
            .is_some()
    {
        return Err(Message(
            "Install and backfill match summaries before starting the game.",
        ));
    }
    Ok(())
}

async fn verify_native(db: &Client) -> Setup<()> {
    let row = db
        .query_one(
            "SELECT bool_and(coalesce(has_table_privilege(to_regclass(tab), permission), false)),
             EXISTS (SELECT FROM pg_constraint k
                WHERE k.contype='f' AND k.conrelid='native_steps'::regclass
                  AND k.confrelid='native_matches'::regclass AND k.confdeltype='c' AND k.convalidated
                  AND k.conkey=ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid=k.conrelid AND attname='id')]
                  AND k.confkey=ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid=k.confrelid AND attname='id')])
           FROM unnest(ARRAY['native_matches','native_steps','native_rooms']) tab
           CROSS JOIN unnest(ARRAY['SELECT','INSERT','UPDATE','DELETE']) permission",
            &[],
        )
        .await?;
    if !row.try_get::<_, bool>(0)? {
        return Err(Message(PERMISSIONS));
    }
    if !row.try_get::<_, bool>(1)? {
        return Err(Message("Invalid native game schema. Check step ownership."));
    }
    Ok(())
}

#[cfg(all(test, unix))]
#[path = "schema_test.rs"]
mod tests;
