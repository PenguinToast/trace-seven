//! Native game and account histories share a cutoff while expiry and the
//! observer's authority are always evaluated at the current time.
mod old_writer;
mod pinned;

use super::super::PAGE;
use crate::native::{
    now,
    testdb::{Node, Peer, replicas},
};
use serde_json::{Value, json};
use tokio::time::{Duration, sleep, timeout};
use tokio_postgres::Client;

struct Fixture {
    admin: Peer,
    corp: Peer,
    id: String,
}

async fn open(db: &Client, node: &Node) -> Fixture {
    let admin = node.member("Moderator").await;
    let corp = node.member("Alice").await;
    let runner = node.member("Bob").await;
    db.execute(
        "INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Moderator'",
        &[],
    )
    .await
    .unwrap();
    let room = corp
        .send(
            "room",
            json!({"format":"starter","side":"corp","private":true,"title":"Hidden 100% room"}),
        )
        .await;
    runner
        .send("join", json!({"room":room,"side":"runner"}))
        .await;
    for seat in [&corp, &runner] {
        seat.send("ready", json!({"room":room,"ready":true})).await;
    }
    let board = corp.send("inspect", json!({"room":room})).await;
    Fixture {
        admin,
        corp,
        id: board["match"].as_str().unwrap().to_owned(),
    }
}

fn fields(section: &str, mut args: Value) -> Value {
    args["section"] = section.into();
    let object = args.as_object_mut().unwrap();
    object.entry("page").or_insert(0.into());
    object.entry("query").or_insert("".into());
    args
}

impl Fixture {
    async fn page(&self, section: &str, args: Value) -> Value {
        self.admin
            .send("adminDirectory", fields(section, args))
            .await
    }
    async fn invalid(&self, section: &str, args: Value) {
        self.admin
            .reject("adminDirectory", fields(section, args), "Invalid request")
            .await;
    }
    async fn data(&self, db: &Client) -> Value {
        db.query_one("SELECT data FROM native_matches WHERE id=$1", &[&self.id])
            .await
            .unwrap()
            .get(0)
    }
    async fn move_and_watch(&self, kind: &str) -> Value {
        let before = self.corp.send("watch", json!({"match":self.id})).await;
        let key = if kind == "concede" {
            json!("concede")
        } else {
            before["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == kind)
                .unwrap()["key"]
                .clone()
        };
        self.corp.send("move",json!({"match":self.id,"revision":before["brief"]["revision"],"branch":before["brief"]["branch"],"key":key})).await;
        self.corp.send("watch", json!({"match":self.id})).await
    }
}

async fn save(db: &Client, template: &Value, id: &str, patch: Value) {
    let mut g = template.clone();
    g["id"] = id.into();
    g.as_object_mut()
        .unwrap()
        .extend(patch.as_object().unwrap().clone());
    let owners = ["corp", "runner"].map(|s| g["seats"][s]["owner"].as_str().unwrap());
    db.execute(
        "INSERT INTO native_matches(id,data,owners,updated) VALUES($1,$2,$3,0)",
        &[&id, &g, &&owners[..]],
    )
    .await
    .unwrap();
}
fn values(page: &Value, group: &str, key: &str) -> Vec<Value> {
    page[group]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r[key].clone())
        .collect()
}
fn ids(page: &Value) -> Vec<Value> {
    values(page, "games", "id")
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_stalled_report_read_does_not_block_gameplay() {
    replicas(async |db,node,_|{
        let table=open(&db,&node).await;
        db.batch_execute("BEGIN; LOCK TABLE bug_reports IN ACCESS EXCLUSIVE MODE").await.unwrap();
        let reports=table.page("reports",json!({}));
        tokio::pin!(reports);
        let play=async {
            timeout(Duration::from_secs(4),async{
                while db.query_opt("SELECT 1 FROM pg_locks WHERE relation='bug_reports'::regclass AND NOT granted AND pg_backend_pid() = ANY(pg_blocking_pids(pid)) LIMIT 1",&[]).await.unwrap().is_none() {
                    sleep(Duration::from_millis(10)).await;
                }
            }).await.expect("directory never reached the reports");
            let state=timeout(Duration::from_secs(3),table.move_and_watch("keep")).await.expect("directory blocked gameplay");
            assert_eq!(state["brief"]["revision"],1);
        };
        tokio::select! {
            _=&mut reports=>panic!("directory bypassed its table lock"),
            ()=play => (),
        }
        db.batch_execute("ROLLBACK").await.unwrap();
        assert_eq!(reports.await["reports"],json!([]));
        db.execute("DELETE FROM admin_accounts",&[]).await.unwrap();
        table.admin.reject("adminDirectory",fields("live",json!({})),"Admin access required").await;
    }).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn account_links_and_recording_expiry_survive_renames_and_page_changes() {
    replicas(async |db,node,_|{
        let t=open(&db,&node).await;
        let live=t.data(&db).await;
        let mut solo=live.clone();
        solo.as_object_mut().unwrap().remove("room");
        solo["title"]="Training".into();
        solo["at"]=1.into();
        solo["seats"]["runner"]=json!({"name":"Apprentice","owner":"AI","ready":true});
        let games:Vec<_>=(0..PAGE).map(|i|format!("game-{i:03}")).collect();
        for name in &games{save(&db,&solo,name,json!({"winner":"corp"})).await;}
        save(&db,&solo,"pruned",json!({"winner":"corp","replayExpired":true})).await;
        save(&db,&solo,"due",json!({"winner":"corp","replayExpiresAt":2})).await;
        let mut guest=solo.clone();
        let corp=&mut guest["seats"]["corp"];
        corp["owner"]="anonymous".into();corp["name"]="Guest".into();corp["account"]=false.into();
        save(&db,&guest,"current",json!({})).await;
        save(&db,&guest,"gone",json!({"guestExpiresAt":2})).await;
        let users=t.page("users",json!({})).await;
        let account=|name:&str|users["users"].as_array().unwrap().iter().find(|u|u["name"]==name).unwrap();
        assert_eq!(account("Moderator")["role"],"admin");
        let alice=account("Alice");
        assert_eq!(alice["role"],"player");
        assert_eq!(alice["games"],PAGE+3);
        let public=t.page("live",json!({})).await;
        assert_eq!(public["total"],2);
        assert_eq!(ids(&public),vec![json!(t.id),json!("current")]);
        let first=&public["games"][0];
        assert_eq!(first["private"],true);
        assert_eq!(first["corpId"],alice["id"]);
        let current=&public["games"][1];
        assert_eq!(current["solo"],true);
        assert!(current.get("corpId").is_none()&&current.get("online").is_none());
        assert_eq!(ids(&t.page("replays",json!({"query":"%"})).await).len(),1);
        assert_eq!(t.page("replays",json!({"query":"@bOB"})).await["games"][0]["id"],t.id);
        let response=json!({"users":users["users"],"games":public["games"]}).to_string();
        for secret in [&live["seed"],&live["room"],&live["seats"]["corp"]["owner"],&json!("offworld_office")]{
            assert!(!response.contains(secret.as_str().unwrap()));
        }
        let first=t.page("replays",json!({})).await;
        let next=t.page("replays",json!({"page":1})).await;
        assert_eq!(first["total"],PAGE+2);
        assert_eq!(first["more"],true);
        assert_eq!(next["more"],false);
        let mut expected=vec![json!(t.id)];
        expected.extend(games.iter().rev().map(|id|json!(id)));
        expected.push(json!("current"));
        assert_eq!([ids(&first),ids(&next)].concat(),expected);
        db.execute("UPDATE accounts SET username='Alicia' WHERE username='Alice'",&[]).await.unwrap();
        let history=t.page("replays",json!({"user":alice["id"],"query":"training","outcome":"finished","kind":"solo","page":1})).await;
        assert_eq!(history["account"]["name"],"Alicia");
        assert_eq!(history["account"]["id"],alice["id"]);
        assert_eq!(history["total"],PAGE+2);
        assert_eq!(history["account"]["games"],alice["games"]);
        assert_eq!(ids(&history).len(),2);
        assert!(history["games"].as_array().unwrap().iter().all(|g|g["corpId"]==alice["id"] && g["corp"]=="Alice"));
        let pruned=t.page("replays",json!({"user":alice["id"],"query":"pruned"})).await;
        assert_eq!(values(&pruned,"games","expired"),vec![json!(true)]);
        let missing=t.page("replays",json!({"user":alice["id"],"query":"unknown","page":99})).await;
        assert_eq!(missing["account"]["games"],alice["games"]);
        assert_eq!(json!([missing["total"],missing["page"],missing["more"],missing["games"]]),json!([0,0,false,[]]));
        t.admin.reject("adminDirectory",fields("replays",json!({"user":"0".repeat(64)})),"unavailable").await;
        let before=t.page("replays",json!({"asOf":1})).await;
        save(&db,&solo,"later",json!({"at":2})).await;
        let after=t.page("replays",json!({"asOf":before["asOf"],"page":99999999})).await;
        assert_eq!(json!([after["total"],after["page"],after["more"]]),json!([PAGE+1,1,false]));
        assert_eq!([ids(&before),ids(&after)].concat(),expected[1..]);
        assert_eq!(t.page("replays",json!({})).await["total"],PAGE+3);
    }).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn live_activity_filters_precede_pagination_and_undated_games_use_deal_time() {
    replicas(async |db, node, _| {
        let t = open(&db, &node).await;
        let mut public = t.data(&db).await;
        let time = now();
        public["publicSeats"] = true.into();
        public["at"] = (time - 3_600_000).into();
        public["lastActiveAt"] = (time - 60_000).into();
        let games: Vec<_> = (0..PAGE).map(|i| format!("recent-{i:03}")).collect();
        for id in &games {
            save(&db, &public, id, json!({})).await;
        }
        save(
            &db,
            &public,
            "resumed",
            json!({"publicSeats":null,"listed":true,"at":1,"lastActiveAt":time}),
        )
        .await;
        save(
            &db,
            &public,
            "legacy",
            json!({"at":time-1_200_000,"lastActiveAt":null}),
        )
        .await;
        save(&db, &public, "expired", json!({"openExpiresAt":time})).await;
        save(&db, &public, "finished", json!({"winner":"runner"})).await;
        let mut filter = json!({"query":"@alice","kind":"public","recent":true});
        let first = t.page("live", filter.clone()).await;
        filter["page"] = 99.into();
        filter["asOf"] = first["asOf"].clone();
        let last = t.page("live", filter).await;
        assert_eq!(
            json!([first["total"], last["total"], last["page"]]),
            json!([PAGE + 1, PAGE + 1, 1])
        );
        let mut expected = vec![json!("resumed")];
        expected.extend(games.iter().rev().map(|id| json!(id)));
        assert_eq!([ids(&first), ids(&last)].concat(), expected);
        let newest = t
            .page("live", json!({"kind":"public","sort":"newest"}))
            .await;
        assert_eq!(newest["games"][0]["id"], "legacy");
        assert_eq!(newest["games"][0]["lastActiveAt"], newest["games"][0]["at"]);
        assert_eq!(
            ids(&t.page("live", json!({"kind":"private"})).await),
            vec![json!(t.id)]
        );
        let finished = t
            .page("replays", json!({"outcome":"finished","sort":"activity"}))
            .await;
        assert_eq!(ids(&finished), vec![json!("finished")]);
        assert!(finished["games"][0].get("online").is_none());
        let ongoing = t
            .page("replays", json!({"outcome":"live","sort":"oldest"}))
            .await;
        assert_eq!(ongoing["total"], PAGE + 3);
        assert_eq!(ongoing["games"][0]["id"], "resumed");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn tied_creation_times_are_inclusive_and_closing_the_last_row_clamps_paging() {
    replicas(async |db,node,_|{
        let t=open(&db,&node).await;
        let cutoff=now() as i64-60_000;
        let count=PAGE+1;
        db.execute("INSERT INTO accounts(owner,username,recovery,profile,created)
            SELECT 'test-'||i,'Visitor'||i,'unused','{}',to_timestamp($1::bigint/1000.0)+interval '999 microseconds'
            FROM generate_series(1,$2::int) i",&[&cutoff,&count]).await.unwrap();
        let users=t.page("users",json!({"query":"visitor","asOf":cutoff})).await;
        assert_eq!(users["asOf"],cutoff);
        assert_eq!(users["total"],count);
        assert_eq!(users["users"].as_array().unwrap().len(),PAGE as usize);
        let next=t.page("users",json!({"query":"visitor","page":1,"asOf":users["asOf"]})).await;
        assert_eq!(next["users"].as_array().unwrap().len(),1);
        let mut all=values(&users,"users","id");all.extend(values(&next,"users","id"));
        let mut unique=std::collections::HashSet::new();
        for user in all {assert!(unique.insert(user));}
        assert_eq!(unique.len(),count as usize);
        let named=t.page("users",json!({"query":"visitor","kind":"player","sort":"name","page":1})).await;
        assert_eq!(values(&named,"users","name"),vec![json!("Visitor9")]);
        assert_eq!(values(&t.page("users",json!({"kind":"admin"})).await,"users","name"),vec![json!("Moderator")]);
        for (section,filter) in [
            ("users",json!({"asOf":-1})),("users",json!({"sort":"activity"})),
            ("live",json!({"kind":"player"})),("live",json!({"outcome":"finished"})),("replays",json!({"recent":true}))
        ] {t.invalid(section,filter).await;}
        db.execute(r#"INSERT INTO bug_reports(id,reporter,description,context,created_at)
          SELECT 'TS-'||lpad(i::text,3,'0'),'old','Sample','{"page":"home"}',
          to_timestamp($1::bigint/1000.0)+interval '999 microseconds' FROM generate_series(1,$2::int) i"#,&[&cutoff,&count]).await.unwrap();
        let first=t.page("reports",json!({"asOf":cutoff})).await;
        assert_eq!(first["total"],count);
        assert_eq!(first["more"],true);
        db.execute(r#"INSERT INTO bug_reports(id,reporter,description,context,created_at)
          VALUES ('TS-later','new','Sample','{"page":"home"}',to_timestamp($1::bigint/1000.0))"#,&[&(cutoff+1)]).await.unwrap();
        let last=t.page("reports",json!({"asOf":first["asOf"],"page":1})).await;
        assert_eq!(values(&last,"reports","id"),vec![json!("TS-001")]);
        assert_eq!(t.page("reports",json!({"sort":"oldest","kind":"general"})).await["reports"][0]["id"],"TS-001");
        assert_eq!(t.page("reports",json!({"kind":"match"})).await["total"],0);
        assert_eq!(t.page("reports",json!({})).await["total"],count+1);
        t.admin.send("adminCloseReport",json!({"report":"TS-001"})).await;
        let clamped=t.page("reports",json!({"asOf":cutoff,"page":1})).await;
        assert_eq!(json!([clamped["page"],clamped["total"],clamped["more"]]),json!([0,PAGE,false]));
        assert_eq!(clamped["reports"],first["reports"]);
        assert_eq!(t.page("reports",json!({"asOf":cutoff,"closed":true})).await["total"],0);
        let closed=t.page("reports",json!({"closed":true,"query":"sample","page":99})).await;
        assert_eq!(json!([closed["page"],closed["total"],closed["reports"][0]["id"]]),json!([0,1,"TS-001"]));
    }).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn report_links_follow_the_recorded_cursor_while_resolution_preserves_contents() {
    replicas(async |db,node,_|{
        let t=open(&db,&node).await;
        let end=t.move_and_watch("concede").await;
        let report=t.corp.send("reportBug",json!({"page":"replay","width":320,"height":568,"description":"Error at the opening deal.",
            "position":{"match":t.id,"branch":end["brief"]["branch"],"step":end["step"],"move":0,"perspective":"corp"}})).await;
        t.corp.reject("adminCloseReport",json!({"report":report}),"Admin access required").await;
        let rev=end["step"].as_i64().unwrap() as i32;
        db.execute("UPDATE native_steps SET frame=''::bytea WHERE id=$1 AND rev=$2",&[&t.id,&rev]).await.unwrap();
        db.execute("UPDATE accounts SET username='Alicia' WHERE username='Alice'",&[]).await.unwrap();
        let mut opened=t.page("reports",json!({"query":"@alicia"})).await["reports"][0].clone();
        assert_eq!(opened["id"],report);
        assert_eq!(opened["user"],t.page("users",json!({"query":"Alicia"})).await["users"][0]["id"]);
        assert_eq!(opened["context"]["position"]["revision"],0);
        assert_eq!(opened["context"]["position"]["recorded"],true);
        assert_eq!(opened["context"]["position"]["status"],"finished");
        let closed=t.admin.send("adminCloseReport",json!({"report":report})).await;
        assert_eq!(t.admin.send("adminCloseReport",json!({"report":report})).await,closed);
        assert_eq!(t.page("reports",json!({})).await["reports"],json!([]));
        opened["closed"]=closed;
        assert_eq!(t.page("reports",json!({"closed":true,"query":t.id,"kind":"match"})).await["reports"],json!([opened]));
        db.execute("UPDATE native_steps SET frame=''::bytea WHERE id=$1",&[&t.id]).await.unwrap();
        assert_eq!(t.page("reports",json!({"closed":true})).await["reports"][0]["context"]["position"]["recorded"],false);
        db.execute("DELETE FROM native_matches WHERE id=$1",&[&t.id]).await.unwrap();
        assert_eq!(t.page("reports",json!({"closed":true})).await["reports"][0]["context"]["position"]["status"],"expired");
    }).await;
}
