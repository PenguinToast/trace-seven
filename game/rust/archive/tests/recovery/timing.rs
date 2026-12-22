use serde_json::json;
use trace7_archive::{Node, timing::Timing};

pub fn check(image: &Node, t: &Timing) {
    let root = image.get("root").unwrap();
    assert_eq!(
        t.current_action.is_some(),
        root.get("currentAction").is_some()
    );
    assert_eq!(
        t.response_pass.is_some(),
        root.get("responsePass").unwrap().as_bool() != Some(false)
    );
    if let Some(uses) = root.get("abilitiesUsed") {
        for u in uses.as_array().unwrap() {
            let u = u.to_json();
            let id = format!("action:ability:{}", json!([u["copy"], u["mode"]]));
            assert_eq!(t.flags[&*id], u["count"].as_i64().unwrap());
        }
    }
}

#[test]
fn restore_slot_identity_priced_inward_response_and_legacy_timing() {
    let image: Node = serde_json::from_value(json!({
        "schema":2,"pieces":{"copy@1":{"uid":"copy"}},
        "root":{"flags":{},"turnWindowOptions":true,
            "currentAction":{"kind":"ability","target":"copy@1","source":{"slot":true},"mode":2},
            "prepared":{"window":"inward","side":"corp","when":"rez","quote":"q",
                "choice":{"kind":"rez","card":"i","credits":2,"terms":"x"}},
            "responsePass":{"turn":2,"declined":[],"emergencyUses":[2,10],"purge":true}}
    }))
    .unwrap();
    let t = Timing::load(&image).unwrap();
    assert_eq!(t.version, 3);
    assert_eq!(t.current_action.unwrap().kind, r#"ability:["copy",2]"#);
    let id = json!([
        "corp", "movement", "inward", null, "rez", "i", null, null, null, null, null
    ])
    .to_string();
    assert_eq!(
        t.prepared.unwrap().choice.unwrap(),
        json!([id, 2, null, "x"]).to_string()
    );
    assert_eq!(
        t.response_pass.unwrap().key,
        r#"[2,["cash/10","cash/2","purge"]]"#
    );
}

#[test]
fn reject_duplicate_uses_of_the_same_physical_ability() {
    let image:Node=serde_json::from_value(json!({"schema":2,"pieces":{},"root":{
        "flags":{},"responsePass":false,"abilitiesUsed":[{"copy":"a","count":2},{"copy":"a","count":1}]
    }})).unwrap();
    assert!(Timing::load(&image).is_err());
}
