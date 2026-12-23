use super::*;

fn chapter(view: &Value) -> bool {
    view["brief"]["chapter"].is_number() && view["brief"]["campaign"] != "second-shift"
}
async fn tape(s: &Session, p: &Peer, seat: &str) -> Value {
    p.send("replay", json!({"match":s.0,"perspective":seat}))
        .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_story_archive_reconstructs_only_prior_choices_and_rematches_recheck_unlocks() {
    testdb::replicas(|db, left, right| async move {
        let p = left.peer("first").await;
        let flags = json!({"contact":"beto","route":"conduit","custody":"decoy","body":"clinic","tape":"commission"});
        let animations = json!({"hedge_fund":"Bull market"});
        let pinned = json!({"hedge_fund":"01110"});
        db.execute("INSERT INTO player_rewards(owner,id) VALUES('first','bull_run')", &[])
            .await
            .unwrap();
        let s = start(
            &p,
            json!({"side":"corp","chapter":10,"runId":"campaign","flags":flags,"level":1,
            "cardBack":"Koi","cardAnimations":animations,"printings":{"hedge_fund":"01110","sure_gamble":"01050"}}),
        )
        .await;
        s.act(&p, "concede").await;
        let p = right.resume(&p);
        let archived = s.watch(&p).await;
        assert_eq!(archived["printings"], pinned);
        let brief = &archived["brief"];
        assert_eq!(brief["campaign"], "second-shift");
        assert_eq!(brief["storyFlags"], flags);
        assert_eq!(brief["mission"], "seal");
        assert_eq!(
            crate::native::rooms::campaign::chapter(brief["chapter"].as_u64().unwrap(), &brief["storyFlags"])
                .unwrap()
                .side,
            Side::Corp
        );
        let stats = p
            .send(
                "replay",
                json!({"match":s.0,"perspective":"corp","formatVersion":3,"stats":true}),
            )
            .await;
        assert_eq!(stats["opponentClicks"], json!({"basicDraw":0,"basicCredit":0}));
        assert_eq!(stats["cardAnimations"], json!({"corp":animations}));
        p.reject(
            "rematch",
            json!({"match":s.0,"cardAnimations":{"hedge_fund":"/custom.webp"}}),
            "card animation",
        )
        .await;
        let replay = rematch(&s, &p, json!({"cardBack":"Orbit"})).await;
        let next = replay.watch(&p).await;
        assert_eq!(next["cardAnimations"], json!({"corp":animations}));
        assert_eq!(next["printings"], pinned);
        let reset = rematch(&s, &p, json!({"cardAnimations":{},"printings":{}}))
            .await
            .watch(&p)
            .await;
        assert_eq!(reset["printings"], json!({}));
        assert!(reset.get("cardAnimations").is_none());
        assert_eq!(next["cardBacks"], json!({"corp":"Orbit","runner":"Classic"}));
        let practice = &next["brief"];
        assert_eq!(practice["storyFlags"], flags);
        assert_eq!(practice["campaign"], "second-shift");
        assert_eq!(practice["chapter"], 10);
        assert_eq!(practice["runId"], "practice");
        assert_eq!(practice["mission"], "seal");
        let omni = tape(&s, &p, "omni").await;
        assert_eq!(omni["views"][0]["mission"]["id"], "seal");
        assert_eq!(omni["cardBacks"], json!({"corp":"Koi","runner":"Classic"}));
        assert_eq!(omni["cardAnimations"], json!({"corp":animations}));
        let early = start(
            &p,
            json!({"side":"corp","chapter":4,"runId":"practice","flags":flags,"level":0}),
        )
        .await;
        assert_eq!(
            early.watch(&p).await["brief"]["storyFlags"],
            json!({"contact":"beto","route":"conduit"})
        );
        let mut old = saved(&db, &s).await;
        old["seats"]["corp"]["cardAnimations"] = json!({"hedge_fund":"Vault lock"});
        replace(&db, &s, &old).await;
        let before = rematch(&s, &p, json!({})).await;
        assert!(before.watch(&p).await.get("cardAnimations").is_none());
        assert_eq!(
            tape(&s, &p, "corp").await["cardAnimations"],
            json!({"corp":{"hedge_fund":"Vault lock"}})
        );
        for k in ["campaign", "storyFlags"] {
            old.as_object_mut().unwrap().remove(k);
        }
        for k in ["cardBack", "cardAnimations"] {
            old["seats"]["corp"].as_object_mut().unwrap().remove(k);
        }
        replace(&db, &s, &old).await;
        let legacy = s.watch(&p).await;
        assert_eq!(legacy["cardBacks"], json!({"corp":"Classic","runner":"Classic"}));
        let old_tape = tape(&s, &p, "corp").await;
        assert_eq!(old_tape["cardBacks"], legacy["cardBacks"]);
        assert!(old_tape.get("cardAnimations").is_none());
        assert!(chapter(&legacy));
        assert_eq!(
            legacy["brief"]["storyFlags"],
            json!({"address":"seal","route":"conduit","custody":"decoy"})
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_full_length_story_match_and_retry_retain_the_chapter_without_a_mission_setup() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("first").await;
        let s = start(
            &p,
            json!({"side":"corp","chapter":9,"runId":"story","level":1}),
        )
        .await;
        let opening = s.watch(&p).await;
        assert_eq!(opening["brief"]["mission"], "ballots");
        assert_eq!(opening["brief"]["fullGame"], true);
        assert!(opening["view"].get("mission").is_none());
        assert_eq!(opening["view"]["servers"].as_array().unwrap().len(), 3);
        let p = right.resume(&p);
        s.act(&p, "keep").await;
        assert!(settle(&s, &p).await["view"].get("mission").is_none());
        s.act(&p, "concede").await;
        let again = rematch(&s, &p, json!({})).await.watch(&p).await;
        assert_eq!(again["brief"]["runId"], "practice");
        assert_eq!(again["brief"]["fullGame"], true);
        assert!(again["view"].get("mission").is_none());
    })
    .await;
}

fn intro() -> Value {
    json!({"side":"corp","chapter":4,"runId":"lessons","level":0})
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_retired_chapter_retains_its_objective_but_never_uses_an_unrelated_lesson() {
    testdb::replicas(|db, left, right| async move {
        let p = left.peer("first").await;
        let s = start(&p, intro()).await;
        let first = s.watch(&p).await;
        assert!(first["instruction"].is_object());
        assert!(!chapter(&first));
        let mut old = saved(&db, &s).await;
        old.as_object_mut().unwrap().remove("campaign");
        replace(&db, &s, &old).await;
        let p = right.resume(&p);
        let current = s.watch(&p).await;
        assert!(chapter(&current));
        assert!(first["openHands"] == true && current["openHands"] != true);
        assert_eq!(current["view"], closed(&first));
        assert_eq!(current["independent"], true);
        assert!(current.get("instruction").is_none());
        s.act(&p, "keep").await;
        settle(&s, &p).await;
        s.act(&p, "concede").await;
        assert_eq!(
            tape(&s, &p, "corp").await["views"][0]["mission"],
            first["view"]["mission"]
        );
        let retry = rematch(&s, &p, json!({})).await.watch(&p).await;
        assert!(chapter(&retry));
        assert!(retry.get("instruction").is_none());
        let fresh = start(&p, intro()).await.watch(&p).await;
        assert!(!chapter(&fresh));
        assert!(fresh["instruction"].is_object());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn story_mission_rewinds_and_untrusted_skirmish_missions_are_ignored() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("first").await;
        let s = start(
            &p,
            json!({"side":"corp","chapter":4,"runId":"practice","level":1}),
        )
        .await;
        let opening = s.watch(&p).await;
        assert_eq!(opening["view"]["mission"]["id"], "line");
        assert!(opening.get("opponentDecklist").is_none());
        assert!(
            opening["view"]["servers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|site| site["id"] == "remote1" && !site["ice"].as_array().unwrap().is_empty())
        );
        let mut args = starter_corp();
        args["mission"] = "seal".into();
        let normal = start(&p, args).await;
        let initial = normal.watch(&p).await;
        assert!(initial["view"].get("mission").is_none());
        command(&normal, &p, "funding").await;
        let p = right.resume(&p);
        normal.act(&p, "keep").await;
        assert!(normal.watch(&p).await["view"].get("mission").is_none());
        let log = p
            .send("log", json!({"match":normal.0,"revision":2,"branch":0}))
            .await;
        let mut expected = initial["view"]["logMessages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| {
                crate::native::matches::playback::messages::line(line.clone()).unwrap()["raw"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect::<Vec<_>>();
        expected.push("corp keeps their hand".into());
        assert_eq!(log, json!(expected));
        s.act(&p, "keep").await;
        settle(&s, &p).await;
        s.act(&p, "credit").await;
        s.act(&p, "undo").await;
        assert_eq!(
            s.watch(&p).await["view"]["mission"],
            opening["view"]["mission"]
        );
        rewind(&s, &p, &json!(0)).await;
        fresh(&s.watch(&p).await, &opening);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_pre_split_story_keeps_its_signed_guide_but_a_practice_retry_is_a_new_game() {
    testdb::replicas(|db, left, right| async move {
        let p = left.peer("first").await;
        let mut wrong = intro();
        wrong["chapter"] = 5.into();
        p.reject("solo", wrong, "No lesson").await;
        let s = start(&p, intro()).await;
        s.act(&p, "keep").await;
        let ready = settle(&s, &p).await;
        assert!(ready["instruction"].is_object());
        let mut old = saved(&db, &s).await;
        old["runId"] = "second-shift-test".into();
        replace(&db, &s, &old).await;
        let p = right.resume(&p);
        let resumed = s.watch(&p).await;
        assert_eq!(resumed["brief"]["runId"], old["runId"]);
        assert!(ready["openHands"] == true && resumed["openHands"] != true);
        assert_eq!(resumed["view"], closed(&ready));
        assert_eq!(resumed["instruction"], ready["instruction"]);
        s.act(&p, "concede").await;
        let r = rematch(&s, &p, json!({})).await;
        let again = r.watch(&p).await;
        assert_eq!(again["brief"]["runId"], "practice");
        assert_eq!(
            again["view"]["mission"]["id"],
            ready["view"]["mission"]["id"]
        );
        assert!(again["brief"].get("lesson").is_none());
        assert!(again.get("instruction").is_none());
        assert_ne!(saved(&db, &r).await["seed"], old["seed"]);
    })
    .await;
}
