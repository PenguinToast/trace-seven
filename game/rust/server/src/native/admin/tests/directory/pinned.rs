use super::*;
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;

// The retained fork ended at revision one. The copy only imported the
// opening, which was once again the head after a rewind.
fn frame(rev: i32) -> Vec<u8> {
    let seat = json!({"identity":{"uid":"identity"},"deck":0,"hand":[],"discard":[],"scored":[],"other":[]});
    let mut board = json!({
        "side":{"$v":[5,"corp",2,"runner"]},"active":"corp","decision":"corp","turn":1,
        "phase":"action","rig":[],"servers":[],"corp":seat,"runner":seat,"logMessages":[],"logCount":0,
    });
    let mut row =
        json!({"formatVersion":3,"reversible":false,"playback":{"kind":"opening"},"rev":rev});
    if rev == 1 {
        board["winner"] = "runner".into();
        row["base"] = 0.into();
        row["playback"] = json!({"actor":"corp","kind":"concede"});
    }
    row["state"] = json!({"facts":{"audience":7,"board":board}});
    row["hash"] = trace7_archive::digest(&serde_json::to_vec(&row).unwrap()).into();
    let state = row.as_object_mut().unwrap().remove("state").unwrap();
    row.as_object_mut().unwrap().remove("rev");
    row["delta"] = if rev == 0 {
        json!([state])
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
    replicas(async |db, node, _| {
        let t = open(&db, &node).await;
        let mut saved = t.data(&db).await;
        saved["version"] = "earlier".into();
        saved["branch"] = 1.into();
        saved["revision"] = 2.into();
        db.execute(
            "INSERT INTO matches(id,c,r,data) SELECT id,data#>>'{seats,corp,owner}',
                data#>>'{seats,runner,owner}',$2 FROM native_matches WHERE id=$1",
            &[&t.id,&saved.to_string()],
        ).await.unwrap();
        db.execute("INSERT INTO steps(id,rev,parent,side,frame,reported) VALUES
            ($1,0,-1,NULL,$2,true),($1,1,0,'corp',$3,true)", &[&t.id,&frame(0),&frame(1)]).await.unwrap();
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
        for (change, restore) in [
            ("UPDATE steps SET reported=false WHERE rev=1","UPDATE steps SET reported=true WHERE rev=1"),
            ("UPDATE matches SET c='unrelated'","UPDATE matches SET c=data::json#>>'{seats,corp,owner}'"),
            ("UPDATE matches SET data=jsonb_set(data::jsonb,'{head}','2')::text",
             "UPDATE matches SET data=jsonb_set(data::jsonb,'{head}','0')::text"),
            ("UPDATE matches SET data=jsonb_set(data::jsonb,'{openExpiresAt}','1')::text",
             "UPDATE matches SET data=(data::jsonb-'openExpiresAt')::text"),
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
    }).await;
}
