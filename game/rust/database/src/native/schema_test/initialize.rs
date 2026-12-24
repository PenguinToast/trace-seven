//! Real schema upgrades run only in disposable schemas. Each owner attempt
//! takes a fresh session so PostgreSQL releases its lock on every exit.
use super::super::{
    exists,
    managed::{initialize_before_retirement, initialize_fixture, verify_fixture},
};
use super::*;
use crate::native::Failure;
use tokio_postgres::Client;

async fn upgrade(config: &Config) -> Setup<()> {
    initialize_fixture(primary(config, None).await?, false).await
}
async fn upgrade_before_retirement(config: &Config) -> Setup<()> {
    initialize_before_retirement(primary(config, None).await?).await
}

async fn v28(config: &Config) -> Setup<Client> {
    upgrade_before_retirement(config).await?;
    primary(config, None).await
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

fn sql_error(result: Setup<()>, code: &str) -> tokio_postgres::Error {
    let err = result.unwrap_err();
    let Failure::Database(err) = err else {
        panic!("{err:?}")
    };
    assert_eq!(err.code().unwrap().code(), code);
    err
}

// tests/server/initialize.test.ts:17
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
        db.batch_execute("ROLLBACK").await?;
        verify_fixture(&db).await
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn retired_standalone_adoption_never_recreates_sources_or_guesses_a_partial_store() {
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
fn a_missing_archive_proof_keeps_the_source_and_ledger_intact() {
    isolated(|config| async move {
        let db = v28(&config).await?;
        db.batch_execute(
            "INSERT INTO rooms VALUES('past','original');
             INSERT INTO native_bootstrap VALUES('rooms');
             INSERT INTO native_archives(kind,id,metadata,payload)
               VALUES ('room','past',jsonb_build_object('data','original'),decode(repeat('ab',36),'hex'))",
        ).await?;
        rejected(upgrade(&config).await, "Verify the archive");
        assert!(!exists(&db, "archived_matches").await?);
        assert!(!super::super::column(&db, "native_archives", "retained").await?);
        db.query_one(
            "SELECT 1 FROM rooms WHERE id='past' AND data='original'",
            &[],
        )
        .await?;
        db.query_one(
            "SELECT 1 FROM native_archives WHERE id='past' AND octet_length(payload)=36",
            &[],
        )
        .await?;
        assert_eq!(
            db.query_one("SELECT max(version) FROM netrunner_migrations", &[])
                .await?
                .get::<_, i32>(0),
            28
        );
        Ok(())
    });
}

const ONLINE_ANNOTATIONS: &str = include_str!("../../../sql/online_annotations.sql");

// The bridge publishes only the projection, with the old writer still
// connected. Synthetic rows test the relational handoff, never replay proof.
async fn online_fixture(config: &Config) -> Setup<Client> {
    let old = v28(config).await?;
    super::super::lease(&old, true).await?;
    old.batch_execute(
        r#"
        INSERT INTO native_bootstrap VALUES ('rooms');
        INSERT INTO rooms VALUES ('closed','{}');
        INSERT INTO matches(id,c,r,data)
          SELECT seat,'AI',seat,jsonb_build_object(
            'id',seat,'at',1,'winner','runner','revision',1,'branch',0,
            'guestExpiresAt',4102444800000,'heist','{}'::jsonb,
            'seats',jsonb_build_object('corp',jsonb_build_object('owner','AI'),
              'runner',jsonb_build_object('owner',seat,'name','Guest','account',false)))::text
          FROM unnest(ARRAY['north','south']) seat;
        INSERT INTO matches(id,c,r,data) VALUES ('puzzle','AI','solver',
          '{"id":"puzzle","puzzle":"edition","at":1,"winner":"runner","revision":1,"solved":true}');
        INSERT INTO puzzle_snapshots VALUES ('puzzle','{}','author');
        INSERT INTO steps(id,rev,parent,frame,reported) VALUES ('north',0,-1,'opening',true);
        INSERT INTO decisions(id,rev,label) VALUES ('north',0,'decision');
        INSERT INTO native_archives(kind,id,metadata,payload)
          SELECT 'room',id,jsonb_build_object('data',data),decode(repeat('ab',36),'hex') FROM rooms
          UNION ALL
          SELECT 'match',id,jsonb_build_object('data',data,'c',c,'r',r,
            'puzzle',jsonb_build_object('author',author,'definition',definition::text)),
            decode(repeat('cd',36),'hex') FROM matches LEFT JOIN puzzle_snapshots ON match_id=id;
        "#,
    )
    .await?;
    let (projection, _) = sql::RETIRE_RECORDINGS
        .split_once("-- Never subtract")
        .unwrap();
    old.batch_execute(projection).await?;
    old.batch_execute(ONLINE_ANNOTATIONS).await?;
    old.batch_execute(
        "CREATE TABLE trace7_archive_transition(ready boolean PRIMARY KEY CHECK(ready), checksum text NOT NULL)",
    )
    .await?;
    old.execute(
        "INSERT INTO trace7_archive_transition VALUES (true,encode(sha256(convert_to($1,'UTF8')),'hex'))",
        &[&sql::RETIRE_RECORDINGS],
    )
    .await?;
    Ok(old)
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn online_transition_requires_the_marker_checksum_and_both_enabled_triggers() {
    isolated(|config| async move {
        let old = online_fixture(&config).await?;
        let reader = primary(&config, None).await?;
        upgrade(&config).await?;
        verify_fixture(&reader).await?;
        for (break_it, restore) in [
            (
                "ALTER TABLE matches DISABLE TRIGGER online_match_annotations",
                "ALTER TABLE matches ENABLE TRIGGER online_match_annotations",
            ),
            (
                "DROP TRIGGER online_archive_annotations ON native_archives",
                ONLINE_ANNOTATIONS,
            ),
            (
                "UPDATE trace7_archive_transition SET checksum=repeat('0',64)",
                "",
            ),
            ("DROP TABLE trace7_archive_transition", ""),
        ] {
            old.batch_execute(break_it).await?;
            rejected(
                upgrade(&config).await,
                "Both retired and live recording stores",
            );
            rejected(verify_fixture(&reader).await, "Run trace7-init");
            if !restore.is_empty() {
                old.batch_execute(restore).await?;
                upgrade(&config).await?;
                verify_fixture(&reader).await?;
            }
        }
        reader.query_one(
            "SELECT 1 FROM netrunner_migrations WHERE version=28 AND minimum_runtime=27
               AND NOT EXISTS(SELECT FROM netrunner_migrations WHERE version>28)
               AND EXISTS(SELECT FROM rooms WHERE id='closed')
               AND EXISTS(SELECT FROM matches JOIN steps USING(id) JOIN decisions USING(id,rev)
                          WHERE id='north' AND frame='opening' AND label='decision')
               AND EXISTS(SELECT FROM puzzle_snapshots WHERE match_id='puzzle' AND author='author')
               AND EXISTS(SELECT FROM archived_matches WHERE id='north' AND retained='{0}' AND reported='{0}')",
            &[],
        ).await?;
        assert!(old.query_one(
            "SELECT pg_advisory_unlock_shared(hashtext('netrunner'),hashtext(current_schema()))",
            &[],
        ).await?.get::<_,bool>(0));
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn online_transition_keeps_guest_claims_and_heist_abandonment_in_sync() {
    isolated(|config| async move {
        let old = online_fixture(&config).await?;
        upgrade(&config).await?;
        let new = primary(&config, None).await?;
        verify_fixture(&new).await?;
        old.batch_execute(
            "INSERT INTO accounts(owner,username,recovery,profile) VALUES
               ('north','North','key','{}'), ('south','South','key','{}')",
        )
        .await?;
        let wrong_name = new
            .batch_execute("UPDATE native_archives SET claimed_name='North' WHERE id='south'")
            .await
            .unwrap_err();
        assert_eq!(wrong_name.code().unwrap().code(), "P0001");
        old.batch_execute(
            r#"UPDATE matches SET data=jsonb_set(jsonb_set(data::jsonb-'guestExpiresAt',
                 '{seats,runner,name}','"North"'),'{seats,runner,account}','true')::text
               WHERE id='north'"#,
        )
        .await?;
        new.batch_execute(
            "UPDATE native_archives SET claimed_name='South' WHERE id='south';
             UPDATE native_archives SET abandoned=true WHERE id='north'",
        )
        .await?;
        old.batch_execute(
            "UPDATE matches SET data=jsonb_set(data::jsonb,'{heistAbandoned}','true')::text WHERE id='south'",
        ).await?;
        new.batch_execute(
            r#"UPDATE native_archives SET replay_links='{"branch":0}' WHERE id='north'"#,
        )
        .await?;
        for invalid in [
            "UPDATE native_archives SET claimed_name=NULL WHERE id='north'",
            "UPDATE matches SET data=jsonb_set(data::jsonb,'{winner}','\"corp\"')::text WHERE id='south'",
        ] {
            let err = old.batch_execute(invalid).await.unwrap_err();
            assert_eq!(err.code().unwrap().code(), "P0001");
        }
        upgrade(&config).await?;
        verify_fixture(&new).await?;
        for name in ["North", "South"] {
            new.query_one(
                "SELECT 1 FROM native_archives a JOIN archived_matches v USING(id) JOIN matches m USING(id)
                 WHERE a.id=lower($1) AND a.claimed_name=$1 AND a.abandoned
                   AND v.data=m.data AND v.summary IS NOT DISTINCT FROM m.summary
                   AND m.data::json#>>'{seats,runner,name}'=$1 AND m.data::json#>>'{seats,runner,account}'='true'
                   AND m.data::json->>'heistAbandoned'='true' AND NOT m.data::jsonb ? 'guestExpiresAt'
                   AND NOT m.data::jsonb ? 'replayLinks' AND (v.replay_links->>'branch'='0' OR a.id='south')
                   AND (a.metadata->>'data')::json->>'guestExpiresAt'='4102444800000'
                   AND a.payload=decode(repeat('cd',36),'hex')",
                &[&name],
            ).await?;
        }
        Ok(())
    });
}

#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn a_verified_digest_cannot_hide_extra_source_fields_or_a_missing_native_head() {
    isolated(|config| async move {
        let mut db = v28(&config).await?;
        // Synthetic storage exercises the relational fence only. This
        // fixture is never published as verified replay data.
        db.batch_execute(r#"
            INSERT INTO native_bootstrap VALUES('rooms');
            INSERT INTO matches(id,c,r,data) VALUES(
              'copy','seat','AI','{"id":"copy","at":1,"revision":3,"seats":{"corp":{"owner":"seat"},"runner":{"owner":"AI"}}}');
            INSERT INTO steps(id,rev,parent,frame) VALUES('copy',0,-1,'opening');
            INSERT INTO native_archives(kind,id,metadata,payload)
              SELECT 'match',id,jsonb_build_object('c',c,'r',r,'data',data),decode(repeat('ab',36),'hex') FROM matches;
            INSERT INTO native_matches(id,data,owners,updated)
              SELECT id,data::jsonb || '{"head":5,"revision":6}'::jsonb,ARRAY['seat'],10 FROM matches;
            INSERT INTO native_steps VALUES('copy',5,-1,'checkpoint');
        "#).await?;
        const EVIDENCE: &str = include_str!("../../../sql/recording_evidence.sql");
        let digest: String = db.query_one(EVIDENCE, &[]).await?.get(0);
        let tx = db.transaction().await?;
        super::super::verify_retirement(&tx, Some(&digest)).await?;
        tx.rollback().await?;

        for table in [
            "matches",
            "steps",
            "decisions",
            "rooms",
            "puzzle_snapshots",
            "native_archives",
        ] {
            let tx = db.transaction().await?;
            tx.batch_execute(&format!(
                "ALTER TABLE {table} ADD COLUMN unexpected text DEFAULT 'must keep'"
            ))
            .await?;
            // The format only includes the known columns. An exact digest
            // still cannot justify deleting an unrecognized field.
            assert_eq!(
                tx.query_one(EVIDENCE, &[]).await?.get::<_, String>(0),
                digest
            );
            rejected(
                super::super::verify_retirement(&tx, Some(&digest)).await,
                "Unrecognized recording storage",
            );
            tx.rollback().await?;
        }
        for (change, stale) in [
            ("UPDATE steps SET reported=true", true),
            (
                "UPDATE native_archives SET payload=decode(repeat('cd',36),'hex')",
                true,
            ),
            ("UPDATE native_matches SET owners=ARRAY['wrong']", false),
            ("UPDATE native_steps SET frame=''::bytea", false),
        ] {
            let tx = db.transaction().await?;
            tx.batch_execute(change).await?;
            assert_eq!(
                tx.query_one(EVIDENCE, &[]).await?.get::<_, String>(0) != digest,
                stale
            );
            rejected(
                super::super::verify_retirement(&tx, Some(&digest)).await,
                "Verify the archive",
            );
            tx.rollback().await?;
        }
        assert_eq!(
            db.query_one("SELECT max(version) FROM netrunner_migrations", &[])
                .await?
                .get::<_, i32>(0),
            28
        );
        assert_eq!(
            db.query_one(EVIDENCE, &[]).await?.get::<_, String>(0),
            digest
        );
        Ok(())
    });
}

// tests/server/initialize.test.ts:193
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
fn a_missing_bootstrap_log_is_installed_on_v26_but_never_reset_on_restore() {
    isolated(|config| async move {
        let db = v28(&config).await?;
        db.batch_execute("DROP TABLE native_bootstrap").await?;
        // Losing this marker could resurrect a room that has already closed.
        rejected(
            upgrade(&config).await,
            "Restore the missing native bootstrap",
        );
        assert!(!exists(&db, "native_bootstrap").await?);

        db.batch_execute(
            "DROP TABLE native_archives; DELETE FROM netrunner_migrations WHERE version>=27",
        )
        .await?;
        rejected(verify_fixture(&db).await, "trace7-init");
        upgrade(&config).await?;
        db.execute("INSERT INTO native_bootstrap VALUES ('rooms')", &[])
            .await?;
        upgrade(&config).await?;
        db.query_one("SELECT 1 FROM native_bootstrap WHERE task='rooms'", &[])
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
fn native_archives_upgrade_online_and_are_never_reset_on_restore() {
    isolated(|config| async move {
        let db = v28(&config).await?;
        db.batch_execute("DROP TABLE native_archives").await?;
        rejected(
            upgrade(&config).await,
            "Restore the missing native archives",
        );
        assert!(!exists(&db, "native_archives").await?);

        // Reproduce v27 with a serving writer holding the shared lease.
        db.batch_execute(
            "DELETE FROM netrunner_migrations WHERE version=28;
             INSERT INTO native_bootstrap VALUES ('rooms');
             SELECT pg_advisory_lock_shared(hashtext('netrunner'),hashtext(current_schema()))",
        )
        .await?;
        rejected(verify_fixture(&db).await, "trace7-init");
        upgrade_before_retirement(&config).await?;
        db.query_one(
            "SELECT 1 FROM netrunner_migrations WHERE version=28 AND minimum_runtime=27",
            &[],
        )
        .await?;
        db.query_one("SELECT 1 FROM native_bootstrap WHERE task='rooms'", &[])
            .await?;
        // Version 29 must fence every old reader before it starts. No
        // ledger entry or schema change may survive a refused attempt.
        rejected(upgrade(&config).await, "Stop the active");
        assert!(exists(&db, "matches").await?);
        assert!(!exists(&db, "archived_matches").await?);
        db.batch_execute("SELECT pg_advisory_unlock_all()").await?;
        upgrade(&config).await?;
        db.query_one(
            "SELECT 1 FROM netrunner_migrations WHERE version=29 AND minimum_runtime=29",
            &[],
        )
        .await?;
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

// tests/server/initialize.test.ts:200
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn original_browser_namespace_survives_rename_and_name_reuse() {
    isolated(|config| async move {
        let db = primary(&config, None).await?;
        db.batch_execute(sql::ACCOUNT).await?;
        db.batch_execute("INSERT INTO accounts(owner,username,recovery,profile) VALUES ('old','before','key','{}')").await?;
        db.batch_execute(sql::EMAIL).await?;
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

// tests/server/initialize.test.ts:213
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn admin_requires_an_explicit_account_reference_independent_of_username_and_profile() {
    isolated(|config| async move {
        let db = primary(&config, None).await?;
        db.batch_execute(sql::ACCOUNT).await?;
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

// tests/server/initialize.test.ts:232
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn bug_reports_pin_only_retained_ancestry() {
    isolated(|config| async move {
        let db = primary(&config, None).await?;
        db.batch_execute(sql::GAME).await?;
        db.batch_execute(sql::BUG_REPORT).await?;
        db.batch_execute(
            r#"INSERT INTO steps (id,rev,parent,frame) VALUES
                ('match',0,-1,'start'),('match',1,0,'move'),('match',2,1,'other branch'),
                ('match',3,1,'surviving cursor'),('match',4,1,'selected'),('match',6,4,'end'),
                ('match',7,3,''),('other',0,-1,'start');
              INSERT INTO bug_reports (id,reporter,description,context) VALUES
                ('a','owner','replay','{"position":{"match":"match","step":6,"revision":4}}'),
                ('b','owner','table','{"position":{"match":"match","step":4}}'),
                ('c','owner','pruned','{"position":{"match":"match","step":7,"revision":3}}'),
                ('d','owner','menu','{}')"#,
        )
        .await?;
        upgrade_before_retirement(&config).await?;
        rejected(upgrade(&config).await, "Verify the archive");
        let rows = db
            .query(
                "SELECT id,rev::int FROM steps WHERE reported ORDER BY rev",
                &[],
            )
            .await?;
        assert_eq!(
            rows.iter()
                .map(|r| (r.get::<_, &str>(0), r.get::<_, i32>(1)))
                .collect::<Vec<_>>(),
            [0, 1, 3, 4, 6].map(|rev| ("match", rev))
        );
        Ok(())
    });
}

// tests/server/initialize.test.ts:283
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn invalid_legacy_email_uniqueness_rolls_back_ddl_and_keeps_accounts() {
    isolated(|config| async move {
        let db = primary(&config, None).await?;
        db.batch_execute(sql::ACCOUNT).await?;
        db.batch_execute("DROP INDEX accounts_verified_email;
         INSERT INTO accounts(owner,username,email,recovery,profile) VALUES
         ('one','one','held@example.org','recovery','{}'),('two','two','held@example.org','recovery','{}')").await?;
        sql_error(upgrade(&config).await, "23505");
        assert_eq!(
            db.query_one("SELECT count(*)::int FROM accounts", &[])
                .await?
                .get::<_, i32>(0),
            2
        );
        for table in ["rooms", "netrunner_migrations"] {
            assert!(!exists(&db, table).await?);
        }
        Ok(())
    });
}

// tests/server/initialize.test.ts:320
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

// tests/server/initialize.test.ts:335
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
        db.batch_execute("DROP TABLE release_bundles").await?;
        upgrade(&config).await?;
        verify_fixture(&db).await?;
        assert!(!exists(&db, "release_bundles").await?);
        Ok(())
    });
}

// tests/server/initialize.test.ts:250
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn offline_stamp_needs_lease_but_the_idempotent_preflight_keeps_writers_running() {
    isolated(|config| async move {
        let db = primary(&config, None).await?;
        db.batch_execute(
            "CREATE TABLE rooms(id text PRIMARY KEY,data text NOT NULL);
                     INSERT INTO rooms VALUES ('live','saved room');
                     SELECT pg_advisory_lock(hashtext('netrunner'),hashtext(current_schema()))",
        )
        .await?;
        // Reject a partial restore before adoption. Once the original tables
        // are back, the writer's exclusive lease still blocks the first stamp.
        rejected(upgrade(&config).await, "Incomplete");
        assert!(!exists(&db, "netrunner_migrations").await?);
        db.batch_execute(sql::GAME).await?;
        rejected(upgrade(&config).await, "Stop the active");
        assert!(!exists(&db, "netrunner_migrations").await?);
        db.batch_execute("SELECT pg_advisory_unlock_all()").await?;
        let second = config.clone();
        let peer = tokio::spawn(async move { upgrade_before_retirement(&second).await });
        upgrade_before_retirement(&config).await?;
        peer.await.unwrap()?;
        rejected(upgrade(&config).await, "Verify the archive");
        rejected(verify_fixture(&db).await, "trace7-init");
        assert_eq!(
            db.query_one("SELECT data FROM rooms WHERE id='live'", &[])
                .await?
                .get::<_, &str>(0),
            "saved room"
        );
        db.batch_execute(
            "SELECT pg_advisory_lock(hashtext('netrunner'),hashtext(current_schema()));
                    BEGIN; LOCK TABLE accounts, rooms IN ROW EXCLUSIVE MODE",
        )
        .await?;
        let reader = v28(&config).await?;
        assert!(!reader.query_one("SELECT pg_try_advisory_xact_lock(hashtext('netrunner'),hashtext(current_schema()))",&[]).await?.get::<_,bool>(0));
        db.batch_execute("ROLLBACK").await?;
        Ok(())
    });
}

// tests/server/initialize.test.ts:296
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn a_version_one_writer_can_still_insert_receipts_and_keep_its_exclusive_lease() {
    isolated(|config| async move {
        let db = primary(&config, None).await?;
        db.batch_execute(sql::GAME).await?;
        db.batch_execute(sql::ACCOUNT).await?;
        db.batch_execute("INSERT INTO receipts VALUES ('player','before','hash','{}');
             CREATE TABLE netrunner_migrations(version int PRIMARY KEY,minimum_runtime int,checksum text);
             INSERT INTO netrunner_migrations VALUES (1,1,'6cd2e72cc0c488893e96c31996bccd2fba12caeee404c473fd9a368bc3a8d174');
             SELECT pg_advisory_lock(hashtext('netrunner'),hashtext(current_schema()))").await?;
        // Earlier online upgrades stay usable. The final native writer
        // transition waits until this exclusive legacy writer drains.
        rejected(upgrade(&config).await, "Stop the active");
        let peer = primary(&config, None).await?;
        db.batch_execute("INSERT INTO receipts VALUES ('player','during','hash','{}')")
            .await?;
        assert_eq!(
            peer.query(
                "SELECT 1 FROM receipts WHERE created_at > now()-interval '1 minute'",
                &[]
            )
            .await?
            .len(),
            2
        );
        assert!(!peer.query_one("SELECT pg_try_advisory_lock_shared(hashtext('netrunner'),hashtext(current_schema()))",&[]).await?.get::<_,bool>(0));
        assert_eq!(
            peer.query_one(
                "SELECT minimum_runtime FROM netrunner_migrations WHERE version=2",
                &[]
            )
            .await?
            .get::<_, i32>(0),
            1
        );
        db.batch_execute("SELECT pg_advisory_unlock_all()").await?;
        upgrade(&config).await?;
        verify_fixture(&peer).await
    });
}

async fn puzzle_counts(db: &Client, rewinds: i32) -> Setup<()> {
    let rows = db.query("SELECT puzzle, count(*)::int, count(*) FILTER(WHERE solved)::int, sum(rewinds)::int,sum(restarts)::int
               FROM puzzle_stats GROUP BY puzzle ORDER BY puzzle",&[]).await?;
    assert_eq!(
        rows.iter()
            .map(|r| (
                r.get::<_, &str>(0),
                [1, 2, 3, 4].map(|i: usize| r.get::<_, i32>(i))
            ))
            .collect::<Vec<_>>(),
        [("one", [1, 1, rewinds, 0]), ("two", [1, 0, 0, 1])]
    );
    Ok(())
}

// tests/server/initialize.test.ts:131
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn standalone_puzzle_stats_survive_ledger_adoption_rollback_and_repeated_writes() {
    isolated(|config| async move {
        let mut db = primary(&config, None).await?;
        db.batch_execute(sql::GAME).await?;
        db.batch_execute(
            r#"INSERT INTO matches VALUES
        ('first','AI','guest','{"puzzle":"one","revision":4,"solved":true,"guestExpiresAt":1}'),
        ('again','AI','guest','{"puzzle":"one","revision":6,"puzzleRewinds":2}'),
        ('new','AI','other','{"puzzle":"one","revision":0}'),
        ('two','guest','AI','{"puzzle":"two","revision":4,"puzzleRestarts":1}')"#,
        )
        .await?;
        super::super::lease(&db, false).await?;
        super::super::prepare_standalone(&mut db, super::super::NativeStore::Absent).await?;
        puzzle_counts(&db, 2).await?;
        assert_eq!(
            db.query("SELECT DISTINCT player FROM puzzle_stats", &[])
                .await?
                .len(),
            2
        );
        db.batch_execute(r#"DELETE FROM matches WHERE id='first'; SELECT pg_advisory_unlock_all();
                   INSERT INTO game_releases(number,commit_sha,notes,notes_id)
                      SELECT n,'revision','{"title":"Same","changes":["Reworded"]}',n::text FROM generate_series(1,2)n;
                   INSERT INTO game_release_changes SELECT notes_id,number FROM game_releases"#)
            .await?;
        upgrade_before_retirement(&config).await?;
        rejected(upgrade(&config).await, "Verify the archive");
        assert_eq!(db.query("SELECT 1 FROM game_release_changes JOIN game_releases USING(number) WHERE notes->'changes'->>0='Reworded'",&[]).await?.len(),2);
        puzzle_counts(&db, 2).await?;
        const SAVE: &str = r#"UPDATE matches SET data='{"puzzle":"one","revision":7,"puzzleRewinds":3}' WHERE id='again'"#;
        db.batch_execute("BEGIN").await?;
        db.batch_execute(SAVE).await?;
        db.batch_execute("ROLLBACK").await?;
        puzzle_counts(&db, 2).await?;
        db.batch_execute(SAVE).await?;
        db.batch_execute(SAVE).await?;
        puzzle_counts(&db, 3).await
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

// tests/server/initialize.test.ts:167
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn a_serving_replica_can_keep_its_lease_while_the_catalog_is_published_once() {
    isolated(|config| async move {
        let db = v28(&config).await?;
        db.batch_execute(
            "DROP TABLE puzzle_catalog; DELETE FROM netrunner_migrations WHERE version>=12;
                  SELECT pg_advisory_lock_shared(hashtext('netrunner'),hashtext(current_schema()))",
        )
        .await?;
        // The catalog commits before the v27 writer transition, which
        // cannot proceed while the legacy replica holds its shared lease.
        rejected(upgrade(&config).await, "Stop the active");
        rejected(verify_fixture(&db).await, "trace7-init");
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

async fn snapshot(db: &Client) -> Setup<Vec<(String, String, i32)>> {
    Ok(db
        .query(
            "SELECT id,xmin::text,(summary).activity::int FROM matches
                    WHERE summary IS DISTINCT FROM NULL ORDER BY id",
            &[],
        )
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect())
}

// tests/server/initialize.test.ts:37
#[test]
#[ignore = "requires checkout-local PostgreSQL"]
fn a_cancelled_backfill_resumes_at_its_first_uncommitted_batch_without_blocking_moves() {
    isolated(|config| async move {
        let db = v28(&config).await?;
        db.batch_execute(
            r#"DELETE FROM netrunner_migrations WHERE version >= 25;
            DROP FUNCTION record_match_summary() CASCADE;
            DROP TYPE match_summary CASCADE;
            INSERT INTO matches(id,c,r,data)
             SELECT lpad(n::text,3,'0'),'AI','guest','{"at":1}' FROM generate_series(1,200)n;
            CREATE FUNCTION slow_match() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN
              PERFORM pg_sleep(3);
              RETURN NEW;
            END $$;
            CREATE TRIGGER slow_match BEFORE UPDATE ON matches FOR EACH ROW WHEN(OLD.id='100')
                EXECUTE FUNCTION slow_match();"#,
        )
        .await?;
        db.batch_execute("BEGIN; UPDATE matches SET data=data WHERE id='001'")
            .await?;
        let error = sql_error(upgrade(&config).await, "55P03");
        assert!(
            error
                .as_db_error()
                .unwrap()
                .message()
                .contains("could not obtain lock")
        );
        db.batch_execute("ROLLBACK").await?;
        let owner = primary(&config, None).await?;
        let pid: i32 = owner
            .query_one("SELECT pg_backend_pid()", &[])
            .await?
            .get(0);
        let worker = tokio::spawn(initialize_fixture(owner, false));
        // Observe the second batch directly, independent of local execution speed.
        while !db
            .query_one(
                "SELECT EXISTS(SELECT FROM pg_stat_activity WHERE pid=$1 AND wait_event='PgSleep')",
                &[&pid],
            )
            .await?
            .get::<_, bool>(0)
        {
            assert!(
                !worker.is_finished(),
                "owner finished before the second batch"
            );
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        db.batch_execute(
            r#"DO $$ BEGIN
          LOCK TABLE matches IN ROW EXCLUSIVE MODE NOWAIT;
          UPDATE matches SET data='{"at":1,"lastActiveAt":9}' WHERE id='200';
        END $$"#,
        )
        .await?;
        sql_error(worker.await.unwrap(), "57014");
        rejected(verify_fixture(&db).await, "trace7-init");
        let partial = snapshot(&db).await?;
        assert_eq!(partial.len(), 65);
        assert_eq!(partial[64].2, 9);
        db.batch_execute("DROP TRIGGER slow_match ON matches")
            .await?;
        db.batch_execute("BEGIN; SELECT id FROM matches WHERE id='001' FOR UPDATE")
            .await?;
        let peer = v28(&config).await?;
        db.batch_execute("ROLLBACK").await?;
        let complete = snapshot(&peer).await?;
        assert_eq!(complete.len(), 200);
        assert_eq!(complete[..64], partial[..64]);
        assert_eq!(complete.last(), partial.last());
        assert!(complete[..199].iter().all(|r| r.2 == 1));
        upgrade_before_retirement(&config).await?;
        rejected(upgrade(&config).await, "Verify the archive");
        assert_eq!(snapshot(&db).await?, complete);
        Ok(())
    });
}
