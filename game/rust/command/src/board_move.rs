//! Server move envelopes, before authenticating a choice against its live offer.
//! A selection and its reserved prefix must agree. Otherwise a peer with an
//! older vocabulary could silently execute the ordinary, unqualified move.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashSet;

type Fields = Map<String, Value>;

// The FFI bridge still returns these codes and a byte offset on success.
// Native socket requests receive the typed selection and the public error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Invalid {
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
    OldInstall = -12,
}

impl Invalid {
    pub fn message(self) -> &'static str {
        match self {
            Self::Request => "Invalid request",
            Self::Installed => "Invalid selection of installed cards",
            Self::Unavailable => "That action is unavailable",
            Self::Selection => "Invalid card selection",
            Self::Install => "Invalid install plan",
            Self::Keep => "Invalid turn pass",
            Self::Approach => "Invalid approach and pass",
            Self::Run => "Invalid run target",
            Self::Host => "Invalid install host",
            Self::Discard => "Invalid discard selection",
            Self::Break => "Invalid selection of subroutines",
            Self::OldInstall => "Refresh the game to use the updated install controls.",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Move<'a> {
    pub key: &'a str,
    pub plan: Plan<'a>,
}

/// Signed keys, source identifiers and handles borrow the incoming frame.
/// Number.isSafeInteger is a protocol check. Resource bounds (e.g. a
/// nonnegative price fitting i16) belong to the native rules adapter.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan<'a> {
    Single,
    ReverseGroups,
    Archives(Archives<'a>),
    Review(Option<&'a str>),
    Funding(Vec<(&'a str, i64)>),
    KeepTurnPass,
    PassOnApproach,
    Run(&'a str),
    IceHost(&'a str),
    RigHost(&'a str),
    Pick(Vec<&'a str>),
    Order(Vec<&'a str>),
    Discards(Vec<&'a str>),
    Install(Vec<&'a str>),
    Break {
        ice: &'a str,
        subs: Vec<&'a str>,
    },
    GripBreak {
        ice: Option<&'a str>,
        cards: Vec<&'a str>,
        subs: Vec<&'a str>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Archives<'a> {
    pub quote: &'a str,
    pub picks: Vec<Pick<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Pick<'a> {
    pub key: &'a str,
    pub source: Option<&'a str>,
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

fn identifier(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| s.len() <= 80 && token(s))
}

fn integer(value: &Value) -> Option<i64> {
    // Keep exact integers as integers, including the two safe extrema.
    // JS also accepts decimal and exponent spellings of integral values.
    if let Some(n) = value.as_i64() {
        return (n.unsigned_abs() < 1 << 53).then_some(n);
    }
    let n = value.as_f64()?;
    (n.abs() < (1u64 << 53) as f64 && n.fract() == 0.0).then_some(n as i64)
}

fn array<'a, T>(value: &'a Value, read: impl Fn(&'a Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_array()?.iter().map(read).collect()
}

fn batch(value: &Value) -> Option<&[Value]> {
    value
        .as_array()
        .filter(|a| (1..=512).contains(&a.len()))
        .map(Vec::as_slice)
}

fn archives<'a>(value: &'a Value, key: &str) -> Option<Archives<'a>> {
    if value.as_object()?.len() != 2 {
        return None;
    }
    let quote = value["quote"].as_str().filter(|s| digest(s))?;
    let items = batch(&value["picks"])?;
    if items[0]["key"] != key {
        return None;
    }
    let mut seen = HashSet::with_capacity(items.len());
    let mut picks = Vec::with_capacity(items.len());
    for v in items {
        let key = v["key"].as_str()?;
        let source = match v.get("source") {
            Some(source) => Some(identifier(source)?),
            None => None,
        };
        if key.len() > 256
            || !decision(key)
            || !seen.insert(key)
            || v.as_object()?.len() != 1 + usize::from(source.is_some())
        {
            return None;
        }
        picks.push(Pick { key, source });
    }
    Some(Archives { quote, picks })
}

fn qualified<'a>(field: &str, value: &'a Value, runner: bool, key: &str) -> Option<Plan<'a>> {
    let target = || decision(key) || shortcut(key, "next/");
    Some(match field {
        "reverseGroups" if value == true && decision(key) => Plan::ReverseGroups,
        "keepTurnPass" if value == true && decision(key) => Plan::KeepTurnPass,
        "passOnApproach" if value == true && decision(key) => Plan::PassOnApproach,
        "archives" if runner && decision(key) => Plan::Archives(archives(value, key)?),
        "reviewPrograms" if runner && target() => Plan::Review(if value == true {
            None
        } else {
            Some(identifier(value)?)
        }),
        "fundingPlan" if decision(key) => Plan::Funding(
            batch(value)?
                .iter()
                .map(|entry| Some((identifier(&entry["source"])?, integer(&entry["amount"])?)))
                .collect::<Option<_>>()?,
        ),
        "runServer" if runner && target() => Plan::Run(identifier(value)?),
        "iceHost" if runner && target() => Plan::IceHost(identifier(value)?),
        "rigHost" if runner && target() => Plan::RigHost(identifier(value)?),
        "pickKeys" | "orderKeys" if value[0] == key => {
            let keys = array(value, |v| v.as_str().filter(|s| decision(s)))?;
            if field == "pickKeys" {
                Plan::Pick(keys)
            } else {
                Plan::Order(keys)
            }
        }
        "discards" if target() => Plan::Discards(array(value, identifier)?),
        "breakPlan" if runner && !matches!(key, "undo" | "free-play") => Plan::Break {
            ice: identifier(&value["ice"])?,
            subs: array(&value["subs"], identifier)?,
        },
        "gripBreak" if runner && (decision(key) || shortcut(key, "respond/")) => Plan::GripBreak {
            ice: match value.get("ice") {
                Some(ice) => Some(identifier(ice)?),
                None => None,
            },
            cards: array(&value["cards"], identifier)?,
            subs: array(&value["subs"], identifier)?,
        },
        _ => return None,
    })
}

fn split(wire: &str) -> (&str, &str) {
    wire.split_once('/')
        .filter(|(prefix, _)| PREFIXES.iter().any(|(name, ..)| prefix == name))
        .unwrap_or(("", wire))
}

/// Decode one envelope in protocol error order. Socket fields outside the
/// plan vocabulary are metadata. Separate plan objects must contain only
/// the selection, including on the FFI and puzzle-authoring paths.
fn decode<'a>(
    runner: bool,
    prefix: &str,
    key: &'a str,
    fields: &'a Fields,
    metadata: bool,
) -> Result<Move<'a>, Invalid> {
    let mut plan = Plan::Single;
    if let Some(ids) = fields.get("trashInstalled") {
        if (runner && (!prefix.is_empty() || !decision(key)))
            || (prefix.is_empty() && matches!(key, "undo" | "free-play"))
        {
            return Err(Invalid::Installed);
        }
        plan = Plan::Install(array(ids, Value::as_str).ok_or(Invalid::Installed)?);
    }
    for &(token, field, error) in PREFIXES {
        let field = if token == "host" && fields.contains_key("rigHost") {
            if fields.contains_key(field) {
                return Err(error);
            }
            "rigHost"
        } else {
            field
        };
        match (prefix == token, fields.get(field)) {
            (false, None) => (),
            (true, Some(value)) if matches!(plan, Plan::Single) => {
                plan = qualified(field, value, runner, key).ok_or(error)?;
            }
            _ => return Err(error),
        }
    }
    if !metadata && fields.len() != usize::from(!matches!(plan, Plan::Single)) {
        return Err(Invalid::Request);
    }
    Ok(Move { key, plan })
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
    let (prefix, key) = split(wire);
    match decode(runner, prefix, key, &fields, false) {
        Ok(m) => (wire.len() - m.key.len()) as i32,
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

/// Socket frames can include credentials and other metadata. Read only
/// the recognized plan fields, leaving the frame and its raw hash intact.
pub fn selection(runner: bool, frame: &Value) -> Result<Move<'_>, Invalid> {
    let wire = frame["key"].as_str().filter(|s| s.encode_utf16().count() <= 256
        && !s.chars().any(|c| c.is_control() || matches!(c, '\u{061C}'|'\u{200E}'|'\u{200F}'|'\u{202A}'..='\u{202E}'|'\u{2066}'..='\u{2069}')))
        .ok_or(Invalid::Request)?;
    if frame.get("trashIce").is_some() {
        return Err(Invalid::OldInstall);
    }
    let (prefix, key) = split(wire);
    let mv = decode(
        runner,
        prefix,
        key,
        frame.as_object().ok_or(Invalid::Request)?,
        true,
    )?;
    // Controls bypass normal menu authentication. A qualified command
    // must never shed its plan and fall through to a preference or concede.
    if matches!(mv.plan, Plan::Install(_)) && !(decision(key) || shortcut(key, "next/")) {
        return Err(Invalid::Installed);
    }
    if matches!(mv.plan, Plan::Break { .. }) && !decision(key) {
        return Err(Invalid::Break);
    }
    Ok(mv)
}

/// Puzzle plans store the key separately. Reuse the same decoder and
/// strict one-field policy without constructing a synthetic socket frame.
pub fn detached<'a>(runner: bool, key: &'a str, fields: &'a Fields) -> Option<Plan<'a>> {
    if fields.len() != 1 || !decision(key) {
        return None;
    }
    let field = fields.keys().next()?;
    let prefix = match field.as_str() {
        "trashInstalled" => "",
        "rigHost" => "host",
        _ => PREFIXES.iter().find(|(_, name, _)| name == field)?.0,
    };
    if key.len() + prefix.len() + usize::from(!prefix.is_empty()) > 256 {
        return None;
    }
    Some(decode(runner, prefix, key, fields, false).ok()?.plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_signed_selection_keeps_its_qualifier_and_only_the_advertised_arguments() {
        let named = format!("12.{}/new", "X".repeat(43));
        let frame = json!({
            "key": format!("grip-break/{named}"), "op": "move", "revision": 4,
            "gripBreak": { "ice": "ice_1", "subs": ["third", "first"], "cards": ["first", "second"], "price": 0 },
            "credentials": {"side": "corp"}
        });
        assert_eq!(
            selection(true, &frame),
            Ok(Move {
                key: &named,
                plan: Plan::GripBreak {
                    ice: Some("ice_1"),
                    subs: vec!["third", "first"],
                    cards: vec!["first", "second"],
                }
            })
        );
        assert_eq!(selection(false, &frame), Err(Invalid::Selection));
        let detached_frame = json!({"rigHost":"host-1"});
        assert_eq!(
            detached(true, &named, detached_frame.as_object().unwrap()),
            Some(Plan::RigHost("host-1"))
        );
    }

    #[test]
    fn conflicting_socket_fields_fail_in_protocol_order_before_the_board_is_consulted() {
        let mut wire = json!({
            "key": "fund/4.5", "fundingPlan": [{"source":"pool","amount":1.0}],
            "orderKeys":["4.5"], "archives":null
        });
        assert_eq!(selection(true, &wire), Err(Invalid::Selection));
        wire["reverseGroups"] = true.into();
        assert_eq!(selection(true, &wire), Err(Invalid::Unavailable));
        wire["trashInstalled"] = json!([]);
        assert_eq!(selection(true, &wire), Err(Invalid::Installed));
        for key in ["concede", "hold", "prepare/3.1"] {
            let frame =
                json!({"key":format!("break/{key}"), "breakPlan":{"ice":"x","subs":["row"]}});
            assert_eq!(selection(true, &frame), Err(Invalid::Break));
        }
        let frame = json!({"key":"host/2.5", "rigHost":"a","iceHost":"b"});
        assert_eq!(selection(true, &frame), Err(Invalid::Host));
    }

    #[test]
    fn shortcuts_are_bound_to_their_seat_and_target_kind() {
        let mac = "-a_".repeat(14) + "0";
        let host = br#"{"rigHost":"rig-1"}"#;
        let pump = br#"{"gripBreak":{"subs":["row"],"cards":["copy"]}}"#;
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
