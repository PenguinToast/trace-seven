//! The browser reads the same inventory when reopening a replay. Only a
//! full face can disclose hosted copies. A reference discloses its ID alone.
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Fields {
    faces: Vec<String>,
    ids: Vec<String>,
    deck_orders: Vec<String>,
    events: BTreeMap<String, Vec<String>>,
}

static FIELDS: LazyLock<Fields> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../../data/printDisclosures.json"))
        .expect("card disclosure inventory")
});

// Consume one named field per step, visiting each element of a list.
fn visit(value: &Value, path: &str, emit: &mut impl FnMut(&Value)) {
    let (key, rest) = path.split_once('.').unwrap_or((path, ""));
    let Some(child) = value.get(key) else { return };
    let mut item = |v: &Value| {
        if rest.is_empty() {
            emit(v);
        } else {
            visit(v, rest, emit);
        }
    };
    match child {
        Value::Array(list) => list.iter().for_each(item),
        v => item(v),
    }
}

fn face(card: &Value, add: &mut impl FnMut(&str)) {
    for key in ["id", "seenId"] {
        if let Some(id) = card[key].as_str() {
            add(id);
        }
    }
    if let Some(hosted) = card["hosted"].as_array() {
        for child in hosted {
            face(child, add);
        }
    }
}

pub(super) fn disclosed(view: &Value, mut add: impl FnMut(&str)) {
    let fields = &*FIELDS;
    for path in &fields.faces {
        visit(view, path, &mut |v| face(v, &mut add));
    }
    let mut id = |v: &Value| {
        if let Some(id) = v.as_str() {
            add(id);
        }
    };
    // The perspective check permits deck order only for full information.
    // Explicit live decklist grants are handled by the snapshot separately.
    for path in fields.ids.iter().chain(&fields.deck_orders) {
        visit(view, path, &mut id);
    }
    for event in view["events"].as_array().into_iter().flatten() {
        if let Some(kind) = event["kind"].as_str()
            && let Some(paths) = fields.events.get(kind)
        {
            for path in paths {
                visit(event, path, &mut id);
            }
        }
    }
}
