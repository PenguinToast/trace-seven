//! Players can report the decision they saw. A stale form cannot authorize
//! a discarded branch or extend the audience of an earlier private report.
use super::*;
use std::sync::Arc;

fn report() -> Value {
    json!({"description":"The result hid the last card.\nI expected to see it.","page":"replay","width":390,"height":844,"build":"a".repeat(64)})
}
fn with_position(page: &str, pos: Value) -> Value {
    let mut issue = report();
    issue["page"] = page.into();
    issue["position"] = pos;
    issue
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_private_report_uses_the_displayed_revision_and_only_the_authorized_fields() {
    testdb::replicas(|db, mut left, right| async move {
        // Mirror the immutable release descriptor normally attached by the listener.
        Arc::get_mut(&mut left.0).unwrap().hello = json!({"hello":"test-build","release":{"live":{"number":213}}});
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        let unknown = left.peer("visitor").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[]).await.unwrap();
        let s = Session(starter(&c, &r).await);
        s.act(&c, "concede").await;
        let old = s.watch(&c).await;
        let form = with_position(
            "table",
            json!({"match":s.0,"perspective":"corp","step":old["step"],"branch":old["brief"]["branch"]}),
        );
        let earlier = c.send("reportBug", form.clone()).await;
        let previous = db
            .query_one("SELECT context FROM bug_reports WHERE id=$1", &[&earlier.as_str().unwrap()])
            .await
            .unwrap()
            .get::<_, Value>(0);
        assert_eq!(previous["position"]["revision"], old["step"]);
        let retained = db
            .query_one(
                "SELECT frame FROM native_steps WHERE id=$1 AND rev=$2",
                &[&s.0, &(old["step"].as_i64().unwrap() as i32)],
            )
            .await
            .unwrap()
            .get::<_, Vec<u8>>(0);
        s_rewind(&s, &c, &r, &old).await;
        s.act(&c, "keep").await;
        let decision = s.watch(&c).await;
        assert_ne!(decision["step"], 1);
        s.act(&r, "concede").await;
        let now = s.watch(&c).await;
        let mut position = json!({"match":s.0,"branch":now["brief"]["branch"],"step":now["step"],"move":1,"perspective":"corp"});
        for p in [&unknown, &r] {
            p.reject("reportBug", with_position("replay", position.clone()), "unavailable").await;
        }
        position["move"] = 3.into();
        c.reject("reportBug", with_position("replay", position.clone()), "unavailable").await;
        position["move"] = 1.into();
        let mut fields = with_position("replay", position.clone());
        fields["position"]["cards"] = json!(["private"]);
        fields["fullKey"] = "private".into();
        fields["user"] = "private".into();
        let id = c.send("reportBug", fields).await;
        let row = db
            .query_one("SELECT id,description,context FROM bug_reports WHERE id=$1", &[&id.as_str().unwrap()])
            .await
            .unwrap();
        assert_eq!(row.get::<_, String>(0), id.as_str().unwrap());
        let mut context = report();
        let description = context.as_object_mut().unwrap().remove("description").unwrap();
        assert_eq!(row.get::<_, String>(1), description.as_str().unwrap());
        position["revision"] = decision["step"].clone();
        position["side"] = "corp".into();
        context["position"] = position;
        context["version"] = "test-build".into();
        context["release"] = 213.into();
        assert_eq!(row.get::<_, Value>(2), context);
        c.reject("reportBug", form, "unavailable").await;
        let row = db
            .query_one("SELECT context FROM bug_reports WHERE id=$1", &[&earlier.as_str().unwrap()])
            .await
            .unwrap();
        assert_eq!(row.get::<_, Value>(0), previous);
        let raw = db
            .query_one(
                "SELECT frame FROM native_steps WHERE id=$1 AND rev=$2",
                &[&s.0, &(old["step"].as_i64().unwrap() as i32)],
            )
            .await
            .unwrap();
        assert_eq!(raw.get::<_, Vec<u8>>(0), retained);
        assert_eq!(s.watch(&c).await, now);
        assert!(!s.watch(&r).await.to_string().contains("The result hid the last card."));
    })
    .await;
}
async fn s_rewind(s: &Session, c: &Peer, r: &Peer, old: &Value) {
    c.send("rewind", s.stamp(old, json!({"to":0}))).await;
    let offer = s.watch(r).await;
    r.send(
        "answer",
        s.stamp(
            &offer,
            json!({"proposal":offer["rewind"]["proposal"],"agree":true}),
        ),
    )
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_report_retry_and_a_race_for_the_last_daily_slot_are_serialized_per_account() {
    testdb::replicas(|db, left, right| async move {
        let a = left.peer("scribe").await;
        let b = right.resume(&a);
        let mut long = report();
        long["description"] = "x".repeat(3001).into();
        assert!(a.request("reportBug", long, "too-long").await.is_err());
        let retry = "same-report";
        let (x, y) = tokio::join!(a.request("reportBug", report(), retry), b.request("reportBug", report(), retry));
        let id = x.unwrap();
        assert_eq!(id, y.unwrap());
        assert_eq!(db.query("SELECT id FROM bug_reports", &[]).await.unwrap().len(), 1);
        db.execute(
            "INSERT INTO bug_reports(id,reporter,description,context)
            SELECT n::text,reporter,description,context FROM bug_reports CROSS JOIN generate_series(1,8) n",
            &[],
        )
        .await
        .unwrap();
        let (x, y) = tokio::join!(a.request("reportBug", report(), "local"), b.request("reportBug", report(), "remote"));
        assert_ne!(x.is_ok(), y.is_ok(), "{x:?} {y:?}");
        a.reject("reportBug", report(), "24 hours").await;
        assert_eq!(a.request("reportBug", report(), retry).await.unwrap(), id);
        db.execute(
            "UPDATE bug_reports SET created_at=now()-interval '24 hours' WHERE id=$1",
            &[&id.as_str().unwrap()],
        )
        .await
        .unwrap();
        assert!(b.send("reportBug", report()).await.is_string());
    })
    .await;
}
