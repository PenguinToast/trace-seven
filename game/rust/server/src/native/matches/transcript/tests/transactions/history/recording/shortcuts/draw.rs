//! NRDB 199, through the live decision, storage and projection paths.
use super::*;
use crate::native::matches::{
    Match, playback,
    profile::{Mode, Outcome, Record},
};
use trace7_live::manual::GameResult;

fn draw(view: &Value) {
    assert_eq!(view["winner"], "draw");
    assert_eq!(view["winCondition"], "simultaneousPoints");
    assert_eq!(view["phase"], "finished");
    for side in ["corp", "runner"] {
        assert_eq!(view[side]["points"], 7);
    }
    assert!(view.get("agendaWin").is_none());
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn an_exchange_creates_a_signed_draw_for_both_seats_without_awarding_a_win() {
    testdb::replicas(|mut db, left, right| async move {
        let c = left.peer("first").await;
        let r = right.peer("second").await;
        db.execute("UPDATE accounts SET auto_share_replay=false", &[])
            .await
            .unwrap();
        let mut pos = position();
        pos["side"] = "corp".into();
        pos["clicks"] = 3.into();
        pos["corp"]["scored"] = json!(["project_atlas", "project_atlas", "merger"]);
        pos["runner"]["scored"] =
            json!(["project_atlas", "project_atlas", "global_food_initiative"]);
        pos["runner"]["tags"] = 1.into();
        pos["corp"]["hand"] = json!(["exchange_of_information"]);
        let s = table(&mut db, pos).await;
        // Pending achievements are payable only on a win.
        let candidates = json!({"pending":[
            {"side":"corp","goal":"bull_run","revision":0},
            {"side":"runner","goal":"double_dip","revision":0}
        ]});
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{rewardProgress}',$2) WHERE id=$1",
            &[&s.0, &candidates],
        )
        .await
        .unwrap();
        let start = s.watch(&c).await;
        assert_eq!(start["pendingAchievements"], json!(["bull_run"]));
        assert_eq!(
            s.watch(&r).await["pendingAchievements"],
            json!(["double_dip"])
        );
        s.act(&c, "play").await;
        for (seat, id) in [("corp", "merger"), ("runner", "global_food_initiative")] {
            let view = &start["view"][seat];
            assert_eq!(view["points"], 6);
            let uid = &view["scored"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == id)
                .unwrap()["uid"];
            pick(&s, &c, |offer| offer["card"] == *uid).await;
        }
        let c = right.resume(&c);
        let r = left.resume(&r);
        let data = solo::saved(&db, &s).await;
        for (peer, owner, side) in [(&c, "first", "corp"), (&r, "second", "runner")] {
            let snap = s.watch(peer).await;
            let v = &snap["view"];
            draw(v);
            assert_eq!(v["reason"], "Both players reached the agenda point goal");
            assert_eq!(v["actions"], json!([]));
            assert_eq!(snap["brief"]["winner"], "draw");
            assert_eq!(snap["brief"]["winCondition"], "simultaneousPoints");
            assert!(snap["brief"].get("openExpiresAt").is_none());
            assert!(snap["brief"]["reopenExpiresAt"].is_number());
            assert!(snap["brief"]["replayExpiresAt"].is_number());
            for k in ["pendingAchievements", "rewards"] {
                assert!(snap.get(k).is_none());
            }
            let result = v["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["kind"] == "result")
                .unwrap();
            assert!(result.get("side").is_none());
            let message = &result["message"];
            assert_eq!(message["key"], "@join");
            assert_eq!(message["args"]["0"]["key"], "Game drawn");
            assert_eq!(message["args"]["1"]["key"], v["reason"]);
            let record = Record::native(data.clone(), &s.0, owner).unwrap();
            assert!(record.counts_for(Mode::Multiplayer));
            assert!(!record.won() && record.outcome == Outcome::Draw);
            assert_eq!(record.finish(), Some("simultaneousPoints"));
            invalid(peer, s.stamp(&snap, json!({"key":"concede"}))).await;
            let replay = peer
                .send("replay", json!({"match":s.0,"perspective":side}))
                .await;
            draw(replay["views"].as_array().unwrap().last().unwrap());
            peer.send("matchTotals", s.stamp(&snap, json!({}))).await;
        }
        assert!(
            db.query("SELECT id FROM player_rewards", &[])
                .await
                .unwrap()
                .is_empty()
        );
        let tx = db.transaction().await.unwrap();
        let m = Match::load(&tx, &s.0, "first", false).await.unwrap();
        assert_eq!(m.winner, Some(GameResult::Draw));
        let (game, head) = m.position(&tx, m.head).await.unwrap();
        assert_eq!(game.trusted_game().result(), Some(GameResult::Draw));
        for board in head.views {
            draw(&playback::compact(board.clone()).unwrap());
            for (field, bad) in [
                ("winner", json!("corp")),
                ("winCondition", json!("points")),
                ("phase", json!("action")),
                ("agendaWin", json!({})),
            ] {
                let mut altered = board.clone();
                altered[field] = bad;
                assert!(playback::compact(altered).is_err());
            }
        }
        tx.commit().await.unwrap();

        let mut wrong = data.clone();
        wrong["winner"] = "corp".into();
        solo::replace(&db, &s, &wrong).await;
        let invalid = crate::native::matches::ARCHIVE;
        c.reject("watch", json!({"match":s.0}), invalid).await;
        // A plausible result for another branch is still invalid for the
        // signed head, even on a cache hit or a read-only traversal.
        wrong["winCondition"] = "points".into();
        solo::replace(&db, &s, &wrong).await;
        c.reject("watch", json!({"match":s.0}), invalid).await;
        c.reject("replay", json!({"match":s.0,"perspective":"corp"}), invalid)
            .await;
        solo::replace(&db, &s, &data).await;
        let finish = s.watch(&c).await;
        c.send("rewind", s.stamp(&finish, json!({"to":0}))).await;
        let vote = s.watch(&r).await;
        r.send(
            "answer",
            s.stamp(
                &vote,
                json!({"agree":true,"proposal":vote["rewind"]["proposal"]}),
            ),
        )
        .await;
        let reopened = s.watch(&c).await;
        for k in [
            "winner",
            "winCondition",
            "replayExpiresAt",
            "reopenExpiresAt",
        ] {
            assert!(reopened["brief"].get(k).is_none());
        }
        fresh(&reopened, &start);
    })
    .await;
}
