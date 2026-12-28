use super::*;

fn counts(state: &Value) -> Vec<u64> {
    state["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["root"].as_array().unwrap())
        .filter(|p| p["id"] != "moon_pool")
        .map(|p| p["counters"]["advancement"].as_u64().unwrap_or_default())
        .collect()
}

fn group(s: &Session, state: &Value, count: usize) -> Value {
    let keys: Vec<_> = actions(state)
        .iter()
        .filter(|a| a["kind"] == "select")
        .take(count)
        .map(|a| a["key"].as_str().unwrap())
        .collect();
    s.stamp(
        state,
        json!({"key":format!("pick/{}",keys[0]),"pickKeys":keys}),
    )
}

// runDrops:10
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn grouped_advancements_are_one_move_and_a_fork_can_select_a_smaller_group() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("first").await;
        let s = puzzle(&p, "low-tide").await;
        pick(&s, &p, |a| a["id"] == "business_as_usual").await;
        pick(&s, &p, |a| a["mode"] == "advance").await;
        let before = s.watch(&p).await;
        let plan = group(&s, &before, usize::MAX);
        let mut bad = plan.clone();
        bad["key"] = plan["pickKeys"][0].clone();
        invalid(&p, bad).await;
        let mut bad = plan.clone();
        bad.as_object_mut().unwrap().remove("pickKeys");
        invalid(&p, bad).await;
        let mut bad = plan.clone();
        bad["pickKeys"][1] = plan["pickKeys"][0].clone();
        invalid(&p, bad).await;
        assert_eq!(s.watch(&p).await["view"], before["view"]);
        assert_eq!(p.send("move", plan.clone()).await, revision(&before) + 1);
        p.reject("move", plan.clone(), "board changed").await;
        let p = right.resume(&p);
        s.act(&p, "credit").await;
        let now = s.watch(&p).await;
        assert_eq!(counts(&now), [2, 1]);
        p.send("rewind", s.stamp(&now, json!({"to":before["step"]})))
            .await;
        let back = s.watch(&p).await;
        fresh(&back, &before);
        invalid(&p, s.stamp(&back, plan)).await;
        p.send("move", group(&s, &back, 1)).await;
        assert_eq!(counts(&s.watch(&p).await), [2, 0]);
    })
    .await;
}

fn gesture(s: &Session, state: &Value, card: &str, server: &str) -> Value {
    let a = offer(state, |a| a["id"] == card);
    s.stamp(
        state,
        json!({"key":format!("run/{}",a["key"].as_str().unwrap()),"runServer":server}),
    )
}

fn verify_run(state: &Value, server: &str, a: &Value, virus_access: Option<u32>) {
    assert_eq!(state["view"]["run"]["server"], server);
    let mut source = json!({"uid":a["card"],"id":a["id"]});
    if let Some(n) = virus_access {
        source["virusAccess"] = n.into();
    }
    assert_eq!(state["view"]["runSource"], source);
}

fn spent_click(before: &Value, after: &Value) {
    let clicks = |v: &Value| v["view"]["runner"]["clicks"].as_u64().unwrap();
    assert_eq!(clicks(before) - clicks(after), 1);
}

fn money(v: &Value) -> i64 {
    v["view"]["runner"]["credits"].as_i64().unwrap()
}

// runDrops:41
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_drop_records_two_decisions_once_and_undo_reopens_only_the_destination() {
    testdb::replicas(|_, left, right| async move {
        let p = left.peer("second").await;
        let s = puzzle(&p, "seed-money").await;
        command(&s, &p, "stop/initiation/always").await;
        let start = s.watch(&p).await;
        let play = offer(&start, |a| a["id"] == "jailbreak" && a["kind"] == "play");
        let plan = gesture(&s, &start, "jailbreak", "hq");
        invalid(&p, gesture(&s, &start, "jailbreak", "archives")).await;
        let mut bare = plan.clone();
        bare["key"] = play["key"].clone();
        invalid(&p, bare).await;
        assert_eq!(s.watch(&p).await["view"], start["view"]);
        once(&p, plan, revision(&start) + 2).await;
        let attack = s.watch(&p).await;
        verify_run(&attack, "hq", play, None);
        spent_click(&start, &attack);
        s.act(&p, "undo").await;
        let p = right.resume(&p);
        let back = s.watch(&p).await;
        assert!(back["view"].get("run").is_none());
        assert_eq!(back["view"]["runSource"], attack["view"]["runSource"]);
        pick(&s, &p, |a| a["mode"] == "rd").await;
        let changed = s.watch(&p).await;
        verify_run(&changed, "rd", play, None);
        spent_click(&start, &changed);
    })
    .await;
}

// runDrops:73
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_fixed_run_is_one_move_and_a_taxed_destination_always_requires_payment_consent() {
    testdb::replicas(|mut db, left, _| async move {
        let p = left.peer("second").await;
        let s = puzzle(&p, "third-from-the-top").await;
        let start = s.watch(&p).await;
        let a = offer(&start, |a| a["kind"] == "ability" && a["id"] == "conduit");
        p.send("move", gesture(&s, &start, "conduit", "rd")).await;
        let after = s.watch(&p).await;
        assert_eq!(revision(&after), revision(&start) + 1);
        verify_run(&after, "rd", a, Some(0));
        assert!(
            after["view"]["rig"]
                .as_array()
                .unwrap()
                .iter()
                .any(|q| q["uid"] == a["card"])
        );

        let _corp = left.peer("first").await;
        let mut pos = position();
        pos["corp"]["identity"] = "earth_station_sea_headquarters".into();
        pos["runner"]["hand"] = json!(["jailbreak"]);
        let s = table(&mut db, pos).await;
        let before = s.watch(&p).await;
        let event = offer(&before, |a| a["id"] == "jailbreak");
        p.send("move", gesture(&s, &before, "jailbreak", "hq"))
            .await;
        let pending = s.watch(&p).await;
        assert!(pending["view"].get("run").is_none());
        assert_eq!(pending["view"]["focus"]["uid"], event["card"]);
        assert_eq!(money(&pending), money(&before));
        pick(&s, &p, |a| a["answer"] == true).await;
        let paid = s.watch(&p).await;
        verify_run(&paid, "hq", event, None);
        assert_eq!(money(&paid), money(&before) - 1);
    })
    .await;
}

fn ice(state: &Value) -> &[Value] {
    state["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "rd")
        .unwrap()["ice"]
        .as_array()
        .unwrap()
}

fn attach(s: &Session, v: &Value, a: &Value, field: &str, target: &Value) -> Value {
    s.stamp(
        v,
        json!({"key":format!("host/{}",a["key"].as_str().unwrap()),(field):target}),
    )
}

// runDrops:111
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_the_selected_unrezzed_ice_gets_the_hosted_program_and_neither_title_leaks() {
    testdb::replicas(|mut db,left,right|async move{
        let c=left.peer("first").await;
        let p=left.peer("second").await;
        let mut pos=position();
        pos["runner"]["hand"]=json!(["tranquilizer"]);
        pos["servers"]=json!([{"id":"rd","ice":[{"id":"palisade","rezzed":false},{"id":"palisade","rezzed":false}]}]);
        let s=table(&mut db,pos).await;
        let before=s.watch(&p).await;
        let guards=ice(&before);
        assert_eq!(guards.len(),2);
        assert!(guards.iter().all(|p|p.get("id").is_none()));
        let a=offer(&before,|a|a["kind"]=="play"&&a["id"]=="tranquilizer");
        assert_eq!(a["iceHosts"],json!([guards[0]["uid"],guards[1]["uid"]]));
        invalid(&p,attach(&s,&before,a,"iceHost",&a["card"])).await;
        assert_eq!(s.watch(&p).await["view"],before["view"]);
        let target=&guards[1]["uid"];
        assert_eq!(p.send("move",attach(&s,&before,a,"iceHost",target)).await,revision(&before)+2);
        let after=s.watch(&p).await;
        let installed=ice(&after);
        assert!(installed.iter().all(|p|p.get("id").is_none()));
        assert!(installed[0]["hosted"].as_array().is_none_or(Vec::is_empty));
        assert_eq!(&installed[1]["uid"],target);
        assert_eq!(installed[1]["hosted"][0]["uid"],a["card"]);
        spent_click(&before,&after);
        assert_eq!(money(&after),money(&before)-2);
        let p=right.resume(&p);
        let middle=revision(&before)+1;
        p.send("rewind",s.stamp(&after,json!({"to":middle}))).await;
        let reply=s.watch(&c).await;
        if let Some(id)=reply["rewind"].get("proposal"){
            c.send("answer",s.stamp(&reply,json!({"proposal":id,"agree":true}))).await;
        }
        let choose=s.watch(&p).await;
        let hosts=actions(&choose).iter().filter(|a|a["pickPurpose"]=="hostOnIce").collect::<Vec<_>>();
        assert_eq!(json!(hosts.iter().map(|a|&a["card"]).collect::<Vec<_>>()),a["iceHosts"]);
        assert!(hosts.iter().all(|a|a.get("id").is_none()));
    }).await;
}

// runDrops:151
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_discounted_host_is_quoted_and_undo_can_replace_it_with_a_paid_install() {
    testdb::replicas(|mut db, left, _| async move {
        let _corp = left.peer("first").await;
        let p = left.peer("second").await;
        let mut pos = position();
        pos["runner"]["hand"] = json!(["dr_nuka_vrolyck"]);
        pos["rig"] = json!(["hackerspace"]);
        let s = table(&mut db, pos).await;
        let before = s.watch(&p).await;
        let a = offer(&before, |a| {
            a["kind"] == "play" && a["id"] == "dr_nuka_vrolyck"
        });
        let uid = &before["view"]["rig"][0]["uid"];
        assert_eq!(a["rigHosts"], json!([{"uid":uid,"cost":0}]));
        invalid(&p, attach(&s, &before, a, "rigHost", &a["card"])).await;
        invalid(&p, attach(&s, &before, a, "iceHost", uid)).await;
        assert_eq!(s.watch(&p).await["view"], before["view"]);
        assert_eq!(
            p.send("move", attach(&s, &before, a, "rigHost", uid)).await,
            revision(&before) + 2
        );
        let after = s.watch(&p).await;
        assert_eq!(after["view"]["rig"][0]["hosted"][0]["uid"], a["card"]);
        assert_eq!(money(&after), money(&before));
        spent_click(&before, &after);
        s.act(&p, "undo").await;
        let back = s.watch(&p).await;
        assert!(
            actions(&back)
                .iter()
                .any(|a| a["pickPurpose"] == "host" && &a["card"] == uid)
        );
        pick(&s, &p, |a| a["mode"] == "decline").await;
        let separate = s.watch(&p).await;
        assert!(
            separate["view"]["rig"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["uid"] == a["card"])
        );
        assert_eq!(money(&separate), money(&before) - 1);
    })
    .await;
}
