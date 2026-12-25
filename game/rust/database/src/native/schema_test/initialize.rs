//! Real schema upgrades run only in disposable schemas. Each owner attempt
//! takes a fresh session so PostgreSQL releases its lock on every exit.
use super::super::{
    exists,
    managed::{initialize_fixture, verify_fixture},
};
use super::*;
use crate::native::Failure;
use tokio_postgres::Client;

async fn upgrade(config: &Config) -> Setup<()> {
    initialize_fixture(primary(config, None).await?, false).await
}
async fn installed(config: &Config) -> Setup<Client> {
    upgrade(config).await?;
    let db = primary(config, None).await?;
    verify_fixture(&db).await?;
    Ok(db)
}

fn rejected(result: Setup<()>, expected: &str) {
    let err = result.unwrap_err();
    assert!(
        matches!(err,Failure::Message(msg) if msg.contains(expected)),
        "{err:?}"
    );
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn ledger_alone_cannot_admit_a_replica_missing_live_keys_or_summaries() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute("BEGIN; DELETE FROM choice_signing")
            .await?;
        rejected(verify_fixture(&db).await, "signing");
        db.batch_execute(
            "ROLLBACK; BEGIN; ALTER VIEW archived_matches RENAME COLUMN summary TO missing",
        )
        .await?;
        rejected(verify_fixture(&db).await, "summary");
        db.batch_execute("ROLLBACK; BEGIN; ALTER VIEW archived_matches RENAME TO missing")
            .await?;
        rejected(verify_fixture(&db).await, "summary");
        db.batch_execute(
            "ROLLBACK; BEGIN; ALTER TABLE native_matches DISABLE TRIGGER native_match_summary",
        )
        .await?;
        rejected(verify_fixture(&db).await, "summary");
        db.batch_execute("ROLLBACK; BEGIN; ALTER TABLE native_matches DROP COLUMN summary")
            .await?;
        rejected(verify_fixture(&db).await, "summary");
        db.batch_execute("ROLLBACK").await?;
        verify_fixture(&db).await
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn online_summaries_preserve_old_writers_and_resume_after_interruption() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute(
            r#"
            DROP TRIGGER native_match_summary ON native_matches;
            DROP FUNCTION summarize_native_match();
            ALTER TABLE native_matches DROP COLUMN summary;
            DELETE FROM netrunner_migrations WHERE version=30;
            INSERT INTO native_matches
              SELECT 'game-'||i,'{"at":3,"openExpiresAt":10,"branch":1,
                "seats":{"corp":{"owner":"AI"},"runner":{"name":"Guest"}}}'::jsonb,
                ARRAY['player'],7 FROM generate_series(1,260) i;
            INSERT INTO native_steps VALUES ('game-1',0,-1,'original')
        "#,
        )
        .await?;
        super::super::lease(&db, true).await?;
        rejected(verify_fixture(&db).await, "trace7-init");
        upgrade(&config).await?;
        db.query_one(
            "SELECT 1 WHERE (SELECT count(*) FROM native_matches
             WHERE (summary).activity=3 AND (summary).kind='solo'
               AND (summary).open_expires=10 AND updated=7)=260
             AND EXISTS (SELECT FROM native_steps WHERE frame='original')",
            &[],
        )
        .await?;
        // Recreate an interrupted fill, then let an old writer finish a game
        // without touching the new column or changing the activity stamp.
        db.batch_execute(
            r#"
            ALTER TABLE native_matches DISABLE TRIGGER native_match_summary;
            UPDATE native_matches SET summary=NULL;
            ALTER TABLE native_matches ENABLE TRIGGER native_match_summary;
            UPDATE native_matches SET data=data || '{"winner":"runner","replayExpiresAt":99,
                "scorecard":{"branch":1,"totals":{}}}' WHERE id='game-1'
        "#,
        )
        .await?;
        rejected(verify_fixture(&db).await, "finish");
        let snapshot = || {
            db.query_one(
                "SELECT xmin::text FROM native_matches WHERE id='game-1' AND updated=7
             AND (summary).finished AND (summary).open_expires IS NULL
             AND (summary).replay_expires=99 AND NOT (summary).missing_totals",
                &[],
            )
        };
        let before: String = snapshot().await?.get(0);
        upgrade(&config).await?;
        assert_eq!(before, snapshot().await?.get::<_, String>(0));
        verify_fixture(&db).await
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standalone_adoption_preserves_receipts_and_refuses_partial_stores() {
    isolated(|config| async move {
        let mut db = primary(&config, None).await?;
        bootstrap(&mut db, false, false).await?;
        db.batch_execute(
            "INSERT INTO receipts(owner,id,hash,result) VALUES('seat','one','opaque','saved');
             INSERT INTO native_archives(kind,id,metadata,payload) VALUES('room','old','{}','record');
             ALTER TABLE puzzle_stats RENAME TO missing_stats;
             SELECT pg_advisory_unlock_all()",
        ).await?;
        rejected(upgrade(&config).await, "complete native game schema");
        assert!(!exists(&db, "netrunner_migrations").await?);
        assert!(!exists(&db, "matches").await?);
        db.batch_execute("ALTER TABLE missing_stats RENAME TO puzzle_stats")
            .await?;
        super::super::lease(&db, true).await?;
        rejected(upgrade(&config).await, "Stop the active");
        db.batch_execute("SELECT pg_advisory_unlock_all()").await?;
        upgrade(&config).await?;
        verify_fixture(&db).await?;
        for name in ["rooms", "matches", "steps", "decisions", "puzzle_snapshots"] {
            assert!(!exists(&db, name).await?);
        }
        db.query_one(
            "SELECT 1 FROM receipts WHERE owner='seat' AND result='saved'",
            &[],
        )
        .await?;
        db.query_one(
            "SELECT 1 FROM native_archives WHERE id='old' AND payload='record'",
            &[],
        )
        .await?;
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn owner_login_rejected_before_any_schema_changes() {
    isolated(|config| async move {
        rejected(
            initialize_fixture(primary(&config, None).await?, true).await,
            "dedicated runtime login",
        );
        let db = primary(&config, None).await?;
        assert!(!exists(&db, "netrunner_migrations").await?);
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn incomplete_ledgers_and_old_recordings_never_trigger_a_conversion() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute(
            "
           INSERT INTO native_rooms VALUES ('room','{}');
           INSERT INTO native_archives(kind,id,metadata,payload) VALUES('room','old','{}','sealed');
           DELETE FROM netrunner_migrations WHERE version>=29",
        )
        .await?;
        rejected(upgrade(&config).await, "native schema 29");
        rejected(verify_fixture(&db).await, "native schema 29");
        db.query_one(
            "SELECT 1 FROM native_rooms WHERE id='room' AND
           (SELECT max(version) FROM netrunner_migrations)=28",
            &[],
        )
        .await?;
        db.batch_execute("DELETE FROM netrunner_migrations").await?;
        rejected(upgrade(&config).await, "native schema 29");
        db.query_one(
            "SELECT 1 FROM native_archives WHERE payload='sealed'
          AND NOT EXISTS (SELECT FROM netrunner_migrations)",
            &[],
        )
        .await?;
        Ok(())
    });
    isolated(|config| async move {
        let mut db = primary(&config, None).await?;
        db.batch_execute(
            "CREATE TABLE rooms(id text PRIMARY KEY,data text NOT NULL);
           INSERT INTO rooms VALUES ('old','original')",
        )
        .await?;
        rejected(upgrade(&config).await, "native schema 29");
        rejected(bootstrap(&mut db, false, false).await, "native schema 29");
        db.query_one("SELECT 1 FROM rooms WHERE data='original'", &[])
            .await?;
        for name in ["netrunner_migrations", "choice_signing", "native_rooms"] {
            assert!(!exists(&db, name).await?);
        }
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn simultaneous_initializers_install_once_and_recheck_with_writers() {
    isolated(|config| async move {
        let other = config.clone();
        let peer = tokio::spawn(async move { upgrade(&other).await });
        upgrade(&config).await?;
        peer.await.unwrap()?;
        let db = primary(&config, None).await?;
        super::super::lease(&db, true).await?;
        let key: Vec<u8> = db
            .query_one("SELECT secret FROM choice_signing", &[])
            .await?
            .get(0);
        db.batch_execute(
            "INSERT INTO native_bootstrap VALUES ('rooms');
            INSERT INTO native_rooms VALUES ('room','{}');
            INSERT INTO receipts(owner,id,hash,result) VALUES('user','id','hash','saved')",
        )
        .await?;
        upgrade(&config).await?;
        db.query_one(
            "SELECT 1 FROM choice_signing WHERE secret=$1
          AND EXISTS(SELECT FROM native_bootstrap WHERE task='rooms')
          AND EXISTS(SELECT FROM native_rooms WHERE id='room')
          AND EXISTS(SELECT FROM receipts WHERE result='saved')
          AND (SELECT count(*) FROM netrunner_migrations)=30",
            &[&key],
        )
        .await?;
        verify_fixture(&db).await
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn revoking_the_last_archive_link_preserves_the_original_and_survives_restart() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        let original = r#"{"id":"game","branch":4,"at":1,"winner":"corp","replayLinks":{"branch":4,"corp":"prior"}}"#;
        db.execute(
            "INSERT INTO native_archives(kind,id,metadata,payload) VALUES
              ('match','game',jsonb_build_object('data',$1::text,'c','A','r','B'),'sealed'),
              ('room','game','{}','closed')",
            &[&original],
        )
        .await?;
        db.query_one(
            "SELECT 1 FROM archived_matches WHERE id='game' AND data=$1 AND replay_links IS NULL",
            &[&original],
        )
        .await?;
        let revoked = serde_json::json!({"branch":4});
        db.execute(
            "UPDATE native_archives SET replay_links=$1 WHERE kind='match' AND id='game'",
            &[&revoked],
        )
        .await?;
        for (kind, invalid) in [
            ("room", revoked.clone()),
            ("match", serde_json::Value::Null),
            ("match", serde_json::json!({})),
        ] {
            let error = db
                .execute(
                    "UPDATE native_archives SET replay_links=$1 WHERE kind=$2 AND id='game'",
                    &[&invalid, &kind],
                )
                .await
                .unwrap_err();
            assert_eq!(error.code().unwrap().code(), "23514");
        }
        upgrade(&config).await?;
        db.query_one(
            "SELECT 1 FROM archived_matches m JOIN native_archives a USING(id)
              WHERE a.kind='match' AND m.id='game' AND m.data=$1 AND a.metadata->>'data'=$1
                AND a.payload='sealed' AND m.replay_links=$2 AND a.replay_links=$2",
            &[&original, &revoked],
        )
        .await?;
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn native_archives_survive_restart_and_enforce_kind_and_identity() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute(
            "INSERT INTO native_archives(kind,id,metadata,payload) VALUES
               ('match','same','{}','saved'), ('room','same','{}','saved')",
        )
        .await?;
        for (kind, code) in [("other", "23514"), ("match", "23505")] {
            let err = db
                .execute(
                    "INSERT INTO native_archives(kind,id,metadata,payload) VALUES ($1,'same','{}','replacement')",
                    &[&kind],
                )
                .await
                .unwrap_err();
            assert_eq!(err.code().unwrap().code(), code);
        }
        upgrade(&config).await?;
        assert_eq!(
            db.query("SELECT 1 FROM native_archives WHERE payload='saved'", &[])
                .await?
                .len(),
            2
        );
        verify_fixture(&db).await
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn original_browser_namespace_survives_rename_and_name_reuse() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute("INSERT INTO accounts(owner,username,recovery,profile,legacy_storage_name) VALUES ('old','before','key','{}','before')").await?;
        db.batch_execute("UPDATE accounts SET username='after' WHERE owner='old';
                    INSERT INTO accounts(owner,username,recovery,profile) VALUES ('new','before','key','{}')").await?;
        upgrade(&config).await?;
        let rows = db
            .query(
                "SELECT owner,legacy_storage_name FROM accounts ORDER BY owner",
                &[],
            )
            .await?;
        assert_eq!(
            rows.iter()
                .map(|r| (r.get::<_, &str>(0), r.get::<_, Option<&str>>(1)))
                .collect::<Vec<_>>(),
            [("new", None), ("old", Some("before"))]
        );
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn admin_requires_an_explicit_account_reference_independent_of_username_and_profile() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute(r#"INSERT INTO accounts(owner,username,recovery,profile) VALUES ('original','Admin','key','{"role":"admin"}')"#).await?;
        upgrade(&config).await?;
        let admins = || db.query("SELECT * FROM admin_accounts", &[]);
        assert!(admins().await?.is_empty());
        let error = db
            .batch_execute("INSERT INTO admin_accounts VALUES ('guest')")
            .await
            .unwrap_err();
        assert_eq!(error.code().unwrap().code(), "23503");
        db.batch_execute("INSERT INTO admin_accounts VALUES ('original');
                     UPDATE accounts SET username='renamed',profile='{}' WHERE owner='original';
                     INSERT INTO accounts(owner,username,recovery,profile) VALUES ('new','Admin','key','{}')").await?;
        upgrade(&config).await?;
        let rows = admins().await?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get::<_, &str>(0), "original");
        db.batch_execute("DELETE FROM accounts WHERE owner='original'")
            .await?;
        assert!(admins().await?.is_empty());
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn compatible_rollback_checks_the_minimum_runtime_and_historical_checksums() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        db.batch_execute(
            "INSERT INTO netrunner_migrations SELECT version+1,minimum_runtime,'next-release'
                 FROM netrunner_migrations ORDER BY version DESC LIMIT 1",
        )
        .await?;
        upgrade(&config).await?;
        verify_fixture(&db).await?;
        db.batch_execute(
            "UPDATE netrunner_migrations SET minimum_runtime=version WHERE checksum='next-release'",
        )
        .await?;
        rejected(upgrade(&config).await, "newer game release");
        rejected(verify_fixture(&db).await, "newer game release");
        db.batch_execute("UPDATE netrunner_migrations SET checksum='different' WHERE version=1")
            .await?;
        rejected(upgrade(&config).await, "differs from this release");
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn serving_never_requires_the_retired_browser_archive() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        assert_eq!(
            db.query_one(
                "SELECT checksum FROM netrunner_migrations WHERE version=2",
                &[]
            )
            .await?
            .get::<_, &str>(0),
            "923a6c6f246da310a5872a76e1173dc5a35728e0f725e1010e5d2ed51491ccbd"
        );
        assert!(!exists(&db, "release_bundles").await?);
        upgrade(&config).await?;
        verify_fixture(&db).await?;
        assert!(!exists(&db, "release_bundles").await?);
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standalone_adoption_preserves_puzzle_stats_and_repeated_release_notes() {
    isolated(|config| async move {
        let mut db = primary(&config, None).await?;
        bootstrap(&mut db, false, false).await?;
        db.batch_execute(r#"INSERT INTO puzzle_stats(puzzle,player,solved,rewinds,restarts)
          SELECT id,sha256(convert_to(id || ':guest','UTF8')),true,2,1
          FROM unnest(ARRAY['one','two']) AS p(id);
          INSERT INTO game_releases(number,commit_sha,notes,notes_id)
          SELECT n,'revision','{"title":"Same","changes":["Reworded"]}',n::text FROM generate_series(1,2)n;
          INSERT INTO game_release_changes SELECT notes_id,number FROM game_releases;
          SELECT pg_advisory_unlock_all()"#).await?;
        upgrade(&config).await?;
        upgrade(&config).await?;
        db.query_one(
            "SELECT count(*) FROM puzzle_stats WHERE solved AND rewinds=2 AND restarts=1
               AND player=sha256(convert_to(puzzle || ':guest','UTF8'))
             HAVING count(DISTINCT player)=2",
            &[],
        )
        .await?;
        assert_eq!(db.query("SELECT 1 FROM game_release_changes JOIN game_releases USING(number) WHERE notes->'changes'->>0='Reworded'",&[]).await?.len(),2);
        Ok(())
    });
}

async fn catalog(db: &Client) -> Setup<Vec<serde_json::Value>> {
    Ok(db
        .query(
            "SELECT definition FROM puzzle_catalog ORDER BY ordinal",
            &[],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect())
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn a_serving_replica_can_keep_its_lease_while_the_catalog_is_published_once() {
    isolated(|config| async move {
        let db = installed(&config).await?;
        super::super::lease(&db, true).await?;
        upgrade(&config).await?;
        let mut library: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../../../puzzles/catalog.json")).unwrap();
        library.extend(
            serde_json::from_str::<Vec<serde_json::Value>>(include_str!(
                "../../../../../puzzles/expansion.json"
            ))
            .unwrap(),
        );
        library.sort_by_key(|v| v["difficulty"].as_u64().unwrap());
        assert_eq!(catalog(&db).await?, library);
        library[0]["title"] = "Revised title".into();
        db.execute(
            "UPDATE puzzle_catalog SET definition=$1 WHERE id=$2",
            &[&library[0], &library[0]["id"].as_str().unwrap()],
        )
        .await?;
        db.batch_execute("SELECT pg_advisory_unlock_all()").await?;
        upgrade(&config).await?;
        verify_fixture(&db).await?;
        assert_eq!(catalog(&db).await?, library);
        Ok(())
    });
}
