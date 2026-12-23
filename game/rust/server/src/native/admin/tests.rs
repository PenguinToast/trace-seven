mod access;
mod directory;
use super::{directory, user_id};
use serde_json::json;

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn merged_history_keeps_expiry_and_account_links_private() {
    crate::native::testdb::isolated(exercise).await;
}

async fn exercise(mut db: tokio_postgres::Client) {
    let tx = db.transaction().await.unwrap();
    tx.batch_execute(r#"
            INSERT INTO accounts(owner,username,recovery,profile) VALUES
                ('private-owner','Alicia','private-recovery','{}');
            INSERT INTO matches(id,c,r,data)
              SELECT id, 'private-owner','AI', json_build_object(
                'id',id,'at',5,'title','Training','revision',1,'branch',0,
                'seats',jsonb_build_object('corp',jsonb_build_object('name','Alice'),
                    'runner',jsonb_build_object('name','Apprentice')),
                'winner',CASE WHEN id NOT IN ('gone','imported') THEN 'corp' END,
                'replayExpired',id='pruned','openExpiresAt',CASE WHEN id='gone' THEN 1 END,
                'seed','private-seed')::text
              FROM unnest(ARRAY['gone','prior','imported','pruned']) id;
            INSERT INTO native_matches(id,data,owners,updated)
              SELECT id, jsonb_build_object(
                'id',id,'at',10,'lastActiveAt',20,'title','100% hidden','revision',2,'branch',1,
                'room',CASE WHEN id='imported' THEN 'private-room' END,
                'seats',jsonb_build_object('corp',jsonb_build_object('owner','private-owner','name','Alice'),
                    'runner',jsonb_build_object('owner','AI','name','Apprentice')),
                'winner',CASE WHEN id='due' THEN 'runner' END,'replayExpiresAt',1,
                'guestExpiresAt',CASE WHEN id='removed' THEN 1 END,
                'seed','private-seed'), ARRAY['private-owner'],20
              FROM unnest(ARRAY['imported','due','removed']) id;
        "#).await.unwrap();

    let users = directory(&tx, &json!({"section":"users","page":0,"query":"@Alicia"}))
        .await
        .unwrap();
    let account = &users["users"][0];
    assert_eq!(account["id"], user_id("private-owner"));
    assert_eq!(account["games"], 4);

    let live = directory(&tx, &json!({"section":"live","query":"%","page":0}))
        .await
        .unwrap();
    assert_eq!(live["total"], 1);
    let table = &live["games"][0];
    assert_eq!(table["id"], "imported");
    assert_eq!(table["corpId"], account["id"]);
    assert_eq!(table["online"], 0);
    assert_eq!(table["lastActiveAt"], 20);
    assert_eq!(table["private"], true);
    assert!(!live.to_string().contains("private-"));

    let mut request = json!({"section":"replays","query":"@aLICE","page":99,"sort":"activity"});
    let retained = directory(&tx, &request).await.unwrap();
    assert_eq!(retained["total"], 2);
    assert_eq!(retained["games"][1]["id"], "prior");
    assert_eq!(retained["games"][1]["solo"], true);
    request["user"] = account["id"].clone();
    request["outcome"] = "finished".into();
    request["kind"] = "solo".into();
    let history = directory(&tx, &request).await.unwrap();
    assert_eq!(history["account"], *account);
    assert_eq!(history["total"], 3);
    assert_eq!(
        history["games"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|g| g["expired"] == true)
            .count(),
        2
    );
    request["query"] = "missing".into();
    let empty = directory(&tx, &request).await.unwrap();
    assert_eq!(empty["account"], *account);
    assert_eq!(empty["games"], json!([]));
    request["user"] = "0".repeat(64).into();
    assert!(directory(&tx, &request).await.is_err());
}
