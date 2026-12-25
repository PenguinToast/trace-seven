use super::*;

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_native_game_shadows_its_archive_before_search_and_expiry_filters() {
    replicas(async |db, node, _| {
        let t = open(&db, &node).await;
        let mut original = t.data(&db).await;
        crate::native::recordings::test_archive(&db, &original, vec![]).await;
        original["id"] = "archive-only".into();
        original["winner"] = "runner".into();
        crate::native::recordings::test_archive(&db, &original, vec![]).await;

        // A seat rename changes the active game, leaving the recorded names intact.
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{seats,corp,name}',to_jsonb('Alicia'::text))
             WHERE id=$1",
            &[&t.id],
        )
        .await
        .unwrap();
        let users = || t.page("users", json!({"query":"@alice"}));
        let accounts = users().await;
        let alice = &accounts["users"][0];
        assert_eq!(alice["games"], 2);
        let live = t
            .page("live", json!({"query":"@ALICIA","kind":"private"}))
            .await;
        assert_eq!(ids(&live), vec![json!(t.id)]);
        assert_eq!(live["games"][0]["corpId"], alice["id"]);
        let old = t.page("replays", json!({"query":"@alice"})).await;
        assert_eq!(ids(&old), vec![json!("archive-only")]);

        db.execute(
            r#"UPDATE native_matches SET data=data || '{"openExpiresAt":1}' WHERE id=$1"#,
            &[&t.id],
        )
        .await
        .unwrap();
        assert_eq!(users().await["users"][0]["games"], 1);
        let history = t.page("replays", json!({"user":alice["id"]})).await;
        assert_eq!(history["account"]["games"], 1);
        assert_eq!(ids(&history), vec![json!("archive-only")]);
    })
    .await;
}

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
