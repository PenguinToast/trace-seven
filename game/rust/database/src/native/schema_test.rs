//! Requires this checkout's PostgreSQL socket. No URL, credentials or schema
//! are inherited, and all application queries use the new schema exclusively.
#[path = "schema_test/initialize.rs"]
mod initialize;

use super::{Setup, bootstrap, sql};
use crate::native::{Access, primary, wait_for_session};
use std::path::Path;
use tokio_postgres::Config;

async fn exercise(config: Config) -> Setup<()> {
    let mut session = primary(&config, None).await?;
    bootstrap(&mut session, false, false).await?;
    let mut peer = primary(&config, None).await?;
    assert!(bootstrap(&mut peer, false, false).await.is_err());
    assert!(bootstrap(&mut peer, true, true).await.is_err());

    let key: Vec<u8> = session
        .query_one("SELECT secret FROM choice_signing", &[])
        .await?
        .try_get(0)?;
    let catalog: i64 = session
        .query_one("SELECT count(*) FROM puzzle_catalog", &[])
        .await?
        .try_get(0)?;
    assert!(catalog > 0);
    session
        .batch_execute(
            "
        INSERT INTO native_archives(kind,id,metadata,payload) VALUES
          ('match','old',jsonb_build_object('c','AI','r','player','data','{\"at\":8}'::text),'saved');
        INSERT INTO native_matches VALUES ('new', '{}', ARRAY['player'], 99);
        INSERT INTO native_steps VALUES ('new',0,-1,'record');
        DELETE FROM native_matches WHERE id='new';
    ",
        )
        .await?;
    assert!(
        session
            .query_opt("SELECT 1 FROM native_steps", &[])
            .await?
            .is_none()
    );
    session
        .batch_execute("SELECT pg_advisory_unlock_all()")
        .await?;
    bootstrap(&mut peer, false, false).await?;
    let restored: Vec<u8> = peer
        .query_one("SELECT secret FROM choice_signing", &[])
        .await?
        .try_get(0)?;
    assert_eq!(key, restored);
    assert_eq!(
        peer.query_one(
            "SELECT (summary).activity FROM archived_matches WHERE id='old'",
            &[]
        )
        .await?
        .try_get::<_, i64>(0)?,
        8
    );
    assert_eq!(
        peer.query_one("SELECT count(*) FROM puzzle_catalog", &[])
            .await?
            .try_get::<_, i64>(0)?,
        catalog
    );

    for name in ["matches", "steps", "decisions", "puzzle_snapshots", "rooms"] {
        assert!(!super::exists(&peer, name).await?);
    }
    peer.batch_execute(
        "SELECT pg_advisory_unlock_all();
         ALTER VIEW archived_matches RENAME TO missing_archive",
    )
    .await?;
    assert!(bootstrap(&mut session, false, false).await.is_err());
    session
        .batch_execute(
            "SELECT pg_advisory_unlock_all();
        ALTER VIEW missing_archive RENAME TO archived_matches;
        DELETE FROM choice_signing",
        )
        .await?;
    assert!(bootstrap(&mut peer, false, false).await.is_err());
    assert!(
        peer.query_opt("SELECT 1 FROM choice_signing", &[])
            .await?
            .is_none()
    );
    // A restored ledger can already have all native tables and grants.
    // Both the native writer floor and a dedicated login are required.
    peer.batch_execute(
        "SELECT pg_advisory_unlock_all();
        CREATE TABLE netrunner_migrations(version integer PRIMARY KEY,
          minimum_runtime integer NOT NULL, checksum text NOT NULL)",
    )
    .await?;
    peer.execute("INSERT INTO choice_signing VALUES(true,$1)", &[&key])
        .await?;
    // The standalone installer has already applied these schemas except
    // for the old hosted asset bundle store. Recreate only that table.
    peer.batch_execute(sql::LEGACY_BUNDLE).await?;
    for (i, migration) in sql::MIGRATIONS.iter().enumerate() {
        if (25..=28).contains(&i) {
            assert!(matches!(
                bootstrap(&mut session, true, true).await,
                Err(super::Message(msg)) if msg.contains("trace7-init")
            ));
            session
                .batch_execute("SELECT pg_advisory_unlock_all()")
                .await?;
        }
        let ddl = migration.parts.concat();
        peer.execute(
            "INSERT INTO netrunner_migrations
            VALUES ($1, $2, encode(sha256(convert_to($3, 'UTF8')), 'hex'))",
            &[&(i as i32 + 1), &migration.minimum, &ddl],
        )
        .await?;
    }
    assert!(super::managed::granted(&session, "nr_game").await?);
    // A complete schema is insufficient if the serving credentials
    // also own it. The owner and runtime must be separate logins.
    assert!(matches!(
        bootstrap(&mut session, true, true).await,
        Err(super::Message(
            "Use a dedicated runtime login without administrative, ownership or CREATE privileges."
        ))
    ));
    peer.batch_execute(
        "SELECT pg_advisory_unlock_all();
        UPDATE netrunner_migrations SET checksum='invalid' WHERE version=1",
    )
    .await?;
    assert!(matches!(
        bootstrap(&mut peer, true, true).await,
        Err(super::Message(
            "Installed Netrunner migration differs from this release."
        ))
    ));
    Ok(())
}

async fn legacy(config: Config) -> Setup<()> {
    let mut db = primary(&config, None).await?;
    db.batch_execute(sql::GAME).await?;
    db.batch_execute(
        r#"
        INSERT INTO matches (id,c,r,data)
          SELECT 'old-' || i,'AI','player','{ "at":8, "unknown":[true, 1.5] }'
          FROM generate_series(1,130) i;
        INSERT INTO steps (id,rev,parent,side,key,frame)
          SELECT id,0,-1,'corp','original',decode('00ff0a01','hex') FROM matches;
        INSERT INTO receipts(owner,id,hash,result) VALUES('player','prior','opaque','"ok"');
        ALTER TABLE steps RENAME TO missing_steps;"#,
    )
    .await?;
    assert!(bootstrap(&mut db, false, false).await.is_err());
    assert!(!super::exists(&db, "steps").await?);
    assert!(!super::exists(&db, "choice_signing").await?);
    assert!(!super::column(&db, "matches", "summary").await?);
    db.batch_execute("SELECT pg_advisory_unlock_all(); ALTER TABLE missing_steps RENAME TO steps;")
        .await?;
    // No conversion proof exists for this source. Preserve every row and
    // refuse to retire it even on the standalone automatic upgrade path.
    assert!(matches!(bootstrap(&mut db, false, false).await,
        Err(super::Message(m)) if m.contains("Verify the archive")));
    assert!(!super::exists(&db, "archived_matches").await?);
    // More than two commit batches. The backfill must not touch unknown
    // match metadata, old recording formats, seat credentials or receipts.
    let count: i64 = db
        .query_one(
            r#"
        SELECT count(*) FROM matches m JOIN steps USING(id)
        WHERE c='AI' AND r='player' AND m.data='{ "at":8, "unknown":[true, 1.5] }'
          AND (summary).activity=8 AND key='original' AND side='corp'
          AND frame=decode('00ff0a01','hex') AND rev=0 AND parent=-1"#,
            &[],
        )
        .await?
        .try_get(0)?;
    assert_eq!(count, 130);
    db.query_one("SELECT 1 FROM receipts WHERE owner='player' AND id='prior' AND hash='opaque' AND result='\"ok\"'", &[]).await?;
    Ok(())
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standalone_lease_and_restore() {
    isolated(exercise)
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standalone_replicas_upgrade_the_native_store_once_under_the_writer_lease() {
    for version in 26..=28 {
        isolated(move |config| async move {
            let mut first = primary(&config, None).await?;
            super::lease(&first, false).await?;
            super::prepare_standalone(&mut first, super::NativeStore::Absent).await?;
            if version < 28 {
                first.batch_execute("DROP TABLE native_archives").await?;
            }
            if version < 27 {
                first.batch_execute("DROP TABLE native_bootstrap").await?;
            } else {
                first
                    .batch_execute("INSERT INTO native_bootstrap VALUES ('rooms')")
                    .await?;
            }
            first.batch_execute(
                "INSERT INTO native_rooms VALUES ('room', '{}');
                 INSERT INTO receipts(owner,id,hash,result) VALUES('player','command','hash','result');
                 SELECT pg_advisory_unlock_all()",
            ).await?;
            super::lease(&first, true).await?;
            let mut second = primary(&config, None).await?;
            assert!(super::local_replica(&mut second).await.is_err());
            assert!(super::exists(&first, "matches").await?);
            assert!(!super::exists(&first, "archived_matches").await?);
            drop(second);
            first
                .batch_execute("SELECT pg_advisory_unlock_all()")
                .await?;
            super::local_replica(&mut first).await?;
            if version < 27 {
                first
                    .batch_execute("INSERT INTO native_bootstrap VALUES ('rooms')")
                    .await?;
            }
            first
                .execute(
                    "INSERT INTO native_archives(kind,id,metadata,payload)
                VALUES ('room','room','{}','saved')",
                    &[],
                )
                .await?;
            let mut second = primary(&config, None).await?;
            super::local_replica(&mut second).await?;
            assert!(!super::exists(&second, "matches").await?);
            second
                .query_one(
                    "SELECT 1 FROM native_rooms JOIN native_archives USING(id)
                 CROSS JOIN native_bootstrap WHERE task='rooms' AND id='room' AND payload='saved'",
                    &[],
                )
                .await?;
            second.query_one("SELECT 1 FROM receipts WHERE owner='player' AND id='command' AND result='result'", &[]).await?;
            Ok(())
        });
    }
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standalone_retirement_never_reinstalls_a_missing_account_store() {
    isolated(|config| async move {
        let mut db = primary(&config, None).await?;
        super::lease(&db, false).await?;
        super::prepare_standalone(&mut db, super::NativeStore::Absent).await?;
        db.batch_execute(
            "INSERT INTO accounts(owner,username,recovery,profile) VALUES('key','Alice','opaque','{}');
             ALTER TABLE accounts RENAME TO missing_accounts;
             SELECT pg_advisory_unlock_all()",
        ).await?;
        assert!(bootstrap(&mut db, false, false).await.is_err());
        assert!(!super::exists(&db, "accounts").await?);
        assert!(super::exists(&db, "matches").await?);
        assert!(!super::exists(&db, "archived_matches").await?);
        db.query_one("SELECT 1 FROM missing_accounts WHERE username='Alice'", &[])
            .await?;
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn preserve_legacy_records_during_upgrade() {
    isolated(legacy)
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn reject_non_durable_or_ambiguous_restores_before_migration() {
    isolated(|config| async move {
        let mut db = primary(&config, None).await?;
        bootstrap(&mut db, false, false).await?;
        for damage in [
            "ALTER TABLE native_rooms SET UNLOGGED",
            "ALTER VIEW archived_matches RENAME COLUMN summary TO hidden",
            "ALTER VIEW archived_matches RENAME COLUMN replay_links TO hidden",
            "ALTER TABLE native_archives ALTER COLUMN replay_links SET NOT NULL",
            "ALTER TABLE native_archives ALTER COLUMN replay_links SET DEFAULT '{}'::jsonb",
            "ALTER TABLE native_archives ALTER COLUMN reported DROP NOT NULL",
            "ALTER TABLE native_archives ALTER COLUMN retained DROP NOT NULL",
            "ALTER TABLE native_archives ALTER COLUMN abandoned DROP NOT NULL",
            "ALTER TABLE receipts RENAME TO missing_receipts",
            "ALTER TABLE accounts DROP COLUMN room_defaults",
            "ALTER TABLE native_bootstrap DROP CONSTRAINT native_bootstrap_pkey",
            "ALTER TABLE native_archives ALTER COLUMN payload DROP NOT NULL",
            "ALTER TABLE native_archives DROP CONSTRAINT native_archives_pkey,
                 ADD PRIMARY KEY(id,kind)",
            "ALTER TABLE native_archives DROP CONSTRAINT native_archives_kind_check,
                 ADD CHECK (kind <> '')",
            "ALTER TABLE native_archives ADD FOREIGN KEY(id) REFERENCES native_matches(id) ON DELETE CASCADE",
            "ALTER TABLE native_steps DROP CONSTRAINT native_steps_pkey,
                 ADD COLUMN extra integer, ADD PRIMARY KEY(id,rev,extra)",
            "ALTER TABLE receipts DROP CONSTRAINT receipts_pkey,
                 ADD COLUMN extra integer, ADD PRIMARY KEY(owner,id,extra)",
            "ALTER TABLE native_steps DROP CONSTRAINT native_steps_id_fkey",
        ] {
            db.batch_execute(&format!("SELECT pg_advisory_unlock_all(); BEGIN; {damage}"))
                .await?;
            assert!(matches!(
                bootstrap(&mut db, false, false).await,
                Err(super::super::Failure::Message(_))
            ));
            db.batch_execute("ROLLBACK").await?;
        }
        Ok(())
    });
}

fn isolated<F: Future<Output = Setup<()>> + Send + 'static>(run: impl FnOnce(Config) -> F) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let socket = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.postgres")
                .canonicalize()
                .unwrap();
            let mut config = Config::new();
            config
                .host_path(socket)
                .port(55431)
                .user("nr_game")
                .dbname("netrunner");
            let db = primary(&config, None).await.unwrap();
            let suffix: String = db
                .query_one("SELECT replace(gen_random_uuid()::text,'-','')", &[])
                .await
                .unwrap()
                .get(0);
            assert!(suffix.len() == 32 && suffix.bytes().all(|b| b.is_ascii_hexdigit()));
            let schema = format!("nr_test_{suffix}");
            db.batch_execute(&format!("CREATE SCHEMA {schema}"))
                .await
                .unwrap();
            config.options(format!("-csearch_path={schema}"));
            let result = tokio::spawn(run(config)).await;
            db.batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
                .await
                .unwrap();
            result.unwrap().unwrap();
        });
}

fn endpoint(mut config: Config) -> crate::native::Endpoint {
    config.ssl_mode(tokio_postgres::config::SslMode::Disable);
    crate::native::Endpoint::new(config, crate::native::Scope::Local).unwrap()
}

fn standby(config: &mut Config) {
    config.options(format!(
        "{} -cdefault_transaction_read_only=on",
        config.get_options().unwrap()
    ));
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn legacy_inventory_forces_read_only_and_keeps_the_selected_schema() {
    use tokio_postgres::{config::TargetSessionAttrs, error::SqlState};
    isolated(|config| async move {
        let owner = primary(&config, None).await?;
        owner
            .batch_execute(
                "CREATE TABLE inventory_probe (id int);
             INSERT INTO inventory_probe VALUES (7)",
            )
            .await?;
        let mut replica = config.clone();
        standby(&mut replica);
        assert!(matches!(
            primary(&replica, None).await,
            Err(crate::native::Failure::Standby)
        ));
        for mut source in [config, replica] {
            // DATABASE_URL normally requests a read-write session.
            source.target_session_attrs(TargetSessionAttrs::ReadWrite);
            let client = crate::native::inventory(source).await?;
            super::pin(&client).await?;
            let row = client
                .query_one(
                    "SELECT id, current_setting('transaction_read_only') FROM inventory_probe",
                    &[],
                )
                .await?;
            assert_eq!(row.get::<_, i32>(0), 7);
            assert_eq!(row.get::<_, String>(1), "on");
            let failure = client
                .batch_execute("DELETE FROM inventory_probe")
                .await
                .unwrap_err();
            assert_eq!(failure.code(), Some(&SqlState::READ_ONLY_SQL_TRANSACTION));
        }
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn writable_startup_discards_starting_and_standby_sessions() {
    isolated(|config| async move {
        let mut attempts = 0;
        let client = wait_for_session(
            Access::Primary,
            std::time::Duration::from_secs(5),
            endpoint(config),
            |mut next| {
                attempts += 1;
                let number = attempts;
                async move {
                    if number == 2 {
                        standby(&mut next);
                    }
                    let db = primary(&next, None).await?;
                    if number == 1 {
                        db.batch_execute(
                            "DO $$ BEGIN RAISE EXCEPTION USING ERRCODE='57P03'; END $$",
                        )
                        .await?;
                    }
                    Ok(db)
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(attempts, 3);
        assert_eq!(
            client
                .query_one("SHOW transaction_read_only", &[])
                .await?
                .get::<_, String>(0),
            "off"
        );
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standby_wait_has_a_deadline_and_invalid_credentials_fail_immediately() {
    use std::time::Duration;
    isolated(|config| async move {
        let err = wait_for_session(
            Access::Primary,
            Duration::from_millis(400),
            endpoint(config.clone()),
            |mut replica| async move {
                standby(&mut replica);
                primary(&replica, None).await
            },
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "Timed out waiting for writable PostgreSQL");
        for (code, expected) in [
            ("28P01", "PostgreSQL setup failed (SQLSTATE 28P01)"),
            ("TOKEN", "PostgreSQL setup failed"),
        ] {
            let mut attempts = 0;
            let err = wait_for_session(
                Access::Primary,
                Duration::from_secs(1),
                endpoint(config.clone()),
                |config| {
                    attempts += 1;
                    async move {
                        let db = primary(&config, None).await?;
                        db.batch_execute(&format!(
                            "DO $$ BEGIN RAISE EXCEPTION USING ERRCODE='{code}', MESSAGE='private failure'; END $$"
                        )).await?;
                        Ok(db)
                    }
                },
            )
            .await
            .unwrap_err();
            assert_eq!(attempts, 1);
            assert_eq!(err.to_string(), expected);
        }
        Ok(())
    });
}
