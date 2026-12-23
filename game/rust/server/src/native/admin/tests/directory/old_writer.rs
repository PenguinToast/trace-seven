use super::*;

// tests/server/initialize.test.ts:107
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn upgrading_an_older_game_preserves_owner_search_and_tracks_winner_and_guest_expiry() {
    replicas(|mut db,node,_|async move{
        let mut game=json!({"id":"legacy","title":"Training","at":1,
            "seats":{"corp":{"owner":"AI","name":"Apprentice"},"runner":{"owner":"guest","name":"Visitor"}}});
        db.batch_execute("DROP FUNCTION record_match_summary() CASCADE; DROP TYPE match_summary CASCADE").await.unwrap();
        db.execute("INSERT INTO matches(id,c,r,data) VALUES ('legacy','AI','guest',$1)",&[&game.to_string()]).await.unwrap();
        trace7_database::native::initialize_test(&mut db).await.unwrap();
        let admin=open(&db,&node).await;
        let browse=|section|admin.page(section,json!({"query":"@visitor","kind":"solo"}));
        let live=browse("live").await;
        assert_eq!(live["total"],1);
        assert_eq!(live["games"][0]["id"],"legacy");
        game["winner"]="corp".into();
        game["openExpiresAt"]=2.into();
        db.execute("UPDATE matches SET data=$1 WHERE id='legacy'",&[&game.to_string()]).await.unwrap();
        assert_eq!(browse("live").await["total"],0);
        let replay=browse("replays").await;
        assert_eq!(replay["total"],1);
        assert_eq!(replay["games"][0]["id"],"legacy");
        game["guestExpiresAt"]=2.into();
        db.execute("UPDATE matches SET data=$1 WHERE id='legacy'",&[&game.to_string()]).await.unwrap();
        assert_eq!(browse("replays").await["total"],0);
    }).await;
}
