//! Local owners install missing objects once. Running replicas consume the
//! owner's migration ledger and grants without attempting privileged DDL.
use super::{Failure::Message, Setup};
use std::time::Duration;
use tokio::time::sleep;
use tokio_postgres::{Client, GenericClient, SimpleQueryMessage, Transaction};

mod managed;
pub(super) use managed::initialize_owner;

mod sql;

const PERMISSIONS: &str =
    "Run trace7-init as the schema owner to install the native tables and runtime grants.";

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
            WHERE current_schema() IS NOT NULL AND current_schema() !~ '^pg_'
              AND current_schema() <> 'information_schema'",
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
        ('decisions','id','text',1), ('decisions','rev','integer',2)";
const RECEIPT_COLUMNS: &str = "
        ('receipts','owner','text',1), ('receipts','id','text',2),
        ('receipts','hash','text',0), ('receipts','result','text',0)";
const NATIVE_COLUMNS: &str = "
        ('native_matches','id','text',1), ('native_matches','data','jsonb',0),
        ('native_matches','owners','text[]',0), ('native_matches','updated','bigint',0),
        ('native_steps','id','text',1), ('native_steps','rev','integer',2),
        ('native_steps','parent','integer',0), ('native_steps','frame','bytea',0),
        ('native_rooms','id','text',1), ('native_rooms','data','jsonb',0)";
const BOOTSTRAP_COLUMNS: &str = "('native_bootstrap','task','text',1)";
const ARCHIVE_COLUMNS: &str = "
        ('native_archives','kind','text',1), ('native_archives','id','text',2),
        ('native_archives','metadata','jsonb',0), ('native_archives','payload','bytea',0)";

const RETIRED_COLUMNS: &str = "
        ('native_archives','kind','text',1), ('native_archives','id','text',2),
        ('native_archives','retained','integer[]',0), ('native_archives','reported','integer[]',0),
        ('native_archives','abandoned','boolean',0)";

#[derive(PartialEq, Eq)]
enum NativeStore {
    Absent,
    TablesOnly,
    WithBootstrap,
    WithArchives,
    Ready,
}

// Only an empty database or a complete, persistent store is safe to migrate.
// CREATE IF NOT EXISTS alone would silently replace one half of a restore.
async fn store_exists(db: &impl GenericClient, columns: &'static str) -> Setup<bool> {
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

/// Local replicas can start concurrently. Only the first process installs
/// or upgrades a standalone schema, retaining the exclusive lease until
/// its shared lease is acquired.
pub(super) async fn local_replica(db: &mut Client) -> Setup<()> {
    pin(db).await?;
    db.batch_execute(
        "SELECT pg_advisory_lock(hashtextextended('native-bootstrap:' || current_schema(), 0))",
    )
    .await?;
    // Standalone stores through v28 need an exclusive lease to retire the
    // old tables. Managed stores always require trace7-init for schema changes.
    let installed =
        exists(db, "netrunner_migrations").await? || exists(db, "archived_matches").await?;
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
    let managed = exists(db, "netrunner_migrations").await?;
    if managed {
        managed::verify_runtime(db).await?;
    } else if public {
        return Err(Message(
            "Initialize the managed game database with trace7-init before starting the server.",
        ));
    }
    let native = inspect(db, managed).await?;
    if native != NativeStore::Ready {
        if managed || replica {
            return Err(Message(PERMISSIONS));
        }
        // bootstrap holds the exclusive session lease across the batched
        // upgrade. Never run GAME against a retired standalone schema.
        prepare_standalone(db, native).await?;
        let tx = db.transaction().await?;
        authorize_retirement(&tx).await?;
        tx.batch_execute(sql::RETIRE_RECORDINGS).await?;
        if inspect(&tx, true).await? != NativeStore::Ready {
            return Err(Message(PERMISSIONS));
        }
        verify_storage(&tx).await?;
        tx.commit().await?;
        return Ok(());
    }
    verify_storage(db).await
}

async fn prepare_standalone(db: &mut Client, native: NativeStore) -> Setup<()> {
    // The pre-retirement archive layout already has every shared table.
    // Never let a partial restore pass as a fresh v28 installation.
    if native == NativeStore::WithArchives {
        return verify_legacy(db).await;
    }
    let tx = db.transaction().await?;
    install(&tx).await?;
    tx.commit().await?;
    upgrade_summaries(db, None).await?;
    verify_legacy(db).await?;
    let tx = db.transaction().await?;
    if native == NativeStore::Absent {
        tx.batch_execute(sql::NATIVE).await?;
    }
    if matches!(native, NativeStore::Absent | NativeStore::TablesOnly) {
        tx.batch_execute(sql::NATIVE_BOOTSTRAP).await?;
    }
    tx.batch_execute(sql::NATIVE_ARCHIVES).await?;
    if inspect(&tx, true).await? != NativeStore::WithArchives {
        return Err(Message(PERMISSIONS));
    }
    tx.commit().await?;
    Ok(())
}

// Reject an incomplete restore before running *any* DDL or generating a key.
// A ledger predating version 24 can legitimately predate the signing table.
async fn inspect(db: &impl GenericClient, requires_key: bool) -> Setup<NativeStore> {
    let legacy = store_exists(db, LEGACY_COLUMNS).await?;
    let receipts = store_exists(db, RECEIPT_COLUMNS).await?;
    let matches = store_exists(db, NATIVE_COLUMNS).await?;
    let tasks = store_exists(db, BOOTSTRAP_COLUMNS).await?;
    let archives = store_exists(db, ARCHIVE_COLUMNS).await?;
    if archives && !tasks {
        return Err(Message("Restore the missing native bootstrap tasks."));
    }
    if tasks && !matches {
        return Err(Message(
            "Restore native games and bootstrap tasks together.",
        ));
    }
    let retired = exists(db, "archived_matches").await?;
    if (retired && !archives)
        || (archives && !retired && column(db, "native_archives", "retained").await?)
    {
        return Err(Message(
            "Restore the missing native archives and match summary view.",
        ));
    }
    if retired
        && (legacy || exists(db, "puzzle_snapshots").await?)
        && !(legacy && managed::online_transition(db).await?)
    {
        return Err(Message(
            "Restore the original schema. Both retired and live recording stores are present.",
        ));
    }
    if retired {
        store_exists(db, RETIRED_COLUMNS).await?;
    }
    if receipts != (retired || legacy) || ((matches || requires_key) && !receipts) {
        return Err(Message(
            "Restore native matches, steps and choice signing together.",
        ));
    }
    if matches {
        verify_native(db).await?;
    }
    if archives {
        verify_archives(db).await?;
    }
    if exists(db, "choice_signing").await? {
        verify_key(db).await?;
    } else if requires_key || matches || (legacy && column(db, "matches", "summary").await?) {
        return Err(Message(
            "Restore the live choice signing key before starting the game.",
        ));
    }
    if legacy {
        summaries(db).await?;
    }
    Ok(if retired {
        NativeStore::Ready
    } else if archives {
        NativeStore::WithArchives
    } else if tasks {
        NativeStore::WithBootstrap
    } else if matches {
        NativeStore::TablesOnly
    } else {
        NativeStore::Absent
    })
}

async fn install(db: &Transaction<'_>) -> Setup<()> {
    db.batch_execute(sql::GAME).await?;
    if !exists(db, "receipts_recent").await? {
        db.batch_execute(sql::STORAGE_UPGRADE).await?;
    }
    if !column(db, "steps", "reported").await? {
        db.batch_execute(sql::REPORT_PATH).await?;
    }
    if !exists(db, "puzzle_catalog").await? {
        db.batch_execute(sql::PUZZLE_CATALOG).await?;
        seed_puzzles(db).await?;
    }
    if !exists(db, "player_rewards").await? {
        db.batch_execute(sql::PLAYER_REWARDS).await?;
        super::rewards::seed(db).await?;
    }
    db.batch_execute(sql::ACCOUNT).await?;
    if !exists(db, "game_releases").await? {
        db.batch_execute(sql::RELEASE).await?;
    }
    if !column(db, "game_releases", "notes_id").await? {
        db.batch_execute(sql::RELEASE_HISTORY).await?;
    }
    if !exists(db, "game_release_changes").await? {
        db.batch_execute(sql::RELEASE_CHANGES).await?;
    }
    for (name, ddl) in [
        ("bug_reports", sql::BUG_REPORT),
        ("bug_report_mail", sql::BUG_REPORT_MAIL),
        ("lobby_messages", sql::LOBBY_CHAT),
        ("choice_signing", sql::STANDALONE_SIGNING),
        ("puzzle_drafts", sql::PUZZLE_AUTHOR),
        ("puzzle_comments", sql::PUZZLE_SOCIAL),
        ("puzzle_stats", sql::PUZZLE_STATS),
        ("player_cards", sql::PLAYER_CARD),
        ("game_start_guards", sql::START_GUARD),
        ("account_attempts", sql::AUTH_CLUSTER),
        ("email_verifications", sql::EMAIL),
        ("join_push_deliveries", sql::JOIN_PUSH),
    ] {
        if !exists(db, name).await? {
            db.batch_execute(ddl).await?;
        }
    }
    for (table, field, ddl) in [
        ("account_attempts", "pool", sql::ATTEMPT),
        ("accounts", "auto_share_replay", sql::REPLAY_SHARING),
        ("accounts", "timing_defaults", sql::TIMING_DEFAULTS),
        ("accounts", "room_defaults", sql::ROOM_DEFAULTS),
        ("sessions", "signed_in_at", sql::SESSION_SIGN_IN),
    ] {
        if !column(db, table, field).await? {
            db.batch_execute(ddl).await?;
        }
    }
    if !exists(db, "admin_accounts").await? || !exists(db, "admin_reports").await? {
        db.batch_execute(sql::ADMIN).await?;
    }
    Ok(())
}

async fn seed_puzzles(db: &Transaction<'_>) -> Setup<()> {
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
    Ok(())
}

async fn summaries(db: &impl GenericClient) -> Setup<Option<bool>> {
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

async fn upgrade_summaries(db: &Client, quoted_role: Option<&str>) -> Setup<()> {
    match summaries(db).await? {
        Some(true) => return Ok(()),
        None => {
            // Old writers need EXECUTE in the same transaction that publishes the trigger.
            if let Some(role) = quoted_role {
                let statement = format!(
                    "{} GRANT EXECUTE ON FUNCTION
                    match_summary_for(text,text,text,text), record_match_summary() TO {role}; {}",
                    sql::MATCH_SUMMARY_FUNCTIONS,
                    sql::INSTALL_MATCH_SUMMARY
                );
                step(db, &statement).await?;
            } else {
                step(db, sql::MATCH_SUMMARY).await?;
            }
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

async fn verify_key(db: &impl GenericClient) -> Setup<()> {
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

async fn verify_storage(db: &impl GenericClient) -> Setup<()> {
    verify_key(db).await?;
    if !db
        .query_one(sql::RETIRED_STORE, &[])
        .await?
        .try_get::<_, bool>(0)?
    {
        return Err(Message(
            "Restore the complete native game schema and archived match summary view.",
        ));
    }
    Ok(())
}

async fn verify_legacy(db: &impl GenericClient) -> Setup<()> {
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

async fn verify_native(db: &impl GenericClient) -> Setup<()> {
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

// An archive must survive deletion of its source. Check the validated
// discriminator expression rather than trusting a constraint's name.
async fn verify_archives(db: &impl GenericClient) -> Setup<()> {
    let row = db
        .query_one(
            "SELECT NOT bool_or(contype='f') AND bool_or(
               contype='c' AND convalidated AND pg_get_expr(conbin,conrelid)
                 = $$(kind = ANY (ARRAY['match'::text, 'room'::text]))$$)
             FROM pg_constraint WHERE conrelid='native_archives'::regclass",
            &[],
        )
        .await?;
    if !row.try_get::<_, bool>(0)? {
        return Err(Message("Invalid native archive constraints."));
    }
    Ok(())
}

#[cfg(all(test, unix))]
#[path = "schema_test.rs"]
mod tests;

// A populated database never advances through this boundary on an ordinary
// restart. The operator supplies the independent fingerprint bracketed by
// successful v28 source verification and a restored-backup rehearsal.
pub(super) async fn authorize_retirement(tx: &Transaction<'_>) -> Setup<()> {
    let expected = std::env::var("GAME_VERIFIED_RECORDINGS").ok();
    verify_retirement(tx, expected.as_deref()).await
}

async fn verify_retirement(tx: &Transaction<'_>, expected: Option<&str>) -> Setup<()> {
    const REFUSE: &str =
        "Verify the archive conversion and recovery drill before retiring original storage.";
    // With every writer fenced, freeze both the evidence and the native
    // checkpoint references until the retirement and ledger stamp commit.
    tx.batch_execute("SET LOCAL row_security = off;
          LOCK TABLE matches, steps, decisions, rooms, puzzle_snapshots, native_archives IN ACCESS EXCLUSIVE MODE;
          LOCK TABLE native_matches, native_steps, native_rooms, native_bootstrap, choice_signing IN SHARE MODE").await?;
    if !tx
        .query_one(include_str!("../../sql/retirement_source.sql"), &[])
        .await?
        .try_get::<_, bool>(0)?
    {
        return Err(Message(
            "Unrecognized recording storage. Preserve every source field and verify the original schema before retirement.",
        ));
    }
    let empty: bool = tx
        .query_one(
            "SELECT NOT EXISTS (SELECT FROM matches)
        AND NOT EXISTS (SELECT FROM rooms) AND NOT EXISTS (SELECT FROM steps)
        AND NOT EXISTS (SELECT FROM decisions) AND NOT EXISTS (SELECT FROM puzzle_snapshots)
        AND NOT EXISTS (SELECT FROM native_archives)",
            &[],
        )
        .await?
        .get(0);
    if empty {
        return Ok(());
    }
    let expected = expected.ok_or(Message(REFUSE))?;
    if expected.len() != 64 || !expected.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Message(REFUSE));
    }
    let ready: bool = tx
        .query_one(include_str!("../../sql/retirement_ready.sql"), &[])
        .await?
        .try_get(0)?;
    if !ready {
        return Err(Message(REFUSE));
    }
    let actual: String = tx
        .query_one(include_str!("../../sql/recording_evidence.sql"), &[])
        .await?
        .get(0);
    if actual != expected {
        return Err(Message(REFUSE));
    }
    Ok(())
}
