use super::*;

async fn pick(s: &Session, p: &Peer, select: impl Fn(&Value) -> bool) {
    let state = s.watch(p).await;
    let offer = state["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| select(a))
        .unwrap_or_else(|| panic!("unavailable in {}", state["view"]["actions"]));
    p.send("move", s.stamp(&state, json!({"key":offer["key"]})))
        .await;
}

fn subroutines<'a>(state: &'a Value, ice: &Value) -> &'a [Value] {
    state["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["ice"].as_array().unwrap())
        .find(|p| p["uid"] == *ice)
        .unwrap()["subs"]
        .as_array()
        .unwrap()
}

fn breaker(state: &Value) -> &Value {
    state["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "cleaver" && a.get("breakQuote").is_some())
        .unwrap()
}

fn broken(state: &Value, ice: &Value) -> Vec<bool> {
    subroutines(state, ice)
        .iter()
        .map(|row| row["broken"].as_bool().unwrap())
        .collect()
}

// recording:405
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_cold_selective_break_keeps_the_authorized_rows_private_and_rejects_the_old_fork_key() {
    testdb::replicas(|_, left, right| async move {
        let r = left.peer("second").await;
        let s = Session(
            r.send("solo", json!({"puzzle":"pressure-test"}))
                .await
                .as_str()
                .unwrap()
                .into(),
        );
        let r = right.resume(&r);
        pick(&s, &r, |a| a["id"] == "red_team").await;
        pick(&s, &r, |a| {
            a["server"] == "archives" || a["mode"] == "archives"
        })
        .await;
        s.act(&r, "continue").await;
        pick(&s, &r, |a| a["id"] == "overclock").await;
        pick(&s, &r, |a| a["server"] == "hq" || a["mode"] == "hq").await;
        let encounter = s.watch(&r).await;
        let r = left.resume(&r);
        let before = s.watch(&r).await;
        assert_eq!(encounter, before);
        let offer = breaker(&before);
        let ice = &offer["breakQuote"]["ice"];
        let rows = subroutines(&before, ice);
        assert_eq!(rows.len(), 3);
        let ids = rows
            .iter()
            .map(|row| row["rowId"].as_str().unwrap())
            .collect::<Vec<_>>();
        let key = format!("break/{}", offer["key"].as_str().unwrap());
        for mut invalid in [
            json!({}),
            json!({"breakPlan":null}),
            json!({"breakPlan":{"ice":ice,"subs":[ids[1],ids[1]]}}),
            json!({"breakPlan":{"ice":ice,"subs":["wrong-row"]}}),
            json!({"breakPlan":{"ice":"other","subs":[ids[1]]}}),
        ] {
            invalid["key"] = key.clone().into();
            r.reject("move", s.stamp(&before, invalid), "subroutine")
                .await;
        }
        r.reject(
            "move",
            s.stamp(
                &before,
                json!({"key":offer["key"],"breakPlan":{"ice":ice,"subs":[ids[1]]}}),
            ),
            "subroutine",
        )
        .await;
        assert_eq!(s.watch(&r).await, before);
        let plan = s.stamp(
            &before,
            json!({"key":key,"breakPlan":{"ice":ice,"subs":[ids[1],ids[2]]}}),
        );
        r.send("move", plan.clone()).await;
        assert_eq!(broken(&s.watch(&r).await, ice), [false, true, true]);
        let history = s.history(&r).await.pop().unwrap();
        let label = history_caption(&history);
        for term in ["Cleaver", "Pharos", "#2, #3", "5₡"] {
            assert!(label.contains(term), "{label}");
        }
        let r = right.resume(&r);
        s.act(&r, "concede").await;
        let caption = format!("runner · {label}");
        for (seat, expected) in [("runner", caption.as_str()), ("corp", "runner decision")] {
            let tape = r
                .send("replay", json!({"match":s.0,"perspective":seat}))
                .await;
            let decisions = tape["decisions"].as_array().unwrap();
            assert_eq!(decisions[decisions.len() - 2], expected);
        }
        r.send(
            "rewind",
            s.stamp(&s.watch(&r).await, json!({"to":encounter["step"]})),
        )
        .await;
        let restored = s.watch(&r).await;
        fresh(&restored, &before);
        r.reject("move", plan, "board changed").await;
        let fork = format!("break/{}", breaker(&restored)["key"].as_str().unwrap());
        r.send(
            "move",
            s.stamp(
                &restored,
                json!({"key":fork,"breakPlan":{"ice":ice,"subs":[ids[0],ids[2]]}}),
            ),
        )
        .await;
        assert_eq!(broken(&s.watch(&r).await, ice), [true, false, true]);
    })
    .await;
}

// recording:370
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_cold_lesson_binds_its_trash_cue_to_the_actual_legal_offer_then_advances() {
    testdb::replicas(|mut db, left, right| async move {
        let r = left.peer("second").await;
        let s = Session(
            r.send(
                "solo",
                json!({"side":"runner","level":0,"runId":"lessons","lesson":"runnerGame"}),
            )
            .await
            .as_str()
            .unwrap()
            .into(),
        );
        for _ in 0..80 {
            let state = s.watch(&r).await;
            let view = &state["view"];
            if view["decision"] == "corp" {
                assert!(
                    r.opponent(&s.0, state["brief"]["revision"].as_i64().unwrap() as i32)
                        .await
                );
            } else if view["phase"] == "access" {
                let find = |v: &Value| {
                    v["view"]["actions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|a| a["access"] == "trash")
                        .unwrap()
                        .clone()
                };
                let mut old = find(&state);
                let quoted = old["creditCost"].as_i64().unwrap();
                assert!(quoted > 0);
                let stale = {
                    let tx = db.transaction().await.unwrap();
                    let m = crate::native::matches::Match::load(&tx, &s.0, "second", false)
                        .await
                        .unwrap();
                    let (game, _) = Box::pin(m.position(&tx, m.head)).await.unwrap();
                    board::SignedMenu::earlier_offer(
                        &m,
                        &game,
                        Runner,
                        Action::Encounter(RunChoice::Trash(quoted as i16 - 1)),
                    )
                };
                for field in ["creditCost", "access"] {
                    old.as_object_mut().unwrap().remove(field);
                }
                let r = right.resume(&r);
                let reopened = s.watch(&r).await;
                let current = find(&reopened);
                assert_ne!(current, old);
                // Stable identity ignores a presentation-only change.
                assert_eq!(current["key"], old["key"]);
                assert_eq!(current["key"], reopened["instruction"]["key"]);
                assert_eq!(current["creditCost"], quoted);
                assert_ne!(current["key"], stale);
                let invalid = s.stamp(&reopened, json!({"key":stale}));
                assert!(r.request("move", invalid, "old-price").await.is_err());
                r.send("move", s.stamp(&reopened, json!({"key":current["key"]})))
                    .await;
                let next = s.watch(&r).await;
                assert_eq!(
                    next["view"]["runner"]["credits"],
                    reopened["view"]["runner"]["credits"].as_i64().unwrap() - quoted
                );
                assert!(
                    next["view"]["corp"]["discard"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|p| p["id"] == "nico_campaign")
                );
                assert_eq!(
                    next["instruction"]["number"],
                    reopened["instruction"]["number"].as_i64().unwrap() + 1
                );
                return;
            } else {
                let key = state["instruction"]["key"]
                    .as_str()
                    .unwrap_or_else(|| panic!("no cue at {state}"));
                r.send("move", s.stamp(&state, json!({"key":key}))).await;
            }
        }
        panic!("the lesson never offered the access");
    })
    .await;
}

fn hq(s: &Value) -> &[Value] {
    s["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|site| site["id"] == "hq")
        .unwrap()["ice"]
        .as_array()
        .unwrap()
}

fn layered(s: &Value) -> Value {
    s["view"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["serverInstall"]["server"] == "hq" && a["serverInstall"]["zone"] == "ice")
        .unwrap()
        .clone()
}

// recording:321
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_layered_ice_install_remembers_which_cards_were_kept_or_replaced_only_in_its_own_history()
{
    use crate::native::matches::{fixed_game, test_seats};
    testdb::replicas(|mut db,left,right|async move{
        let c=left.peer("first").await;
        let r=left.peer("second").await;
        let game=fixed_game("layers","starter");
        let mut seats=test_seats();
        for side in ["corp","runner"]{seats[side]["deck"]["format"]="starter".into();}
        let s=Session::insert(&mut db,"layers",game,json!({"seats":seats}),Timing::smart()).await;
        s.act(&c,"keep").await;
        s.act(&r,"keep").await;
        pick(&s,&c,|a|a["server"]=="hq").await;
        let current=s.watch(&c).await;
        let c=right.resume(&c);
        let first=s.history(&c).await.remove(0);
        assert_eq!(first,json!({"rev":0,"turn":0,"phase":"mulligan","side":"corp","labelMessage":{"key":"Keep hand"},"eventMessage":{"cause":{"kind":"rule","rule":"setup"},"kind":"other","message":{"key":"Corp keeps their hand"},"side":"corp"}}));
        let before=s.watch(&c).await;
        assert_eq!(before,current);
        let second=layered(&before);
        assert_eq!(hq(&before)[0]["installedThisTurn"],true);
        assert_eq!(second["serverInstall"]["cost"],1);
        c.send("move",s.stamp(&before,json!({"key":second["key"],"trashInstalled":[]}))).await;
        let both=s.watch(&c).await;
        assert_eq!(hq(&both).len(),2);
        let history=s.history(&c).await.pop().unwrap();
        assert!(history_caption(&history).contains("Keep all ice"),"{history}");
        c.send("rewind",s.stamp(&both,json!({"to":before["step"]}))).await;
        let restored=s.watch(&c).await;
        let fork=layered(&restored);
        assert_ne!(second["key"],fork["key"]);
        let mut expected=second.clone();
        expected["key"]=fork["key"].clone();
        assert_eq!(expected,fork);
        c.send("move",s.stamp(&restored,json!({"key":fork["key"],"trashInstalled":[hq(&restored)[0]["uid"]]}))).await;
        let placed=s.watch(&c).await;
        assert_eq!(hq(&placed).len(),1);
        assert_eq!(hq(&placed)[0]["id"],second["id"]);
        let changed=s.history(&c).await.pop().unwrap();
        assert!(history_caption(&changed).contains("Trash #1 Whitespace"),"{changed}");
        assert_eq!(s.history(&r).await.pop().unwrap()["labelMessage"],json!({"key":"Corp decision"}));
        let c=left.resume(&c);
        s.act(&c,"concede").await;
        let caption=format!("corp · {}",history_caption(&changed));
        for (peer,side,expected) in [(&c,"corp",caption.as_str()),(&r,"runner","corp decision")] {
            let tape=peer.send("replay",json!({"match":s.0,"perspective":side})).await;
            let decisions=tape["decisions"].as_array().unwrap();
            assert_eq!(decisions[decisions.len()-2],expected);
        }
    }).await;
}
