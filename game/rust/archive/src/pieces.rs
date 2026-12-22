//! Resolve physical copies without cloning the engine image. Historical
//! snapshots may retain a live copy's counter bag, installation, or both.
//! Slots always follow the saved object's order, independent of the index.
//! The live catalog still checks that a print exists and is executable.
use crate::{Error, Node};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Corp,
    Runner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Facedown,
    Faceup,
    Rezzed,
}

pub struct Piece<'a> {
    pub key: &'a str,
    pub uid: &'a str,
    pub id: &'a str,
    pub owner: Side,
    pub zone: &'a str,
    pub server: Option<&'a str>,
    pub installed: i64,
    pub orientation: Orientation,
    pub play_entry: Option<&'a Node>,
    pub play_action: Option<&'a Node>,
    raw: &'a Node,
    host: Option<usize>,
    installation: usize,
    counters: usize,
}

pub struct Pieces<'a> {
    slots: HashMap<&'a str, usize>,
    ordered: Vec<Piece<'a>>,
    // Only old installations need a replacement bag. Keep the original
    // in the archive so its checksum and historical views never change.
    upgraded: HashMap<usize, Node>,
}

fn text<'a>(row: &'a Node, key: &str) -> Result<&'a str, Error> {
    row.get(key).and_then(Node::as_str).ok_or(Error::Invalid)
}

fn optional<'a>(row: &'a Node, key: &str) -> Result<Option<&'a str>, Error> {
    row.get(key)
        .map(|v| v.as_str().ok_or(Error::Invalid))
        .transpose()
}

fn safe_key(key: &str) -> bool {
    !matches!(key, "__proto__" | "constructor") && !key.starts_with('$')
}

// A field from a newer writer may be skipped only if it cannot hide an
// ownership anchor referenced from a field understood by this reader.
fn has_anchor(value: &Node) -> bool {
    if let Some(fields) = value.as_object() {
        fields
            .iter()
            .any(|(key, child)| key.as_ref() == "$id" || has_anchor(child))
    } else {
        value
            .as_array()
            .is_some_and(|items| items.iter().any(has_anchor))
    }
}

fn action(value: &Node) -> bool {
    value.as_object().is_some_and(|fields| fields.len() == 4)
        && matches!(text(value, "kind"), Ok("play" | "ability" | "subroutine"))
        && ["key", "id", "uid"]
            .iter()
            .all(|key| text(value, key).is_ok())
}

fn event(value: &Node, nested: bool) -> bool {
    let Some(fields) = value.as_object() else {
        return false;
    };
    ["corp", "runner", "omni", "spectator"].iter().all(|key| {
        value
            .get(key)
            .and_then(Node::as_i64)
            .is_some_and(|n| n >= 0)
    }) && fields.iter().all(|(key, child)| match key.as_ref() {
        "corp" | "runner" | "omni" | "spectator" => true,
        "events" if !nested => event(child, true),
        "action" if !nested => action(child),
        _ => false,
    })
}

fn validate_fields(value: &Node) -> Result<(), Error> {
    for (key, field) in value.as_object().ok_or(Error::Invalid)? {
        let valid = match key.as_ref() {
            "owner" | "zone" | "id" | "uid" | "server" | "host" | "rezzed" | "faceup"
            | "installed" | "marks" | "counters" => true,
            "playEntry" => event(field, false),
            "playAction" => action(field),
            extra => safe_key(extra) && !has_anchor(field),
        };
        if !valid {
            return Err(Error::Invalid);
        }
    }
    Ok(())
}

// upgradeInstallationMarks preserves an explicitly saved zero and deletes
// the superseded name. All aliases of this installation see the same object.
fn upgrade(marks: &Node) -> Option<Node> {
    let mut changed = None;
    for (from, to) in [
        ("jeevesTurn", "actionRefundTurn"),
        ("declinePatch", "declinedTrashDiscount"),
    ] {
        if let Some(value) = marks.get(from) {
            let fields = changed.get_or_insert_with(|| marks.as_object().unwrap().to_vec());
            fields.retain(|(name, _)| name.as_ref() != from);
            if marks.get(to).is_none() {
                fields.push((to.into(), value.clone()));
            }
        }
    }
    changed.map(Node::object)
}

impl<'a> Pieces<'a> {
    pub fn load(image: &'a Node) -> Result<Self, Error> {
        if image.get("schema").and_then(Node::as_i64) != Some(2) {
            return Err(Error::Unsupported);
        }
        let rows = image
            .get("pieces")
            .and_then(Node::as_object)
            .ok_or(Error::Invalid)?;
        if rows.len() > i32::MAX as usize {
            return Err(Error::Unsupported);
        }
        let slots: HashMap<&str, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, (key, _))| (key.as_ref(), i))
            .collect();
        let lookup = |key: &str| slots.get(key).copied().ok_or(Error::Invalid);
        let mut ordered = Vec::with_capacity(rows.len());
        let mut upgraded = HashMap::new();
        for (i, (key, row)) in rows.iter().enumerate() {
            validate_fields(row)?;
            let uid = optional(row, "uid")?;
            if key.is_empty()
                || match uid {
                    Some(id) => !key
                        .strip_prefix(id)
                        .is_some_and(|rest| rest.starts_with('@')),
                    None => key.contains('@'),
                }
            {
                return Err(Error::Invalid);
            }
            let id = text(row, "id")?;
            if id.is_empty() {
                return Err(Error::Invalid);
            }
            let owner = match text(row, "owner")? {
                "corp" => Side::Corp,
                "runner" => Side::Runner,
                _ => return Err(Error::Invalid),
            };
            let flag = |key| row.get(key).and_then(Node::as_bool).ok_or(Error::Invalid);
            let orientation = match (flag("rezzed")?, flag("faceup")?) {
                (true, _) => Orientation::Rezzed,
                (_, true) => Orientation::Faceup,
                _ => Orientation::Facedown,
            };
            let bag = |field: &str| -> Result<usize, Error> {
                let saved = row.get(field).ok_or(Error::Invalid)?;
                if let Some(alias) = saved.as_str() {
                    let slot = lookup(alias)?;
                    // The owner must supply the bag itself, never another
                    // alias, even if that chain would eventually terminate.
                    rows[slot]
                        .1
                        .get(field)
                        .and_then(Node::as_object)
                        .ok_or(Error::Invalid)?;
                    return Ok(slot);
                }
                for (name, n) in saved.as_object().ok_or(Error::Invalid)? {
                    if !safe_key(name) || n.as_i64().is_none() {
                        return Err(Error::Invalid);
                    }
                }
                Ok(i)
            };
            let installation = bag("marks")?;
            if installation == i
                && let Some(bag) = upgrade(row.get("marks").unwrap())
            {
                upgraded.insert(i, bag);
            }
            ordered.push(Piece {
                key,
                uid: uid.unwrap_or(key),
                id,
                owner,
                orientation,
                zone: text(row, "zone")?,
                server: optional(row, "server")?,
                installed: row
                    .get("installed")
                    .and_then(Node::as_i64)
                    .ok_or(Error::Invalid)?,
                play_entry: row.get("playEntry"),
                play_action: row.get("playAction"),
                raw: row,
                host: optional(row, "host")?.map(lookup).transpose()?,
                installation,
                counters: bag("counters")?,
            });
        }
        Ok(Self {
            slots,
            ordered,
            upgraded,
        })
    }

    pub fn get(&self, id: &str) -> Option<&'a Node> {
        self.piece(id).map(|p| p.raw)
    }
    pub fn piece(&self, id: &str) -> Option<&Piece<'a>> {
        self.slots.get(id).map(|&slot| &self.ordered[slot])
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Piece<'a>> {
        self.ordered.iter()
    }
    pub fn len(&self) -> usize {
        self.ordered.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ordered.is_empty()
    }
    pub fn host(&self, piece: &Piece<'a>) -> Option<&Piece<'a>> {
        self.ordered.get(piece.host?)
    }
    pub fn marks(&self, piece: &Piece<'a>) -> Option<&Node> {
        self.upgraded
            .get(&piece.installation)
            .or_else(|| self.ordered.get(piece.installation)?.raw.get("marks"))
    }
    pub fn counters(&self, piece: &Piece<'a>) -> Option<&'a Node> {
        self.ordered.get(piece.counters)?.raw.get("counters")
    }

    /// Zero-based [host or -1, installation owner, counter owner] per slot.
    pub fn bindings(&self) -> Vec<[i32; 3]> {
        self.iter()
            .map(|p| {
                [
                    p.host.map_or(-1, |i| i as i32),
                    p.installation as i32,
                    p.counters as i32,
                ]
            })
            .collect()
    }
}
