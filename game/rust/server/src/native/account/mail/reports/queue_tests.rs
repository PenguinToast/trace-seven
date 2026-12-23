//! Actual report receipts and queue leases with a captured transport. Tests
//! never set process-wide mail credentials or send anything to a provider.
use super::*;
use crate::native::{reports, testdb};
use serde_json::Value;

const BODY: &str = "The result hid the last card.\nI expected to see it.";
fn report() -> Value {
    json!({"description":BODY,"page":"replay","width":390,"height":844,
        "replyTo":"forged@example.org","to":"forged@example.org"})
}
fn response(status: u16) -> Option<reqwest::Response> {
    Some(
        hyper::Response::builder()
            .status(status)
            .body(br#"{"id":"mock-provider-id"}"#.to_vec())
            .unwrap()
            .into(),
    )
}
fn payload(request: &reqwest::Request) -> Value {
    serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_committed_retry_cannot_resend_or_replace_the_verified_reply_address() {
    testdb::replicas(|db, left, _| async move {
        let reporter = left.peer("reporter").await;
        db.execute(
            "UPDATE accounts SET email='verified@example.org' WHERE owner='reporter'",
            &[],
        )
        .await
        .unwrap();
        let submit = || ENABLED.scope(true, reporter.request("reportBug", report(), "first-mail"));
        let id = submit().await.unwrap();
        let mail = tests::support();
        let mut sent = 0;
        assert!(
            next_with(&db, &mail, async |req| {
                sent += 1;
                let message = payload(&req);
                assert_eq!(message["to"], json!(["support@traceseven.net"]));
                assert_eq!(message["reply_to"], "verified@example.org");
                assert!(
                    message["subject"]
                        .as_str()
                        .unwrap()
                        .contains(id.as_str().unwrap())
                );
                assert!(message["text"].as_str().unwrap().contains(BODY));
                assert!(!message.to_string().contains("forged@example.org"));
                response(200)
            })
            .await
            .unwrap()
        );
        assert_eq!(submit().await.unwrap(), id);
        assert!(
            !next_with(&db, &mail, async |_| panic!("duplicate send"))
                .await
                .unwrap()
        );
        assert_eq!(sent, 1);
        assert_eq!(
            db.query("SELECT id FROM bug_reports", &[])
                .await
                .unwrap()
                .len(),
            1
        );
    })
    .await;
}

async fn again(db: &Client) {
    db.execute(
        "UPDATE bug_report_mail SET next_attempt=now()-interval '1 day'",
        &[],
    )
    .await
    .unwrap();
}
async fn pending(db: &Client) -> (i32, Option<String>) {
    let row = db
        .query_one(
            "SELECT attempts,uncertain_since::text FROM bug_report_mail",
            &[],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_ambiguous_attempt_keeps_its_original_deadline_and_a_new_report_has_one_claimant() {
    testdb::replicas(|mut db, left, _| async move {
        let reporter = left.peer("reporter").await;
        let mail = tests::support();
        ENABLED.scope(false, reporter.send("reportBug", report())).await;
        let tx = db.transaction().await.unwrap();
        ENABLED
            .scope(true, reports::handle(&tx, &reporter.identity, "reportBug", &report(), &json!({})))
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert!(db.query("SELECT report_id FROM bug_report_mail", &[]).await.unwrap().is_empty());
        let id = ENABLED.scope(true, reporter.send("reportBug", report())).await;
        assert!(next_with(&db, &mail, async |_| response(429)).await.unwrap());
        assert_eq!(pending(&db).await, (1, None));
        again(&db).await;
        assert!(next_with(&db, &mail, async |_| None).await.unwrap());
        let (attempts, uncertain) = pending(&db).await;
        assert_eq!(attempts, 2);
        assert!(uncertain.is_some());
        assert!(!next_with(&db, &mail, async |_| panic!("early retry")).await.unwrap());
        again(&db).await;
        assert!(next_with(&db, &mail, async |_| response(429)).await.unwrap());
        assert_eq!(pending(&db).await, (3, uncertain));
        db.execute(
            "UPDATE bug_report_mail SET uncertain_since=now()-interval '24 hours',next_attempt=now()",
            &[],
        )
        .await
        .unwrap();
        assert!(!next_with(&db, &mail, async |_| panic!("outside idempotency window")).await.unwrap());
        assert_eq!(pending(&db).await.0, 3);
        let fresh = ENABLED.scope(true, reporter.send("reportBug", report())).await;
        let send = async |req: reqwest::Request| {
            let msg = payload(&req);
            assert_eq!(req.headers()["idempotency-key"], format!("bug-report/{}", fresh.as_str().unwrap()));
            assert_eq!(msg["text"], format!("{BODY}\n\nThis report has no contact email."));
            assert!(msg.get("reply_to").is_none());
            response(200)
        };
        let (first, second) = tokio::join!(next_with(&db, &mail, send), next_with(&db, &mail, send));
        assert_ne!(first.unwrap(), second.unwrap());
        assert_eq!(
            db.query_one("SELECT report_id FROM bug_report_mail", &[])
                .await
                .unwrap()
                .get::<_, String>(0),
            id.as_str().unwrap()
        );
    })
    .await;
}
