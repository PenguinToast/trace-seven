use super::*;
use tokio_postgres::Transaction;

async fn encode(tx: &Transaction<'_>, input: Value, prior: Option<&Value>) -> Value {
    let saved = profile::validate(tx, USER, &input, prior.map(|v| (v, None)), false)
        .await
        .unwrap()
        .0;
    serde_json::from_str(&profile::encode(&saved).unwrap()).unwrap()
}

async fn invalid(tx: &Transaction<'_>, input: Value, prior: Option<&Value>, msg: &str) {
    let Failure(code, message) =
        profile::validate(tx, USER, &input, prior.map(|v| (v, None)), false)
            .await
            .unwrap_err();
    assert_eq!(code, 400);
    assert!(message.contains(msg), "{message}");
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn workshop_deck_names_retain_whole_emoji_and_reject_split_surrogates() {
    isolated(|mut db| async move {
        let key = "a".repeat(64);
        let mut draft = opponent(&json!("starter-runner"), Side::Runner).unwrap();
        draft["name"] = format!("{}🌱 (copy)", "a".repeat(111)).into();
        let valid = json!({"custom":{(key.clone()):draft}});
        let tx = db.transaction().await.unwrap();
        assert_eq!(encode(&tx, valid.clone(), None).await, valid);
        tx.rollback().await.unwrap();
        // A lone high surrogate has no Rust String representation. Submit
        // the malformed JSON to the actual account decoder.
        let broken = json!({"data":valid}).to_string().replace("🌱", "a\\ud83c");
        let rejected = http(&mut db, &request("profile"), broken.as_bytes()).await;
        assert_eq!(rejected.status, 400);
        assert!(rejected.body["error"].as_str().unwrap().contains("Invalid"));
    })
    .await;
}

const STYLE: &str = "overdrive_switchboard";

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn profile_rewrites_preserve_earned_styles_and_validate_each_equipped_slot() {
    isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        tx.execute(
            "INSERT INTO player_rewards VALUES ($1,$2)",
            &[&USER, &STYLE],
        )
        .await
        .unwrap();
        let initial = encode(
            &tx,
            json!({"cardStyles":{"unlocked":[STYLE],"equipped":[STYLE]}}),
            None,
        )
        .await;
        tx.execute("DELETE FROM player_rewards", &[]).await.unwrap();
        assert_eq!(encode(&tx, json!({}), Some(&initial)).await, initial);
        let back = encode(
            &tx,
            json!({"cardStyles":{"unlocked":[],"equipped":[]}}),
            Some(&initial),
        )
        .await;
        assert_eq!(
            back["cardStyles"],
            json!({"unlocked":[STYLE],"equipped":[]})
        );
        for styles in [
            json!({"unlocked":[],"equipped":[STYLE]}),
            json!({"unlocked":["/custom.webp"],"equipped":[]}),
            json!({"unlocked":[STYLE],"equipped":[STYLE],"art":"https://example.org/a"}),
            json!({"unlocked":[STYLE,STYLE],"equipped":[]}),
            Value::Null,
        ] {
            invalid(
                &tx,
                json!({"cardStyles":styles}),
                Some(&initial),
                "Invalid card styles",
            )
            .await;
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn printings_are_bound_to_a_card_and_independent_from_earned_styles() {
    isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        tx.execute(
            "INSERT INTO player_rewards VALUES ($1,$2)",
            &[&USER, &STYLE],
        )
        .await
        .unwrap();
        let art = json!({"sure_gamble":"01050","matryoshka":"33094/5"});
        let styles = json!({"unlocked":[STYLE],"equipped":[STYLE]});
        let initial = encode(&tx, json!({"cardStyles":styles,"printings":art}), None).await;
        assert_eq!(initial["printings"], art);
        tx.execute("DELETE FROM player_rewards", &[]).await.unwrap();
        assert_eq!(
            encode(&tx, json!({"printings":{}}), Some(&initial)).await,
            json!({"cardStyles":styles,"printings":{}})
        );
        for pins in [
            Value::Null,
            json!([]),
            json!({"hedge_fund":"01050"}),
            json!({"sure_gamble":STYLE}),
            json!({"sure_gamble":"/custom.webp"}),
            json!({"sure_gamble":1050}),
            json!({"sure_gamble":null}),
            json!({"matryoshka":"33094/6"}),
            json!({"__proto__":"01050"}),
        ] {
            invalid(
                &tx,
                json!({"printings":pins}),
                Some(&initial),
                "Unknown profile artwork",
            )
            .await;
        }
        invalid(
            &tx,
            json!({"printings":{"sure_gamble":"01050"},"cardStyles":styles}),
            None,
            "Invalid card styles",
        )
        .await;
    })
    .await;
}

async fn claim(api: Api<'_>, cookie: &str, tip: &str, game: Option<&Value>, learned: bool) -> bool {
    let mut request = json!({"user":USER,"claimTip":tip,"learned":learned});
    if let Some(game) = game {
        request["match"] = game.clone();
    }
    let answer = api.call("profile", request, cookie).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.body["claimed"].as_bool().unwrap()
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn tips_merge_across_devices_once_per_subject_even_after_older_profile_writes() {
    replicas(|db, left, right| async move {
        let (a, b) = (local(&left), local(&right));
        let first = register(a, &db, data()).await.login();
        let second = sign_in(b, PASSWORD).await.login();
        let mut seat = a.socket(USER, &first).await;
        let lesson = seat
            .send("solo", json!({"side":"runner","runId":"lessons","level":0}))
            .await;
        for learned in [true, false] {
            assert!(!claim(a, &first, "card-menu", Some(&lesson), learned).await);
        }
        let puzzle = seat.send("solo", json!({"puzzle":"pocket-change"})).await;
        assert_eq!(
            a.call(
                "profile",
                json!({"user":USER,"match":puzzle,"claimTip":"unknown"}),
                &first
            )
            .await
            .status,
            400
        );
        assert!(claim(a, &first, "card-menu", Some(&puzzle), true).await);
        let mut prior = data();
        prior["seenTips"] = json!(["card-menu"]);
        prior["tipMatches"] = json!([puzzle]);
        db.execute(
            "UPDATE accounts SET profile=$1 WHERE username=$2",
            &[&prior.to_string(), &USER],
        )
        .await
        .unwrap();
        let (x, y) = tokio::join!(
            claim(a, &first, "program-install", Some(&puzzle), false),
            claim(b, &second, "program-install", Some(&puzzle), false)
        );
        assert_ne!(x, y);
        assert!(claim(b, &second, "board-jumps", Some(&puzzle), false).await);
        let saved = b.account(&second).await;
        let mut expected = data();
        expected["seenTips"] = json!(["board-jumps", "card-menu", "program-install"]);
        assert_eq!(saved.body["data"], expected);
        assert_eq!(saved.body["version"], 4);
        assert_eq!(save(a, &first, 4, json!({})).await.status, 200);
        let next = seat.send("solo", json!({"puzzle":"low-tide"})).await;
        for tip in ["board-jumps", "card-menu", "program-install"] {
            assert!(!claim(a, &first, tip, Some(&next), false).await);
        }
        assert!(claim(b, &second, "run-drag", Some(&puzzle), false).await);
        assert!(!claim(a, &first, "opponent-moves", Some(&lesson), false).await);
        let (x, y) = tokio::join!(
            claim(a, &first, "opponent-moves", Some(&puzzle), false),
            claim(b, &second, "opponent-moves", Some(&next), false)
        );
        assert_ne!(x, y);
        assert!(!claim(a, &first, "keyboard-hints", None, false).await);
        assert!(!claim(a, &first, "discord", Some(&lesson), false).await);
        let (x, y) = tokio::join!(
            claim(a, &first, "discord", None, false),
            claim(b, &second, "discord", None, false)
        );
        assert_ne!(x, y);
        assert!(!claim(a, &first, "discord", None, false).await);
    })
    .await;
}

async fn deal(socket: &mut Socket, side: Side) -> Value {
    let (mine, enemy) = if side == Side::Corp {
        ("starter-corp", "starter-runner")
    } else {
        ("starter-runner", "starter-corp")
    };
    let deck = opponent(&json!(mine), side).unwrap();
    let game = socket
        .send(
            "solo",
            json!({"side":side.name(),"deck":deck,"enemy":enemy,"level":0}),
        )
        .await;
    socket.watch(&game).await
}

fn preference(board: &Value, key: &str) -> Value {
    let mut stamp = Socket::stamp(board);
    stamp["key"] = key.into();
    stamp
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn concurrent_timing_preferences_merge_per_side_and_leave_profile_revisions_untouched() {
    replicas(|db, left, right| async move {
        let (a, b) = (local(&left), local(&right));
        let cookie = register(a, &db, json!({})).await.login();
        let mut first = a.socket(USER, &cookie).await;
        let mut second = b.socket(USER, &cookie).await;
        let initial = a.account(&cookie).await.body;
        let runner = deal(&mut first, Side::Runner).await;
        let other = deal(&mut second, Side::Runner).await;
        tokio::join!(
            first.send("move", preference(&runner, "stop/program-install/always")),
            second.send("move", preference(&other, "stop/response/able"))
        );
        let corp = deal(&mut first, Side::Corp).await;
        first.send("move", preference(&corp, "windows")).await;
        let corp = deal(&mut second, Side::Corp).await;
        let runner = deal(&mut first, Side::Runner).await;
        second
            .reject(
                "move",
                preference(&corp, "stop/program-install/always"),
                "unavailable",
            )
            .await;
        first
            .reject(
                "move",
                preference(&runner, "stop/program-install/pass"),
                "unavailable",
            )
            .await;
        assert_eq!(
            save(a, &cookie, initial["version"].as_i64().unwrap(), data())
                .await
                .status,
            200
        );
        assert_eq!(a.account(&cookie).await.body["data"], data());
        assert_eq!(corp["view"]["manualWindows"], true);
        assert_eq!(corp["view"]["stops"], json!({}));
        assert_eq!(runner["view"]["manualWindows"], false);
        assert_eq!(
            runner["view"]["stops"],
            json!({"program-install":"always","response":"able"})
        );
        first
            .send("move", preference(&runner, "stop/response/smart"))
            .await;
        assert_eq!(
            deal(&mut first, Side::Runner).await["view"]["stops"],
            json!({"program-install":"always"})
        );
        second.send("move", preference(&corp, "windows")).await;
        let reset = deal(&mut second, Side::Corp).await;
        assert_eq!(reset["view"]["stops"], json!({}));
        assert_eq!(reset["view"]["manualWindows"], false);
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn replay_opt_out_survives_an_older_profile_and_can_be_explicitly_reset() {
    replicas(|db, node, _| async move {
        let api = local(&node);
        let cookie = register(api, &db, json!({})).await.login();
        assert_eq!(
            save(api, &cookie, 1, json!({"autoShareReplay":"false"}))
                .await
                .status,
            400
        );
        assert_eq!(
            save(api, &cookie, 1, json!({"autoShareReplay":false}))
                .await
                .body,
            json!({"version":2,"autoShareReplay":false})
        );
        assert_eq!(
            save(api, &cookie, 2, data()).await.body,
            json!({"version":3,"autoShareReplay":false})
        );
        db.execute("UPDATE accounts SET profile='{}',version=version+1", &[])
            .await
            .unwrap();
        assert_eq!(
            api.account(&cookie).await.body["data"]["autoShareReplay"],
            false
        );
        assert_eq!(
            save(api, &cookie, 4, json!({"autoShareReplay":true}))
                .await
                .body,
            json!({"version":5,"autoShareReplay":true})
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn artwork_rejects_locked_or_foreign_choices_and_preserves_legacy_selections() {
    isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        tx.execute("INSERT INTO player_rewards VALUES ($1,'all_in')", &[&USER])
            .await
            .unwrap();
        let identity = &opponent(&json!("starter-runner"), Side::Runner).unwrap()["identity"];
        let fields = json!({"portrait":identity,"banner":"Dawn","playmat":"Plain","cardBack":"Skyhook","cardAnimations":{"sure_gamble":"Chip toss"}});
        let saved = encode(&tx, fields.clone(), None).await;
        assert_eq!(saved, fields);
        tx.execute("DELETE FROM player_rewards", &[]).await.unwrap();
        assert_eq!(encode(&tx, fields.clone(), Some(&saved)).await, saved);
        invalid(
            &tx,
            json!({"cardAnimations":{"sure_gamble":"High cards"}}),
            Some(&saved),
            "locked",
        )
        .await;
        assert_eq!(encode(&tx, json!({}), Some(&saved)).await, fields);
        for (name, value) in [
            ("playmat", json!("Default")),
            ("cardAnimations", json!({})),
            ("portrait", json!("Gabriel Santiago")),
        ] {
            let mut expected = fields.clone();
            expected[name] = value.clone();
            let updated = encode(&tx, json!({(name):value}), Some(&saved)).await;
            assert_eq!(updated, expected);
            assert_eq!(encode(&tx, json!({}), Some(&updated)).await, expected);
        }
        for input in [
            json!({"portrait":"cleaver"}),
            json!({"banner":"Plain"}),
            json!({"playmat":"toString"}),
            json!({"playmat":"/custom.webp"}),
            json!({"portrait":"/portraits/gabriel.webp"}),
            json!({"portrait":null}),
            json!({"cardBack":"Dawn"}),
            json!({"cardAnimations":null}),
            json!({"cardAnimations":[]}),
            json!({"cardAnimations":{"hedge_fund":"High cards"}}),
            json!({"cardAnimations":{"sure_gamble":"Chip toss","other":"private"}}),
            json!({"cardAnimations":{"__proto__":"Vault lock"}}),
        ] {
            invalid(&tx, input, Some(&saved), "Unknown").await;
        }
    })
    .await;
}
