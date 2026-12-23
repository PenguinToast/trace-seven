use super::*;
use crate::native::{
    KEY,
    matches::{Input, Side, Timing, fixed_game},
    testdb,
};

fn table() -> Match {
    serde_json::from_value(json!({
        "id":"game","seed":"hidden-seed","title":"Private","revision":2,"branch":1,
        "at":1,"head":2,"score":{"turn":2,"corp":3,"runner":0},
        "seats":{"corp":{"owner":"first","name":"First","account":true,"deck":{"format":"boosted","identity":"corp_id","cards":{"hidden-card":2}}},
                 "runner":{"owner":"second","name":"Second","account":true,"deck":{"format":"boosted","identity":"runner_id"}}},
        "messages":["hidden-chat"],"watchKey":"hidden-watch","fullKey":"hidden-full",
        "watchInvite":"hidden-invite","puzzleDefinition":{"secret":"hidden-puzzle"},
        "replayLinks":{"branch":1,"corp":{"key":"hidden-link"}},"publicSeats":true,
        "rewind":{"proposal":"hidden-plan","to":1,"by":"corp","count":1,
                  "point":{"rev":1,"turn":2,"phase":"corp","side":"corp","label":"Decision","labelMessage":{"key":"Decision"}}},
        "rewindPrivate":{"rev":1,"turn":2,"phase":"corp","side":"corp","label":"hidden-choice","labelMessage":{"key":"hidden-choice"}},
        "votes":["corp"],"shares":["runner"],"grantedView":"runner","swapSides":true,"replayRevealed":true,
        "scorecard":{"branch":1,"totals":{"runs":3}},"room":"table","winner":"corp",
        "lastActiveAt":2,"reopenExpiresAt":3,"replayExpiresAt":40
    })).unwrap()
}

#[test]
fn expiry_removes_credentials_and_recovery_data_but_preserves_the_branch_result() {
    let mut m = table();
    assert_eq!(m.due(2), None);
    assert_eq!(m.due(3), Some(Due::Finalize));
    m.finalize(3).unwrap();
    assert!(m.rewind.is_none() && m.rewind_private.is_none());
    assert!(m.shares.has(Side::Runner));
    assert!(m.votes.has(Side::Corp));
    assert_eq!(m.option("replayLinks")["corp"]["key"], "hidden-link");
    assert_eq!(m.due(39), None);
    assert_eq!(m.due(40), Some(Due::Expire));
    m.history_only();
    assert_eq!(m.due(100), None);
    let mut m: Match = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    assert!(m.votes.is_empty() && m.shares.is_empty());
    assert!(m.granted_view.is_none() && !m.replay_revealed);
    assert!(m.swap_sides.is_none());
    assert!(!serde_json::to_string(&m).unwrap().contains("hidden-"));
    let b = m.brief(Side::Corp);
    assert_eq!(b["winner"], "corp");
    assert_eq!(b["identities"]["runner"], "runner_id");
    assert_eq!(b["deckFormats"]["corp"], "boosted");
    assert_eq!(b["score"]["corp"], 3);
    assert_eq!(b["totals"]["runs"], 3);
    assert_eq!(b["shared"], false);
    assert_eq!(b["opponent"]["share"], false);
    assert!(m.check_recording().is_err());
    m.branch += 1;
    assert!(m.scorecard().is_none());
}

#[test]
fn solved_guest_credit_remains_claimable_only_until_the_guest_deadline() {
    let mut m = table();
    m.winner = None;
    m.open_expires_at = Some(7);
    m.guest_expires_at = Some(30);
    m.settings.remove("room");
    m.seats[Side::Runner].owner = "AI".into();
    m.seats[Side::Corp].account = false;
    m.settings.insert("puzzle".into(), "public".into());
    m.settings.insert("solved".into(), true.into());
    assert_eq!(m.due(7), Some(Due::Expire));
    m.history_only();
    assert_eq!(m.due(29), None);
    assert!(m.scorecard().is_none());
    assert_eq!(m.due(30), Some(Due::DeleteGuest));
    assert!(m.guest(&["wrong".into()]).is_err());
    assert_eq!(m.guest(&["first".into()]).unwrap(), Some("first"));
    assert_eq!(m.brief(Side::Corp)["solved"], true);
    m.seats[Side::Corp].account = true;
    assert!(m.guest(&["first".into()]).is_err());
    m.guest_expires_at = None;
    assert_eq!(m.due(30), None);
}

// Real frames and a branch pinned by a report. The test helper only opens
// this checkout's local socket and creates a random, disposable schema.
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn compact_then_expire_preserves_private_archives_until_deadline_and_leaves_reused_rooms_alone()
 {
    testdb::isolated(recording).await;
}
async fn recording(mut db: Client) {
    KEY.get_or_init(|| [42; 32]);
    let mut m = table();
    m.settings.remove("scorecard");
    m.settings.remove("puzzleDefinition");
    m.revision = 0;
    m.head = 0;
    m.rewind = None;
    let mut game = fixed_game(&m.seed, "boosted");
    let timing = Timing::manual();
    timing.configure(&mut game);
    m.track(&game);
    let tx = db.transaction().await.unwrap();
    m.insert(&tx).await.unwrap();
    let point = m.record(&tx, &game, -1, None, None, timing).await.unwrap();
    m.advance(&tx, &mut game, &point, Side::Runner, Input::Concede)
        .await
        .unwrap();
    m.persist(&tx).await.unwrap();
    let totals = m.match_totals(&tx).await.unwrap();
    tx.batch_execute(r#"INSERT INTO native_rooms VALUES('table','{"match":"replacement"}');
          INSERT INTO native_steps VALUES('game',99,0,'branch');
          INSERT INTO bug_reports(id,reporter,description,context) VALUES('issue','reporter','report','{"position":{"match":"game","revision":99}}')"#).await.unwrap();
    tx.commit().await.unwrap();

    let timestamp = m.activity() as i64;
    assert_eq!(
        db.query(RECENT, &[&timestamp, &timestamp, &""])
            .await
            .unwrap()
            .len(),
        1
    );
    let deadline = m.reopen_expires_at.unwrap();
    assert!(
        db.query_one(DAILY, &[&"", &(deadline as i64)])
            .await
            .unwrap()
            .get::<_, bool>(1)
    );
    maintain(&mut db, None, "game", deadline).await.unwrap();
    let loaded: Json<Match> = db
        .query_one("SELECT data FROM native_matches WHERE id='game'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(loaded.0.scorecard(), Some(&totals));
    assert!(
        !db.query_one(DAILY, &[&"", &(deadline as i64)])
            .await
            .unwrap()
            .get::<_, bool>(1)
    );
    let (ended, _) = loaded.0.position(&db, m.head).await.unwrap();
    assert_eq!(ended.trusted_game().winner, Some(Side::Corp));
    assert!(
        db.query_opt("SELECT 1 FROM native_steps WHERE rev=99", &[])
            .await
            .unwrap()
            .is_some()
    );

    maintain(&mut db, None, "game", m.replay_expires_at.unwrap())
        .await
        .unwrap();
    assert!(
        db.query_opt("SELECT 1 FROM native_steps", &[])
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.query_opt(
            "SELECT 1 FROM native_rooms WHERE data->>'match'='replacement'",
            &[]
        )
        .await
        .unwrap()
        .is_some()
    );
    assert!(
        db.query_opt("SELECT 1 FROM bug_reports WHERE id='issue'", &[])
            .await
            .unwrap()
            .is_some()
    );
    let retained: Json<Match> = db
        .query_one("SELECT data FROM native_matches WHERE id='game'", &[])
        .await
        .unwrap()
        .get(0);
    let b = retained.0.brief(Side::Corp);
    assert_eq!(b["totals"], totals);
    assert_eq!(b["replayExpired"], true);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_guest_receipt_follows_only_its_own_attempt_and_the_claimed_result_survives() {
    testdb::isolated(guests).await;
}
async fn guests(mut db: Client) {
    let mut guest = table();
    guest.settings.remove("room");
    guest.settings.insert("solved".into(), true.into());
    guest.settings.insert("puzzle".into(), "published".into());
    guest.winner = None;
    guest.seats[Side::Runner].owner = "AI".into();
    guest.seats[Side::Corp].account = false;
    guest.open_expires_at = Some(7);
    guest.guest_expires_at = Some(30);
    for id in ["claim", "unclaimed"] {
        guest.id = id.into();
        db.execute(
            "INSERT INTO native_matches VALUES($1,$2,ARRAY['first'],1)",
            &[&id, &Json(&guest)],
        )
        .await
        .unwrap();
        db.execute("INSERT INTO native_steps VALUES($1,0,-1,'secret')", &[&id])
            .await
            .unwrap();
        let result = json!({"native":true,"guestMatch":id}).to_string();
        db.execute(
            "INSERT INTO receipts(owner,id,hash,result) VALUES('first',$1,'hash',$2)",
            &[&id, &result],
        )
        .await
        .unwrap();
    }
    maintain(&mut db, None, "claim", 7).await.unwrap();
    assert!(
        db.query_opt("SELECT 1 FROM native_steps WHERE id='claim'", &[])
            .await
            .unwrap()
            .is_none()
    );
    let row = db.query_one("SELECT id FROM receipts", &[]).await.unwrap();
    assert_eq!(row.get::<_, &str>(0), "unclaimed");
    // Signup won the row lock before the cleanup candidate was read.
    db.execute("UPDATE native_matches SET data=jsonb_set(data - 'guestExpiresAt','{seats,corp,account}','true') WHERE id='claim'",&[]).await.unwrap();
    for id in ["claim", "unclaimed"] {
        maintain(&mut db, None, id, 30).await.unwrap();
    }
    assert!(
        db.query_opt("SELECT 1 FROM receipts", &[])
            .await
            .unwrap()
            .is_none()
    );
    let row = db
        .query_one("SELECT id, data FROM native_matches", &[])
        .await
        .unwrap();
    assert_eq!(row.get::<_, &str>(0), "claim");
    let value: Value = row.get(1);
    assert_eq!(value["solved"], true);
    assert_eq!(value["seats"]["corp"]["account"], true);
    assert_eq!(value["head"], -1);
}
