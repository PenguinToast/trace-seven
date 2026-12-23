//! Table controls consume current, authenticated offers. At each boundary
//! query both seats through the actual snapshot and command path.
use super::*;
use crate::native::matches::Match;

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn two_mulligans_do_not_hide_the_mandatory_draw_or_count_the_new_hands() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session(starter(&c, &r).await);
        for (seat, step) in [
            (&c, "mulligan"),
            (&r, "mulligan"),
            (&c, "draw"),
            (&c, "credit"),
            (&c, "concede"),
        ] {
            s.act(seat, step).await;
        }
        let c = right.resume(&c);
        let expected = s.watch(&c).await["brief"]["totals"].clone();
        assert_eq!(expected["corp"]["draws"], 2);
        assert_eq!(expected["runner"]["draws"], 0);
        for metric in ["basicDraw", "basicCredit"] {
            assert_eq!(expected["corp"][metric], 1);
            assert_eq!(expected["runner"][metric], 0);
        }
        assert_eq!(s.watch(&r).await["brief"]["totals"], expected);
        Match::forget_cached_heads(&s.0);
        let tx = db.transaction().await.unwrap();
        let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
        assert_eq!(m.match_totals(&tx).await.unwrap(), expected);
        tx.commit().await.unwrap();
        for (seat, as_side, opponent) in [(&c, "corp", 0), (&r, "runner", 1)] {
            let tape = seat
                .send(
                    "replay",
                    json!({"match":s.0,"perspective":as_side,"formatVersion":3,"stats":true}),
                )
                .await;
            assert_eq!(
                tape["opponentClicks"],
                json!({"basicCredit":opponent,"basicDraw":opponent})
            );
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn both_start_passes_precede_the_mandatory_draw_and_spend_no_click() {
    testdb::replicas(|_, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = Session(starter(&c, &r).await);
        for seat in [&c, &r] {
            command(&s, seat, "stop/start-window/always").await;
        }
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        s.act(&c, "continue").await;
        let before = s.watch(&r).await;
        assert_eq!(before["view"]["decision"], "runner");
        assert_eq!(rows(&before["view"]["corp"]["hand"]).len(), 5);
        s.act(&r, "continue").await;
        let after = s.watch(&c).await;
        assert_eq!(rows(&after["view"]["corp"]["hand"]).len(), 6);
        assert_eq!(after["view"]["corp"]["clicks"], 3);
        assert_eq!(after["view"]["window"], "response");
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn declining_the_response_keeps_lunch_and_using_it_directly_returns_priority() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        for direct in [false, true] {
            let mut p = position();
            p["side"] = "corp".into();
            p["clicks"] = 3.into();
            p["rig"] = json!(["no_free_lunch"]);
            p["servers"] = json!([{"id":"remote1","root":["nico_campaign"]}]);
            let s = table(&mut db, p).await;
            let waiting = s.watch(&r).await;
            let rig = &waiting["view"]["rig"][0]["uid"];
            let choices = rows(&waiting["view"]["responses"]);
            let offered = choices
                .iter()
                .find(|a| &a["card"] == rig)
                .unwrap_or_else(|| panic!("{choices:?}"));
            if direct {
                command(&s, &r, offered["key"].as_str().unwrap()).await;
            } else {
                command(&s, &r, "respond").await;
                assert_eq!(s.watch(&r).await["view"]["decision"], "runner");
                s.act(&r, "continue").await;
            }
            let after = s.watch(&c).await;
            assert_eq!(after["view"]["decision"], "corp");
            assert_eq!(rows(&after["view"]["rig"]).len(), usize::from(!direct));
            assert_eq!(
                rows(&after["view"]["runner"]["discard"])
                    .iter()
                    .any(|p| p["id"] == "no_free_lunch"),
                direct
            );
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn planning_on_urtica_keeps_the_current_rez_and_the_next_advance_separate() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = placed(
            &mut db,
            "plans",
            json!({
                "corp":{"hand":["nico_campaign"]},
                "servers":[{"id":"remote1","root":["urtica_cipher"]}],
                "rig":["stoneship_chart_room"]
            }),
            |seats| {
                seats["corp"]["deck"]["cards"]["urtica_cipher"] = 1.into();
                seats["runner"]["deck"]["cards"]["stoneship_chart_room"] = 1.into();
            },
        )
        .await;
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        s.act(&c, "continue").await;
        let state = s.watch(&c).await;
        let v = &state["view"];
        let id = offer(&state, |a| a["kind"] == "rez" && a["id"] == "urtica_cipher")["card"]
            .as_str()
            .unwrap();
        let for_card = |field: &str| {
            rows(&v[field])
                .iter()
                .filter(|a| a["card"] == id)
                .map(|a| a["kind"].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(for_card("actions"), ["rez"]);
        assert_eq!(for_card("nextActions"), ["advance"]);
        for (field, kind) in [("unavailable", "advance"), ("nextUnavailable", "rez")] {
            assert_eq!(
                rows(&v[field][id])
                    .iter()
                    .map(|a| a["kind"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                [kind]
            );
        }
        let next = rows(&v["nextActions"]);
        assert!(
            next.iter()
                .all(|a| a["key"].as_str().is_some_and(|k| k.starts_with("next/")))
        );
        let install = next
            .iter()
            .find(|a| a["server"] == "remote1" && a["id"] == "nico_campaign")
            .unwrap();
        assert_eq!(install["serverInstall"]["required"], json!([id]));
        assert!(s.watch(&r).await["view"].get("nextActions").is_none());
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_queued_run_or_event_never_commits_the_current_paid_play() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let mut p = position();
        p["corp"]["scored"] = json!(["false_lead"]);
        p["rig"] = json!(["no_free_lunch"]);
        p["runner"]["hand"] = json!(["sure_gamble"]);
        let s = table(&mut db, p).await;
        for _ in 0..2 {
            s.act(&r, "credit").await;
        }
        let state = s.watch(&r).await;
        let _ = offer(&state, |a| {
            a["id"] == "no_free_lunch" && a["kind"] == "ability"
        });
        let next = rows(&state["view"]["nextActions"]);
        assert!(!next.iter().any(|a| a["id"] == "no_free_lunch"));
        assert!(
            next.iter()
                .any(|a| a["kind"] == "run" && a["server"] == "rd"),
            "{next:?}"
        );
        assert!(
            next.iter()
                .any(|a| a["kind"] == "play" && a["id"] == "sure_gamble")
        );
        s.act(&r, "continue").await;
        for peer in [&c, &r] {
            assert!(s.watch(peer).await["view"].get("nextActions").is_none());
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_fresh_tag_pause_resolves_its_own_offer_and_stays_hidden_from_the_corp() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        for id in ["flip_switch", "no_free_lunch"] {
            let mut p = position();
            p["runner"]["tags"] = 1.into();
            p["rig"] = json!([id]);
            let s = table(&mut db, p).await;
            pick(&s, &r, |a| a["kind"] == "run" && a["server"] == "rd").await;
            Match::forget_cached_heads(&s.0);
            let resumed = left.resume(&r);
            let state = s.watch(&resumed).await;
            let v = &state["view"];
            assert_eq!(v["window"], "initiation", "{}", v["phase"]);
            let key = &v["pause"]["key"];
            let clear = offer(&state, |a| a["key"] == *key);
            assert_eq!(clear["abilityMode"], "remove-tag");
            assert!(s.watch(&c).await["view"].get("pause").is_none());
            command(&s, &resumed, key.as_str().unwrap()).await;
            let next = s.watch(&r).await;
            assert_eq!(next["view"]["runner"]["tags"], 0);
            assert!(next["view"].get("pause").is_none());
            s.act(&r, "jack-out").await;
        }
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn approach_shortfall_and_secret_rd_access_belong_to_different_seats() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let mut p = position();
        p["corp"]["credits"] = 1.into();
        p["corp"]["deck"] = json!(["offworld_office"]);
        p["servers"] = json!([{"id":"rd","ice":[{"id":"palisade","rezzed":false}]}]);
        let s = table(&mut db, p).await;
        pick(&s, &r, |a| a["kind"] == "run" && a["server"] == "rd").await;
        let offer = s.watch(&c).await;
        let own = &offer["view"];
        assert_eq!(own["pause"]["reason"], "board");
        assert!(
            own["pickHintMessage"].to_string().contains("2"),
            "{}",
            own["pickHintMessage"]
        );
        let opp = s.watch(&r).await;
        for key in ["pause", "pickHintMessage"] {
            assert!(opp["view"].get(key).is_none());
        }
        s.act(&c, "continue").await;
        s.act(&r, "continue").await;
        assert_eq!(
            s.watch(&r).await["view"]["accessing"]["id"],
            "offworld_office"
        );
        assert!(s.watch(&c).await["view"].get("accessing").is_none());
        pick(&s, &r, |a| a["access"] == "steal").await;
        let after = s.watch(&r).await;
        assert_eq!(
            after["view"]["runner"]["scored"][0]["id"],
            "offworld_office"
        );
        assert!(after["view"].get("accessing").is_none());
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn indistinguishable_hidden_installs_count_per_step_without_recounting_or_retaining_the_cards()
 {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let mut pos = position();
        pos["side"] = "corp".into();
        pos["clicks"] = 3.into();
        pos["corp"]["hand"] = json!(["palisade", "palisade", "palisade"]);
        let s = table(&mut db, pos).await;
        async fn totals(db: &mut tokio_postgres::Client, s: &Session) -> Option<Value> {
            Match::forget_cached_heads(&s.0);
            let tx = db.transaction().await.unwrap();
            let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
            m.match_totals(&tx).await.ok()
        }
        pick(&s, &c, |a| a["server"] == "hq").await;
        let first = s.watch(&c).await["step"].clone();
        let one = totals(&mut db, &s).await.unwrap();
        assert_eq!(one["corp"]["installs"], 1);
        assert_eq!(one["corp"]["basicCredit"], 0);
        pick(&s, &c, |a| a["server"] == "rd").await;
        s.act(&c, "credit").await;
        let two = totals(&mut db, &s).await.unwrap();
        assert_eq!(two["corp"]["installs"], 2);
        assert_eq!(two["corp"]["basicCredit"], 1);
        assert!(!two.to_string().contains("palisade"));
        let after = s.watch(&c).await;
        c.send("rewind", s.stamp(&after, json!({"to":first}))).await;
        let pending = s.watch(&r).await;
        if pending["rewind"].is_object() {
            r.send(
                "answer",
                s.stamp(
                    &pending,
                    json!({"agree":true,"proposal":pending["rewind"]["proposal"]}),
                ),
            )
            .await;
        }
        assert_eq!(totals(&mut db, &s).await.unwrap(), one);
        for (server, count) in [("rd", 2), ("archives", 3)] {
            pick(&s, &c, |a| a["server"] == server).await;
            let selected = totals(&mut db, &s).await.unwrap();
            assert_eq!(selected["corp"]["installs"], count);
            assert_eq!(selected["corp"]["basicCredit"], 0);
            assert_eq!(totals(&mut db, &s).await.unwrap(), selected);
        }
        let rev = first.as_i64().unwrap() as i32;
        db.execute(
            "DELETE FROM native_steps WHERE id=$1 AND rev=$2",
            &[&s.0, &rev],
        )
        .await
        .unwrap();
        assert!(totals(&mut db, &s).await.is_none());
    })
    .await
}
