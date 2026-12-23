//! Server move envelopes, before authenticating a choice against its live offer.
//! A selection and its reserved prefix must agree. Otherwise a peer with an
//! older vocabulary could silently execute the ordinary, unqualified move.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashSet;

type Fields = Map<String, Value>;

// The worker maps negative codes to the existing public errors. A successful
// parse returns only the number of ASCII prefix bytes to strip.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(i32)]
enum Invalid {
    Request = -1,
    Installed = -2,
    Unavailable = -3,
    Selection = -4,
    Install = -5,
    Keep = -6,
    Approach = -7,
    Run = -8,
    Host = -9,
    Discard = -10,
    Break = -11,
}

// In protocol error precedence order. iceHost and rigHost share a prefix.
const PREFIXES: &[(&str, &str, Invalid)] = &[
    ("reverse-groups", "reverseGroups", Invalid::Unavailable),
    ("archives", "archives", Invalid::Selection),
    ("review-programs", "reviewPrograms", Invalid::Install),
    ("fund", "fundingPlan", Invalid::Request),
    ("keep-turn", "keepTurnPass", Invalid::Keep),
    ("approach", "passOnApproach", Invalid::Approach),
    ("run", "runServer", Invalid::Run),
    ("host", "iceHost", Invalid::Host),
    ("pick", "pickKeys", Invalid::Selection),
    ("order", "orderKeys", Invalid::Selection),
    ("discard", "discards", Invalid::Discard),
    ("break", "breakPlan", Invalid::Break),
    ("grip-break", "gripBreak", Invalid::Selection),
];

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

fn digest(s: &str) -> bool {
    s.len() == 43 && token(s)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

// Historical numeric positions, signed choices and named public designs
// remain distinct. A shortcut (next/respond) always uses an unnamed digest.
fn decision(s: &str) -> bool {
    let Some((generation, id)) = s.split_once('.') else {
        return false;
    };
    digits(generation)
        && match id.split_once('/') {
            Some((mac, name)) => digest(mac) && token(name),
            None => digits(id) || digest(id),
        }
}

fn shortcut(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix)
        .and_then(|s| s.split_once('.'))
        .is_some_and(|(generation, mac)| digits(generation) && digest(mac))
}

fn identifier(value: &Value) -> bool {
    value.as_str().is_some_and(|s| s.len() <= 80 && token(s))
}

fn integer(value: &Value) -> bool {
    // The worker sends JSON.stringify output, so safe integers are always
    // decimal integers. Never round a large or fractional price into range.
    value.as_i64().is_some_and(|v| v.unsigned_abs() < 1 << 53)
}

fn all(value: &Value, valid: fn(&Value) -> bool) -> bool {
    value.as_array().is_some_and(|a| a.iter().all(valid))
}

fn batch(value: &Value) -> Option<&Vec<Value>> {
    value.as_array().filter(|a| (1..=512).contains(&a.len()))
}

fn archives(value: &Value, key: &str) -> bool {
    let Some(archive) = value.as_object() else {
        return false;
    };
    if archive.len() != 2 || !value["quote"].as_str().is_some_and(digest) {
        return false;
    }
    let Some(picks) = batch(&value["picks"]) else {
        return false;
    };
    let mut seen = HashSet::with_capacity(picks.len());
    picks[0]["key"] == key
        && picks.iter().all(|v| {
            let Some(pick) = v.as_object() else {
                return false;
            };
            let Some(key) = v["key"].as_str() else {
                return false;
            };
            // Only key and optional source can accompany a pick. Decision keys
            // are ASCII, so their byte and UTF-16 length limits agree.
            let source = pick.get("source");
            key.len() <= 256
                && decision(key)
                && seen.insert(key)
                && source.is_none_or(identifier)
                && pick.len() == 1 + usize::from(source.is_some())
        })
}

fn valid(field: &str, value: &Value, runner: bool, key: &str) -> bool {
    let target = || decision(key) || shortcut(key, "next/");
    match field {
        "reverseGroups" | "keepTurnPass" | "passOnApproach" => value == true && decision(key),
        "archives" => runner && decision(key) && archives(value, key),
        "reviewPrograms" => runner && target() && (value == true || identifier(value)),
        "fundingPlan" => {
            decision(key)
                && batch(value).is_some_and(|split| {
                    split
                        .iter()
                        .all(|a| identifier(&a["source"]) && integer(&a["amount"]))
                })
        }
        "runServer" | "iceHost" | "rigHost" => runner && target() && identifier(value),
        "pickKeys" | "orderKeys" => {
            value[0] == key && all(value, |v| v.as_str().is_some_and(decision))
        }
        "discards" => target() && all(value, identifier),
        "breakPlan" => {
            runner
                && !matches!(key, "undo" | "free-play")
                && identifier(&value["ice"])
                && all(&value["subs"], integer)
        }
        "gripBreak" => {
            runner
                && (decision(key) || shortcut(key, "respond/"))
                && value.get("ice").is_none_or(identifier)
                && all(&value["subs"], integer)
                && all(&value["cards"], identifier)
        }
        _ => false,
    }
}

fn validate(runner: bool, wire: &str, plan: &Fields) -> Result<usize, Invalid> {
    let trash = plan.get("trashInstalled");
    if let Some(ids) = trash
        && ((runner && !decision(wire))
            || matches!(wire, "undo" | "free-play")
            || !all(ids, Value::is_string))
    {
        return Err(Invalid::Installed);
    }
    let (prefix, key) = wire.split_once('/').unwrap_or(("", wire));
    let mut offset = 0;
    for &(token, field, error) in PREFIXES {
        let field = if token == "host" && plan.contains_key("rigHost") {
            if plan.contains_key(field) {
                return Err(error);
            }
            "rigHost"
        } else {
            field
        };
        match (prefix == token, plan.get(field)) {
            (false, None) => (),
            (true, Some(value)) if trash.is_none() && valid(field, value, runner, key) => {
                offset = token.len() + 1;
            }
            _ => return Err(error),
        }
    }
    if plan.len() != usize::from(trash.is_some()) + usize::from(offset > 0) {
        return Err(Invalid::Request);
    }
    Ok(offset)
}

pub fn parse(runner: bool, key: &[u8], plan: &[u8]) -> i32 {
    let Ok(wire) = std::str::from_utf8(key) else {
        return Invalid::Request as i32;
    };
    if plan.is_empty() {
        // A single button press needs no JSON parser, maps or allocations.
        if let Some((name, _)) = wire.split_once('/')
            && let Some((_, _, error)) = PREFIXES.iter().find(|(token, ..)| *token == name)
        {
            return *error as i32;
        }
        return 0;
    }
    let Ok(fields) = serde_json::from_slice(plan) else {
        // JS permits e.g. escaped unpaired surrogates in ignored fields.
        // Defer only unrepresentable input to the reference parser.
        return i32::MIN;
    };
    match validate(runner, wire, &fields) {
        Ok(offset) => offset as i32,
        Err(error) => error as i32,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discard<'a> {
    pub required: Option<usize>,
    pub first: Option<&'a str>,
    pub end: bool,
    #[serde(borrow)]
    pub eligible: Vec<Option<&'a str>>,
    #[serde(borrow)]
    pub ids: Vec<&'a str>,
}

impl Discard<'_> {
    pub fn validate(&self) -> &'static str {
        if self.ids.is_empty()
            || self.required != Some(self.ids.len())
            || (!self.end && self.ids.first().copied() != self.first)
        {
            return "count";
        }
        let mut selected = std::collections::HashSet::with_capacity(self.ids.len());
        if !self.ids.iter().all(|&uid| selected.insert(uid)) {
            return "count";
        }
        for uid in self.eligible.iter().flatten() {
            selected.remove(uid);
        }
        if selected.is_empty() {
            "ok"
        } else {
            "selection"
        }
    }
}

/// Compose a board selection for a caller that has a separate key and
/// plan. An unrecognized field can never degrade to an unqualified click.
pub fn with_plan(key: &str, plan: &Fields) -> Option<Value> {
    if plan.len() != 1 {
        return None;
    }
    let field = plan.keys().next()?;
    let mut frame = plan.clone();
    let wire = if field == "trashInstalled" {
        key.to_owned()
    } else {
        let (token, _, _) = PREFIXES.iter().find(|(_, name, _)| *name == field)?;
        format!("{token}/{key}")
    };
    frame.insert("key".into(), wire.into());
    Some(Value::Object(frame))
}

/// Validate the complete set of known plan fields from a socket frame.
/// Ignore unrelated protocol metadata (connection ID, branch, etc.).
pub fn selection(runner: bool, frame: &Value) -> Option<&str> {
    let key = frame["key"].as_str().filter(|k| k.len() <= 256)?;
    if frame.get("trashIce").is_some() {
        return None;
    }
    let fields: Fields = PREFIXES
        .iter()
        .map(|p| p.1)
        .chain(["rigHost", "trashInstalled"])
        .filter_map(|k| frame.get(k).map(|v| (k.to_owned(), v.clone())))
        .collect();
    let offset = validate(runner, key, &fields).ok()?;
    Some(&key[offset..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shortcuts_are_bound_to_their_seat_and_target_kind() {
        let mac = "-a_".repeat(14) + "0";
        let host = br#"{"rigHost":"rig-1"}"#;
        let pump = br#"{"gripBreak":{"subs":[1],"cards":["copy"]}}"#;
        let next = format!("host/next/32.{mac}");
        let respond = format!("grip-break/respond/32.{mac}");
        assert_eq!(parse(true, next.as_bytes(), host), 5);
        assert_eq!(parse(true, respond.as_bytes(), pump), 11);
        assert_eq!(parse(false, next.as_bytes(), host), Invalid::Host as i32);
        for key in [
            "host/next/32.1",
            &format!("{next}/named"),
            &format!("host/respond/32.{mac}"),
        ] {
            assert_eq!(parse(true, key.as_bytes(), host), Invalid::Host as i32);
        }
        assert_eq!(parse(true, b"host/32.1", host), 5);
        assert_eq!(
            parse(true, format!("host/32.{mac}/named").as_bytes(), host),
            5
        );
    }

    #[test]
    fn archives_requires_an_ordered_quote_and_unique_copies() {
        let mut plan = json!({"archives": {
            "quote":"A".repeat(43),
            "picks":[{"key":"1.3"},{"key":"1.2","source":"host"}]
        }});
        let check = |p: &Value| parse(true, b"archives/1.3", p.to_string().as_bytes());
        assert_eq!(check(&plan), 9);
        for invalid in [
            json!([{"key":"1.2"},{"key":"1.3"}]),
            json!([{"key":"1.3"},{"key":"1.3","source":"host"}]),
            json!([{"key":"1.3","source":null}]),
            json!([{"key":"1.3","extra":"ignored?"}]),
        ] {
            plan["archives"]["picks"] = invalid;
            assert_eq!(check(&plan), Invalid::Selection as i32);
        }
    }

    #[test]
    fn missing_and_conflicting_selections_never_reduce_to_an_ordinary_move() {
        assert_eq!(parse(true, b"pick/2.5", b""), Invalid::Selection as i32);
        assert_eq!(
            parse(true, b"2.5", br#"{"pickKeys":["2.5"]}"#),
            Invalid::Selection as i32
        );
        assert_eq!(
            parse(true, b"host/2.5", br#"{"iceHost":"a","rigHost":"b"}"#),
            Invalid::Host as i32
        );
        assert_eq!(
            parse(
                false,
                b"fund/2.5",
                br#"{"fundingPlan":[{"source":"a","amount":1}],"discards":[]}"#
            ),
            Invalid::Discard as i32
        );
        assert_eq!(
            parse(
                false,
                b"fund/2.5",
                br#"{"fundingPlan":[{"source":"a","amount":9007199254740992}]}"#
            ),
            Invalid::Request as i32
        );
    }
}
