//! tests/server/paidResponses.test.ts. Submit genuine client frames against
//! the same database from both seats, including the loser of each race.
use super::*;
use crate::native::matches::playback;
use crate::native::matches::{self, playback::compact};

fn offers(snapshot: &Value) -> &[Value] {
    snapshot["view"]["responses"]
        .as_array()
        .unwrap_or_else(|| panic!("no responses in {}", snapshot["view"]["phase"]))
}
fn payment(s: &Session, state: &Value, card: &Value) -> Value {
    let offer = offers(state)
        .iter()
        .find(|a| a["gripPump"].is_number())
        .unwrap();
    s.stamp(state,json!({"key":format!("grip-break/{}",offer["key"].as_str().unwrap()),"gripBreak":{"subs":[],"cards":[card]}}))
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_response_debits_the_named_grip_copy_once_then_waits_for_its_trash_reaction() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let mut p = position();
        p["side"] = json!("corp");
        p["clicks"] = json!(3);
        p["runner"]["hand"] = json!(["strike_fund", "strike_fund"]);
        p["rig"] = json!(["audrey_v2"]);
        let s = table(&mut db, p).await;
        let before = s.watch(&r).await;
        let hand = &before["view"]["runner"]["hand"];
        let kept = &hand[0]["uid"];
        let paid = &hand[1]["uid"];
        assert_ne!(paid, kept);
        let stale = payment(&s, &before, paid);
        s.act(&c, "credit").await;
        r.reject("move", stale.clone(), "board changed").await;
        let now = s.watch(&r).await;
        let current = payment(&s, &now, paid);
        let mut expired = current.clone();
        expired["key"] = stale["key"].clone();
        invalid(&r, expired).await;
        invalid(&r, payment(&s, &now, &before["view"]["rig"][0]["uid"])).await;
        assert_eq!(s.watch(&r).await, now);
        once(&r, current, revision(&now) + 2).await;
        let cold = right.resume(&r);
        let prompt = s.watch(&cold).await;
        let runner = &prompt["view"]["runner"];
        assert_eq!(runner["hand"][0]["uid"], *kept);
        assert_eq!(runner["hand"].as_array().unwrap().len(), 1);
        assert_eq!(runner["discard"][0]["uid"], *paid);
        let balance = before["view"]["runner"]["credits"].as_i64().unwrap();
        assert_eq!(runner["credits"], balance);
        assert!(
            !s.watch(&c).await["view"]
                .to_string()
                .contains(kept.as_str().unwrap())
        );
        pick(&s, &cold, |a| a["answer"] == true).await;
        assert_eq!(
            s.watch(&cold).await["view"]["runner"]["credits"],
            balance + 2
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn one_revision_can_accept_a_bluff_or_the_opposing_click_but_never_both() {
    testdb::replicas(|_, left, right| async move {
        let c = left.peer("first").await;
        let r = left.peer("second").await;
        let s = Session(starter(&c, &r).await);
        let initial = s.watch(&r).await;
        assert!(initial["view"]["responses"].is_null());
        invalid(&r, s.stamp(&initial, json!({"key":"respond"}))).await;
        s.act(&c, "keep").await;
        s.act(&r, "keep").await;
        s.act(&c, "credit").await;
        let open = s.watch(&c).await;
        assert_eq!(open["undo"], true);
        assert!(open["view"]["responses"].is_null());
        assert_eq!(s.watch(&r).await["view"]["responses"], json!([]));
        let request = s.stamp(&open, json!({"key":"respond"}));
        invalid(&c, request.clone()).await;
        let rival = right.resume(&r);
        let claim = s.stamp(&open, json!({"key":Session::key(&open,"credit")}));
        let a = matches::random::<18>().unwrap();
        let b = matches::random::<18>().unwrap();
        let (click, respond) = tokio::join!(
            c.request("move", claim, &a),
            rival.request("move", request, &b)
        );
        assert_ne!(click.is_ok(), respond.is_ok());
        let spent = i64::from(click.is_ok());
        let lost = click.err().or_else(|| respond.err()).unwrap();
        assert!(format!("{lost:?}").contains("board changed"));
        let next = s.watch(&c).await;
        assert_eq!(revision(&next), revision(&open) + 1);
        let before = &open["view"]["corp"];
        assert_eq!(
            next["view"]["corp"]["clicks"],
            before["clicks"].as_i64().unwrap() - spent
        );
        assert_eq!(
            next["view"]["corp"]["credits"],
            before["credits"].as_i64().unwrap() + spent
        );
        if spent != 0 {
            command(&s, &r, "respond").await;
        }
        let bluff = s.watch(&r).await;
        assert_eq!(bluff["view"]["phase"], "response");
        assert_eq!(actions(&bluff).len(), 1);
        assert_eq!(actions(&bluff)[0]["kind"], "continue");
        for peer in [&c, &r] {
            let now = s.watch(peer).await;
            assert_eq!(now["undo"], false);
            peer.reject("move", s.stamp(&now, json!({"key":"undo"})), "locked")
                .await;
        }
        s.act(&r, "continue").await;
        let closed = s.watch(&r).await;
        assert_eq!(closed["view"]["decision"], "corp");
        assert!(closed["view"]["responses"].is_null());
        invalid(&r, s.stamp(&closed, json!({"key":"respond"}))).await;
        assert!(free(&s.history(&c).await).is_empty());
    })
    .await;
}

fn unsigned(v: &[Value]) -> Vec<Value> {
    v.iter()
        .cloned()
        .map(|mut a| {
            a.as_object_mut().unwrap().remove("key");
            a
        })
        .collect()
}
fn caption(h: &[Value]) -> &str {
    let point = h.last().unwrap();
    point["labelMessage"]["key"].as_str().unwrap()
}

async fn paired(responder: trace7_live::manual::Side) {
    testdb::replicas(move |mut db,left,right|async move{
        let c=left.peer("first").await;
        let r=left.peer("second").await;
        let (active,other,owner)=if responder==Corp{(&r,&c,"second")}else{(&c,&r,"first")};
        let turn=responder.other().name();
        let mut p=position();
        p["side"]=json!(turn);
        p["clicks"]=json!(if responder==Corp{4}else{3});
        p["rig"]=json!(["no_free_lunch"]);
        p["servers"]=json!([{"id":"remote1","root":["nico_campaign"]},{"id":"remote2","root":["nico_campaign"]}]);
        let s=table(&mut db,p).await;
        let previous=s.watch(other).await;
        let old=&offers(&previous)[0]["key"];
        s.act(active,"credit").await;
        let open=s.watch(active).await;
        assert_eq!(open["undo"],true);
        assert_eq!(open["view"]["phase"],"action");
        assert_eq!(open["view"]["window"],"response");
        assert!(open["view"]["responses"].is_null());
        let paid=offer(&open,|a|if responder==Corp{a["kind"]=="ability"&&a["id"]=="no_free_lunch"}else{a["kind"]=="rez"&&a["id"]=="nico_campaign"});
        other.reject("move",s.stamp(&previous,json!({"key":old})),"board changed").await;
        invalid(other,s.stamp(&open,json!({"key":old}))).await;
        let options=offers(&s.watch(other).await).to_vec();
        let waiting=delivered(other.publish("move",s.stamp(&open,json!({"key":"respond"}))).await,owner,&open);
        assert_eq!(waiting["view"]["decision"],responder.name());
        assert!(actions(&waiting).is_empty());
        assert!(waiting["view"]["responses"].is_null());
        assert_eq!(waiting["undo"],false);
        active.reject("move",s.stamp(&open,json!({"key":paid["key"]})),"board changed").await;
        let prompt=s.watch(other).await;
        assert_eq!(prompt["view"]["phase"],"response");
        assert!(prompt["view"]["responses"].is_null());
        assert_eq!(actions(&prompt).iter().filter(|a|a["kind"]!="continue").map(|a|&a["card"]).collect::<Vec<_>>(),options.iter().map(|a|&a["card"]).collect::<Vec<_>>());
        assert_eq!(caption(&s.history(other).await),"Respond between clicks");
        let private=json!([s.watch(&r).await["view"],s.history(&r).await]).to_string();
        for secret in ["nico_campaign","Nico Campaign","respond/"]{assert!(!private.contains(secret),"{secret}");}
        s.act(other,"continue").await;
        let closed=s.watch(active).await;
        assert_eq!(closed["view"]["decision"],turn);
        assert_eq!(closed["view"][turn]["clicks"],open["view"][turn]["clicks"]);
        invalid(other,s.stamp(&closed,json!({"key":"respond"}))).await;
        active.send("rewind",s.stamp(&closed,json!({"to":open["step"]}))).await;
        let vote=s.watch(other).await;
        assert!(vote["view"]["responses"].is_null());
        other.send("answer",s.stamp(&vote,json!({"proposal":vote["rewind"]["proposal"],"agree":true}))).await;
        let before=s.watch(active).await;
        fresh(&before,&open);
        command(&s,other,"stop/encounter-ice/always").await;
        let offered=s.watch(other).await;
        assert_eq!(revision(&offered),revision(&before));
        assert_eq!(offered["view"]["stops"]["encounter-ice"],"always");
        assert_eq!(s.watch(active).await["view"],before["view"]);
        let current=offers(&offered);
        assert_eq!(unsigned(current),unsigned(&options));
        if responder==Corp{
            assert_eq!(current.len(),2);
            assert!(current.iter().all(|a|a["id"]=="nico_campaign"));
            assert_ne!(current[0]["key"],current[1]["key"]);
        }
        let selected=current.last().unwrap();
        invalid(other,s.stamp(&offered,json!({"key":options.last().unwrap()["key"]}))).await;
        let request=s.stamp(&offered,json!({"key":selected["key"]}));
        invalid(active,request.clone()).await;
        invalid(other,s.stamp(&offered,json!({"key":format!("{}x",selected["key"].as_str().unwrap())}))).await;
        let mut bad=request.clone();
        bad["branch"]=open["brief"]["branch"].clone();
        other.reject("move",bad,"board changed").await;
        let receipt=matches::random::<18>().unwrap();
        let delivery=other.dispatch("move",request.clone(),&receipt).await.unwrap();
        assert_eq!(delivery.value,revision(&before)+1);
        assert_eq!(other.request("move",request.clone(),&receipt).await.unwrap(),delivery.value);
        other.reject("move",request,"board changed").await;
        active.reject("move",s.stamp(&before,json!({"key":paid["key"]})),"board changed").await;
        let resolved=delivered(delivery.notifications,owner,&before);
        let v=&resolved["view"];
        assert_eq!(v["phase"],"action");
        assert_eq!(v["decision"],turn);
        assert_eq!(v[turn]["clicks"],open["view"][turn]["clicks"]);
        offer(&resolved,|a|a["kind"]==paid["kind"]&&a["card"]==paid["card"]);
        assert_eq!(v["corp"]["credits"],before["view"]["corp"]["credits"].as_i64().unwrap()-if responder==Corp{2}else{0});
        assert_eq!(v["runner"]["credits"],before["view"]["runner"]["credits"].as_i64().unwrap()+if responder==Runner{3}else{0});
        let rezzed:Vec<_>=v["servers"].as_array().unwrap().iter().flat_map(|s|s["root"].as_array().unwrap()).filter(|p|p["rezzed"]==true).map(|p|&p["uid"]).collect();
        if responder==Corp{assert_eq!(rezzed,[&selected["card"]]);}else{
            assert!(rezzed.is_empty());
            assert!(v["runner"]["discard"].as_array().unwrap().iter().any(|p|p["uid"]==selected["card"]));
        }
        assert_eq!(resolved["undo"],false);
        assert_eq!(s.watch(other).await["undo"],false);
        assert_eq!(caption(&s.history(other).await),"Respond between clicks");
        assert_eq!(caption(&s.history(active).await),if responder==Corp{"Corp decision"}else{"Runner decision"});
        invalid(other,s.stamp(&resolved,json!({"key":"respond"}))).await;
        let cold=right.resume(active);
        assert_eq!(s.watch(&cold).await["view"],resolved["view"]);
        assert_eq!(s.watch(&right.resume(other)).await["view"]["stops"]["encounter-ice"],"always");
        s.act(&cold,"concede").await;
        let tape=cold.send("replay",json!({"match":s.0,"perspective":turn})).await;
        let views=tape["views"].as_array().unwrap();
        for (offset,snap) in [(2,&resolved),(3,&open)]{
            let mut expected=compact(snap["view"].clone()).unwrap();
            playback::messages::expand(&mut expected).unwrap();
            expected["actions"]=json!([]);
            assert_eq!(views[views.len()-offset],expected);
        }
        assert!(!tape["decisions"].to_string().contains("respond/"));
    }).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_direct_corp_response_preserves_priority_copy_and_cost_across_a_rewind() {
    Box::pin(paired(Corp)).await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_direct_runner_response_preserves_priority_copy_and_cost_across_a_rewind() {
    Box::pin(paired(Runner)).await;
}
