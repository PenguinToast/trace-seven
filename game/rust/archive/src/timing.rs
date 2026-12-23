//! Private timing state in a schema-2 position. Borrow handles and captions
//! from the image. Only comparison keys need their live JSON representation.
use crate::{Error, Node};
use serde_json::json;
use std::borrow::Cow;
use std::collections::HashMap;

type Result<T> = std::result::Result<T, Error>;

// Upper bound of the retained TypeScript image format, independent of
// the rules used to continue play. Version 12 distinguishes hosted
// conditions from cards in storage.
const LAST_IMAGE_VERSION: i64 = 12;

pub struct Timing<'a> {
    pub version: u8,
    pub flags: HashMap<Cow<'a, str>, i64>,
    pub current_action: Option<Action<'a>>,
    pub prepared: Option<Selection<'a>>,
    pub response_request: Option<Selection<'a>>,
    pub response_pass: Option<Pass>,
}

pub struct Selection<'a> {
    pub side: &'a str,
    pub window: Option<&'a str>,
    pub when: Option<&'a str>,
    pub quote: Option<&'a str>,
    pub ice: Option<&'a str>,
    pub follow_up: bool,
    pub choice: Option<String>,
}

pub struct Pass {
    pub key: String,
    pub context: Option<String>,
    pub generation: Option<i64>,
}

pub struct Action<'a> {
    pub kind: Cow<'a, str>,
    /// Piece table keys preserve distinct snapshots with the same UID.
    pub target: Option<&'a str>,
    pub source: Option<Source<'a>>,
}
pub enum Source<'a> {
    Basic(&'a str),
    Card {
        card: &'a str,
        slot: Option<&'a str>,
        audience: Option<&'a str>,
        cost: Option<&'a str>,
        action: Option<CardAction<'a>>,
    },
}
pub struct CardAction<'a> {
    pub kind: &'a str,
    pub key: &'a str,
    pub id: &'a str,
    pub uid: &'a str,
}

fn field<'a>(n: &'a Node, key: &str) -> Result<&'a Node> {
    n.get(key).ok_or(Error::Invalid)
}
fn text(n: &Node) -> Result<&str> {
    n.as_str().ok_or(Error::Invalid)
}
fn one<'a>(n: &'a Node, values: &[&str]) -> Result<&'a str> {
    let s = text(n)?;
    values.contains(&s).then_some(s).ok_or(Error::Invalid)
}
fn side(n: &Node) -> Result<&str> {
    one(field(n, "side")?, &["corp", "runner"])
}
fn integer(n: &Node) -> Result<i64> {
    n.as_i64()
        .filter(|v| v.unsigned_abs() <= 9_007_199_254_740_991)
        .ok_or(Error::Invalid)
}
fn count(n: &Node) -> Result<i64> {
    let v = integer(n)?;
    (v >= 0).then_some(v).ok_or(Error::Invalid)
}
fn yes(n: &Node, key: &str) -> Result<bool> {
    match n.get(key) {
        None => Ok(false),
        Some(Node::Bool(true)) => Ok(true),
        _ => Err(Error::Invalid),
    }
}
fn list(n: &Node) -> Result<&[Node]> {
    n.as_array().ok_or(Error::Invalid)
}
fn mode(n: &Node) -> Result<serde_json::Value> {
    Ok(match n.get("mode") {
        None => serde_json::Value::Null,
        Some(Node::Text(s)) => json!(s.as_ref()),
        Some(v) => json!(integer(v)?),
    })
}
fn ability(copy: &str, n: &Node) -> Result<String> {
    if copy.is_empty() {
        return Err(Error::Invalid);
    }
    Ok(format!("ability:{}", json!([copy, mode(n)?])))
}
fn piece<'a>(pieces: &'a Node, key: &'a str) -> Result<&'a str> {
    let entry = field(pieces, key)?;
    entry.as_object().ok_or(Error::Invalid)?;
    Ok(entry.get("uid").map(text).transpose()?.unwrap_or(key))
}

fn action<'a>(n: &'a Node, pieces: &'a Node) -> Result<Action<'a>> {
    let kind = one(
        field(n, "kind")?,
        &[
            "credit",
            "draw",
            "remove-tag",
            "advance",
            "trash-resource",
            "run",
            "purge",
            "ability",
            "operation",
            "event",
            "install",
            "expend",
        ],
    )?;
    let target = n.get("target").map(text).transpose()?;
    let target_uid = target.map(|k| piece(pieces, k)).transpose()?;
    let mut original = target_uid;
    let source = match n.get("source") {
        None => None,
        Some(s @ Node::Text(_)) => Some(Source::Basic(one(
            s,
            &[
                "credit",
                "remove-tag",
                "advance",
                "trash-resource",
                "run",
                "backup",
            ],
        )?)),
        Some(s) => {
            s.as_object().ok_or(Error::Invalid)?;
            let card = s
                .get("card")
                .map(text)
                .transpose()?
                .or(target)
                .ok_or(Error::Invalid)?;
            let uid = piece(pieces, card)?;
            let slot = match s.get("slot") {
                None => None,
                Some(Node::Bool(true)) => Some(uid),
                Some(v) => Some(text(v)?),
            };
            original = slot.or(target_uid).or(Some(uid));
            let action = if let Some(a) = s.get("action") {
                Some(CardAction {
                    kind: one(field(a, "kind")?, &["play", "ability", "subroutine"])?,
                    key: text(field(a, "key")?)?,
                    id: text(field(a, "id")?)?,
                    uid: text(field(a, "uid")?)?,
                })
            } else {
                None
            };
            Some(Source::Card {
                card,
                slot,
                action,
                audience: s
                    .get("audience")
                    .map(|v| one(v, &["corp", "runner", "omni"]))
                    .transpose()?,
                cost: s
                    .get("cost")
                    .map(|v| {
                        one(
                            v,
                            &[
                                "access", "install", "score", "rez", "expend", "play", "bank",
                            ],
                        )
                    })
                    .transpose()?,
            })
        }
    };
    let kind = if kind == "ability" {
        let copy = n
            .get("copy")
            .map(text)
            .transpose()?
            .or(original)
            .ok_or(Error::Invalid)?;
        Cow::Owned(ability(copy, n)?)
    } else {
        if n.get("copy").is_some() || n.get("mode").is_some() {
            return Err(Error::Invalid);
        }
        Cow::Borrowed(kind)
    };
    Ok(Action {
        kind,
        target,
        source,
    })
}

// A pass compares unpriced options without a window. A prepared response
// compares the agreed price and the actual timing window, including inward.
fn key(n: &Node, side: &str, window: Option<&str>) -> Result<String> {
    let phase = match window {
        Some("inward") => "movement",
        Some(w) => w,
        None => "response",
    };
    let opt = |key| n.get(key).map(text).transpose();
    Ok(json!([
        side,
        phase,
        window,
        null,
        text(field(n, "kind")?)?,
        opt("card")?,
        opt("id")?,
        opt("target")?,
        opt("server")?,
        opt("dynamic")?,
        mode(n)?
    ])
    .to_string())
}
fn selection(n: &Node, plan: bool) -> Result<Selection<'_>> {
    let side = side(n)?;
    let (window, when, quote) = if plan {
        (
            Some(one(
                field(n, "window")?,
                &[
                    "start-window",
                    "response",
                    "end-window",
                    "initiation",
                    "approach-ice",
                    "encounter-ice",
                    "movement",
                    "inward",
                    "approach-server",
                ],
            )?),
            Some(one(
                field(n, "when")?,
                &["continue", "pass", "rez", "act", "resolve"],
            )?),
            Some(text(field(n, "quote")?)?),
        )
    } else {
        (None, None, None)
    };
    let choice = match n.get("choice") {
        None if !plan => None,
        None => return Err(Error::Invalid),
        Some(c @ Node::Text(_)) if plan => Some(one(c, &["ask", "pass"])?.to_owned()),
        Some(c) => {
            let id = key(c, side, Some(window.unwrap_or("response")))?;
            let credits = c.get("credits").map(integer).transpose()?;
            let clicks = c.get("clicks").map(integer).transpose()?;
            let terms = c
                .get("terms")
                .map(text)
                .transpose()?
                .filter(|s| !s.is_empty());
            Some(
                match terms {
                    Some(t) => json!([id, credits, clicks, t]),
                    None => json!([id, credits, clicks]),
                }
                .to_string(),
            )
        }
    };
    Ok(Selection {
        side,
        window,
        when,
        quote,
        choice,
        ice: n.get("ice").map(text).transpose()?,
        follow_up: yes(n, "followUp")?,
    })
}
fn strings(n: &Node) -> Result<Vec<&str>> {
    list(n)?.iter().map(text).collect()
}
fn context(n: &Node) -> Result<String> {
    let mut active = Vec::new();
    for c in list(field(n, "runner")?)? {
        active.push((
            text(field(c, "card")?)?,
            integer(field(c, "power")?)?,
            field(c, "muted")?.as_bool().ok_or(Error::Invalid)?,
        ));
    }
    Ok(json!([
        count(field(n, "grip")?)?,
        count(field(n, "stack")?)?,
        count(field(n, "tags")?)?,
        count(field(n, "core")?)?,
        integer(field(n, "runnerCredits")?)?,
        integer(field(n, "corpCredits")?)?,
        integer(field(n, "hq")?)?,
        active,
        strings(field(n, "corp")?)?,
        field(n, "drew")?.as_bool().ok_or(Error::Invalid)?,
        field(n, "removedTags")?.as_bool().ok_or(Error::Invalid)?
    ])
    .to_string())
}
fn pass(n: &Node) -> Result<Option<Pass>> {
    if matches!(n, Node::Bool(false)) {
        return Ok(None);
    }
    let turn = count(field(n, "turn")?)?;
    let mut ids = Vec::new();
    for c in list(field(n, "declined")?)? {
        ids.push(key(c, side(c)?, None)?);
    }
    if let Some(v) = n.get("emergencyUses") {
        for amount in list(v)? {
            ids.push(format!("cash/{}", count(amount)?));
        }
    }
    if let Some(v) = n.get("installs") {
        for i in list(v)? {
            ids.push(
                json!([
                    text(field(i, "source")?)?,
                    strings(field(i, "targets")?)?,
                    field(i, "costWaived")?.as_bool().ok_or(Error::Invalid)?
                ])
                .to_string(),
            );
        }
    }
    // JavaScript sorts keys by UTF-16 code unit, then appends purge.
    ids.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    if yes(n, "purge")? {
        ids.push("purge".to_owned());
    }
    let context = n.get("context").map(context).transpose()?;
    let generation = n.get("generation").map(count).transpose()?;
    if context.is_none() && generation.is_some() {
        return Err(Error::Invalid);
    }
    Ok(Some(Pass {
        key: json!([turn, ids]).to_string(),
        context,
        generation,
    }))
}

impl<'a> Timing<'a> {
    pub fn load(image: &'a Node) -> Result<Self> {
        if field(image, "schema")?.as_i64() != Some(2) {
            return Err(Error::Unsupported);
        }
        let root = field(image, "root")?;
        let pieces = field(image, "pieces")?;
        let version = if let Some(v) = root.get("timingVersion") {
            let v = count(v)?;
            if v > LAST_IMAGE_VERSION {
                return Err(Error::Unsupported);
            }
            v as u8
        } else {
            let mut v = 0;
            for (i, k) in [
                "combinedMovement",
                "openWindowOptions",
                "turnWindowOptions",
                "publicQuestions",
            ]
            .iter()
            .enumerate()
            {
                if yes(root, k)? {
                    v = (i + 1) as u8;
                }
            }
            v
        };
        let plain = field(root, "flags")?.as_object().ok_or(Error::Invalid)?;
        let mut flags = HashMap::with_capacity(plain.len());
        for (k, v) in plain {
            if k.starts_with("action:ability:")
                || k.starts_with('$')
                || matches!(k.as_ref(), "constructor" | "__proto__")
            {
                return Err(Error::Invalid);
            }
            flags.insert(Cow::Borrowed(k.as_ref()), integer(v)?);
        }
        if let Some(uses) = root.get("abilitiesUsed") {
            for u in list(uses)? {
                let key = format!("action:{}", ability(text(field(u, "copy")?)?, u)?);
                let times = count(field(u, "count")?)?;
                if times == 0 || flags.insert(Cow::Owned(key), times).is_some() {
                    return Err(Error::Invalid);
                }
            }
        }
        Ok(Self {
            version,
            flags,
            current_action: root
                .get("currentAction")
                .map(|a| action(a, pieces))
                .transpose()?,
            prepared: root
                .get("prepared")
                .map(|p| selection(p, true))
                .transpose()?,
            response_request: root
                .get("responseRequest")
                .map(|p| selection(p, false))
                .transpose()?,
            response_pass: pass(field(root, "responsePass")?)?,
        })
    }
}
