//! tests/server/puzzleDrafts.test.ts
use super::session::*;
use trace7_live::manual::{CURRENT_CARD_POOL, CURRENT_TIMING};

const SAVE: &str = "savePuzzleDraft";
const PUBLISH: &str = "publishPuzzle";
const OPEN: &str = "puzzleDraft";
const PAGE: &str = "communityPuzzles";
const LISTING: &str = "communityPuzzle";

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn exported_json_creates_an_independent_private_draft_with_both_plans_and_facedown_cards() {
    replicas(async |db, left, _| {
        let author = left.peer("author").await;
        let mut p = definition(&db, "branch-office").await;
        if p["corp"]["discard"].is_null() {
            p["corp"]["discard"] = json!([]);
        }
        p["corp"]["discard"].as_array_mut().unwrap().extend([
            json!("hedge_fund"),
            json!({"id":"hedge_fund","faceup":false}),
        ]);
        let original = create(&author, &p).await;
        let shared = publish(&author, &original, "public").await;
        let mut exported = author.send(OPEN, address(&shared)).await["puzzle"].take();
        let copy = create(&author, &exported).await;
        assert_ne!(shared["id"], copy["id"]);
        assert!(copy.get("publication").is_none());
        assert_eq!(author.send(OPEN, address(&copy)).await["puzzle"], p);
        exported["title"] = "Revised".into();
        author.send(SAVE, edit(&copy, &exported)).await;
        assert_eq!(author.send(OPEN, address(&shared)).await["puzzle"], p);
        let listing = author
            .send(LISTING, json!({"puzzle":shared["publication"]["id"]}))
            .await;
        assert_eq!(listing["plans"], 2);
        for key in [
            "moves",
            "replies",
            "preferWhen",
            "decisions",
            "alternatives",
        ] {
            assert!(listing.get(key).is_none());
        }
        assert_eq!(author.send(PAGE, json!({})).await, json!([listing]));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn only_unrecorded_drafts_get_a_new_pool_pin_and_edits_cannot_drop_it() {
    replicas(async |db, left, _| {
        let author = left.peer("author").await;
        let mut recorded = definition(&db, "cover-charge").await;
        let mut empty = recorded.clone();
        empty["moves"] = json!([]);
        let old = create(&author, &empty).await;
        let mut first = author.send(OPEN, address(&old)).await;
        assert_eq!(first["puzzle"]["solutionPool"], CURRENT_CARD_POOL);
        assert_eq!(first["puzzle"]["solutionVersion"], CURRENT_TIMING);
        first["puzzle"]["moves"] = recorded["moves"].clone();
        let saved = author.send(SAVE, edit(&first, &first["puzzle"])).await;
        recorded["title"] = "Revised".into();
        recorded.as_object_mut().unwrap().remove("solutionVersion");
        let edited = author.send(SAVE, edit(&saved, &recorded)).await;
        let reopened = author.send(OPEN, address(&edited)).await;
        assert_eq!(reopened["puzzle"]["solutionPool"], CURRENT_CARD_POOL);
        assert_eq!(reopened["puzzle"]["solutionVersion"], CURRENT_TIMING);
        empty["alternatives"] = json!([{"moves":recorded["moves"]}]);
        let fork = create(&author, &empty).await;
        assert!(
            author.send(OPEN, address(&fork)).await["puzzle"]
                .get("solutionPool")
                .is_none()
        );
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn reopening_an_unversioned_recording_leaves_the_publication_link_and_snapshot_untouched() {
    replicas(async |db, left, _| {
        let author = left.peer("author").await;
        let recorded = definition(&db, "cover-charge").await;
        let mut old = recorded.clone();
        old.as_object_mut().unwrap().remove("solutionVersion");
        let draft = create(&author, &old).await;
        let shared = publish(&author, &draft, "link").await;
        let mut reopened = author.send(OPEN, address(&shared)).await;
        assert_eq!(reopened["puzzle"], old);
        // A previous release could have returned the same recording with
        // an inferred pin while the stored definition was unversioned.
        let resaved = author.send(SAVE, edit(&reopened, &recorded)).await;
        assert_eq!(resaved["publication"], shared["publication"]);
        assert_eq!(author.send(OPEN, address(&resaved)).await["puzzle"], old);
        reopened["puzzle"]["title"] = "Revised".into();
        let updated = author.send(SAVE, edit(&resaved, &reopened["puzzle"])).await;
        assert_eq!(updated["publication"]["current"], false);
        let row = db
            .query_one(
                "SELECT published,definition FROM puzzle_drafts WHERE id=$1",
                &[&draft["id"].as_str().unwrap()],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, Value>(0), old);
        assert_eq!(row.get::<_, Value>(1), reopened["puzzle"]);
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn sharing_rotates_grants_and_only_a_verified_edition_can_replace_a_publication() {
    replicas(async |db, left, right| {
        let author = left.peer("author").await;
        let other = right.peer("other").await;
        let original = author.send("puzzles", json!({})).await;
        let mut p = definition(&db, OFFICIAL).await;
        let first_hint = p["hints"][0].clone();
        p["title"] = "The original".into();
        p["hints"] = json!(["", ""]);
        p["insight"] = "".into();
        let save = || author.request(SAVE, json!({"puzzle":p,"owner":"other"}), "save");
        let created = save().await.unwrap();
        assert_eq!(save().await.unwrap(), created);
        assert_eq!(other.send("puzzleDrafts", json!({})).await, json!([]));
        assert_eq!(author.send(OPEN, address(&created)).await["puzzle"], p);
        for op in [OPEN, "deletePuzzleDraft", PUBLISH, SAVE] {
            let mut payload = edit(&created, &p);
            payload["visibility"] = "public".into();
            other.reject(op, payload, "available").await;
        }
        other
            .reject("solo", json!({"puzzle":created["id"]}), "Unknown puzzle")
            .await;
        let grant = grant(&created, "link");
        let shared = author
            .request(PUBLISH, grant.clone(), "grant")
            .await
            .unwrap();
        let puzzle = &shared["publication"]["id"];
        let key = &shared["publication"]["key"];
        assert!(crate::native::puzzles::community(puzzle).is_some());
        let raw = key.as_str().unwrap();
        assert_eq!(raw.len(), 43);
        assert!(
            raw.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        );
        let fields = json!({"puzzle":puzzle});
        assert_eq!(other.send(PAGE, json!({})).await, json!([]));
        for op in ["solo", LISTING] {
            other.reject(op, fields.clone(), "available").await;
            other
                .reject(
                    op,
                    json!({"puzzle":puzzle,"puzzleKey":"wrong"}),
                    "available",
                )
                .await;
        }
        let mut listing = other
            .send(LISTING, json!({"puzzle":puzzle,"puzzleKey":key}))
            .await;
        assert_eq!(listing["author"], "author");
        assert_eq!(listing["hints"], p["hints"]);
        assert_eq!(listing["insight"], "");
        for key in ["moves", "runner", "corp", "key", "publication", "owner"] {
            assert!(listing.get(key).is_none());
        }
        author.reject(SAVE, edit(&created, &p), "changed").await;
        let mut altered = p.clone();
        altered["id"] = "another-seed".into();
        author
            .reject(SAVE, edit(&shared, &altered), "Invalid puzzle")
            .await;
        let public = publish(&author, &shared, "public").await;
        assert_eq!(public["publication"]["id"], *puzzle);
        assert!(public["publication"].get("key").is_none());
        assert_eq!(listing["public"], false);
        listing["public"] = true.into();
        assert_eq!(other.send(PAGE, json!({})).await, json!([listing]));
        let rotated = publish(&author, &public, "link").await;
        assert_ne!(rotated["publication"]["key"], *key);
        other
            .reject(
                LISTING,
                json!({"puzzle":puzzle,"puzzleKey":key}),
                "available",
            )
            .await;
        author.reject_id(PUBLISH, grant, "grant", "changed").await;
        let mut altered = p.clone();
        altered["title"] = "Edited".into();
        altered["hints"] = json!([first_hint]);
        let edited = author.send(SAVE, edit(&rotated, &altered)).await;
        assert_eq!(edited["publication"]["current"], false);
        assert_eq!(
            author.send(LISTING, fields.clone()).await["title"],
            p["title"]
        );
        let updated = publish(&author, &edited, "public").await;
        assert_ne!(updated["publication"]["id"], *puzzle);
        assert_eq!(updated["publication"]["current"], true);
        let entries = other.send(PAGE, json!({})).await;
        assert_eq!(entries.as_array().unwrap().len(), 1);
        assert_eq!(entries[0]["title"], "Edited");
        assert_eq!(entries[0]["hints"], json!([first_hint, ""]));
        other
            .reject(
                "solo",
                json!({"puzzle":puzzle,"puzzleKey":rotated["publication"]["key"]}),
                "available",
            )
            .await;
        p["moves"].as_array_mut().unwrap().pop();
        let unfinished = author.send(SAVE, edit(&updated, &p)).await;
        let mut fake = super::session::grant(&unfinished, "public");
        fake["verified"] = true.into();
        author.reject(PUBLISH, fake, "winning solution").await;
        publish(&author, &unfinished, "private").await;
        assert_eq!(other.send(PAGE, json!({})).await, json!([]));
        assert_eq!(other.send("puzzles", json!({})).await, original);
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_pinned_attempt_survives_revocation_and_is_erased_at_guest_expiry() {
    replicas(async |mut db, left, right| {
        let guest = left.guest("guest");
        let resumed = right.resume(&guest);
        let stranger = right.peer("stranger").await;
        let author = right.peer("author").await;
        let mut p = definition(&db, OFFICIAL).await;
        for op in [
            "puzzleDrafts",
            OPEN,
            SAVE,
            "deletePuzzleDraft",
            PUBLISH,
            "puzzleAuthorPlay",
        ] {
            guest
                .reject(op, json!({"puzzle":p,"mode":"edit"}), "Sign in")
                .await;
        }
        p["title"] = "@work {card}".into();
        let created = create(&author, &p).await;
        let shared = publish(&author, &created, "link").await;
        let puzzle = &shared["publication"]["id"];
        let key = &shared["publication"]["key"];
        let grant = json!({"puzzle":puzzle,"puzzleKey":key});
        let query = json!({"puzzle":puzzle});
        guest.reject("solo", query.clone(), "available").await;
        let (id, other) = tokio::join!(
            guest.send("solo", grant.clone()),
            resumed.send("solo", grant)
        );
        assert_eq!(id, other);
        let opening = watch(&guest, &id).await;
        assert_eq!(opening["brief"]["puzzle"], *puzzle);
        assert!(!opening.to_string().contains(key.as_str().unwrap()));
        assert_eq!(saved(&db, &id).await["seed"], format!("puzzle/{OFFICIAL}"));
        author.send("deletePuzzleDraft", address(&shared)).await;
        assert_eq!(resumed.send("solo", query.clone()).await, id);
        assert_eq!(
            resumed.send(LISTING, query.clone()).await["title"],
            p["title"]
        );
        assert_eq!(watch(&resumed, &id).await["view"], opening["view"]);
        for op in ["solo", LISTING, "watch", "puzzleSolution", "spectate"] {
            assert!(
                stranger
                    .request(op, json!({"puzzle":puzzle,"puzzleKey":key,"match":id}), op)
                    .await
                    .is_err(),
                "{op}"
            );
        }
        let tape = || resumed.send("puzzleSolution", json!({"match":id,"formatVersion":1}));
        let solution = tape().await;
        // Historical positions deliberately omit live controls. Verify the
        // entire public recording projection, including the authorized cards.
        demo_opening(&solution["views"][0], &opening["view"]);
        assert_eq!(
            solution["views"].as_array().unwrap().last().unwrap()["winner"],
            p["side"]
        );
        play(&guest, &id, "concede").await;
        deadline(&mut db, &id, "reopenExpiresAt").await;
        assert_eq!(saved(&db, &id).await["playbackOnly"], true);
        assert_eq!(guest.send("solo", query.clone()).await, id);
        resumed
            .reject(
                "solo",
                json!({"puzzle":puzzle,"puzzleKey":key,"restartPuzzle":id}),
                "available",
            )
            .await;
        assert_eq!(
            resumed.send(LISTING, query.clone()).await["title"],
            p["title"]
        );
        assert_eq!(
            tape().await["views"].as_array().unwrap().last().unwrap()["winner"],
            p["side"]
        );
        db.execute(
            "UPDATE native_matches SET data=jsonb_set(data,'{guestExpiresAt}','1') WHERE id=$1",
            &[&id.as_str().unwrap()],
        )
        .await
        .unwrap();
        guest.reject(LISTING, query, "available").await;
        deadline(&mut db, &id, "guestExpiresAt").await;
        assert!(
            db.query(
                "SELECT 1 FROM native_matches WHERE id=$1",
                &[&id.as_str().unwrap()]
            )
            .await
            .unwrap()
            .is_empty()
        );
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn publication_pages_hold_the_cursor_when_a_link_becomes_public() {
    replicas(async |db, left, _| {
        let author = left.peer("author").await;
        let created = create(&author, &definition(&db, OFFICIAL).await).await;
        db.execute(
            "INSERT INTO puzzle_drafts(id,owner,definition,edition,published,published_at)
            SELECT gen_random_uuid(),owner,definition,'user-'||gen_random_uuid(),definition,now()
            FROM puzzle_drafts CROSS JOIN generate_series(1,55) WHERE id=$1",
            &[&created["id"].as_str().unwrap()],
        )
        .await
        .unwrap();
        let link = publish(&author, &created, "link").await;
        let first = author.send(PAGE, json!({})).await;
        let rows = first.as_array().unwrap();
        assert_eq!(rows.len(), 54);
        let current = publish(&author, &link, "public").await;
        let rest = author
            .send(PAGE, json!({"before":rows.last().unwrap()["id"]}))
            .await;
        let ids: std::collections::HashSet<_> = rows
            .iter()
            .chain(rest.as_array().unwrap())
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids.len(), 55);
        assert!(!ids.contains(current["publication"]["id"].as_str().unwrap()));
        assert_eq!(
            author.send(PAGE, json!({})).await[0]["id"],
            current["publication"]["id"]
        );
    })
    .await
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn the_published_grip_payment_runs_against_the_live_opponent() {
    replicas(async |_db, left, right| {
        let author = left.peer("author").await;
        let player = right.peer("solver").await;
        let p = crate::native::matches::solved_shortcut();
        let draft = create(&author, &p).await;
        let edition = publish(&author, &draft, "link").await;
        let publication = &edition["publication"];
        let id = player
            .send(
                "solo",
                json!({"puzzle":publication["id"],"puzzleKey":publication["key"]}),
            )
            .await;
        let state = until_solver(&player, &id, "corp").await;
        let v = &state["view"];
        assert_eq!(v["decision"], "corp");
        assert_eq!(
            v["runner"]["discard"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["sure_gamble", "creative_commission", "jailbreak"]
        );
        assert_eq!(
            v["rig"][0]["counters"]["virus"]
                .as_i64()
                .unwrap_or_default(),
            0
        );
        assert_eq!(v["runner"]["tags"], 0);
    })
    .await;
}
