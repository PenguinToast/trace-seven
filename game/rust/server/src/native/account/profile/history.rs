//! Deck preferences are private even when the underlying registration is public.
use super::*;
use crate::native::testdb;
use trace7_command::Side::*;

fn save(new: Value, old: &Value) -> Result<Value> {
    let mut data = json!({});
    decks::save(&mut data, &new, old)?;
    Ok(data)
}

fn label(n: usize) -> String {
    format!("n{n:025}")
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn old_clients_keep_choices_and_only_skirmish_accepts_a_fixed_list() {
    testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        let data = json!({"deckChoice":{"exact":trace7_formats::current_format("startup").unwrap()},
            "skirmishChoice":{"current":"eternal"}});
        let saved = validate(&tx, "owner", &data, None, false).await.unwrap().0;
        let prior = Some((&saved, None));
        assert_eq!(
            validate(&tx, "owner", &json!({}), prior, false)
                .await
                .unwrap()
                .0,
            data
        );
        assert_eq!(
            validate(&tx, "owner", &json!({"skirmishChoice":null}), prior, false)
                .await
                .unwrap()
                .0,
            json!({"deckChoice":data["deckChoice"],"skirmishChoice":null})
        );
        assert!(
            validate(
                &tx,
                "owner",
                &json!({"skirmishChoice":{"exact":"starter"}}),
                None,
                false
            )
            .await
            .is_ok()
        );
        for choice in [
            json!({"current":"open"}),
            json!({"exact":"core"}),
            json!({"exact":"constructor"}),
            json!({"exact":"standard","current":"standard"}),
            json!({"current":"startup","privateDeck":"a"}),
        ] {
            for key in ["deckChoice", "skirmishChoice"] {
                assert!(
                    validate(&tx, "owner", &json!({(key):choice}), None, false)
                        .await
                        .is_err()
                );
            }
        }
        assert!(
            validate(
                &tx,
                "owner",
                &json!({"deckChoice":{"exact":"starter"}}),
                None,
                false
            )
            .await
            .is_err()
        );
    })
    .await;
}

#[test]
fn a_draft_keeps_its_reviewed_edition_and_rejects_incompatible_ban_lists() {
    let format = "history:standard-elevation:standard_ban_list_25_10";
    let token = "b".repeat(64);
    let mut deck = deck::opponent(&json!("docklands"), Runner).unwrap();
    deck["format"] = format.into();
    let submitted = |d: &Value| save(json!({"custom":{(token.clone()):d}}), &Value::Null);
    let data = submitted(&deck).unwrap();
    let saved = &data["custom"][&token];
    assert_eq!(deck::opponent(saved, Runner).unwrap()["format"], format);
    for bad in [
        "constructor",
        "history:standard-vantage_point:",
        &format!("{format}:"),
        "history:standard-elevation:napd_mwl_1_0",
        "history:standard-elevation:startup_balance_update_25_04",
    ] {
        assert!(!known_format(bad));
        deck["format"] = bad.into();
        assert!(submitted(&deck).is_err());
        assert!(deck::opponent(&deck, Runner).is_err());
    }
}

#[test]
fn deleting_a_draft_prunes_its_private_tags_without_renaming_the_preset() {
    let id = "e".repeat(64);
    let key = label(1);
    let preset = "reboot-precon-4";
    let deck = deck::opponent(&json!(preset), Runner).unwrap();
    let custom = json!({(id.clone()):deck});
    let prefs = json!({"decks":{(id.clone()):{"favorite":true,"labels":[key],"archived":true},
        (preset):{"recent":1234}},"labels":{(key.clone()):{"name":"友だち 👨‍👩‍👧","color":"pink"}}});
    let submit = json!({"custom":custom,"deckPrefs":prefs});
    let saved = save(submit.clone(), &Value::Null).unwrap();
    assert_eq!(save(json!({"custom":custom}), &saved).unwrap(), submit);
    let mut old = submit.clone();
    old["deckPrefs"]["decks"]["retired-preset"] = json!({"favorite":true});
    assert_eq!(save(old, &Value::Null).unwrap()["deckPrefs"], prefs);
    let deleted = save(json!({"custom":{}}), &saved).unwrap();
    assert_eq!(
        deleted["deckPrefs"]["decks"],
        json!({(preset):{"recent":1234}})
    );
    assert_eq!(deleted["deckPrefs"]["labels"], json!({}));
    let mut with_metadata = deck.clone();
    with_metadata["deckPrefs"] = prefs;
    assert!(save(json!({"custom":{(id):with_metadata}}), &Value::Null).is_err());
    assert_eq!(deck::opponent(&with_metadata, Runner).unwrap(), deck);
}

#[test]
fn recent_limits_are_independent_per_side_and_do_not_drop_favorites() {
    let runner = deck::opponent(&json!("spar-anarch"), Runner).unwrap();
    let mut custom = json!({});
    let mut prefs = json!({"spar-hb":{"favorite":true,"recent":1}});
    for n in 0..=40 {
        let id = format!("{n:064}");
        custom[&id] = runner.clone();
        prefs[&id] = json!({"favorite":true,"recent":n+2});
    }
    let data = save(
        json!({"custom":custom,"deckPrefs":{"decks":prefs,"labels":{}}}),
        &Value::Null,
    )
    .unwrap();
    prefs["0".repeat(64)] = json!({"favorite":true});
    assert_eq!(data["deckPrefs"]["decks"], prefs);
}

#[test]
fn a_stale_label_id_cannot_be_restored_by_reusing_its_name() {
    let [a, b, c] = [1, 2, 3].map(label);
    let initial = json!({"deckPrefs":{"decks":{"spar-hb":{"favorite":true,"labels":[a]}},
        "labels":{(a.clone()):{"name":"Renamed","color":"orange"}},"deleted":[b]}});
    let saved = save(initial.clone(), &Value::Null).unwrap();
    assert_eq!(save(json!({}), &saved).unwrap(), initial);
    let update = json!({"decks":{"spar-hb":{"favorite":true,"labels":[b,c]}},
        "labels":{(b.clone()):{"name":"Deleted","color":"blue"},(c.clone()):{"name":"Renamed","color":"pink"}},"deleted":[a]});
    let data = save(json!({"deckPrefs":update}), &saved).unwrap();
    let merged = &data["deckPrefs"];
    assert_eq!(
        merged["decks"],
        json!({"spar-hb":{"favorite":true,"labels":[c]}})
    );
    assert_eq!(merged["labels"], json!({(c.clone()):update["labels"][&c]}));
    assert_eq!(merged["deleted"], json!([a, b]));
}

#[test]
fn invalid_membership_unicode_and_metadata_are_rejected() {
    let id = label(1);
    let decks = json!({"spar-hb":{"labels":[id]}});
    let labels = json!({(id.clone()):{"name":"Private","color":"mint"}});
    let reject = |data: Value| {
        assert!(
            matches!(
                save(json!({"deckPrefs":data}), &Value::Null),
                Err(Failure(400, "Invalid deck library."))
            ),
            "{data}"
        )
    };
    for bad in [
        Value::Null,
        json!({"decks":decks}),
        json!({"labels":labels}),
        json!({"decks":decks,"labels":labels,"extra":true}),
        json!({"decks":decks,"labels":{}}),
        json!({"decks":decks,"labels":{"__proto__":labels[&id]}}),
        json!({"decks":decks,"labels":labels,"deleted":["constructor"]}),
        json!({"decks":decks,"labels":labels,"deleted":[id]}),
    ] {
        reject(bad);
    }
    for name in [
        "bad\0",
        "bad\u{202e}",
        "\u{200b}",
        " untrimmed",
        &"x".repeat(33),
    ] {
        reject(json!({"decks":decks,"labels":{(id.clone()):{"name":name,"color":"mint"}}}));
    }
    // An unpaired surrogate cannot enter a Rust String. Reject at the
    // request decoder, before the profile is materialized.
    let wire = json!({"deckPrefs":{"decks":decks,"labels":labels}})
        .to_string()
        .replace("Private", r"bad\udfff");
    assert!(serde_json::from_str::<Value>(&wire).is_err());
    reject(
        json!({"decks":decks,"labels":{(id.clone()):{"name":"Private","color":"url(https://evil.example)"}}}),
    );
    let mut duplicate = labels.clone();
    duplicate[label(2)] = json!({"name":"ＰＲＩＶＡＴＥ","color":"mint"});
    reject(json!({"decks":decks,"labels":duplicate}));
    let many = (0..13).map(label).collect::<Vec<_>>();
    let mut excess = json!({});
    for key in &many {
        excess[key] = json!({"name":key,"color":"mint"});
    }
    reject(json!({"decks":{"spar-hb":{"labels":many}},"labels":excess}));
    for bad in [
        json!({"labels":[id,id]}),
        json!({"favorite":"yes"}),
        json!({"recent":-1}),
        json!({"recent":1.5}),
        json!({"notes":"private"}),
        json!({"archived":true}),
    ] {
        reject(json!({"decks":{"spar-hb":bad},"labels":labels}));
    }
}
