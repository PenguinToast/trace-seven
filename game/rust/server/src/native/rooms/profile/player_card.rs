//! Player profiles across account saves, live replica pushes and archived seats.
use super::*;
use crate::native::testdb::{self, Peer};
use tokio_postgres::Client;

fn policy_for(audience: &str) -> Value {
    json!({"audience":audience,"multi":false,"solo":false,"created":false,
        "skirmish":false, "identities":false,"recent":false,"totals":false})
}

async fn card(p: &Peer) -> Value {
    p.send("playerCard", json!({})).await
}

async fn share(p: &Peer, privacy: &Value, revision: i32, rotate: bool) {
    assert_eq!(
        p.send(
            "setPlayerPrivacy",
            json!({"privacy":privacy,"revision":revision,"rotate":rotate})
        )
        .await,
        revision + 1
    );
}

async fn visit(p: &Peer, key: &Value) -> Value {
    let mut args = json!({"owner":"Nightjar","name":"Nightjar"});
    if !key.is_null() {
        args["key"] = key.clone();
    }
    p.send("visitPlayerCard", args).await
}

async fn runner(p: &Peer, room: &Value) -> Value {
    p.send("inspect", json!({"room":room})).await["seats"]["runner"].take()
}

async fn listed(db: &Client, p: &Peer) -> Value {
    let (v, _) = crate::native::rooms::lobby(db, &p.identity, &[], None)
        .await
        .unwrap();
    v["rooms"][0].clone()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn profile_keys_are_opt_in_and_revoked_independently_of_art_saves() {
    testdb::replicas(|db, left, right| async move {
        let host = left.peer("Nightjar").await;
        let rival = right.peer("Rival").await;
        let guest = right.guest(&"a".repeat(64));
        let room = host
            .send(
                "room",
                json!({"format":"starter","side":"runner","private":false}),
            )
            .await;
        let private = policy_for("private");
        assert_eq!(card(&host).await["privacy"], private);
        assert!(runner(&rival, &room).await.get("profileKey").is_none());
        assert_eq!(visit(&guest, &Value::Null).await, Value::Null);
        for op in ["playerCard", "previewPlayerCard", "setPlayerPrivacy"] {
            guest.reject(op, json!({"owner":"Nightjar"}), "Sign in").await;
        }
        let public = policy_for("public");
        assert_eq!(
            rival
                .send("previewPlayerCard", json!({"owner":"Nightjar","privacy":public}))
                .await["name"],
            "Rival"
        );
        assert_eq!(
            rival.send("playerCard", json!({"owner":"Nightjar"})).await["name"],
            "Rival"
        );
        let mut bad = public.clone();
        bad["multi"] = "false".into();
        host.reject(
            "setPlayerPrivacy",
            json!({"privacy":bad,"revision":0}),
            "Invalid request",
        )
        .await;
        share(&host, &public, 0, false).await;
        host.reject(
            "setPlayerPrivacy",
            json!({"privacy":private,"revision":0}),
            "changed",
        )
        .await;
        let key = card(&host).await["key"].take();
        assert!(key.is_string());
        let seat = runner(&rival, &room).await;
        assert_eq!(seat["profileKey"], key);
        assert_eq!(seat["portrait"], "Koi");
        let listing = listed(&db, &rival).await;
        assert_eq!(listing["seats"]["runner"]["profileKey"], key);
        assert!(listing["seats"]["runner"].get("portrait").is_none());
        assert_eq!(
            visit(&guest, &key).await,
            json!({"name":"Nightjar","art":{"portrait":"Koi","banner":"Dusk"}})
        );
        let link_only = policy_for("link");
        share(&host, &link_only, 1, false).await;
        assert!(runner(&rival, &room).await.get("profileKey").is_none());
        assert_eq!(visit(&guest, &key).await, Value::Null);
        let link = card(&host).await["key"].take();
        let account =
            json!({"privacy":public,"playmat":"Station One","portrait":"Orbit","banner":"Heinlein"});
        db.execute(
            "UPDATE accounts SET profile=$1 WHERE owner='Nightjar'",
            &[&account.to_string()],
        )
        .await
        .unwrap();
        let seat = runner(&rival, &room).await;
        assert!(seat.get("profileKey").is_none());
        assert_eq!(seat["portrait"], "Orbit");
        assert_eq!(
            visit(&guest, &link).await,
            json!({"name":"Nightjar","art":{"portrait":"Orbit","banner":"Heinlein"}})
        );
        share(&host, &link_only, 2, true).await;
        assert_eq!(visit(&guest, &link).await, Value::Null);
        let rotated = card(&host).await["key"].take();
        assert!(visit(&guest, &rotated).await.is_object());
        share(&host, &private, 3, false).await;
        assert_eq!(visit(&guest, &rotated).await, Value::Null);
        assert!(card(&host).await.get("key").is_none());
        host.reject(
            "setPlayerPrivacy",
            json!({"privacy":public,"revision":3}),
            "changed",
        )
        .await;
    })
    .await;
}

async fn archive(db: &Client, m: &Value) {
    db.execute(
        "INSERT INTO native_archives(kind,id,metadata,payload)
         VALUES ('match',$1,jsonb_build_object('c',$2::text,'r',$3::text,'data',$4::text,'puzzle',null),'')",
        &[
            &m["id"].as_str().unwrap(),
            &m["seats"]["corp"]["owner"].as_str().unwrap(),
            &m["seats"]["runner"]["owner"].as_str().unwrap(),
            &m.to_string(),
        ],
    )
    .await
    .unwrap();
}

async fn recent(p: &Peer, owner: &str, key: Option<&Value>) -> Value {
    let history = p
        .send(
            "matchHistory",
            json!({"query":"OldName","status":2,"page":0}),
        )
        .await;
    let own = card(p).await;
    let m = &own["multi"];
    let mut rows = vec![&history["games"][0]];
    for rec in [&m["both"], &m["runner"], &m["identities"][0]] {
        rows.push(&rec["gamesRecent"][0]["brief"]);
    }
    for game in rows {
        assert_eq!(game["opponent"]["name"], "OldName");
        assert_eq!(game["opponent"].get("profileKey"), key);
        assert!(!game.to_string().contains(owner));
    }
    own
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_expired_replay_uses_the_historical_name_and_only_the_current_public_link() {
    testdb::replicas(|db, left, right| async move {
        let host = left.member("Nightjar").await;
        let opponent = right.member("NewName").await;
        let namesake = right.member("OldName").await;
        let owner = &opponent.identity.owner;
        let m = json!({"id":"expired","at":1,"title":"Archived table","room":"gone",
            "seats":{"runner":{"name":"Nightjar","owner":host.identity.owner,"account":true},
                "corp":{"name":"OldName","owner":owner,"account":true}},
            "winner":"runner","replayExpired":true,"identities":{"runner":"own-id","corp":"other-id"},
            "revision":10,"branch":0,"shares":[],"votes":[]});
        archive(&db, &m).await;
        let mut privacy = policy_for("public");
        for field in ["multi", "recent", "identities"] {
            privacy[field] = true.into();
        }
        share(&namesake, &privacy, 0, false).await;
        share(&host, &privacy, 0, false).await;
        recent(&host, owner, None).await;
        share(&opponent, &privacy, 0, false).await;
        let key = card(&opponent).await["key"].take();
        assert!(key.is_string());
        let own = recent(&host, owner, Some(&key)).await;
        let visitor = visit(&namesake, &own["key"]).await;
        assert!(!visitor.to_string().contains(key.as_str().unwrap()));
        assert_eq!(visitor["multi"]["recent"], json!([{"side":"runner","won":true}]));
        share(&opponent, &privacy, 1, true).await;
        let rotated = card(&opponent).await["key"].take();
        assert_ne!(rotated, key);
        recent(&host, owner, Some(&rotated)).await;
        privacy["audience"] = "link".into();
        share(&opponent, &privacy, 2, false).await;
        recent(&host, owner, None).await;
        assert_eq!(visit(&host, &rotated).await, Value::Null);
        share(&opponent, &policy_for("private"), 3, false).await;
        recent(&host, owner, None).await;
    })
    .await;
}

fn finished(at: u8, c: &Peer, r: &Peer) -> Value {
    let totals = json!({"corp":{"spent":999},"runner":{"spent":15,"agendas":3,"basicCredit":0},
        "successfulRuns":2,"runs":5,"fired":99,"broken":7});
    let mut m = json!({"id":format!("secret-match-{at}"),"at":at,"title":"secret-table","room":"secret-room",
        "seats":{"corp":{"name":c.identity.user,"owner":c.identity.owner,"account":true},
            "runner":{"name":r.identity.user,"owner":r.identity.owner,"account":true}},
        "winner":"runner","winCondition":"points","identities":{"runner":"own-id","corp":"secret-id"},
        "revision":10,"branch":0,"scorecards":{"branch":0,"runner":totals},"shares":[],"votes":[]});
    match at {
        1 => m["branch"] = 1.into(), // obsolete scorecard
        2 => {
            m["replayExpired"] = true.into();
            m["seats"]["corp"]["name"] = "EarlierName".into();
        }
        3 => m["scorecards"]["runner"] = json!({"corp":{},"runner":{"basicCredit":4}}),
        4 => {
            m["winner"] = "corp".into();
            m.as_object_mut().unwrap().remove("winCondition");
            m["reason"] = "secret legacy caption".into();
        }
        5 => {
            m.as_object_mut().unwrap().remove("winner");
        }
        6 => {
            m.as_object_mut().unwrap().remove("room");
            m["seats"]["corp"]["owner"] = "AI".into();
        }
        7 => {
            m["winner"] = "draw".into();
            m["winCondition"] = "simultaneousPoints".into();
        }
        _ => unreachable!(),
    }
    m
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn totals_exclude_obsolete_branches_and_private_results_and_score_draws_for_both_seats() {
    testdb::replicas(|db, left, right| async move {
        let host = left.member("Nightjar").await;
        let visitor = right.member("GuestViewer").await;
        let corp = right.member("HiddenOpponent").await;
        for at in 1..=6 {
            archive(&db, &finished(at, &corp, &host)).await;
        }
        let edition = json!({"title":"Public title","art":"identity","side":"runner","difficulty":2,"moves":["secret solution"]});
        db.execute(
            r#"INSERT INTO puzzle_drafts(id,owner,definition,edition,published,published_at,link_key)
            VALUES ('draft',$1,'{"title":"secret edit"}','public-edition',$2,now(),NULL),
                   ('other',$1,'{}','secret-edition',$2,now(),'invite-only')"#,
            &[&host.identity.owner, &edition],
        )
        .await
        .unwrap();
        let mine = card(&host).await;
        let record = &mine["multi"]["runner"];
        assert_eq!(record["games"], 4);
        assert_eq!(record["wins"], 3);
        assert_eq!(mine["skirmish"]["both"]["games"], 1);
        let totals = &record["totals"];
        assert_eq!(totals["games"], 3);
        assert_eq!(
            totals["values"],
            json!({"agendas":6,"spent":30,"basicCredit":4,"runs":10,"successfulRuns":4,"broken":14})
        );
        assert_eq!(totals["coverage"]["spent"], 2);
        assert_eq!(totals["coverage"]["basicCredit"], 3);
        assert_eq!(record["gamesRecent"][0]["vs"], json!({"games":4,"wins":3}));

        let mut privacy = policy_for("public");
        for key in ["multi", "created", "totals", "recent"] {
            privacy[key] = true.into();
        }
        let preview = host.send("previewPlayerCard", json!({"privacy":privacy})).await;
        assert!(card(&host).await.get("key").is_none());
        share(&host, &privacy, 0, false).await;
        let key = card(&host).await["key"].take();
        let mut args = json!({"key":key,"privacy":privacy});
        args["privacy"]["identities"] = true.into();
        args["privacy"]["solo"] = true.into();
        let public = visitor.send("visitPlayerCard", args.clone()).await;
        assert_eq!(public, preview);
        let mut keys: Vec<_> = public.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["art", "created", "multi", "name"]);
        assert_eq!(
            public["multi"]["recent"],
            json!([{"side":"runner","won":false},
            {"side":"runner","won":true,"finish":"points"},{"side":"runner","won":true,"finish":"points"}])
        );
        assert_eq!(public["created"][0]["title"], "Public title");
        for hidden in ["secret", "own-id", "HiddenOpponent", "EarlierName", "gamesRecent", "999"] {
            assert!(!public.to_string().contains(hidden), "leaked {hidden}");
        }
        privacy["identities"] = true.into();
        privacy["recent"] = false.into();
        privacy["totals"] = false.into();
        privacy["solo"] = true.into();
        share(&host, &privacy, 1, false).await;
        db.execute("UPDATE puzzle_drafts SET link_key='no-longer-public' WHERE id='draft'", &[])
            .await
            .unwrap();
        let narrowed = visitor.send("visitPlayerCard", args).await;
        assert_eq!(narrowed["created"], json!([]));
        assert_eq!(narrowed["multi"]["identities"][0]["id"], "own-id");
        for hidden in ["recent", "totals", "daily", "secret", "hiddenopponent"] {
            assert!(!narrowed.to_string().to_lowercase().contains(hidden), "leaked {hidden}");
        }
        archive(&db, &finished(7, &corp, &host)).await;
        for (viewer, wins) in [(&host, 3), (&corp, 1)] {
            let card = card(viewer).await;
            let both = &card["multi"]["both"];
            assert_eq!(both["games"], 5);
            assert_eq!(both["draws"], 1);
            assert_eq!(both["wins"], wins);
            assert_eq!(both["gamesRecent"][0]["brief"]["winner"], "draw");
            assert_eq!(both["gamesRecent"][0]["vs"], json!({"games":5,"wins":wins,"draws":1}));
        }
    })
    .await
}

/// Use the account HTTP handler and the production Postgres LISTEN path,
/// so no test hook can refresh a portrait hidden from a remote viewer.
async fn art(db: &mut Client, host: &Peer, version: i32, data: Value) {
    let origin = "http://localhost:4310";
    let req: crate::app::Request = serde_json::from_value(json!({
        "method":"POST","url":"/api/profile",
        "headers":{"origin":origin,"content-type":"application/json"},
        "client":{"origin":origin,"network":"127.0.0.1","access":{"operation":"profile","session":host.identity.session}}
    }))
    .unwrap();
    let body = json!({"user":host.identity.user,"version":version,"data":data});
    let reply = account::http(db, &req, body.to_string().as_bytes()).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_invite_preview_tracks_a_waiting_seat_without_exposing_account_data() {
    testdb::clustered(|mut db, left, right| async move {
        let host = left.member("Pilot").await;
        let rival = left.member("Rival").await;
        let visitor = right.member("Visitor").await;
        db.execute(
            r#"UPDATE accounts SET profile='{"portrait":"/unknown"}' WHERE owner=$1"#,
            &[&host.identity.owner],
        )
        .await
        .unwrap();
        let mut h = host.socket().await;
        let mut r = rival.socket().await;
        let mut v = visitor.socket().await;
        let room = h
            .send(
                "room",
                json!({"format":"starter","side":"runner","private":true}),
            )
            .await;
        let invite = v.send("inspect", json!({"room":room,"watch":true})).await;
        assert_eq!(invite["seats"]["runner"]["portrait"], "Koi");
        let listed_room = listed(&db, &visitor).await;
        assert_eq!(listed_room["seats"], json!({}));
        rival
            .reject(
                "inspect",
                json!({"room":listed_room["id"],"watch":true}),
                "",
            )
            .await;
        h.send("switch", json!({"room":room})).await;
        r.send("join", json!({"room":room,"side":"runner"})).await;
        h.send(
            "ready",
            json!({"room":room,"ready":true,"portrait":"Orbit"}),
        )
        .await;
        let info = r.send("inspect", json!({"room":room})).await;
        assert_eq!(info["seats"]["corp"]["portrait"], "Koi");
        art(
            &mut db,
            &host,
            1,
            json!({"portrait":"Noise","banner":"Heinlein"}),
        )
        .await;
        let seated = r
            .next(|f| f["rooms"][0]["seats"]["corp"]["portrait"] == "Noise")
            .await;
        let inspected = v
            .next(|f| f["roomPreview"]["value"]["seats"]["corp"]["portrait"] == "Noise")
            .await;
        for item in [&seated["rooms"][0], &inspected["roomPreview"]["value"]] {
            assert_eq!(item["id"], room);
            let seats = &item["seats"];
            assert_eq!(seats["corp"]["ready"], true);
            assert!(seats["corp"].get("profileKey").is_none());
            assert_eq!(seats["runner"]["portrait"], "Koi");
            for private in ["Heinlein", "owner", "banner"] {
                assert!(!seats.to_string().contains(private), "leaked {private}");
            }
        }
        assert_eq!(listed(&db, &visitor).await["seats"], json!({}));
        r.send("ready", json!({"room":room,"ready":true})).await;
        let ended = v
            .next(|f| f["roomPreview"]["id"] == room && f["roomPreview"]["value"].is_null())
            .await;
        assert_eq!(ended["roomPreview"], json!({"id":room}));
        visitor
            .reject("inspect", json!({"room":room}), "Table unavailable")
            .await;
        let playing = r.send("inspect", json!({"room":room})).await;
        let game = playing["match"].as_str().unwrap();
        assert!(!playing["seats"].to_string().contains("portrait"));
        let saved: Value = db
            .query_one("SELECT data FROM native_matches WHERE id=$1", &[&game])
            .await
            .unwrap()
            .get(0);
        assert!(!saved["seats"].to_string().contains("portrait"));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn live_portraits_follow_authorized_viewers_across_replicas_but_never_enter_replay() {
    testdb::clustered(|mut db, left, right| async move {
        let c = left.member("Pilot").await;
        let r = left.member("Rival").await;
        share(&c, &policy_for("link"), 0, false).await;
        let key = card(&c).await["key"].take();
        art(&mut db, &c, 1, json!({"portrait":"Noise"})).await;
        let mut corp = c.socket().await;
        let mut runner = r.socket().await;
        let room = corp
            .send(
                "room",
                json!({"format":"starter","side":"corp","private":true,"spectators":true}),
            )
            .await;
        runner
            .send("join", json!({"room":room,"side":"runner"}))
            .await;
        for p in [&mut corp, &mut runner] {
            p.send("ready", json!({"room":room,"ready":true,"spectators":true}))
                .await;
        }
        let game = runner.send("inspect", json!({"room":room})).await["match"].take();
        let args = json!({"match":game});
        let host = corp.send("watch", args.clone()).await;
        let visitor = right.member("Visitor").await;
        visitor
            .reject("watch", args.clone(), "Table unavailable")
            .await;
        visitor
            .reject("spectate", args.clone(), "unavailable")
            .await;
        let mut v = visitor.socket().await;
        let board = v
            .send(
                "spectate",
                json!({"match":game,"watchKey":host["watchKey"]}),
            )
            .await;
        let rival = runner.send("watch", args.clone()).await;
        for state in [&host, &board, &rival] {
            assert_eq!(state["portraits"], json!({"corp":"Noise","runner":"Koi"}));
            assert!(!state.to_string().contains(key.as_str().unwrap()));
        }
        art(&mut db, &c, 2, json!({"portrait":"Director Haas"})).await;
        let portraits = json!({"corp":"Director Haas","runner":"Koi"});
        for p in [&mut runner, &mut v] {
            let frame = p
                .next(|f| f["snapshot"]["portraits"]["corp"] == "Director Haas")
                .await;
            assert_eq!(frame["snapshot"]["portraits"], portraits);
            assert_eq!(
                frame["snapshot"]["brief"]["revision"],
                host["brief"]["revision"]
            );
        }
        let resumed = right.resume(&r).send("watch", args.clone()).await;
        assert_eq!(resumed["portraits"], portraits);
        corp.send(
            "move",
            json!({"match":game,"key":"concede","revision":host["brief"]["revision"],
            "branch":host["brief"]["branch"]}),
        )
        .await;
        assert!(runner.send("watch", args).await.get("portraits").is_none());
        let replay = runner
            .send("replay", json!({"match":game,"perspective":"runner"}))
            .await
            .to_string();
        assert!(!replay.contains("\"portrait\":"));
        assert!(!replay.contains("\"portraits\":"));
    })
    .await;
}
