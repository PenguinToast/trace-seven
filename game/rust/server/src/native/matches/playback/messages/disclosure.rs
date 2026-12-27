//! Guard the public shape of older, stored captions before passing them
//! through to a browser. A hidden source carries no copy data. In a joint
//! charge even the number of hidden contributors must remain private.
use serde_json::Value;
use trace7_live::manual::id;

fn opaque(v: &Value, length: std::ops::RangeInclusive<usize>) -> bool {
    v.as_str().is_some_and(|s| {
        length.contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    })
}

fn handle(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        (1..=128).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && !matches!(
                s,
                "__proto__"
                    | "constructor"
                    | "toString"
                    | "valueOf"
                    | "hasOwnProperty"
                    | "isPrototypeOf"
                    | "propertyIsEnumerable"
                    | "toLocaleString"
                    | "__defineGetter__"
                    | "__defineSetter__"
                    | "__lookupGetter__"
                    | "__lookupSetter__"
            )
    })
}

fn ordinal(v: &Value) -> bool {
    matches!(v.as_u64(), Some(1..=9_007_199_254_740_991))
}

fn reference(v: &Value) -> bool {
    ordinal(v) || opaque(v, 14..=64)
}

fn card(cause: &Value) -> bool {
    let Some(fields) = cause.as_object() else {
        return false;
    };
    if cause["kind"] == "hidden" {
        return fields.len() == 1;
    }
    let Some(print) = cause["id"].as_str().and_then(|s| id(s).ok()) else {
        return false;
    };
    cause["kind"] == "card"
        && fields.iter().all(|(key, v)| match key.as_str() {
            "kind" | "id" => true,
            "uid" => handle(v),
            "face" => v
                .as_u64()
                .is_some_and(|n| n <= print.card().faces.len() as u64),
            "playAt" => ordinal(v) && fields.contains_key("uid"),
            "playEvent" => reference(v) && fields.contains_key("uid"),
            _ => false,
        })
}

fn cause(c: &Value) -> bool {
    let Some(fields) = c.as_object() else {
        return false;
    };
    match c["kind"].as_str() {
        Some("hidden" | "card") => card(c),
        _ if fields.len() != 2 => false,
        Some("event") => reference(&c["event"]),
        Some("entry") => ordinal(&c["at"]),
        Some("rule") => {
            handle(&c["rule"])
                && c["rule"].as_str().is_some_and(|s| {
                    s.as_bytes()[0].is_ascii_lowercase()
                        && s.bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                })
        }
        Some("sources") => c["sources"].as_array().is_some_and(|v| {
            let mut hidden = false;
            (2..=512).contains(&v.len())
                && v.iter().all(|entry| {
                    card(entry)
                        && (entry["kind"] != "hidden" || !std::mem::replace(&mut hidden, true))
                })
        }),
        _ => false,
    }
}

// The archive reader already bounded the tree and removed private fields.
// Leave old title-only slots alone. Check every explicit print, even in a list.
fn public_titles(message: &Value) -> bool {
    let Some(args) = message["args"].as_object() else {
        return true;
    };
    if message["key"] == "@card" {
        let Some(name) = args.get("id").and_then(Value::as_str) else {
            return true;
        };
        let face = args.get("face").and_then(Value::as_u64).unwrap_or(0);
        return id(name).is_ok_and(|print| {
            usize::try_from(face).is_ok_and(|face| {
                args["0"]
                    .as_str()
                    .is_some_and(|title| print.matches_title(face, title))
            })
        });
    }
    args.values()
        .all(|arg| !arg.is_object() || public_titles(arg))
}

pub(super) fn valid(entry: &Value) -> bool {
    public_titles(&entry["message"])
        && entry.get("cause").is_none_or(cause)
        && entry.get("action").is_none_or(|a| {
            a.as_object().is_some_and(|fields| fields.len() == 4)
                && matches!(a["kind"].as_str(), Some("play" | "ability" | "subroutine"))
                && (entry["cause"]["kind"] != "hidden" || a["kind"] == "play")
                && opaque(&a["key"], 14..=14)
                && a["id"].as_str().is_some_and(|s| id(s).is_ok())
                && handle(&a["uid"])
        })
}
