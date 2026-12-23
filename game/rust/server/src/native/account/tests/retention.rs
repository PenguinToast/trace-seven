use super::{browser::*, *};
use crate::native::{
    matches::retention::maintain_at,
    now,
    rooms::deck::opponent,
    testdb::{clustered, replicas},
};
use trace7_command::Side;

const DAY: u64 = 86_400_000;
const GUEST_LIFETIME: u64 = 30 * DAY;
const REPLAY_LIFETIME: u64 = 90 * DAY;
fn setup() -> Value {
    json!({"side":"corp","level":0,"deck":opponent(&json!("starter-corp"),Side::Corp).unwrap(),"enemy":"starter-runner"})
}

async fn expiry(db: &Client, game: &Value) -> u64 {
    let time: i64 = db
        .query_one(
            "SELECT (data->>'guestExpiresAt')::bigint FROM native_matches WHERE id=$1",
            &[&game.as_str().unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    time.try_into().unwrap()
}

async fn set_expiry(db: &Client, game: &Value, at: Option<u64>) {
    let time = at.map(|v| i64::try_from(v).unwrap());
    assert_eq!(db.execute("UPDATE native_matches SET data=CASE WHEN $1::bigint IS NULL THEN data-'guestExpiresAt' ELSE jsonb_set(data,'{guestExpiresAt}',to_jsonb($1::bigint)) END WHERE id=$2",
       &[&time,&game.as_str().unwrap()]).await.unwrap(),1);
}

async fn receipts(db: &Client, game: &Value) -> i64 {
    db.query_one(
        "SELECT count(*) FROM receipts WHERE result::json->>'guestMatch'=$1",
        &[&game.as_str().unwrap()],
    )
    .await
    .unwrap()
    .get(0)
}

async fn sweep(db: &mut Client, game: &Value) {
    let id = game.as_str().unwrap();
    maintain_at(db, id, now()).await.unwrap();
    // Native steps store the decisions alongside state deltas.
    for relation in ["native_matches", "native_steps"] {
        let count: i64 = db
            .query_one(
                &format!("SELECT count(*) FROM {relation} WHERE id=$1"),
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 0, "{relation}");
    }
    assert_eq!(receipts(db, game).await, 0);
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn guest_deal_renews_on_play_and_claim_retains_only_live_matches_and_their_recordings() {
    clustered(|mut db, left, right| async move {
        let guest_cookie = public_site(&left).account("").await.guest();
        let owner = digest(&format!(
            "guest\0https://example.test\0{}",
            guest_cookie.split_once('=').unwrap().1
        ));
        let seat = left.guest(&owner);
        let mut guest = public_site(&left).guest(&guest_cookie, 'a').await;
        let before = now();
        let active = guest.send("solo", setup()).await;
        let completed = guest.send("solo", setup()).await;
        let expired = seat
            .request("solo", setup(), "first-request")
            .await
            .unwrap();
        let end = expiry(&db, &completed).await;
        assert!((before + GUEST_LIFETIME..=now() + GUEST_LIFETIME).contains(&end));
        set_expiry(&db, &completed, Some(end - DAY)).await;
        let before_move = guest.watch(&completed).await;
        assert_eq!(before_move["brief"]["guestExpiresAt"], end - DAY);
        guest.answer(&before_move, "concede").await;
        let result = guest.watch(&completed).await["brief"].clone();
        assert!(result["guestExpiresAt"].as_u64().unwrap() >= before + GUEST_LIFETIME);
        assert_eq!(result["replayExpiresAt"], result["guestExpiresAt"]);
        guest.play(&expired, "concede").await;
        set_expiry(&db, &expired, Some(now())).await;
        guest
            .reject("watch", json!({"match":expired}), "unavailable")
            .await;
        seat.reject_id("solo", setup(), "first-request", "unavailable")
            .await;
        let page = json!({"query":"","status":0,"page":0});
        assert_eq!(
            guest.send("matchHistory", page.clone()).await["counts"],
            json!([2, 1, 1, 0])
        );
        let site = public_site(&right);
        let signed = site
            .call("register", signup(&db, "NewPlayer").await, &guest_cookie)
            .await
            .login();
        let mut player = site.socket("NewPlayer", &signed).await;
        assert!(
            player.watch(&active).await["brief"]
                .get("guestExpiresAt")
                .is_none()
        );
        let done = player.watch(&completed).await["brief"].clone();
        assert!(done.get("guestExpiresAt").is_none());
        assert!(done["replayExpiresAt"].as_u64().unwrap() >= before + REPLAY_LIFETIME);
        player
            .reject("replay", json!({"match":expired}), "unavailable")
            .await;
        assert_eq!(
            player.send("matchHistory", page).await["counts"],
            json!([2, 1, 1, 0])
        );
        assert_eq!(receipts(&db, &expired).await, 2);
        sweep(&mut db, &expired).await;
        for game in [&active, &completed] {
            maintain_at(&mut db, game.as_str().unwrap(), now())
                .await
                .unwrap();
        }
        let survivors: i64 = db
            .query_one("SELECT count(*) FROM native_matches", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(survivors, 2);
        assert_eq!(player.watch(&completed).await["brief"], done);
        assert!(
            player.watch(&active).await["brief"]
                .get("guestExpiresAt")
                .is_none()
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn local_expired_puzzle_restarts_without_adding_a_deadline_to_an_undated_guest_game() {
    replicas(|mut db, node, _| async move {
        let mut guest = local(&node).guest("", 'a').await;
        let legacy = guest.send("solo", setup()).await;
        set_expiry(&db, &legacy, None).await;
        guest.play(&legacy, "concede").await;
        assert!(
            guest.watch(&legacy).await["brief"]
                .get("guestExpiresAt")
                .is_none()
        );
        let puzzle = json!({"puzzle":"pocket-change"});
        let first = guest.send("solo", puzzle.clone()).await;
        assert_eq!(guest.send("solo", puzzle.clone()).await, first);
        assert!(expiry(&db, &first).await > now());
        set_expiry(&db, &first, Some(now())).await;
        let next = guest.send("solo", puzzle).await;
        assert_ne!(next, first);
        sweep(&mut db, &first).await;
        guest.watch(&next).await;
        guest.watch(&legacy).await;
    })
    .await;
}
