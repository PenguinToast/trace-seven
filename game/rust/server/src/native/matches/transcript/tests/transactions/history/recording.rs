//! Cross-connection recording tests. A move is sent through command
//! dispatch in a private checkout schema. A switch to the second node
//! uses the same session credentials but no client or socket state.
use super::*;
mod editions;
mod encounter;
mod playback;
mod shortcuts;
mod spectating;
use crate::native::{
    delivery::Notice,
    testdb::{self, Peer},
};

async fn starter(c: &Peer, r: &Peer) -> String {
    let room = c
        .send(
            "room",
            json!({"format":"starter","side":"corp","private":true}),
        )
        .await;
    r.send("join", json!({"room":room,"side":"runner"})).await;
    for (peer, side) in [(c, Corp), (r, Runner)] {
        let deck = crate::native::rooms::deck::opponent(
            &json!(format!("starter-{}", side.name())),
            crate::native::matches::lifecycle::room_side(side),
        )
        .unwrap();
        peer.send("deck", json!({"room":room,"deck":deck})).await;
        peer.send("ready", json!({"room":room,"ready":true})).await;
    }
    c.send("inspect", json!({"room":room})).await["match"]
        .as_str()
        .unwrap()
        .into()
}

struct Session(String);
impl Session {
    /// Inject only the initial deal. Every subsequent operation uses the
    /// normal committed command, authorization, recovery and notice paths.
    async fn insert(
        db: &mut tokio_postgres::Client,
        seed: &str,
        mut game: ManualMatch,
        settings: Value,
        timing: Timing,
    ) -> Self {
        let mut base = json!({"id":crate::native::matches::random::<18>().unwrap(),"seed":seed,"at":crate::native::now(),
            "title":"Recorded position","head":0,"revision":0,"branch":0,"score":{}});
        base.as_object_mut()
            .unwrap()
            .extend(settings.as_object().unwrap().clone());
        let mut m: crate::native::matches::Match = serde_json::from_value(base).unwrap();
        timing.configure(&mut game);
        m.track(&game);
        let tx = db.transaction().await.unwrap();
        m.insert(&tx).await.unwrap();
        m.record(&tx, &game, -1, None, None, timing).await.unwrap();
        tx.commit().await.unwrap();
        Self(m.id)
    }
    async fn watch(&self, p: &Peer) -> Value {
        p.send("watch", json!({"match":self.0})).await
    }
    async fn history(&self, p: &Peer) -> Vec<Value> {
        p.send("history", json!({"match":self.0})).await["history"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn stamp(&self, v: &Value, mut args: Value) -> Value {
        args["match"] = json!(self.0);
        for field in ["revision", "branch"] {
            args[field] = v["brief"][field].clone();
        }
        args
    }
    fn key<'a>(s: &'a Value, kind: &'a str) -> &'a str {
        if matches!(kind, "concede" | "undo") {
            return kind;
        }
        s["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["kind"] == kind)
            .and_then(|a| a["key"].as_str())
            .unwrap_or_else(|| {
                panic!(
                    "{kind} in {} {:?}",
                    s["view"]["phase"],
                    s["view"]["actions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|a| &a["kind"])
                        .collect::<Vec<_>>()
                )
            })
    }
    async fn act(&self, p: &Peer, kind: &str) {
        let s = self.watch(p).await;
        p.send("move", self.stamp(&s, json!({"key":Self::key(&s,kind)})))
            .await;
    }
    async fn kept(c: &Peer, r: &Peer) -> Self {
        let s = Self(starter(c, r).await);
        s.act(c, "keep").await;
        s.act(r, "keep").await;
        s
    }
}

/// Compare the localized record with a legacy plain-text export only in
/// presentation tests. The live history carries one structured caption.
fn history_caption(point: &Value) -> String {
    assert!(point.get("label").is_none() && point.get("event").is_none());
    assert!(point["eventMessage"].get("raw").is_none());
    crate::native::matches::playback::messages::english(&point["labelMessage"]).unwrap()
}

fn free(h: &[Value]) -> Vec<Value> {
    h.iter()
        .filter(|p| p["free"] == true)
        .map(|p| p["rev"].clone())
        .collect()
}

fn fresh(actual: &Value, previous: &Value) {
    crate::native::testdb::fresh_offer(&actual["view"], &previous["view"]);
}

fn pushed_to<'a>(
    snapshot: &'a crate::native::delivery::Addressed,
    owner: &str,
) -> Option<&'a Value> {
    let who = crate::native::Identity::fixture(owner.to_owned(), Some(owner.to_owned()), None);
    snapshot.for_peer(crate::native::peer::Destination::for_test(&who))
}

fn delivered(notices: Vec<Notice>, seat: &str, previous: &Value) -> Value {
    let snapshot = notices
        .into_iter()
        .find_map(|n| match n {
            Notice::Seat(snapshot) => pushed_to(&snapshot, seat).cloned(),
            _ => None,
        })
        .expect("other seat must receive a push");
    let snapshot = snapshot["snapshot"].clone();
    assert_eq!(
        snapshot["brief"]["revision"],
        previous["brief"]["revision"].as_i64().unwrap() + 1
    );
    snapshot
}

// recording:145
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn safe_suffix_survives_a_single_undo_and_a_fork_but_never_a_disclosure() {
    testdb::replicas(|_, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session::kept(&c, &r).await;
        let start = s.watch(&c).await;
        s.act(&c, "credit").await;
        let one = s.watch(&c).await;
        s.act(&c, "credit").await;
        let old = s.watch(&c).await;
        assert_eq!(
            free(&s.history(&c).await),
            [start["step"].clone(), one["step"].clone()]
        );
        assert!(free(&s.history(&r).await).is_empty());
        r.reject("move", s.stamp(&old, json!({"key":"undo"})), "locked")
            .await;
        let undo = delivered(
            c.publish("move", s.stamp(&old, json!({"key":"undo"})))
                .await,
            "second",
            &old,
        );
        assert_eq!(
            undo["lastRewind"],
            json!({"by":"corp","count":1,"branch":1,"turn":one["view"]["turn"]})
        );
        assert_eq!(undo["step"], one["step"]);
        assert_eq!(s.watch(&c).await["undo"], true);
        s.act(&c, "credit").await;
        let c = right.resume(&c);
        let r = right.resume(&r);
        let current = s.watch(&c).await;
        assert_eq!(s.watch(&r).await["lastRewind"], undo["lastRewind"]);
        c.reject(
            "rewind",
            s.stamp(&current, json!({"to":old["step"]})),
            "timeline",
        )
        .await;
        let request = s.stamp(&current, json!({"to":start["step"]}));
        let sent = delivered(
            c.publish("rewind", request.clone()).await,
            "second",
            &current,
        );
        assert!(sent["rewind"].is_null());
        assert_eq!(
            sent["lastRewind"],
            json!({"by":"corp","count":2,"branch":2,"turn":start["view"]["turn"]})
        );
        let back = s.watch(&c).await;
        fresh(&back, &start);
        assert_eq!(back["undo"], false);
        c.reject("rewind", request, "board changed").await;
        s.act(&c, "draw").await;
        let drawn = s.watch(&c).await;
        s.act(&c, "credit").await;
        assert_eq!(free(&s.history(&c).await), [drawn["step"].clone()]);
        c.send(
            "rewind",
            s.stamp(&s.watch(&c).await, json!({"to":start["step"],"free":true})),
        )
        .await;
        let vote = s.watch(&r).await;
        assert_eq!(vote["rewind"]["by"], "corp");
        assert_eq!(
            vote["rewind"]["point"]["labelMessage"],
            json!({"key":"Corp decision"})
        );
        assert_eq!(vote["lastRewind"], sent["lastRewind"]);
        let hand = vote["view"]["corp"]["hand"].as_array().unwrap();
        assert_eq!(
            hand.len(),
            drawn["view"]["corp"]["hand"].as_array().unwrap().len()
        );
        assert!(hand.iter().all(|c| c.get("id").is_none()));
    })
    .await;
}

// recording:195
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn undoing_a_reply_does_not_reopen_the_preceding_seats_permit() {
    testdb::replicas(|_, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let s = Session::kept(&c, &r).await;
        for kind in ["credit", "credit", "credit", "end-turn", "select"] {
            s.act(&c, kind).await;
        }
        let handoff = s.watch(&c).await;
        assert_eq!(handoff["undo"], true);
        s.act(&r, "credit").await;
        s.act(&r, "undo").await;
        let returned = s.watch(&c).await;
        fresh(&returned, &handoff);
        assert_eq!(returned["undo"], false);
        assert_eq!(returned["lastRewind"]["by"], "runner");
        c.reject("move", s.stamp(&returned, json!({"key":"undo"})), "locked")
            .await;
        let last = s.history(&c).await.pop().unwrap();
        c.send("rewind", s.stamp(&returned, json!({"to":last["rev"]})))
            .await;
        assert_eq!(s.watch(&r).await["rewind"]["by"], "corp");
    })
    .await;
}

// recording:216
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn finished_replay_grants_capture_each_profile_once_and_authorize_reports() {
    testdb::replicas(|db,left,right| async move{
        let c=left.peer("first").await;
        let r=left.peer("second").await;
        let s=Session(starter(&c,&r).await);
        let replay=|seat:&str|json!({"match":s.0,"perspective":seat,"compression":"gzip"});
        c.reject("replay",replay("runner"),"Complete the match").await;
        db.execute("UPDATE accounts SET auto_share_replay=false WHERE owner='first'",&[]).await.unwrap();
        s.act(&r,"concede").await;
        let result=s.watch(&c).await;
        assert_eq!(result["brief"]["shared"],false);
        assert_eq!(result["brief"]["grantedView"],"runner");
        assert_eq!(c.send("replay",replay("runner")).await,r.send("replay",replay("runner")).await);
        r.reject("replay",replay("corp"),"shared").await;
        for p in [&c,&r]{
            p.reject("replay",replay("omni"),"Both seats").await;
            p.reject("rewind",s.stamp(&result,json!({"to":0})),"shared").await;
            p.reject("dismissOffer",s.stamp(&result,json!({"offer":"share","by":"runner"})),"shared").await;
        }
        let mut report=json!({"description":"Move at the opening deal","width":900,"height":600,"page":"replay",
        "position":{"match":s.0,"branch":result["brief"]["branch"],"step":result["step"],"move":0,"perspective":"runner"}});
        assert!(!c.send("reportBug",report.clone()).await.is_null());
        report["position"]["perspective"]="corp".into();
        r.reject("reportBug",report,"unavailable").await;
        db.execute("UPDATE accounts SET auto_share_replay = (owner='first')",&[]).await.unwrap();
        let c=right.resume(&c);let r=right.resume(&r);
        assert_eq!(c.send("replay",replay("runner")).await,r.send("replay",replay("runner")).await);
        r.reject("replay",replay("corp"),"shared").await;
        c.send("share",s.stamp(&result,json!({"grant":true,"accept":true}))).await;
        assert_eq!(s.watch(&r).await["brief"]["shared"],true);
        assert!(!r.send("replay",replay("omni")).await.is_null());
    }).await;
}

async fn propose(s: &Session, by: &Peer, runner: &Peer, rev: &Value) -> Value {
    by.send("rewind", s.stamp(&s.watch(by).await, json!({"to":rev})))
        .await;
    let pending = s.watch(runner).await;
    assert_eq!(pending["brief"]["winner"], "runner");
    assert_eq!(
        pending["rewind"]["point"]["labelMessage"],
        json!({"key":"Corp decision"})
    );
    s.stamp(&pending, json!({"proposal":pending["rewind"]["proposal"]}))
}

// recording:252
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn ending_a_fork_needs_separate_replay_consent_and_the_reopened_head_keeps_table_chat() {
    testdb::replicas(|db,left,right|async move{
        let c=left.peer("first").await;
        let r=right.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false",&[]).await.unwrap();
        let s=Session::kept(&c,&r).await;
        let before=s.watch(&c).await;
        s.act(&c,"concede").await;
        let result=s.watch(&r).await;
        let last=s.history(&r).await.pop().unwrap();
        assert_eq!(last["labelMessage"],json!({"key":"Corp decision"}));
        assert_eq!(last["rev"],before["brief"]["revision"]);
        c.send("share",s.stamp(&result,json!({}))).await;
        r.send("rematch",s.stamp(&s.watch(&r).await,json!({}))).await;
        let request=propose(&s,&c,&r,&last["rev"]).await;
        // The record names only the edge. No label, event, keyed offer
        // or balance snapshot is needed to rebuild either review.
        let rev=result["step"].as_i64().unwrap() as i32;
        let row=db.query_one("SELECT data->'rewind', frame FROM native_matches JOIN native_steps USING(id) WHERE id=$1 AND rev=$2",&[&s.0,&rev]).await.unwrap();
        let proposal=row.get::<_,Value>(0);
        assert_eq!(proposal,json!({"by":"corp","proposal":request["proposal"],"count":1,"to":last["rev"],"first":rev}));
        let saved=row.get::<_,Vec<u8>>(1);
        assert!(!saved.is_empty());
        let rewind=&s.watch(&c).await["rewind"];
        assert_eq!(rewind["point"]["labelMessage"],json!({"key":"Concede"}));
        assert_eq!(rewind["contextMessages"]["distance"],json!({"key":"{0} decision back","args":{"0":1}}));
        assert_eq!(rewind["contextMessages"]["board"]["args"]["0"]["args"]["0"],before["view"]["corp"]["credits"]);
        let answer=|mut request:Value,agree:bool|{request["agree"]=agree.into();request};
        c.reject("answer",answer(request.clone(),true),"other player").await;
        r.reject("share",request.clone(),"pending rewind").await;
        c.reject("rematch",request.clone(),"pending rewind").await;
        r.send("chat",json!({"match":s.0,"text":"Only the concession?"})).await;
        r.send("answer",answer(request,false)).await;
        assert_eq!(s.watch(&r).await["view"],result["view"]);
        assert_eq!(s.watch(&c).await["brief"]["share"],true);
        let next=propose(&s,&r,&r,&last["rev"]).await;
        c.send("answer",answer(next,true)).await;
        let prior=db.query_one("SELECT frame FROM native_steps WHERE id=$1 AND rev=$2",&[&s.0,&rev]).await.unwrap();
        assert_eq!(prior.get::<_,Vec<u8>>(0),saved);
        let resumed=s.watch(&c).await;
        fresh(&resumed,&before);
        assert!(resumed["brief"]["winner"].is_null());
        assert_eq!(resumed["brief"]["share"],false);
        assert_eq!(s.watch(&r).await["brief"]["rematch"],false);
        assert_eq!(resumed["chat"].as_array().unwrap().last().unwrap()["text"],"Only the concession?");
        s.act(&c,"credit").await;
        s.act(&r,"concede").await;
        c.reject("share",s.stamp(&result,json!({})),"board changed").await;
        r.reject("rematch",s.stamp(&result,json!({})),"board changed").await;
        r.send("share",s.stamp(&s.watch(&r).await,json!({"grant":true,"accept":false}))).await;
        assert_eq!(c.send("replay",json!({"match":s.0,"perspective":"runner"})).await["perspective"],"runner");
        r.reject("replay",json!({"match":s.0,"perspective":"omni"}),"Both seats").await;
        for p in [&c,&r] {p.send("rematch",s.stamp(&s.watch(p).await,json!({}))).await;}
        c.reject("rewind",s.stamp(&s.watch(&c).await,json!({"to":0})),"rematch").await;
    }).await;
}

fn gain(snapshot: &Value) -> &Value {
    let view = &snapshot["view"];
    let events = view["events"].as_array().unwrap();
    let credit = events.last().unwrap();
    let id = &credit["eventId"];
    assert!(id.is_string(), "{credit}");
    assert_eq!(credit["at"], view["logCount"]);
    let gain = &view["resources"][0];
    assert!(
        gain["transactionId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    );
    assert_eq!(gain["owner"], credit["at"]);
    assert_eq!(gain["cause"], json!({"kind":"event","event":id}));
    gain
}

// recording:512
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_open_vote_does_not_move_the_receipt_or_history_off_the_original_revision() {
    testdb::replicas(|_, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session::kept(&c, &r).await;
        s.act(&c, "credit").await;
        let start = s.watch(&c).await;
        let previous = s.watch(&r).await;
        assert!(start["step"].is_number());
        gain(&start);
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(
            s.watch(&c).await["view"]["resources"],
            start["view"]["resources"]
        );
        s.act(&c, "credit").await;
        let next = s.watch(&r).await;
        assert_ne!(next["step"], start["step"]);
        assert_eq!(
            next["view"]["corp"]["credits"],
            start["view"]["corp"]["credits"].as_i64().unwrap() + 1
        );
        assert_eq!(
            next["view"]["eventCount"],
            previous["view"]["eventCount"].as_i64().unwrap() + 1
        );
        let mut expected = gain(&previous).clone();
        let current = gain(&next);
        assert_ne!(current["cause"], expected["cause"]);
        assert_ne!(current["transactionId"], expected["transactionId"]);
        expected["transactionId"] = current["transactionId"].clone();
        expected["owner"] = next["view"]["logCount"].clone();
        expected["cause"] = current["cause"].clone();
        assert_eq!(next["view"]["resources"], json!([expected]));
        r.send("rewind", s.stamp(&next, json!({"to":start["step"]})))
            .await;
        let vote = s.watch(&r).await;
        assert_eq!(vote["step"], next["step"]);
        assert!(vote["brief"]["revision"].as_i64() > next["brief"]["revision"].as_i64());
        assert_eq!(vote["view"]["resources"], next["view"]["resources"]);
    })
    .await;
}

fn ids(cards: &[Value]) -> Vec<&str> {
    let mut ids = cards
        .iter()
        .map(|card| card["id"].as_str().unwrap())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids
}

// recording:468
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_discard_plan_and_the_confirmed_hq_discards_stay_private_when_both_sessions_reconnect() {
    testdb::replicas(|_, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session::kept(&c, &r).await;
        for kind in ["draw", "credit", "credit"] {
            s.act(&c, kind).await;
        }
        let before = s.watch(&c).await;
        let other = s.watch(&r).await;
        let offer = before["view"]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["discardCount"] == 2)
            .unwrap();
        let cards = &before["view"]["corp"]["hand"].as_array().unwrap()[..2];
        let picks = cards.iter().map(|p| p["uid"].clone()).collect::<Vec<_>>();
        let key = format!("discard/{}", offer["key"].as_str().unwrap());
        for bad in [
            json!({"key":offer["key"],"discards":picks}),
            json!({"key":key}),
            json!({"key":key,"discards":[picks[0],picks[0]]}),
        ] {
            c.reject("move", s.stamp(&before, bad), "discard").await;
        }
        assert_eq!(s.watch(&c).await, before);
        let c = right.resume(&c);
        let r = right.resume(&r);
        assert_eq!(s.watch(&c).await, before);
        assert_eq!(s.watch(&r).await, other);
        c.send(
            "move",
            s.stamp(&before, json!({"key":key,"discards":picks})),
        )
        .await;
        let after = s.watch(&c).await;
        let other = s.watch(&r).await;
        assert_eq!(
            after["brief"]["revision"],
            before["brief"]["revision"].as_i64().unwrap() + 1
        );
        let archives = other["view"]["corp"]["discard"].as_array().unwrap();
        assert_eq!(archives.len(), 2);
        assert!(
            archives
                .iter()
                .all(|p| p.get("id").is_none() && !picks.contains(&p["uid"]))
        );
        let label = s.history(&c).await.pop().unwrap();
        let private = history_caption(&label);
        assert!(
            private.starts_with("End turn · Discard ") && private.contains(", "),
            "{label}"
        );
        assert_eq!(
            s.history(&r).await.pop().unwrap()["labelMessage"],
            json!({"key":"Corp decision"})
        );
        let c = left.resume(&c);
        let r = left.resume(&r);
        assert_eq!(s.watch(&c).await, after);
        assert_eq!(s.watch(&r).await, other);
        s.act(&r, "credit").await;
        assert_eq!(
            ids(s.watch(&c).await["view"]["corp"]["discard"]
                .as_array()
                .unwrap()),
            ids(cards)
        );
        s.act(&r, "concede").await;
        let caption = format!("corp · {private}");
        for (peer, side, expected) in [
            (&c, "corp", caption.as_str()),
            (&r, "runner", "corp decision"),
        ] {
            let tape = peer
                .send("replay", json!({"match":s.0,"perspective":side}))
                .await;
            let rows = tape["decisions"].as_array().unwrap();
            assert_eq!(rows[rows.len() - 3], expected);
        }
    })
    .await;
}
