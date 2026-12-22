//! Merge the two normalized manual views. The result is private archive
//! data, to be projected for one authorized seat before transmission.
use serde_json::{Map, Value};

const CORP: u8 = 1;
const RUNNER: u8 = 2;

pub fn capture(corp: Value, runner: Value) -> Result<Value, &'static str> {
    if !corp.is_object() || !runner.is_object() {
        return Err("Invalid observable facts");
    }
    Ok(Value::Object(Map::from_iter([
        ("audience".into(), (CORP | RUNNER).into()),
        ("board".into(), merge(Some(corp), Some(runner))?),
    ])))
}

fn check_key(key: &str) -> Result<(), &'static str> {
    if matches!(key, "$v" | "__proto__") {
        return Err("Invalid observable field");
    }
    Ok(())
}

// A private subtree can be moved intact under one mask. Its descendants
// still need the same reserved-key check as a shared object.
fn check_private(value: &Value) -> Result<(), &'static str> {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                check_key(key)?;
                check_private(child)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                check_private(child)?;
            }
        }
        _ => {}
    }
    Ok(())
}

// None means an absent field or array slot. Some(Null) is a visible value,
// including a deliberately hidden card in an otherwise public hand.
fn merge(corp: Option<Value>, runner: Option<Value>) -> Result<Value, &'static str> {
    Ok(match (corp, runner) {
        (Some(Value::Object(mut left)), Some(Value::Object(mut right))) => {
            for (key, child) in &mut left {
                check_key(key)?;
                *child = merge(Some(child.take()), right.remove(key))?;
            }
            for (key, child) in right {
                check_key(&key)?;
                left.insert(key, merge(None, Some(child))?);
            }
            Value::Object(left)
        }
        (Some(Value::Array(mut left)), Some(Value::Array(right))) => {
            let mut rest = right.into_iter();
            for child in &mut left {
                *child = merge(Some(child.take()), rest.next())?;
            }
            for child in rest {
                left.push(merge(None, Some(child))?);
            }
            Value::Array(left)
        }
        (Some(a), Some(b)) if a == b => a,
        (a, b) => {
            let mut table = Vec::with_capacity(if a.is_some() && b.is_some() { 4 } else { 2 });
            for (bit, value) in [(CORP, a), (RUNNER, b)] {
                if let Some(value) = value {
                    check_private(&value)?;
                    table.push(bit.into());
                    table.push(value);
                }
            }
            Value::Object(Map::from_iter([("$v".into(), Value::Array(table))]))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn private_menus_hidden_cards_and_absent_slots_have_distinct_masks() {
        let corp = json!({"hand":[{"uid":"c1","id":"ipo"},null],"actions":[{"kind":"keep"}]});
        let runner = json!({"hand":[{"uid":"hidden"},null,null],"focus":null});
        assert_eq!(
            capture(corp, runner).unwrap(),
            json!({"audience":3,"board":{
                "hand":[{"uid":{"$v":[1,"c1",2,"hidden"]},"id":{"$v":[1,"ipo"]}},null,{"$v":[2,null]}],
                "actions":{"$v":[1,[{"kind":"keep"}]]},
                "focus":{"$v":[2,null]}
            }})
        );
        for key in ["$v", "__proto__"] {
            let invalid = json!({"actions":[{(key):null}]});
            assert!(capture(invalid.clone(), json!({})).is_err());
            assert!(capture(invalid.clone(), invalid).is_err());
        }
    }
}
