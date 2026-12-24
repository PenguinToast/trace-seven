use super::*;
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;

fn frame(rev: i32, preference: bool) -> Vec<u8> {
    let seat = json!({"identity":{"uid":"identity"},"deck":0,"hand":[],"discard":[],"scored":[],"other":[]});
    let mut board = json!({
        "side":{"$v":[5,"corp",2,"runner"]},"active":"corp","decision":"corp","turn":1,
        "phase":"action","rig":[],"servers":[],"corp":seat,"runner":seat,"logMessages":[],"logCount":0,
    });
    let mut row =
        json!({"formatVersion":3,"reversible":false,"playback":{"kind":"opening"},"rev":rev});
    if rev > 0 {
        row["base"] = (rev - 1).into();
        if preference {
            row["playback"] = json!({"actor":"corp","kind":"preference"});
        } else {
            board["winner"] = "runner".into();
            row["playback"] = json!({"actor":"corp","kind":"concede"});
        }
    }
    row["state"] = json!({"facts":{"audience":7,"board":board}});
    row["hash"] = trace7_archive::digest(&serde_json::to_vec(&row).unwrap()).into();
    let state = row.as_object_mut().unwrap().remove("state").unwrap();
    row.as_object_mut().unwrap().remove("rev");
    row["delta"] = if rev == 0 {
        json!([state])
    } else if preference {
        json!([])
    } else {
        json!({"facts":{"board":{"winner":["runner"]}}})
    };
    let mut bytes = ZlibEncoder::new(b"T7\x03".to_vec(), Compression::fast());
    bytes.write_all(&serde_json::to_vec(&row).unwrap()).unwrap();
    bytes.finish().unwrap()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn copied_game_reports_retain_only_the_authenticated_pinned_fork() {
    replicas(async |mut db, node, _| {
        let t = open(&db, &node).await;
        let mut saved = t.data(&db).await;
        saved["version"] = "earlier".into();
        saved["branch"] = 1.into();
        saved["revision"] = 2.into();
        let tx = db.transaction().await.unwrap();
        crate::native::recordings::test_archive(&tx, &saved, vec![
            (0,-1,None,frame(0,false),true),
            (1,0,Some("corp".into()),frame(1,false),true)
        ]).await;
        tx.commit().await.unwrap();
        db.execute("UPDATE native_matches SET data=data || $2 WHERE id=$1",
            &[&t.id,&json!({"branch":1,"revision":3})]).await.unwrap();
        let position = json!({"match":t.id,"branch":0,"step":1,"revision":1,"side":"corp"});
        db.execute("INSERT INTO bug_reports(id,reporter,description,context)
            VALUES('pinned','owner','report',$1)", &[&json!({"position":position})]).await.unwrap();
        let request = json!({"match":t.id,"report":"pinned","step":0,"revision":0,"branch":1,"formatVersion":3});
        t.corp.reject("adminReplay",request.clone(),"Admin access required").await;
        t.admin.reject("adminReplay",json!({"match":t.id,"report":"other","step":1}),
            "This report has no position in this match").await;
        let inbox = t.page("reports",json!({})).await;
        assert_eq!(inbox["reports"][0]["context"]["position"]["recorded"],true);
        let tape = t.admin.send("adminReplay",request.clone()).await;
        assert_eq!(tape["branch"],0);
        assert_eq!(tape["version"],"earlier");
        assert_eq!(tape["reportedMove"],1);
        assert_eq!(tape["steps"][1]["move"]["kind"],"concede");
        let main = t.admin.send("adminReplay",json!({"match":t.id,"step":1,"formatVersion":3})).await;
        assert_eq!(main["branch"],1);
        assert_eq!(main["steps"].as_array().unwrap().len(),1);
        db.batch_execute("CREATE TEMP TABLE original AS SELECT metadata FROM native_archives WHERE kind='match'").await.unwrap();
        let restore_meta = "UPDATE native_archives SET metadata=(SELECT metadata FROM original) WHERE kind='match'";
        for (change, restore) in [
            ("UPDATE native_archives SET reported=ARRAY[0]", "UPDATE native_archives SET reported=ARRAY[0,1]"),
            ("UPDATE native_matches SET owners=ARRAY['unrelated']",
             "UPDATE native_matches SET owners=ARRAY[data#>>'{seats,corp,owner}',data#>>'{seats,runner,owner}']"),
            ("UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb(jsonb_set((metadata->>'data')::jsonb,'{head}','2')::text))",
             restore_meta),
            ("UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb(jsonb_set((metadata->>'data')::jsonb,'{openExpiresAt}','1')::text))",
             restore_meta),
            ("UPDATE native_matches SET data=jsonb_set(data,'{replayExpired}','true')",
             "UPDATE native_matches SET data=data-'replayExpired'"),
            ("INSERT INTO native_steps SELECT id,1,0,''::bytea FROM native_matches",
             "DELETE FROM native_steps WHERE rev=1"),
        ] {
            db.batch_execute(change).await.unwrap();
            let inbox = t.page("reports",json!({})).await;
            assert_eq!(inbox["reports"][0]["context"]["position"]["recorded"],false,"{change}");
            assert!(t.admin.request("adminReplay",request.clone(),"denied").await.is_err(),"{change}");
            db.batch_execute(restore).await.unwrap();
        }
        assert_eq!(t.admin.send("adminReplay",request).await,tape);
    }).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn archived_reports_resolve_a_portable_cursor_before_a_pruned_tail_without_writes() {
    replicas(async |mut db, node, _| {
        let t = open(&db, &node).await;
        let current = t.data(&db).await;
        let saved = json!({"id":"archived","branch":1,"head":2,"revision":3,"version":"earlier",
            "title":"Earlier","at":1,"winner":"runner","shares":[],"votes":[],"room":"old-room",
            "seats":{"corp":{"owner":current["seats"]["corp"]["owner"],"name":"Alice","account":true},
                     "runner":{"owner":current["seats"]["runner"]["owner"],"name":"Bob","account":true}}});
        let tx = db.transaction().await.unwrap();
        crate::native::recordings::test_archive(&tx, &saved, vec![
            (0,-1,None,frame(0,false),false),
            (1,0,Some("corp".into()),frame(1,true),false),
            (2,1,Some("corp".into()),frame(2,false),false),
            (3,2,Some("runner".into()),vec![],false)
        ]).await;
        tx.commit().await.unwrap();
        let marker = "SELECT xmin::text FROM native_archives WHERE kind='match' AND id='archived'";
        let before: String = db.query_one(marker,&[]).await.unwrap().get(0);
        let mut payload = json!({"page":"replay","width":390,"height":844,"description":"Older replay",
            "position":{"match":"archived","branch":0,"step":3,"move":1,"formatVersion":3,"perspective":"corp"}});
        t.admin.reject("reportBug",payload.clone(),"unavailable").await;
        let report = t.corp.send("reportBug",payload.clone()).await;
        let inbox = t.page("reports",json!({})).await;
        let position = &inbox["reports"][0]["context"]["position"];
        assert_eq!(position["revision"],2);
        assert_eq!(position["step"],2);
        assert_eq!(position["recorded"],true);
        let tape = t.admin.send("adminReplay",json!({"match":"archived","report":report,"formatVersion":3})).await;
        assert_eq!(tape["reportedMove"],1);
        assert_eq!(tape["steps"].as_array().unwrap().len(),2);
        for invalid in [
            json!({"step":3,"branch":0}),
            json!({"step":3,"branch":0,"move":3}),
            json!({"step":3,"branch":1,"move":1,"formatVersion":3}),
        ] {
            let mut wrong = payload.clone();
            wrong["position"]=invalid;
            wrong["position"]["match"]="archived".into();
            wrong["position"]["perspective"]="corp".into();
            t.corp.reject("reportBug",wrong,"unavailable").await;
        }
        payload["position"]["move"]=2.into();
        t.corp.reject("reportBug",payload,"unavailable").await;
        let after: String = db.query_one(marker,&[]).await.unwrap().get(0);
        assert_eq!(before,after);
    }).await;
}
