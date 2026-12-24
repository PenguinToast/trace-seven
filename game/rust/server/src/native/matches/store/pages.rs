//! Match history is a fresh seat-specific projection, even when the result
//! outlives its recording or a different connection changes a rematch vote.
use super::{PAGE, lobby};
use crate::native::testdb::{self, Peer};
use serde_json::{Value, json};

async fn page(p: &Peer, query: &str, status: u8, index: u8) -> Value {
    p.send(
        "matchHistory",
        json!({"query":query,"status":status,"page":index}),
    )
    .await
}
fn ids(p: &Value) -> Vec<Value> {
    p["games"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].clone())
        .collect()
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn retained_scorecards_are_branch_and_seat_scoped_while_profile_links_remain_live() {
    testdb::replicas(|db,node,_| Box::pin(async move{
        let corp=node.member("SeatedCorp").await;
        let runner=node.member("SeatedRunner").await;
        let c=&corp.identity.owner;
        let r=&runner.identity.owner;
        let mut m=json!({
            "id":"expired","title":"Saved result","at":1,"room":"gone","winner":"runner",
            "seats":{"corp":{"owner":c,"name":"SeatedCorp","account":true},"runner":{"owner":r,"name":"SeatedRunner","account":true}},
            "branch":2,"revision":12,"replayExpired":true,"votes":["runner"],"shares":["corp"],"grantedView":"corp",
            "identities":{"corp":"jinteki_personal_evolution","runner":"other"},
            "printings":{"jinteki_personal_evolution":"31050","abagnale":"private-pin"},
            "scorecards":{"branch":2,"corp":{"corp":{"draws":8},"runner":{}},"runner":{"corp":{},"runner":{"spent":7}}},
            "seed":"private-seed","messages":[{"text":"private-message"}]
        });
        db.execute("INSERT INTO native_archives(kind,id,metadata,payload)
           VALUES ('match','expired',jsonb_build_object('c',$1::text,'r',$2::text,'data',$3::text,'puzzle',null),'')",&[c,r,&m.to_string()]).await.unwrap();
        db.execute("INSERT INTO player_cards(owner,privacy,revision,link_key) VALUES ($1,$2,1,'current-link')",&[r,&json!({"audience":"public"})]).await.unwrap();
        for (p,side,link) in [(&corp,"corp",Some("current-link")),(&runner,"runner",None)]{
            let row=&page(p,"",0,0).await["games"][0];
            assert_eq!(row["replayExpired"],true,"{row}");
            assert!(row.get("grantedView").is_none());
            assert_eq!(row["opponent"]["rematch"],false);
            assert_eq!(row["opponent"]["profileKey"].as_str(),link);
            assert_eq!(row["totals"],m["scorecards"][side]);
            assert_eq!(row["identityPrintings"],json!({"jinteki_personal_evolution":"31050"}));
            for private in ["private-","scorecards","seats"]{assert!(!row.to_string().contains(private));}
        }
        db.execute("UPDATE player_cards SET privacy=$1 WHERE owner=$2",&[&json!({"audience":"link"}),r]).await.unwrap();
        assert!(page(&corp,"",0,0).await["games"][0]["opponent"].get("profileKey").is_none());
        m["branch"]=3.into();
        db.execute("UPDATE native_archives SET metadata=jsonb_set(metadata,'{data}',to_jsonb($1::text))
           WHERE kind='match' AND id='expired'",&[&m.to_string()]).await.unwrap();
        assert!(page(&runner,"",0,0).await["games"][0].get("totals").is_none());
    })).await;
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn history_has_stable_ties_cutoffs_and_seat_scoped_search_across_devices() {
    testdb::replicas(|db,left,right| Box::pin(async move{
        let player=left.member("Alice").await;
        let rival=left.member("Renee").await;
        let mut corp=player.socket().await;
        let mut runner=rival.socket().await;
        let (_,id)=corp.deal(&mut runner,false).await;
        corp.play(&id,"concede").await;
        let old:Value=db.query_one("UPDATE native_matches SET data=jsonb_set(jsonb_set(data,'{at}','1'),'{seats,runner,name}',to_jsonb('Renée'::text)) WHERE id=$1 RETURNING data",&[&id.as_str().unwrap()]).await.unwrap().get(0);
        let active=player.send("solo",json!({"side":"corp","runId":"lessons","lesson":"corpIntro","level":0})).await;
        player.send("solo",json!({"puzzle":"pocket-change"})).await;
        let mut ordered=vec![active.clone()];
        for i in (0..PAGE).rev() {
            let chapter=format!("chapter-{i:03}");
            let game=json!({"id":chapter,"title":"Chapter","at":2,"revision":1,"branch":0,"winner":"runner","replayExpired":true,
                "campaign":"second-shift","chapter":4,"runId":"older-run","winCondition":"points","head":-1,"seed":"","score":{},
                "seats":{"corp":{"owner":player.identity.owner,"name":"Alice","account":true},"runner":{"owner":"AI","name":"AI","account":false}}});
            db.execute("INSERT INTO native_matches(id,data,owners,updated) VALUES($1,$2,ARRAY[$3::text],2)",&[&chapter,&game,&player.identity.owner]).await.unwrap();
            ordered.push(chapter.into());
        }
        ordered.push(id.clone());
        let owner=right.resume(&player);
        let stranger=left.member("Clara").await;
        let first=page(&owner,"",0,0).await;
        assert!(!lobby(&db,&player.identity.owner).await.unwrap().iter().any(|g|g["id"]==id));
        assert_eq!(first["counts"],json!([PAGE+2,1,PAGE+1,0]));
        assert_eq!(ids(&first).len(),PAGE);
        let last=page(&owner,"",0,20).await;
        assert_eq!(last["page"],1);
        assert_eq!([ids(&first),ids(&last)].concat(),ordered);
        assert_eq!(ids(&page(&owner,"",1,0).await),[active]);
        let found=page(&owner,"renee syndicate defeat",2,0).await;
        assert_eq!(found["counts"],json!([1,0,1,0]));
        assert_eq!(found["games"][0]["id"],id);
        assert_eq!(found["games"][0]["opponent"]["name"],"Renée");
        assert_eq!(found["games"][0]["side"],"corp");
        for secret in [old["seed"].as_str().unwrap(),"offworld_office"]{assert!(!found.to_string().contains(secret));}
        assert_eq!(page(&owner,"offworld",0,0).await["counts"][0],0);
        assert_eq!(page(&rival,"victory",0,0).await["games"][0]["side"],"runner");
        assert_eq!(page(&stranger,"",0,0).await["counts"],json!([0,0,0,0]));
        let attempt=json!({"runId":"older-run","chapter":4});
        assert_eq!(owner.send("chapterAttempt",attempt.clone()).await["id"],ordered[1]);
        assert_eq!(rival.send("chapterAttempt",attempt).await,Value::Null);
        db.execute("UPDATE native_matches SET data=jsonb_set(data,'{votes}',$1) WHERE id=$2",&[&json!(["runner"]),&id.as_str().unwrap()]).await.unwrap();
        assert_eq!(page(&owner,"renee",0,0).await["games"][0]["opponent"]["rematch"],true);
        let newer=player.send("solo",json!({"side":"corp","runId":"lessons","level":0})).await;
        let next=owner.send("matchHistory",json!({"query":"","status":0,"page":1,"asOf":first["asOf"]})).await;
        assert_eq!(next["counts"],first["counts"]);
        assert_eq!(ids(&next),ids(&last));
        assert_eq!(page(&owner,"",0,0).await["games"][0]["id"],newer);
        owner.reject("matchHistory",json!({"query":"","status":0,"page":1,"asOf":-1}),"").await;
    })).await;
}
