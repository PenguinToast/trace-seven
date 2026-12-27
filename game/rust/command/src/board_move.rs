//! Server move envelopes, before authenticating a choice against its live offer.
//! A selection and its reserved prefix must agree. Otherwise a peer with an
//! older vocabulary could silently execute the ordinary, unqualified move.
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

type Fields = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    Request,
    Installed,
    Unavailable,
    Selection,
    Install,
    Keep,
    Approach,
    Run,
    Host,
    Discard,
    Break,
    OldInstall,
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

// The browser binds and prefixes the same fields. A bare install selection
// predates qualifiers. Two mutually exclusive host targets share one.
static QUALIFIERS: LazyLock<BTreeMap<&str, &str>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/moveQualifiers.json"))
        .expect("move qualifiers")
});

// Error precedence applies only when decoding a malformed command.
const FIELDS: &[(&str, Invalid)] = &[
    ("reverseGroups", Invalid::Unavailable),
    ("archives", Invalid::Selection),
    ("reviewPrograms", Invalid::Install),
    ("fundingPlan", Invalid::Request),
    ("keepTurnPass", Invalid::Keep),
    ("passOnApproach", Invalid::Approach),
    ("runServer", Invalid::Run),
    ("iceHost", Invalid::Host),
    ("pickKeys", Invalid::Selection),
    ("orderKeys", Invalid::Selection),
    ("discards", Invalid::Discard),
    ("breakPlan", Invalid::Break),
    ("gripBreak", Invalid::Selection),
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
        .filter(|(prefix, _)| !prefix.is_empty() && QUALIFIERS.values().any(|name| prefix == name))
        .unwrap_or(("", wire))
}

/// Decode one envelope in protocol error order. Socket fields outside the
/// plan vocabulary are metadata. Separate plan objects must contain only
/// the selection when authoring a puzzle.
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
    for &(field, error) in FIELDS {
        let field = if field == "iceHost" && fields.contains_key("rigHost") {
            if fields.contains_key(field) {
                return Err(error);
            }
            "rigHost"
        } else {
            field
        };
        match (prefix == QUALIFIERS[field], fields.get(field)) {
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
    let prefix = QUALIFIERS.get(field.as_str())?;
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
    fn live_and_detached_selections_preserve_the_same_signed_offer() {
        let key = format!("12.{}", "x".repeat(43));
        let cases = [
            ("reverseGroups", "reverse-groups/", json!(true)),
            (
                "archives",
                "archives/",
                json!({"quote":"q".repeat(43),"picks":[{"key":key}]}),
            ),
            ("reviewPrograms", "review-programs/", json!("program")),
            (
                "fundingPlan",
                "fund/",
                json!([{"source":"pool","amount":2}]),
            ),
            ("keepTurnPass", "keep-turn/", json!(true)),
            ("passOnApproach", "approach/", json!(true)),
            ("runServer", "run/", json!("hq")),
            ("iceHost", "host/", json!("ice")),
            ("rigHost", "host/", json!("program")),
            ("pickKeys", "pick/", json!([key])),
            ("orderKeys", "order/", json!([key])),
            ("discards", "discard/", json!(["grip"])),
            ("breakPlan", "break/", json!({"ice":"ice","subs":["row"]})),
            (
                "gripBreak",
                "grip-break/",
                json!({"ice":"ice","subs":["row"],"cards":["grip"]}),
            ),
            ("trashInstalled", "", json!([])),
        ];
        assert_eq!(cases.len(), QUALIFIERS.len());
        for (field, prefix, value) in cases {
            let mut plan = Map::from_iter([(field.to_owned(), value)]);
            let mut socket = Value::Object(plan.clone());
            socket["key"] = format!("{prefix}{key}").into();
            let live = selection(true, &socket).unwrap();
            assert_eq!(live.key, key);
            assert_ne!(live.plan, Plan::Single);
            assert_eq!(detached(true, &key, &plan), Some(live.plan));
            plan.insert("unrecognized".into(), true.into());
            assert!(detached(true, &key, &plan).is_none());
            if !prefix.is_empty() {
                socket["key"] = key.clone().into();
                assert!(selection(true, &socket).is_err(), "{field}");
            }
        }
    }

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
        let host = |key: &str| json!({"key":key,"rigHost":"rig-1"});
        let pump = json!({"key": format!("grip-break/respond/32.{mac}"),
            "gripBreak":{"subs":["row"],"cards":["copy"]}});
        let next = format!("host/next/32.{mac}");
        let response = selection(true, &pump).unwrap();
        assert_eq!(response.key, format!("respond/32.{mac}"));
        assert_eq!(
            response.plan,
            Plan::GripBreak {
                ice: None,
                subs: vec!["row"],
                cards: vec!["copy"],
            }
        );
        assert_eq!(selection(false, &host(&next)), Err(Invalid::Host));
        for key in [
            "host/next/32.1",
            &format!("{next}/named"),
            &format!("host/respond/32.{mac}"),
        ] {
            assert_eq!(selection(true, &host(key)), Err(Invalid::Host));
        }
        for key in [&next[..], "host/32.1", &format!("host/32.{mac}/named")] {
            let frame = host(key);
            assert_eq!(
                selection(true, &frame),
                Ok(Move {
                    key: key.strip_prefix("host/").unwrap(),
                    plan: Plan::RigHost("rig-1"),
                })
            );
        }
    }

    #[test]
    fn archives_requires_an_ordered_quote_and_unique_copies() {
        let mut plan = json!({"key":"archives/1.3","archives": {
            "quote":"A".repeat(43),
            "picks":[{"key":"1.3"},{"key":"1.2","source":"host"}]
        }});
        assert_eq!(
            selection(true, &plan),
            Ok(Move {
                key: "1.3",
                plan: Plan::Archives(Archives {
                    quote: &"A".repeat(43),
                    picks: vec![
                        Pick {
                            key: "1.3",
                            source: None
                        },
                        Pick {
                            key: "1.2",
                            source: Some("host")
                        }
                    ],
                })
            })
        );
        for invalid in [
            json!([{"key":"1.2"},{"key":"1.3"}]),
            json!([{"key":"1.3"},{"key":"1.3","source":"host"}]),
            json!([{"key":"1.3","source":null}]),
            json!([{"key":"1.3","extra":"ignored?"}]),
        ] {
            plan["archives"]["picks"] = invalid;
            assert_eq!(selection(true, &plan), Err(Invalid::Selection));
        }
    }

    #[test]
    fn missing_and_conflicting_selections_never_reduce_to_an_ordinary_move() {
        assert_eq!(
            selection(true, &json!({"key":"pick/2.5"})),
            Err(Invalid::Selection)
        );
        assert_eq!(
            selection(true, &json!({"key":"2.5","pickKeys":["2.5"]})),
            Err(Invalid::Selection)
        );
        assert_eq!(
            selection(true, &json!({"key":"host/2.5","iceHost":"a","rigHost":"b"})),
            Err(Invalid::Host)
        );
        assert_eq!(
            selection(
                false,
                &json!({"key":"fund/2.5","fundingPlan":[{"source":"a","amount":1}],"discards":[]})
            ),
            Err(Invalid::Discard)
        );
        assert_eq!(
            selection(
                false,
                &json!({"key":"fund/2.5","fundingPlan":[{"source":"a","amount":9007199254740992_i64}]})
            ),
            Err(Invalid::Request)
        );
    }
}
