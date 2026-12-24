//! Publish, restart and rollback exercise the same isolated PostgreSQL ledger.
use super::*;
use crate::native::testdb::{connect, empty_schema, isolated, schema};
use trace7_database::native::initialize_test;

const RELEASE: &str = include_str!("../../../../database/sql/release.sql");
const RELEASE_HISTORY: &str = include_str!("../../../../database/sql/release_history.sql");

async fn record(db: &mut Client, n: i64, catalog: &[Change]) -> Vec<Value> {
    let (live, earlier) = publish(db, n, &format!("{n:040x}"), catalog).await.unwrap();
    std::iter::once(live).chain(earlier).collect()
}

async fn notes_empty(db: &Client) {
    for sql in [
        "SELECT 1 FROM game_releases",
        "SELECT 1 FROM game_release_changes",
    ] {
        assert!(db.query(sql, &[]).await.unwrap().is_empty());
    }
}

// tests/server/initialize.test.ts:347
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn skipped_releases_publish_together_once_across_same_and_different_simultaneous_builds() {
    schema(|mut db,config|async move {
        notes_empty(&db).await;
        let mut replica=connect(&config).await;
        let entries:Vec<Change>=serde_json::from_value(json!([
            {"id":"controls","title":"Controls","changes":["New controls"]},
            {"id":"preview","title":"Ice","changes":["Prototype"]},
            {"id":"draft","title":"Ice","changes":["Earlier controls"],"supersedes":"preview"},
            {"id":"costs","title":"Costs","changes":["Earlier costs"]},
            {"id":"ice","title":"Ice","changes":["Break ice","Boost strength"],"supersedes":["draft","costs"]},
            {"id":"bids","title":"Bids","changes":["Smarter bids"]},
            {"id":"more-controls","title":"Controls","changes":["New controls"],"supersedes":"controls"},
            {"id":"other","title":"Ice","changes":["Break ice","Boost strength"],"supersedes":["draft","costs"]}
        ])).unwrap();
        let first=record(&mut db,192,&entries[..1]).await;
        assert_eq!(first.len(),1);
        assert_eq!(first[0]["notes"],json!({"title":"Controls","changes":["New controls"]}));
        let (a,b)=tokio::join!(record(&mut db,196,&entries[..6]),record(&mut replica,196,&entries[..6]));
        assert_eq!(a,b);
        assert_eq!(a.len(),2);
        assert_eq!(a[0]["number"],196);
        assert_eq!(a[0]["notes"],json!({"title":"Highlights","changes":["Break ice","Boost strength","Smarter bids"]}));
        assert!(a[0]["firstLive"].as_u64().unwrap()<1<<53);
        assert_eq!(a[1],first[0]);
        assert_eq!(record(&mut db,196,&entries[..7]).await,a);
        assert!(publish(&mut db,196,&"c".repeat(40),&entries[..6]).await.unwrap_err().to_string().contains("different commit"));
        assert_eq!(record(&mut db,192,&entries[..1]).await,first);
        assert_eq!(record(&mut db,197,&entries[..4]).await[0]["notes"],json!({"title":"","changes":[]}));
        let resumed=record(&mut db,198,&entries[..7]).await;
        assert_eq!(resumed[0]["notes"],first[0]["notes"]);
        assert_eq!(resumed.last(),first.first());
        let rows=db.query("SELECT change_id,number FROM game_release_changes ORDER BY change_id",&[]).await.unwrap();
        assert_eq!(rows.iter().map(|r|(r.get::<_,&str>(0),r.get::<_,i64>(1))).collect::<Vec<_>>(),
              [("bids",196),("controls",192),("costs",196),("draft",196),("ice",196),("more-controls",198),("preview",196)]);
        let (a,b)=tokio::join!(record(&mut db,199,&entries),record(&mut replica,200,&entries));
        let changes=[a,b].iter().flat_map(|h| h[0]["notes"]["changes"].as_array().unwrap().clone()).collect::<Vec<_>>();
        assert_eq!(json!(changes),json!(["Break ice","Boost strength"]));
        for n in 201..=210 { record(&mut db,n,&entries).await; }
        let history=record(&mut db,210,&entries).await;
        assert_eq!(history.len(),8);
        assert_eq!(history[7]["notes"]["changes"],json!(["Break ice","Boost strength"]));
    }).await;
}

// tests/server/initialize.test.ts:401
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn duplicate_first_id_rolls_back_the_stamp_and_every_claim() {
    isolated(|mut db| async move {
        let entry = json!({"id":"draft","title":"Draft","changes":["A new deck"]});
        let entries = ledger_catalog(serde_json::from_value(json!([entry, entry])).unwrap());
        let e = publish(&mut db, 1, "same", &entries).await.unwrap_err();
        let sql = e
            .get_ref()
            .unwrap()
            .downcast_ref::<tokio_postgres::Error>()
            .unwrap();
        assert_eq!(sql.code().unwrap().code(), "23505");
        notes_empty(&db).await;
        assert_eq!(
            publish(&mut db, 1, "same", &entries[..1]).await.unwrap().0["notes"]["changes"],
            entry["changes"]
        );
    })
    .await;
}

async fn stamps(db: &Client, columns: &str) -> Vec<Value> {
    db.query(
        &format!("SELECT to_jsonb(t) FROM (SELECT {columns} FROM game_releases ORDER BY number)t"),
        &[],
    )
    .await
    .unwrap()
    .iter()
    .map(|r| r.get(0))
    .collect()
}

// tests/server/initialize.test.ts:414
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn legacy_editions_published_before_and_during_online_migration_are_honored() {
    empty_schema(|mut db, _|async move{
        db.batch_execute(RELEASE).await.unwrap();
        db.batch_execute(RELEASE_HISTORY).await.unwrap();
        db.batch_execute(r#"INSERT INTO game_releases(number,commit_sha,notes,notes_id) VALUES
             (191,'a','{"title":"old","changes":["old"]}','old'),(192,'a','{"title":"","changes":[]}',NULL)"#).await.unwrap();
        let before=stamps(&db,"*").await;
        initialize_test(&mut db).await.unwrap();
        assert_eq!(stamps(&db,"*").await,before);
        let row=db.query_one("SELECT change_id,number FROM game_release_changes",&[]).await.unwrap();
        assert_eq!((row.get::<_,&str>(0),row.get::<_,i64>(1)),("old",191));
        db.batch_execute(r#"INSERT INTO game_releases(number,commit_sha,notes,notes_id)
                  VALUES (193,'a','{"title":"during","changes":["during"]}','during')"#).await.unwrap();
        let entries=["old","during","fresh"].map(|s|Change{id:s.into(),title:s.into(),changes:vec![s.into()],supersedes:None});
        assert_eq!(record(&mut db,196,&entries).await[0]["notes"],json!({"title":"fresh","changes":["fresh"]}));
    }).await;
}

// tests/server/initialize.test.ts:436
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn cumulative_editions_are_normalized_only_once_including_outside_the_visible_window() {
    empty_schema(|mut db, _| async move {
        db.batch_execute(RELEASE).await.unwrap();
        db.batch_execute(
            r#"INSERT INTO game_releases(number,commit_sha,notes) VALUES
             (1,'a','{"title":"Decks","changes":["Saved decks"]}'),
             (12,'c','{"title":"Cards","changes":["Saved decks","New cards","Replay","Resume"]}');
           INSERT INTO game_releases(number,commit_sha,notes)
             SELECT n,'b','{"title":"Matches","changes":["Resume","Saved decks","Replay","Resume"]}'
                FROM generate_series(3,10)n"#,
        )
        .await
        .unwrap();
        let stamps_before = stamps(&db, "number,commit_sha,first_live").await;
        initialize_test(&mut db).await.unwrap();
        assert_eq!(
            stamps(&db, "number,commit_sha,first_live").await,
            stamps_before
        );
        let notes = stamps(&db, "notes").await;
        assert_eq!(notes.len(), 10);
        assert_eq!(
            notes[0]["notes"],
            json!({"title":"Decks","changes":["Saved decks"]})
        );
        assert_eq!(
            notes[1]["notes"],
            json!({"title":"Matches","changes":["Resume","Replay"]})
        );
        for item in &notes[2..9] {
            assert_eq!(item["notes"], json!({"title":"","changes":[]}));
        }
        assert_eq!(
            notes[9]["notes"],
            json!({"title":"Cards","changes":["New cards"]})
        );
        let entries = [Change {
            id: "preview".into(),
            title: "Preview".into(),
            changes: vec!["New cards".into()],
            supersedes: None,
        }];
        let history = record(&mut db, 13, &entries).await;
        assert_eq!(
            history
                .iter()
                .map(|r| r["number"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [13, 12, 10, 9, 8, 7, 6, 5]
        );
        assert_eq!(
            history[0]["notes"],
            json!({"title":"Preview","changes":["New cards"]})
        );
        initialize_test(&mut db).await.unwrap();
        assert_eq!(record(&mut db, 13, &entries).await, history);
    })
    .await;
}
