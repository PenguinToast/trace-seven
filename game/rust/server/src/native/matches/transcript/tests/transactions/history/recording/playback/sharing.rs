//! A bearer grant identifies one owner's recording on a single branch. It
//! must never authorize the live room, an opposing hand or private statistics.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;

fn unpack(tape: &Value) -> Value {
    assert_eq!(tape["encoding"], "gzip");
    let data = STANDARD.decode(tape["data"].as_str().unwrap()).unwrap();
    serde_json::from_reader(GzDecoder::new(&data[..])).unwrap()
}

fn publish(s: &Session, perspective: &str, guests: bool) -> Value {
    json!({"match":s.0,"branch":0,"key":null,"perspective":perspective,"guests":guests})
}

fn read(s: &Session, grant: &Value) -> Value {
    json!({"match":s.0,"key":grant["key"]})
}

// replayLinks:13
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn each_seat_owns_its_retries_guest_opt_in_and_revocation_without_granting_live_access() {
    testdb::replicas(|db, left, right| Box::pin(permissions(db, left, right))).await;
}
async fn permissions(db: Client, left: testdb::Node, right: testdb::Node) {
    use crate::native::matches::{playback, store};
    let c = left.peer("first").await;
    let r = left.peer("second").await;
    let viewer = right.peer("viewer").await;
    let guest = right.guest("anonymous");
    let s = Session(starter(&c, &r).await);
    let target = json!({"match":s.0,"branch":0});
    let create = publish(&s, "corp", false);
    c.reject("setReplayLink", create.clone(), "Complete the match")
        .await;
    c.send("chat", json!({"match":s.0,"text":"For the seats only"}))
        .await;
    let now = s.watch(&c).await;
    c.send("move", s.stamp(&now, json!({"key":"funding"})))
        .await;
    s.act(&c, "keep").await;
    s.act(&r, "keep").await;
    s.act(&c, "concede").await;
    assert!(c.send("replayLink", target.clone()).await.is_null());
    viewer
        .reject("setReplayLink", create.clone(), "unavailable")
        .await;
    let mut bad = create.clone();
    bad["guests"] = "false".into();
    assert!(c.request("setReplayLink", bad, "invalid").await.is_err());
    for perspective in ["runner", "omni"] {
        c.reject("setReplayLink", publish(&s, perspective, false), "own view")
            .await;
    }

    let link = c
        .request("setReplayLink", create.clone(), "publish")
        .await
        .unwrap();
    db.execute(
        "UPDATE native_matches SET data=(data::text)::jsonb WHERE id=$1",
        &[&s.0],
    )
    .await
    .unwrap();
    assert_eq!(
        c.request("setReplayLink", create.clone(), "publish")
            .await
            .unwrap(),
        link
    );
    assert_eq!(c.send("replayLink", target.clone()).await, link);
    assert!(r.send("replayLink", target).await.is_null());
    let key = link["key"].as_str().unwrap();
    for (owner, peer) in [("first", &c), ("second", &r)] {
        assert!(!s.watch(peer).await.to_string().contains(key));
        assert!(
            !json!(store::lobby(&db, owner).await.unwrap())
                .to_string()
                .contains(key)
        );
    }
    assert!(
        !db.query("SELECT result::text FROM receipts", &[])
            .await
            .unwrap()
            .iter()
            .any(|row| row
                .get::<_, Option<String>>(0)
                .is_some_and(|s| s.contains(key)))
    );
    let basic = read(&s, &link);
    let own = c
        .send("replay", json!({"match":s.0,"perspective":"corp"}))
        .await;
    let packed=viewer.send("linkedReplay",json!({"match":s.0,"key":key,"compression":"gzip","perspective":"omni","formatVersion":2})).await;
    let v2 = unpack(&packed);
    assert_eq!(v2["perspective"], "corp");
    assert_eq!(
        v2["views"].as_array().unwrap().len(),
        own["views"].as_array().unwrap().len()
    );
    for (v, full) in v2["views"]
        .as_array()
        .unwrap()
        .iter()
        .zip(own["views"].as_array().unwrap())
    {
        let mut compact = playback::compact(full.clone()).unwrap();
        compact["actions"] = json!([]);
        assert_eq!(v, &compact);
    }
    assert!(!own.to_string().contains("For the seats only"));
    let mut current_request =
        json!({"match":s.0,"key":key,"perspective":"omni","formatVersion":3,"stats":true});
    let current = viewer.send("linkedReplay", current_request.clone()).await;
    assert!(current.get("opponentClicks").is_none());
    assert_eq!(current, replay(&c, &s, "corp").await);
    assert_eq!(current["perspective"], "corp");
    assert_eq!(current["steps"].as_array().unwrap().len(), 4);
    assert_eq!(
        current["steps"][2]["move"],
        json!({"kind":"private","actor":"runner"})
    );
    assert!(!current.to_string().contains("For the seats only"));
    current_request["legacyMove"] = 1.into();
    let mut compressed = current_request.clone();
    compressed["compression"] = "gzip".into();
    let old = viewer.send("linkedReplay", compressed).await;
    assert_eq!(old["bookmark"], 0);
    assert_eq!(unpack(&old["replay"]), current);
    current_request["legacyMove"] = 3.into();
    assert_eq!(
        viewer.send("linkedReplay", current_request.clone()).await,
        json!({"replay":current,"bookmark":2})
    );
    assert_eq!(
        c.send(
            "replay",
            json!({"match":s.0,"perspective":"corp","formatVersion":3,"legacyMove":999})
        )
        .await,
        json!({"replay":current,"bookmark":3})
    );
    for query in [current_request, basic.clone()] {
        guest
            .reject("linkedReplay", query, "Sign in to watch this replay.")
            .await;
    }
    guest
        .reject(
            "linkedReplay",
            json!({"match":s.0,"key":"wrong"}),
            "unavailable",
        )
        .await;
    for op in [
        "watch",
        "replay",
        "replayLink",
        "setReplayLink",
        "log",
        "spectate",
    ] {
        let mut auth = create.clone();
        auth["key"] = key.into();
        assert!(
            viewer
                .request(op, auth, &format!("private-{op}"))
                .await
                .is_err(),
            "{op}"
        );
    }

    let other = r.send("setReplayLink", publish(&s, "runner", false)).await;
    let mut update = publish(&s, "corp", true);
    update["key"] = key.into();
    let rotated = c.send("setReplayLink", update).await;
    assert_ne!(rotated["key"], key);
    viewer.reject("linkedReplay", basic, "unavailable").await;
    c.reject_id("setReplayLink", create, "publish", "link changed")
        .await;
    let revoke = |link: &Value| json!({"match":s.0,"branch":0,"key":link["key"],"revoke":true});
    c.reject("setReplayLink", revoke(&link), "link changed")
        .await;
    assert_eq!(guest.send("linkedReplay", read(&s, &rotated)).await, own);
    assert!(c.send("setReplayLink", revoke(&rotated)).await.is_null());
    guest
        .reject("linkedReplay", read(&s, &rotated), "unavailable")
        .await;
    assert_eq!(
        viewer.send("linkedReplay", read(&s, &other)).await["perspective"],
        "runner"
    );
    db.execute(
        "UPDATE native_matches SET data=jsonb_set(data,'{replayExpiresAt}','1') WHERE id=$1",
        &[&s.0],
    )
    .await
    .unwrap();
    viewer
        .reject("linkedReplay", read(&s, &other), "unavailable")
        .await;
}

// replayLinks:88
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn sharing_closes_multiplayer_rewind_without_giving_the_opponent_private_moves() {
    testdb::replicas(|db, left, _| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let s = Session(starter(&c, &r).await);
        let mut stats = json!({"match":s.0,"perspective":"runner","formatVersion":3,"stats":true});
        r.reject("replay", stats.clone(), "Complete the match")
            .await;
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        for kind in ["credit", "draw", "concede"] {
            s.act(&c, kind).await;
        }
        let result = s.watch(&r).await;
        assert!(result["brief"].get("replayRevealed").is_none());
        let tape = r.send("replay", stats.clone()).await;
        assert_eq!(
            tape["opponentClicks"],
            json!({"basicDraw":1,"basicCredit":1})
        );
        for entry in &tape["steps"].as_array().unwrap()[3..] {
            assert_eq!(entry["move"], json!({"kind":"private","actor":"corp"}));
        }
        let counts = r.send("matchTotals", json!({"match":s.0,"branch":0})).await;
        assert_eq!(result["brief"]["totals"], counts);
        assert_eq!(counts["corp"]["basicDraw"], 1);
        assert_eq!(counts["corp"]["basicCredit"], 1);
        assert_eq!(counts["runner"]["basicDraw"], 0);
        stats["stats"] = false.into();
        assert!(
            r.send("replay", stats)
                .await
                .get("opponentClicks")
                .is_none()
        );
        let request = publish(&s, "corp", false);
        r.send("rewind", s.stamp(&result, json!({"to":0}))).await;
        c.reject("setReplayLink", request.clone(), "pending rewind")
            .await;
        let pending = s.watch(&c).await;
        c.send(
            "answer",
            s.stamp(
                &pending,
                json!({"agree":false,"proposal":pending["rewind"]["proposal"]}),
            ),
        )
        .await;
        let link = c.send("setReplayLink", request).await;
        c.send(
            "setReplayLink",
            json!({"match":s.0,"branch":0,"key":link["key"],"revoke":true}),
        )
        .await;
        r.reject(
            "replay",
            json!({"match":s.0,"perspective":"corp"}),
            "shared",
        )
        .await;
        r.reject(
            "rewind",
            s.stamp(&s.watch(&r).await, json!({"to":0})),
            "shared",
        )
        .await;
    })
    .await;
}

// replayLinks:129
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn guest_solo_replay_is_bound_to_match_branch_and_both_expiries() {
    testdb::replicas(|db, left, right| async move {
        let owner = left.guest("playing");
        let viewer = right.guest("watching");
        let deck = crate::native::rooms::deck::opponent(
            &json!("starter-corp"),
            crate::native::matches::lifecycle::room_side(Corp),
        )
        .unwrap();
        let solo = json!({"side":"corp","deck":deck,"enemy":"starter-runner","level":0});
        let s = Session(
            owner
                .send("solo", solo.clone())
                .await
                .as_str()
                .unwrap()
                .into(),
        );
        let second = Session(owner.send("solo", solo).await.as_str().unwrap().into());
        s.act(&owner, "concede").await;
        second.act(&owner, "concede").await;
        let mut create = publish(&s, "omni", true);
        let link = owner.send("setReplayLink", create.clone()).await;
        let tape = viewer.send("linkedReplay", read(&s, &link)).await;
        assert_eq!(
            tape,
            owner
                .send("replay", json!({"match":s.0,"perspective":"omni"}))
                .await
        );
        assert!(
            !tape["views"][0]["runner"]["deckOrder"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        viewer
            .reject("linkedReplay", read(&second, &link), "unavailable")
            .await;
        viewer
            .reject(
                "setReplayLink",
                json!({"match":s.0,"branch":0,"key":link["key"],"revoke":true}),
                "unavailable",
            )
            .await;
        owner
            .send("rewind", s.stamp(&s.watch(&owner).await, json!({"to":0})))
            .await;
        viewer
            .reject("linkedReplay", read(&s, &link), "unavailable")
            .await;
        s.act(&owner, "concede").await;
        owner
            .reject("setReplayLink", create.clone(), "rewound")
            .await;
        viewer
            .reject("linkedReplay", read(&s, &link), "unavailable")
            .await;
        assert!(
            owner
                .send("replayLink", json!({"match":s.0,"branch":1}))
                .await
                .is_null()
        );
        create["branch"] = 1.into();
        let next = owner.send("setReplayLink", create).await;
        assert_ne!(next["key"], link["key"]);
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{guestExpiresAt}','1') WHERE id=$1",
            &[&s.0],
        )
        .await
        .unwrap();
        viewer
            .reject("linkedReplay", read(&s, &next), "unavailable")
            .await;
    })
    .await;
}

// replayLinks:159
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_prep_link_never_grants_the_hidden_corp_plan_or_the_players_stats() {
    testdb::replicas(|_,left,_|async move{
        let p=left.peer("runner").await;
        let heist=json!({"edition":trace7_heist::EDITION,"signature":"docklands_pass","security":1,"job":"warehouse","attempt":1});
        let s=Session(p.send("solo",json!({"heist":heist})).await.as_str().unwrap().into());
        s.act(&p,"concede").await;
        let request=|perspective:&str|json!({"match":s.0,"perspective":perspective,"formatVersion":3,"stats":true});
        for side in ["corp","omni"] {
            p.reject("setReplayLink",publish(&s,side,false),"own view").await;
            p.reject("replay",request(side),"share").await;
        }
        let mut expected=p.send("replay",request("runner")).await;
        assert_eq!(expected.as_object_mut().unwrap().remove("opponentClicks").unwrap(),json!({"basicDraw":0,"basicCredit":0}));
        let link=p.send("setReplayLink",publish(&s,"runner",false)).await;
        let mut query=request("runner");
        query["key"]=link["key"].clone();
        assert_eq!(p.send("linkedReplay",query).await,expected);
    }).await;
}
