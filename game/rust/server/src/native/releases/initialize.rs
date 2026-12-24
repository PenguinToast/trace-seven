//! Publish, restart and rollback exercise the same isolated PostgreSQL ledger.
use super::*;
use crate::native::testdb::{connect, isolated, schema};
use trace7_database::native::initialize_test;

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

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn restart_preserves_identical_highlights_claimed_by_different_releases() {
    isolated(|mut db| async move {
        let entries = ledger_catalog(
            serde_json::from_value(json!([
                {"id":"decks","title":"Decks","changes":["Saved decks"]},
                {"id":"more-decks","title":"Decks","changes":["Saved decks"]}
            ]))
            .unwrap(),
        );
        // Some published editions carry their claim only on the release itself.
        let notes = json!({"title":"Decks","changes":["Saved decks"]});
        db.execute(
            "INSERT INTO game_releases(number,commit_sha,notes,notes_id)
             VALUES (1,$1,$2,'decks')",
            &[&format!("{:040x}", 1), &notes],
        )
        .await
        .unwrap();
        let first = record(&mut db, 1, &entries[..1]).await;
        for number in 2..=9 {
            assert_eq!(
                record(&mut db, number, &entries[..1]).await[0]["notes"],
                json!({"title":"","changes":[]})
            );
        }
        let history = record(&mut db, 10, &entries).await;
        assert_eq!(history[0]["notes"], notes);
        assert_eq!(history[0]["notes"], first[0]["notes"]);
        assert_eq!(
            history
                .iter()
                .map(|r| r["number"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [10, 9, 8, 7, 6, 5, 4, 3]
        );

        initialize_test(&mut db).await.unwrap();
        assert_eq!(record(&mut db, 10, &entries).await, history);
        assert_eq!(record(&mut db, 1, &entries[..1]).await, first);
        assert_eq!(
            record(&mut db, 11, &entries).await[0]["notes"],
            json!({"title":"","changes":[]})
        );
    })
    .await;
}
