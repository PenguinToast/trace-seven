use super::*;
use crate::native::testdb;

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn backfill_skips_foreground_locks_and_rechecks_games_before_retry() {
    testdb::schema(|mut db, config| async move {
        db.batch_execute(
            "INSERT INTO matches(id,c,r,data) VALUES
             ('room','left','right','{\"room\":\"table\"}'),
             ('raid','AI','raider','{\"heist\":{}}'),
             ('puzzle','AI','solver','{\"puzzle\":\"edition\"}'),
             ('watch','AI','watcher','{}'),
             ('invalid','AI','player','{}'),
             ('expired','AI','guest','{\"guestExpiresAt\":1}'),
             ('finished','AI','player','{\"winner\":\"runner\"}');",
        )
        .await
        .unwrap();
        let mut busy = testdb::connect(&config).await;
        let foreground = busy.transaction().await.unwrap();
        foreground.batch_execute(
            "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account:right',0));
             SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':native-heist:raider',0));
             SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle:solver'),hashtext('edition'));
             SELECT FROM matches WHERE id='watch' FOR UPDATE;",
        ).await.unwrap();

        // The room's second owner, either special mode and a racing watch
        // must not queue the worker or mask the remaining invalid recording.
        let mut report = Report::default();
        timeout(Duration::from_secs(5), copy(&mut db, &mut report))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(report.passed, 0);
        assert_eq!(report.blocked["busy"], 4);
        assert_eq!(report.blocked["unsupported"], 1);
        assert_eq!(report.blocked.len(), 2);
        foreground.batch_execute(
            "INSERT INTO native_matches VALUES ('watch','{}',ARRAY['watcher'],1);
             UPDATE matches SET data='{\"heistAbandoned\":true}' WHERE id='raid';
             UPDATE matches SET data='{\"openExpiresAt\":1}' WHERE id='room';
             UPDATE matches SET data='{\"guestExpiresAt\":1}' WHERE id='puzzle';",
        ).await.unwrap();
        foreground.commit().await.unwrap();

        let mut retry = Report::default();
        copy(&mut db, &mut retry).await.unwrap();
        assert_eq!(retry.passed, 0);
        assert_eq!(retry.blocked.len(), 1);
        assert_eq!(retry.blocked["unsupported"], 1);
        assert_eq!(
            db.query_one("SELECT count(*) FROM native_matches", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            1
        );
    })
    .await;
}
