//! Durable support notifications. Each replica may claim one report at
//! a time. The database transaction ends before any outbound request, so
//! gameplay does not wait on either delivery or rate-limit backoff.
use super::{DeliveryError, MAIL, Mailbox, SUPPORT, credentials, deliver, plain};
use serde_json::json;
use std::time::Duration;
use tokio::{
    sync::{Notify, oneshot},
    task::JoinHandle,
};
use tokio_postgres::{Client, Error, Transaction};

static WAKE: Notify = Notify::const_new();
const POLL: Duration = Duration::from_secs(30);

fn configured() -> Option<&'static Mailbox> {
    MAIL.get().filter(|mail| mail.reports)
}

#[cfg(test)]
tokio::task_local! {
    static ENABLED: bool;
}

pub(in crate::native) async fn queue(
    tx: &Transaction<'_>,
    id: &str,
    owner: &str,
) -> Result<(), Error> {
    let enabled = configured().is_some();
    #[cfg(test)]
    let enabled = ENABLED.try_with(|value| *value).unwrap_or(enabled);
    if enabled {
        // Snapshot the verified account address. No client-written fields
        // can redirect the message or supply the support reply address.
        tx.execute(
            "INSERT INTO bug_report_mail (report_id,reply_to)
                    VALUES ($1,(SELECT email FROM accounts WHERE owner=$2))",
            &[&id, &owner],
        )
        .await?;
    }
    Ok(())
}

pub(in crate::native) fn committed() {
    // A notification arriving during the final empty SELECT is retained.
    WAKE.notify_one();
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Accepted,
    Rejected,
    Uncertain,
}

fn rejected(status: u16) -> bool {
    // A conflict may be another attempt with the same idempotency key.
    matches!(status, 400 | 401 | 403 | 404 | 422 | 429)
}

fn request(
    mail: &Mailbox,
    id: &str,
    description: &str,
    reply: Option<&str>,
) -> Option<reqwest::Request> {
    let code = id.strip_prefix("TS-")?;
    if code.len() != 16
        || !code
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_lowercase())
        || !plain(description, 3000, true)
        || crate::native::reports::trim(description).is_empty()
    {
        return None;
    }
    let mut message =
        json!({"from":mail.sender,"to":[SUPPORT],"subject":format!("Trace Seven bug report {id}")});
    if let Some(address) = reply {
        message["reply_to"] = credentials::email(&json!(address)).ok()?.into();
        message["text"] = description.into();
    } else {
        message["text"] = format!("{description}\n\nThis report has no contact email.").into();
    }
    mail.resend(&message, Some(&format!("bug-report/{id}")))
}

fn outcome(result: Result<(), DeliveryError>) -> Outcome {
    match result {
        Ok(()) => Outcome::Accepted,
        Err(DeliveryError::Invalid) => Outcome::Rejected,
        Err(DeliveryError::Status(status)) if rejected(status) => Outcome::Rejected,
        Err(_) => Outcome::Uncertain,
    }
}

// Keep ambiguous deliveries within Resend's 24-hour deduplication window.
// The claim itself marks the attempt uncertain in case this worker crashes.
const CLAIM: &str = "WITH due AS (
    SELECT report_id, uncertain_since FROM bug_report_mail WHERE next_attempt <= now()
      AND (uncertain_since IS NULL OR uncertain_since > now() - interval '23 hours')
    ORDER BY next_attempt, report_id LIMIT 1 FOR UPDATE SKIP LOCKED
  )
  UPDATE bug_report_mail q SET attempts=q.attempts+1,
    uncertain_since=coalesce(q.uncertain_since,now()),
    next_attempt=now() + interval '1 minute' * (1 << least(q.attempts,6))
  FROM due JOIN admin_reports r ON r.id=due.report_id
  WHERE q.report_id=due.report_id
  RETURNING q.report_id,r.description,q.reply_to,q.attempts,due.uncertain_since IS NOT NULL";

fn acknowledgement(outcome: Outcome, previously_uncertain: bool) -> Option<&'static str> {
    // A late acknowledgement cannot modify a newer claimant's lease.
    match outcome {
        Outcome::Accepted => Some("DELETE FROM bug_report_mail WHERE report_id=$1 AND attempts=$2"),
        Outcome::Rejected if !previously_uncertain => Some(
            "UPDATE bug_report_mail SET uncertain_since=NULL WHERE report_id=$1 AND attempts=$2",
        ),
        _ => None,
    }
}

async fn next(db: &Client, mail: &Mailbox) -> Result<bool, Error> {
    next_with(db, mail, async |r| mail.client.execute(r).await.ok()).await
}

async fn next_with(
    db: &Client,
    mail: &Mailbox,
    transmit: impl AsyncFnOnce(reqwest::Request) -> Option<reqwest::Response>,
) -> Result<bool, Error> {
    let Some(item) = db.query_opt(CLAIM, &[]).await? else {
        return Ok(false);
    };
    let id: &str = item.try_get(0)?;
    let attempt: i32 = item.try_get(3)?;
    let previous: bool = item.try_get(4)?;
    let request = request(mail, id, item.try_get(1)?, item.try_get(2)?);
    let outcome = outcome(deliver(request, Some("id"), transmit).await);
    if outcome != Outcome::Accepted {
        eprintln!("Bug report mail pending for retry");
    }
    if let Some(sql) = acknowledgement(outcome, previous) {
        db.execute(sql, &[&id, &attempt]).await?;
    }
    Ok(true)
}

pub(in crate::native) struct Worker {
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}
impl Worker {
    pub(in crate::native) async fn close(self) {
        let _ = self.stop.send(());
        let _ = self.task.await;
    }
}

pub(in crate::native) fn start() -> Option<Worker> {
    let mail = configured()?;
    let (stop, mut shutdown) = oneshot::channel();
    let task = tokio::spawn(async move {
        let mut poll = tokio::time::interval(POLL);
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut client: Option<Client> = None;
        loop {
            tokio::select! {
                _=&mut shutdown=>break,
                _=WAKE.notified()=>(),
                _=poll.tick()=>(),
            }
            if client.as_ref().is_none_or(Client::is_closed) {
                let Ok(db) = trace7_database::native::connect().await else {
                    continue;
                };
                if db.batch_execute("SET application_name='trace7-report-mail'; SET statement_timeout='15s'; SET lock_timeout='5s'").await.is_err() {
                    continue;
                }
                client = Some(db);
            }
            // Finish an in-flight request on shutdown but start no new ones.
            if let Some(db) = &client {
                loop {
                    if !matches!(
                        shutdown.try_recv(),
                        Err(oneshot::error::TryRecvError::Empty)
                    ) {
                        return;
                    }
                    match next(db, mail).await {
                        Ok(true) => (),
                        Ok(false) => break,
                        Err(_) => {
                            eprintln!("Unable to process the bug report queue");
                            break;
                        }
                    }
                }
            }
        }
    });
    Some(Worker { stop, task })
}

#[cfg(test)]
mod queue_tests;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn support() -> Mailbox {
        super::super::tests::options(&[
            ("EMAIL_FROM", "Trace Seven <accounts@mail.traceseven.net>"),
            ("RESEND_API_KEY", "test-only-key"),
            ("BUG_REPORT_EMAIL", "support@traceseven.net"),
        ])
        .unwrap()
        .unwrap()
    }

    const ID: &str = "TS-0123456789ABCDEF";
    const TEXT: &str = "The match froze.\nExtra details.";

    #[tokio::test]
    async fn repeat_reports_keep_the_same_request_key_and_fixed_routing() {
        let mail = support();
        for address in [Some("Player@Example.com"), Some("Player@Example.com"), None] {
            let built = request(&mail, ID, TEXT, address);
            let result=deliver(built,Some("id"),async |r| {
                assert_eq!(r.method(),"POST");
                assert_eq!(r.url().as_str(),"https://api.resend.com/emails");
                assert_eq!(r.headers()["authorization"],"Bearer test-only-key");
                assert_eq!(r.headers()["idempotency-key"],format!("bug-report/{ID}"));
                let actual:serde_json::Value=serde_json::from_slice(r.body().unwrap().as_bytes().unwrap()).unwrap();
                let mut expected=json!({"from":"Trace Seven <accounts@mail.traceseven.net>","to":["support@traceseven.net"],
                    "subject":format!("Trace Seven bug report {ID}"),"text":TEXT});
                if address.is_some() {
                    expected["reply_to"]="player@example.com".into();
                } else {
                    expected["text"]=format!("{TEXT}\n\nThis report has no contact email.").into();
                }
                assert_eq!(actual,expected);
                Some(hyper::Response::new(br#"{"id":"mail-id"}"#.to_vec()).into())
            }).await;
            assert_eq!(outcome(result), Outcome::Accepted);
        }
    }

    #[tokio::test]
    async fn invalid_reports_never_leave_and_ambiguous_replies_remain_private() {
        let mail = support();
        for built in [
            request(&mail, "other", TEXT, None),
            request(&mail, ID, &"x".repeat(3001), None),
            request(&mail, ID, TEXT, Some("a@example.org\nBcc: b@example.org")),
        ] {
            let result = deliver(built, Some("id"), async |_| {
                panic!("invalid report transmitted")
            })
            .await;
            assert_eq!(outcome(result), Outcome::Rejected);
        }
        for status in [429u16, 409, 500, 0, 200] {
            let mut attempts = 0;
            let result = deliver(request(&mail, ID, TEXT, None), Some("id"), async |_| {
                attempts += 1;
                (status != 0).then(|| {
                    hyper::Response::builder()
                        .status(status)
                        .body(b"PRIVATE".to_vec())
                        .unwrap()
                        .into()
                })
            })
            .await;
            assert_eq!(attempts, 1);
            assert!(!format!("{result:?}").contains("PRIVATE"));
            if status == 429 {
                assert_eq!(result, Err(DeliveryError::Status(429)));
                assert_eq!(outcome(result), Outcome::Rejected);
            } else {
                assert_eq!(outcome(result), Outcome::Uncertain);
            }
        }
    }

    #[test]
    fn an_uncertain_delivery_never_restarts_the_idempotency_window() {
        for code in [400, 401, 403, 404, 422, 429] {
            assert!(rejected(code));
        }
        for code in [408, 409, 500, 503] {
            assert!(!rejected(code));
        }
        assert!(acknowledgement(Outcome::Rejected, false).is_some());
        assert!(acknowledgement(Outcome::Rejected, true).is_none());
        for prior in [true, false] {
            assert!(acknowledgement(Outcome::Uncertain, prior).is_none());
            assert!(acknowledgement(Outcome::Accepted, prior).is_some());
        }
    }

    #[test]
    fn one_fixed_recipient_and_only_the_verified_reply_address() {
        let mail = Mailbox::new(
            "http://127.0.0.1:1234",
            "Trace Seven <accounts@example.org>",
        )
        .unwrap();
        let id = "TS-010203040506F7A8";
        let req = request(&mail, id, "private issue", Some(" Verified@Example.org ")).unwrap();
        let body: serde_json::Value =
            serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(
            body,
            json!({"from":"Trace Seven <accounts@example.org>","to":[SUPPORT],
            "subject":"Trace Seven bug report TS-010203040506F7A8","text":"private issue",
            "reply_to":"verified@example.org"})
        );
        assert_eq!(
            req.headers()["idempotency-key"],
            "bug-report/TS-010203040506F7A8"
        );
        assert!(req.headers().get("authorization").is_none());
        assert!(
            request(
                &mail,
                id,
                "issue",
                Some("to@example.org\nBcc: bad@example.org")
            )
            .is_none()
        );
        assert!(request(&mail, "other", "issue", None).is_none());
        let req = request(&mail, id, "issue", None).unwrap();
        let body: serde_json::Value =
            serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body["text"], "issue\n\nThis report has no contact email.");
        assert!(body.get("reply_to").is_none());
    }
}
