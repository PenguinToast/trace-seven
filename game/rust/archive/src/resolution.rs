//! Borrowed schema-2 decision stack. The engine supplies the game object,
//! derived progress fields and card-specific interruption checks on resume.
//! These records contain private choices and are never a viewer projection.
use crate::{Error, Node};
use std::collections::{HashMap, HashSet};
mod owners;

type Result<T> = std::result::Result<T, Error>;
use Error::Invalid;

#[cfg_attr(test, derive(Clone))]
pub struct Resolution<'a> {
    pub choice: Choice<'a>,
    pub selection: Facts<'a>,
    /// Outermost transaction first, with the current decision as the leaf.
    pub active: Vec<Activity<'a>>,
    requested_by: Option<owners::Call<'a>>,
    anchors: HashMap<i64, &'a Node>,
}

#[cfg_attr(test, derive(Clone))]
pub struct Choice<'a> {
    pub choose: &'a str,
    pub card: Option<&'a str>,
    pub mechanic: Option<&'a str>,
    pub contest: Option<&'a str>,
    pub route: Option<&'a str>,
    pub ordinal: Option<i64>,
    pub card_type: Option<&'a str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Owner<'a> {
    Card(&'a str),
    Mechanic(&'a str),
}
#[cfg_attr(test, derive(Clone))]
pub struct Activity<'a> {
    call: owners::Call<'a>,
    caller: Option<owners::Call<'a>>,
    pub owner: Owner<'a>,
    pub progress: Facts<'a>,
    pub control: Option<Control<'a>>,
}
#[cfg_attr(test, derive(Clone))]
pub struct Control<'a> {
    pub side: Option<&'a str>,
    pub source: Option<Source<'a>>,
    pub subroutine: Option<Subroutine<'a>>,
}
#[cfg_attr(test, derive(Clone))]
pub enum Source<'a> {
    Named(&'a str),
    Card {
        piece: &'a str,
        attribution: &'a Node,
    },
}
#[cfg_attr(test, derive(Clone))]
pub struct Subroutine<'a> {
    pub row: Option<&'a Node>,
    pub boosts: Option<&'a Node>,
    pub outer_added: bool,
    pub blocks_spend: bool,
}

// The save format uses stable role names only at the boundary of a record.
const ROLES: [(&str, &str); 5] = [
    ("p", "subject"),
    ("q", "chosenCard"),
    ("t", "affected"),
    ("n", "quantity"),
    ("r", "currentRun"),
];

#[cfg_attr(test, derive(Clone))]
pub struct Facts<'a>(Option<&'a Node>);
impl<'a> Facts<'a> {
    /// Read the local name (e.g. p). The result is still a compact value.
    pub fn get(&self, name: &str) -> Option<&'a Node> {
        let row = self.0?;
        row.get(name).or_else(|| {
            ROLES
                .iter()
                .find(|(local, _)| *local == name)
                .and_then(|(_, role)| row.get(role))
        })
    }
    pub fn record(&self) -> Option<&'a Node> {
        self.0
    }
}

fn check(ok: bool) -> Result<()> {
    ok.then_some(()).ok_or(Invalid)
}
fn keys(node: &Node, allowed: &[&str]) -> Result<()> {
    check(
        node.as_object()
            .ok_or(Invalid)?
            .iter()
            .all(|(k, _)| allowed.contains(&k.as_ref())),
    )
}
fn optional<'a>(node: &'a Node, field: &str) -> Result<Option<&'a str>> {
    node.get(field)
        .map(|n| n.as_str().ok_or(Invalid))
        .transpose()
}
fn text<'a>(node: &'a Node, field: &str) -> Result<&'a str> {
    optional(node, field)?.ok_or(Invalid)
}
impl<'a> Choice<'a> {
    fn read(n: &'a Node) -> Result<Self> {
        keys(
            n,
            &[
                "choose", "card", "mechanic", "contest", "route", "ordinal", "cardType",
            ],
        )?;
        let field = |key| {
            let value = optional(n, key)?;
            check(value.is_none_or(|s| !s.is_empty() && !s.contains('/') && !s.starts_with('@')))?;
            Ok(value)
        };
        let choice = Self {
            choose: field("choose")?.ok_or(Invalid)?,
            card: field("card")?,
            mechanic: field("mechanic")?,
            contest: field("contest")?,
            route: field("route")?,
            card_type: field("cardType")?,
            ordinal: n
                .get("ordinal")
                .map(|v| v.as_i64().filter(|&v| v > 0).ok_or(Invalid))
                .transpose()?,
        };
        check(choice.card.is_none() || choice.mechanic.is_none())?;
        check(matches!(choice.contest, None | Some("psi" | "trace")))?;
        Ok(choice)
    }
}

#[derive(Default)]
struct Links<'a> {
    anchors: HashMap<i64, &'a Node>,
    visiting: HashSet<i64>,
    done: HashSet<i64>,
}

impl<'a> Links<'a> {
    // Both trees are indexed before reading. Forward references are legal.
    fn index(&mut self, n: &'a Node) -> Result<()> {
        if let Some(obj) = n.as_object() {
            for (k, v) in obj {
                if k.as_ref() == "$id" {
                    let id = v.as_i64().filter(|&id| id > 0).ok_or(Invalid)?;
                    check(self.anchors.insert(id, n).is_none())?;
                }
                self.index(v)?;
            }
        } else if let Some(items) = n.as_array() {
            for v in items {
                self.index(v)?;
            }
        }
        Ok(())
    }
    fn resolve(&self, n: &'a Node) -> Result<&'a Node> {
        if let Some(link) = n.get("$ref") {
            keys(n, &["$ref"])?;
            return self
                .anchors
                .get(&link.as_i64().ok_or(Invalid)?)
                .copied()
                .ok_or(Invalid);
        }
        Ok(n)
    }

    // Domain links may point into the game. Shared progress itself must
    // form a DAG. Visit a shared owner once, irrespective of fan-out.
    fn validate(&mut self, n: &'a Node, pieces: &Node) -> Result<()> {
        let n = self.resolve(n)?;
        let anchor = n.get("$id").and_then(Node::as_i64);
        if let Some(id) = anchor {
            if self.done.contains(&id) {
                return Ok(());
            }
            check(self.visiting.len() < 128 && self.visiting.insert(id))?;
        }
        if let Some(items) = n.as_array() {
            for v in items {
                self.validate(v, pieces)?;
            }
        } else if let Some(fields) = n.as_object() {
            let tag = fields
                .iter()
                .find(|(k, _)| k.starts_with('$') && k.as_ref() != "$id");
            if let Some((k, v)) = tag {
                let tag = k.as_ref();
                let shared = matches!(
                    tag,
                    "$array"
                        | "$set"
                        | "$map"
                        | "$arrow"
                        | "$order"
                        | "$site"
                        | "$cascade"
                        | "$installation"
                );
                check(fields.iter().all(|(key, _)| {
                    key == k
                        || shared && key.as_ref() == "$id"
                        || tag == "$source" && key.as_ref() == "action"
                        || tag == "$cascade" && key.as_ref() == "rows"
                }))?;
                match tag {
                    "$undefined" => check(v.as_bool() == Some(true))?,
                    "$number" => check(matches!(v.as_str(), Some("Infinity" | "-Infinity")))?,
                    "$piece" | "$source" | "$installation" => {
                        check(pieces.get(v.as_str().ok_or(Invalid)?).is_some())?
                    }
                    "$array" | "$set" | "$map" => {
                        for item in v.as_array().ok_or(Invalid)? {
                            if tag == "$map" {
                                check(matches!(item.as_array(), Some([_, _])))?;
                            }
                            self.validate(item, pieces)?;
                        }
                    }
                    "$order" => self.validate(v, pieces)?,
                    "$cascade" => self.validate(n.get("rows").ok_or(Invalid)?, pieces)?,
                    "$print" | "$server" | "$cascadeRow" => check(v.as_str().is_some())?,
                    "$game" | "$run" | "$boosts" | "$heist" | "$systems" => {
                        check(v.as_i64() == Some(1))?
                    }
                    "$iceRow" | "$cascadeView" => check(v.as_i64().is_some_and(|i| i >= 0))?,
                    "$ordered" | "$subroutine" | "$arrow" | "$site" => (),
                    _ => return Err(Invalid),
                }
            } else {
                for (k, v) in fields {
                    check(
                        !k.ends_with("Message")
                            && !matches!(
                                k.as_ref(),
                                "__proto__"
                                    | "constructor"
                                    | "menu"
                                    | "prompt"
                                    | "question"
                                    | "options"
                                    | "choices"
                                    | "label"
                                    | "handler"
                                    | "continuation"
                                    | "pickGroup"
                                    | "pickHint"
                                    | "declineLabel"
                                    | "effectChoices"
                                    | "splitEffects"
                                    | "splitGroupA"
                                    | "reverseGroups"
                                    | "publicPurpose"
                                    | "caption"
                                    | "handlerId"
                                    | "stage"
                                    | "callback"
                                    | "programCounter"
                                    | "menuIndex"
                                    | "optionIndex"
                                    | "choiceIndex"
                                    | "selectedIndex"
                                    | "consequences"
                                    | "waiting"
                                    | "cleanup"
                                    | "functionName"
                            ),
                    )?;
                    self.validate(v, pieces)?;
                }
            }
        }
        if let Some(id) = anchor {
            self.visiting.remove(&id);
            self.done.insert(id);
        }
        Ok(())
    }
    fn facts(&self, row: Option<&'a Node>) -> Result<Facts<'a>> {
        let Some(row) = row else {
            return Ok(Facts(None));
        };
        let n = self.resolve(row)?;
        check(
            n.as_object()
                .ok_or(Invalid)?
                .iter()
                .all(|(k, _)| !k.starts_with('$') || k.as_ref() == "$id"),
        )?;
        for (local, role) in ROLES {
            check(n.get(local).is_none() || n.get(role).is_none())?;
        }
        Ok(Facts(Some(n)))
    }
    fn control(&self, n: &'a Node) -> Result<Control<'a>> {
        let n = self.resolve(n)?;
        keys(n, &["$id", "side", "source", "subroutine"])?;
        let side = optional(n, "side")?;
        check(matches!(side, None | Some("corp" | "runner")))?;
        let source = n
            .get("source")
            .map(|s| self.source(self.resolve(s)?))
            .transpose()?;
        let subroutine = n
            .get("subroutine")
            .map(|s| {
                let s = self.resolve(s)?;
                keys(s, &["$id", "row", "boosts", "outerAdded", "blocksSpend"])?;
                let flag = |k| match s.get(k) {
                    None => Ok(false),
                    Some(n) if n.as_bool() == Some(true) => Ok(true),
                    _ => Err(Invalid),
                };
                Ok(Subroutine {
                    row: s.get("row"),
                    boosts: s.get("boosts"),
                    outer_added: flag("outerAdded")?,
                    blocks_spend: flag("blocksSpend")?,
                })
            })
            .transpose()?;
        Ok(Control {
            side,
            source,
            subroutine,
        })
    }
    fn source(&self, s: &'a Node) -> Result<Source<'a>> {
        if let Some(name) = s.as_str() {
            check(matches!(
                name,
                "credit" | "remove-tag" | "advance" | "trash-resource" | "run" | "backup"
            ))?;
            return Ok(Source::Named(name));
        }
        let installed = s.get("$source").is_some();
        let piece = if installed {
            keys(s, &["$source", "action"])?;
            text(s, "$source")?
        } else {
            keys(s, &["$id", "card", "audience", "slot", "action", "cost"])?;
            optional(s, "slot")?;
            check(matches!(
                optional(s, "audience")?,
                None | Some("corp" | "runner" | "omni")
            ))?;
            check(matches!(
                optional(s, "cost")?,
                None | Some("access" | "install" | "score" | "rez" | "expend" | "play" | "bank")
            ))?;
            text(s.get("card").ok_or(Invalid)?, "$piece")?
        };
        if let Some(a) = s.get("action") {
            let a = self.resolve(a)?;
            if installed {
                keys(a, &["kind", "key"])?;
            } else {
                keys(a, &["$id", "kind", "key", "uid", "id"])?;
                text(a, "uid")?;
                text(a, "id")?;
            }
            text(a, "key")?;
            let kind = text(a, "kind")?;
            check(matches!(kind, "ability" | "subroutine") || !installed && kind == "play")?;
        }
        Ok(Source::Card {
            piece,
            attribution: s,
        })
    }
}

impl<'a> Resolution<'a> {
    pub fn load(image: &'a Node) -> Result<Self> {
        check(image.get("schema").and_then(Node::as_i64) == Some(2))?;
        let root = image.get("root").ok_or(Invalid)?;
        let pieces = image.get("pieces").ok_or(Invalid)?;
        check(root.as_object().is_some() && pieces.as_object().is_some())?;
        let n = image.get("resolution").ok_or(Invalid)?;
        keys(n, &["choice", "selection", "active"])?;
        let choice = Choice::read(n.get("choice").ok_or(Invalid)?)?;
        let mut links = Links::default();
        links.index(root)?;
        links.index(n)?;
        links.validate(n, pieces)?;
        let selection = links.facts(n.get("selection"))?;
        let mut active = Vec::new();
        let mut caller = None;
        if let Some(rows) = n.get("active") {
            let rows = rows.as_array().ok_or(Invalid)?;
            check(!rows.is_empty())?;
            for row in rows {
                keys(row, &["card", "mechanic", "progress", "control"])?;
                let owner = match (optional(row, "card")?, optional(row, "mechanic")?) {
                    (Some(name), None) if !name.is_empty() => Owner::Card(name),
                    (None, Some(name)) if !name.is_empty() && name != "phase-analysis" => {
                        Owner::Mechanic(name)
                    }
                    _ => return Err(Invalid),
                };
                let progress = links.facts(row.get("progress"))?;
                let control = row.get("control").map(|v| links.control(v)).transpose()?;
                let call = owners::Call::bind(row, control.as_ref());
                active.push(Activity {
                    call,
                    caller,
                    owner,
                    progress,
                    control,
                });
                caller = Some(call);
            }
        }
        Ok(Self {
            choice,
            selection,
            active,
            requested_by: caller,
            anchors: links.anchors,
        })
    }

    /// Look up an encoded field's shared owner, preserving pointer identity.
    pub fn resolve(&self, n: &'a Node) -> Result<&'a Node> {
        match n.get("$ref") {
            None => Ok(n),
            Some(id) => self
                .anchors
                .get(&id.as_i64().ok_or(Invalid)?)
                .copied()
                .ok_or(Invalid),
        }
    }
}
