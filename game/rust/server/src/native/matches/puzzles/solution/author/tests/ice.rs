//! The editor must preserve the exact action, even off-run. A newly
//! deserialized author request replays every prior decision from scratch.
use super::*;

fn opening(ice: &str) -> Value {
    let mut def = opponent_opening();
    def["title"] = "Initial title".into();
    def["active"] = "corp".into();
    def["clicks"] = 3.into();
    def["corp"]["hand"] = json!(["unleash"]);
    def["corp"]["credits"] = 25.into();
    def["runner"]["tags"] = 1.into();
    def["servers"][0]["ice"] = json!([{"id":ice,"rezzed":false}]);
    def["servers"][1]["ice"] = json!([{"id":"maskirovka","rezzed":false}]);
    def
}

fn append(def: &mut Value, action: &Value) -> Value {
    let result = author_play(
        &json!({"mode":"record","action":{"key":action["key"]}}),
        def.clone(),
    )
    .unwrap();
    assert!(result["error"].is_null(), "{action} {}", result["error"]);
    def["moves"] = result["moves"].clone();
    assert_eq!(result["validCount"], def["moves"].as_array().unwrap().len());
    result["view"].clone()
}

fn offer(v: &Value, pred: impl Fn(&Value) -> bool) -> &Value {
    v["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| pred(a))
        .unwrap_or_else(|| panic!("No offer in {}", v["actions"]))
}

fn replay(def: &Value) -> Editor {
    let mut editor = Editor::open(def, def, Side::Corp).unwrap();
    editor
        .play(&Input::deserialize(&json!({"mode":"record"})).unwrap())
        .unwrap();
    assert_eq!(editor.states.len(), def["moves"].as_array().unwrap().len());
    editor
}

fn unleash(def: &mut Value) -> Value {
    let start = author_play(&json!({"mode":"record"}), def.clone()).unwrap();
    let select = append(
        def,
        offer(&start["view"], |a| {
            a["kind"] == "play" && a["id"] == "unleash"
        }),
    );
    let id = def["servers"][0]["ice"][0]["id"].clone();
    let v = append(
        def,
        offer(&select, |a| a["kind"] == "select" && a["id"] == id),
    );
    assert!(v["run"].is_null());
    v
}

#[test]
fn unleash_records_a_focused_ice_row_or_a_real_decline_without_an_encounter() {
    let mut def = opening("neural_katana");
    let v = unleash(&mut def);
    assert_eq!(v["focus"]["id"], "neural_katana");
    for fire in [true, false] {
        let mut line = def.clone();
        let action = offer(&v, |a| {
            a["pickPurpose"] == "fireSub"
                && if fire {
                    a["mode"] == 0
                } else {
                    a["mode"] == "decline"
                }
        });
        let i = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| a["key"] == action["key"])
            .unwrap();
        let typed = super::typed::capture(&line, &v, i, &json!({})).unwrap();
        append(&mut line, action);
        let movement = &line["moves"][2];
        assert_eq!(*movement, typed);
        if fire {
            assert_eq!(movement["kind"], "subroutine");
            assert_eq!(movement["ice"]["id"], "neural_katana");
            assert_eq!(movement["effect"], "fire");
            assert_eq!(movement["index"], 0);
            // An amount alone cannot address an external firing. Even a
            // single available row needs the correct operation and ice.
            let parent = replay(&def);
            let amount = Step::deserialize(&json!({
                "kind":"choice","actor":"corp","purpose":"fireSub","amount":0
            }))
            .unwrap();
            assert!(amount.resolve(&v).is_none());
            assert!(amount.selection(&parent.game).is_err());
            assert!(
                Step::deserialize(movement)
                    .unwrap()
                    .selection(&parent.game)
                    .is_ok()
            );
            let mut nested = v.clone();
            nested["run"] =
                json!({"temporaryIce":{"id":"kessleroid","subs":[{"broken":false,"fired":false}]}});
            // The historical reader may only follow positional instructions.
            assert!(
                Step::deserialize(movement)
                    .unwrap()
                    .resolve(&nested)
                    .is_none()
            );
            let mut legacy = movement.clone();
            assert!(legacy.as_object_mut().unwrap().remove("variant").is_some());
            let i = Step::deserialize(&legacy)
                .unwrap()
                .resolve(&nested)
                .unwrap();
            assert_eq!(encode::record(&nested, i).as_ref(), Some(&legacy));
            assert!(
                Step::deserialize(&legacy)
                    .unwrap()
                    .selection(&parent.game)
                    .is_ok()
            );
        } else {
            assert_eq!(movement["kind"], "choice");
            assert_eq!(movement["purpose"], "fireSub");
            assert_eq!(movement["mode"], "decline");
        }
        let settled = replay(&line);
        let g = settled.game.trusted_game();
        assert_eq!(g.runner.hand.len(), if fire { 4 } else { 7 });
        assert_eq!(g.runner.tags, 0);
        assert!(g.servers[0].ice[0].rezzed);
    }
}

#[test]
fn every_lycian_combination_survives_a_reordered_menu_and_replays_with_only_those_subtypes() {
    let mut def = opening("lycian_multi_munition");
    let v = unleash(&mut def);
    assert_eq!(v["actions"].as_array().unwrap().len(), 7);
    let mut keys = std::collections::BTreeSet::new();
    for mask in 1..=7 {
        let kinds = ["barrier", "sentry", "code gate"];
        let expected = kinds
            .iter()
            .enumerate()
            .filter_map(|(bit, s)| (mask & (1 << bit) != 0).then_some(*s))
            .collect::<Vec<_>>();
        let a = offer(&v, |a| {
            a["message"]["kind"] == "iceTypes" && a["message"]["types"] == json!(expected)
        });
        assert!(keys.insert(a["key"].as_str().unwrap()));
        let mut line = def.clone();
        let i = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|row| row["key"] == a["key"])
            .unwrap();
        let typed = super::typed::capture(&line, &v, i, &json!({})).unwrap();
        append(&mut line, a);
        let movement = &line["moves"][2];
        assert_eq!(*movement, typed);
        assert_eq!(movement["kind"], "subtypes");
        assert_eq!(movement["source"]["id"], "lycian_multi_munition");
        assert_eq!(movement["types"], json!(expected));
        let mut shuffled = v.clone();
        shuffled["actions"].as_array_mut().unwrap().reverse();
        let idx = Step::deserialize(movement)
            .unwrap()
            .resolve(&shuffled)
            .unwrap();
        assert_eq!(shuffled["actions"][idx]["key"], a["key"]);
        // Reordering the names is the same set. Repeating one cannot
        // stand in for another name or authorize another declaration.
        let types = line["moves"][2]["types"].as_array_mut().unwrap();
        types.reverse();
        let mut repeated = line["moves"][2].clone();
        repeated["types"]
            .as_array_mut()
            .unwrap()
            .push(expected[0].into());
        assert!(
            Step::deserialize(&repeated)
                .unwrap()
                .selection(&replay(&def).game)
                .is_err()
        );
        let settled = replay(&line);
        let g = settled.game.trusted_game();
        let ice = &g.servers[0].ice[0];
        for name in kinds {
            assert_eq!(g.ice_has_type(ice, name), expected.contains(&name));
        }
    }
}

#[test]
fn author_choice_survives_draft_serialization_but_not_an_edit_at_the_same_revision() {
    let mut def = opening("neural_katana");
    let board = author_play(&json!({"mode":"record"}), def.clone()).unwrap();
    let editor = Editor::open(&def, &def, Side::Corp).unwrap();
    let g = &editor.game;
    let reversed: Vec<_> = g
        .menu(Side::Corp)
        .iter()
        .rev()
        .map(offer_keys(g, Side::Corp))
        .collect();
    let actions = board["view"]["actions"].as_array().unwrap();
    assert!(actions.len() > 1);
    assert_eq!(reversed.len(), actions.len());
    for (actual, original) in reversed.iter().zip(actions.iter().rev()) {
        assert_eq!(actual.as_str(), original["key"]);
    }
    let credit = offer(&board["view"], |a| a["kind"] == "credit");
    let key = &credit["key"];
    let mut same: Value = serde_json::from_slice(&serde_json::to_vec(&def).unwrap()).unwrap();
    same["title"] = "New title".into();
    let view = append(&mut same, credit);
    assert_eq!(view["corp"]["credits"], 26);
    assert_ne!(offer(&view, |a| a["kind"] == "credit")["key"], *key);
    def["servers"][0]["ice"][0]["id"] = "lycian_multi_munition".into();
    let stale = author_play(&json!({"mode":"record","action":{"key":key}}), def).unwrap();
    assert_eq!(stale["error"]["key"], STALE);
    assert_eq!(stale["moves"], json!([]));
}
