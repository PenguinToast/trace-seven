use super::*;

// tests/server/initialize.test.ts:107
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn upgrading_an_older_game_preserves_owner_search_and_tracks_winner_and_guest_expiry() {
    replicas(|mut db, node, _| async move {
        let tx = db.transaction().await.unwrap();
        for id in ["open", "won", "expired"] {
            let game = json!({"id":id,"title":"Training","at":1,
                "seats":{"corp":{"owner":"AI","name":"Apprentice"},
                        "runner":{"owner":"guest","name":"Visitor"}},
                "winner":(id!="open").then_some("corp"),
                "openExpiresAt":(id!="open").then_some(2),
                "guestExpiresAt":(id=="expired").then_some(2)
            });
            crate::native::recordings::test_archive(&tx, &game, vec![]).await;
        }
        tx.commit().await.unwrap();
        trace7_database::native::initialize_test(&mut db)
            .await
            .unwrap();
        let admin = open(&db, &node).await;
        let browse = |section| admin.page(section, json!({"query":"@visitor","kind":"solo"}));
        let live = browse("live").await;
        assert_eq!(live["total"], 1);
        assert_eq!(live["games"][0]["id"], "open");
        let replay = admin
            .page(
                "replays",
                json!({"query":"@visitor","kind":"solo","outcome":"finished"}),
            )
            .await;
        assert_eq!(replay["total"], 1);
        assert_eq!(replay["games"][0]["id"], "won");
        assert_eq!(browse("replays").await["total"], 2);
    })
    .await;
}
