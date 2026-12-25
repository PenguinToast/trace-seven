//! Local owners initialize empty stores once. Running replicas consume the
//! owner's migration ledger and grants without attempting privileged DDL.
use super::{Failure::Message, Setup};
use tokio_postgres::{Client, GenericClient, Transaction};

mod managed;
pub(super) use managed::initialize_owner;

mod sql;
mod summaries;

const PERMISSIONS: &str =
    "Run trace7-init as the schema owner to install the native tables and runtime grants.";

async fn exists(db: &impl GenericClient, name: &str) -> Setup<bool> {
    Ok(db
        .query_one("SELECT to_regclass($1) IS NOT NULL", &[&name])
        .await?
        .try_get(0)?)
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
const RELEASE_COLUMNS: &str = "
        ('game_releases','number','bigint',1), ('game_releases','commit_sha','text',0),
        ('game_releases','notes','jsonb',0),
        ('game_releases','first_live','timestamp with time zone',0),
        ('game_release_changes','change_id','text',1), ('game_release_changes','number','bigint',0)";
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
        ('native_archives','metadata','jsonb',0), ('native_archives','payload','bytea',0),
        ('native_archives','retained','integer[]',0), ('native_archives','reported','integer[]',0),
        ('native_archives','abandoned','boolean',0)";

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
/// a standalone schema, retaining the exclusive lease until
/// its shared lease is acquired.
pub(super) async fn local_replica(db: &mut Client) -> Setup<()> {
    pin(db).await?;
    db.batch_execute(
        "SELECT pg_advisory_lock(hashtextextended('native-bootstrap:' || current_schema(), 0))",
    )
    .await?;
    // Take the exclusive writer lease only to initialize an empty local store.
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
        verify_storage(db).await?;
        summaries::verify(db).await?;
        return summaries::complete(db).await;
    } else if public {
        return Err(Message(
            "Initialize the managed game database with trace7-init before starting the server.",
        ));
    }
    let tx = db.transaction().await?;
    if replica {
        // local_replica holds the standalone bootstrap lock. An existing
        // store needs the same additive upgrade as a single local writer.
        verify_storage(&tx).await?;
        summaries::standalone(&tx).await?;
    } else {
        install_or_verify(&tx).await?;
    }
    tx.commit().await?;
    summaries::fill(db).await
}

// An application table, view or sequence can be the only surviving part
// of a failed restore. Never fill in missing objects or replace a lost key.
async fn install_or_verify(db: &Transaction<'_>) -> Setup<()> {
    let empty: bool = db.query_one(
        "SELECT NOT EXISTS (SELECT FROM pg_class WHERE relnamespace=quote_ident(current_schema())::regnamespace
             AND relkind IN ('r','p','v','m','f','S'))",
        &[],
    ).await?.get(0);
    if empty {
        db.batch_execute(sql::BASELINE).await?;
        seed_puzzles(db).await?;
        let mut key = [0u8; 32];
        getrandom::fill(&mut key)
            .map_err(|_| Message("Cannot generate the choice signing key."))?;
        db.execute(
            "INSERT INTO choice_signing(id,secret) VALUES(true,$1)",
            &[&&key[..]],
        )
        .await?;
    }
    verify_storage(db).await?;
    summaries::standalone(db).await
}

async fn seed_puzzles(db: &Transaction<'_>) -> Setup<()> {
    db.execute(
        "INSERT INTO puzzle_catalog(id, definition)
            SELECT value->>'id', value FROM jsonb_array_elements($1::text::jsonb || $2::text::jsonb)
            WITH ORDINALITY ORDER BY (value->>'difficulty')::numeric, ordinality",
        &[
            &include_str!("../../../../puzzles/catalog.json"),
            &include_str!("../../../../puzzles/expansion.json"),
        ],
    )
    .await?;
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
    if db.query_one(
        "SELECT EXISTS(SELECT FROM unnest(ARRAY['rooms','matches','steps','decisions','puzzle_snapshots']) name
              WHERE to_regclass(name) IS NOT NULL)", &[]).await?.get::<_,bool>(0) {
        return Err(Message(managed::PRE_BASELINE));
    }
    for columns in [
        RELEASE_COLUMNS,
        RECEIPT_COLUMNS,
        NATIVE_COLUMNS,
        BOOTSTRAP_COLUMNS,
        ARCHIVE_COLUMNS,
    ] {
        if !store_exists(db, columns).await? {
            return Err(Message(
                "Restore the complete native game schema and archived match summary view.",
            ));
        }
    }
    if !exists(db, "choice_signing").await? {
        return Err(Message(
            "Restore the live choice signing key before starting the game.",
        ));
    }
    verify_native(db).await?;
    verify_archives(db).await?;
    verify_key(db).await?;
    if !db
        .query_one(sql::VERIFY_STORAGE, &[])
        .await?
        .try_get::<_, bool>(0)?
    {
        return Err(Message(
            "Restore the complete native game schema and archived match summary view.",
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
