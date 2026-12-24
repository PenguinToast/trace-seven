use super::*;
use crate::native::{receipts, testdb};

fn finished(owner: &str, account: bool) -> Value {
    let corp = deck::preset("starter-corp", Side::Corp).unwrap().wire;
    let runner = deck::preset("starter-runner", Side::Runner).unwrap().wire;
    let mut game = json!({
        "id":"previous","title":"Skirmish · Adaptive","level":3,
        "at":1,"revision":8,"branch":2,"head":7,"winner":"corp",
        "seed":"","playbackOnly":true,"votes":[],"shares":[],
        "replayExpiresAt":now() + 600_000,
        "seats":{
            "corp":{"owner":"AI","name":"Adaptive","deck":corp},
            "runner":{"owner":owner,"name":"Old name","account":account,"deck":runner}
        }
    });
    if !account {
        game["guestExpiresAt"] = (now() + 300_000).into();
    }
    game
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn historical_solo_deals_once_from_saved_lists_without_reviving_the_recording() {
    testdb::replicas(|db, left, right| async move {
        let player = left.peer("NewName").await;
        let old = finished("NewName", true);
        db.execute(
            "INSERT INTO matches(id,c,r,data) VALUES('previous','AI','NewName',$1)",
            &[&old.to_string()],
        )
        .await
        .unwrap();
        let lobby = matches::lobby(&db, "NewName").await.unwrap();
        let game = &lobby[0];
        let mut p = json!({"match":game["id"],"branch":game["branch"],"revision":game["revision"],
            "side":"corp","level":2,"deck":{},"enemy":"built","opponentSteps":true,
            "chapter":4,"seed":"client","cardBack":"Koi"});
        let id = player.request("rematch", p.clone(), "deal").await.unwrap();
        let session = right.resume(&player);
        assert_eq!(
            session.request("rematch", p.clone(), "deal").await.unwrap(),
            id
        );
        assert_ne!(id, game["id"]);
        let next: Value = db
            .query_one("SELECT data FROM native_matches", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(next["id"], id);
        assert_eq!(next["level"], 1);
        assert_eq!(next["opponentSteps"], true);
        assert_eq!(next["seats"]["runner"]["name"], "NewName");
        assert_eq!(next["seats"]["runner"]["cardBack"], "Koi");
        assert_eq!(next["seats"]["corp"]["owner"], "AI");
        assert_eq!(next["seats"]["corp"]["name"], "Operator");
        for side in ["corp", "runner"] {
            assert_eq!(next["seats"][side]["deck"], old["seats"][side]["deck"]);
        }
        assert!(!next["seed"].as_str().unwrap().is_empty());
        assert_ne!(next["seed"], "client");
        for field in ["chapter", "winner", "playbackOnly", "guestExpiresAt"] {
            assert!(next[field].is_null());
        }
        assert_eq!(
            db.query_one("SELECT data FROM matches", &[])
                .await
                .unwrap()
                .get::<_, String>(0),
            old.to_string()
        );
        p["connectionId"] = receipts::connection_id(&session.identity).unwrap().into();
        p["revision"] = 7.into();
        session.reject("rematch", p.clone(), "board changed").await;
        p["revision"] = 8.into();
        let next = session.send("rematch", p.clone()).await;
        assert_ne!(next, id);
        db.execute(
            "INSERT INTO native_matches(id,data,owners,updated)
            SELECT 'open'||n,'{}',ARRAY['NewName'],1 FROM generate_series(1,14) n",
            &[],
        )
        .await
        .unwrap();
        testdb::HOSTED
            .scope(true, session.reject("rematch", p, "16 open matches"))
            .await;
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn historical_retry_requires_a_retained_solo_seat_and_two_legal_registrations() {
    testdb::replicas(|db, left, _| async move {
        let guest = left.guest("guest");
        let old = finished("guest", false);
        db.execute(
            "INSERT INTO matches(id,c,r,data) VALUES('previous','AI','guest',$1)",
            &[&old.to_string()],
        )
        .await
        .unwrap();
        let p = json!({"match":"previous","branch":2,"revision":8});
        left.guest("stranger")
            .reject("rematch", p.clone(), UNAVAILABLE)
            .await;
        for (path, value, error) in [
            ("/guestExpiresAt", json!(1), UNAVAILABLE),
            ("/replayExpiresAt", json!(1), "recording expired"),
            ("/winner", Value::Null, UNAVAILABLE),
            ("/seats/runner/owner", json!("someone-else"), UNAVAILABLE),
            ("/seats/runner/account", json!(true), UNAVAILABLE),
            ("/seats/corp/deck", Value::Null, "legal deck"),
            ("/seats/runner/deck/side", json!("corp"), "legal deck"),
            ("/level", json!(99), "difficulty"),
        ] {
            let mut invalid = old.clone();
            *invalid.pointer_mut(path).unwrap() = value;
            db.execute("UPDATE matches SET data=$1", &[&invalid.to_string()])
                .await
                .unwrap();
            guest.reject("rematch", p.clone(), error).await;
        }
        for (key, value, error) in [
            ("room", json!("table"), UNAVAILABLE),
            ("puzzle", json!("test"), "Restart this puzzle"),
            ("heistSeed", json!("old"), "heist briefing"),
            ("replayExpired", json!(true), "recording expired"),
            ("rewind", json!({}), "pending rewind"),
        ] {
            let mut invalid = old.clone();
            invalid[key] = value;
            db.execute("UPDATE matches SET data=$1", &[&invalid.to_string()])
                .await
                .unwrap();
            guest.reject("rematch", p.clone(), error).await;
        }
        db.execute("UPDATE matches SET data=$1", &[&old.to_string()])
            .await
            .unwrap();
        assert!(
            db.query("SELECT FROM native_matches", &[])
                .await
                .unwrap()
                .is_empty()
        );
        guest.send("rematch", p.clone()).await;
        let next: Value = db
            .query_one("SELECT data FROM native_matches", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(next["seats"]["runner"]["name"], "Old name");
        assert!(next["guestExpiresAt"].as_i64().unwrap() > now());
        db.execute(
            "INSERT INTO native_matches(id,data,owners,updated)
             VALUES('previous','{}',ARRAY['different'],2)",
            &[],
        )
        .await
        .unwrap();
        guest.reject("rematch", p, UNAVAILABLE).await;
    })
    .await;
}
