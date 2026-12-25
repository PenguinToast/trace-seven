//! Validate all visibility alternatives and materialize a single perspective.
use crate::{Error, Node, Viewer, pieces::Side, seat};
use serde_json::Value as Json;

/// Bind selection of a historical alternative to its disclosure rules.
/// Orientation changes how a full recording is displayed, never which
/// visibility bit is used to obtain it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Audience {
    Limited(Viewer),
    Full(Side),
}

impl Audience {
    pub(crate) fn viewer(self) -> Viewer {
        match self {
            Self::Limited(viewer) => viewer,
            Self::Full(Side::Corp) => Viewer::Corp,
            Self::Full(Side::Runner) => Viewer::Runner,
        }
    }

    pub(crate) fn owns(self, side: &str) -> bool {
        match self {
            Self::Limited(Viewer::Corp) => side == "corp",
            Self::Limited(Viewer::Runner) => side == "runner",
            Self::Limited(Viewer::Spectator) => false,
            Self::Full(_) => matches!(side, "corp" | "runner"),
        }
    }

    pub(crate) fn project(self, state: &Node) -> Result<Json, Error> {
        let bit = match self {
            Self::Limited(viewer) => viewer as u8,
            Self::Full(_) => 4,
        };
        seat::sanitize(owned(state, bit)?, self, state)
    }
}

fn mask(node: &Node) -> Result<u8, Error> {
    match node.as_i64() {
        Some(n @ 1..=15) => Ok(n as u8),
        _ => Err(Error::Invalid),
    }
}

fn board(state: &Node, bit: u8) -> Result<(&Node, u8), Error> {
    let facts = state.get("facts").ok_or(Error::Invalid)?;
    let audience = mask(facts.get("audience").ok_or(Error::Invalid)?)?;
    if audience & 3 != 3 || !bit.is_power_of_two() {
        return Err(Error::Invalid);
    }
    if audience & bit == 0 {
        return Err(Error::MissingPerspective);
    }
    let board = facts.get("board").ok_or(Error::Invalid)?;
    if board.as_object().is_none() || board.get("$v").is_some() {
        return Err(Error::Invalid);
    }
    Ok((board, audience))
}

// Always check every alternative's audience. A second alternative may
// overlap an earlier match or escape its enclosing audience.
fn select(table: &Node, audience: u8, bit: u8) -> Result<Option<(&Node, u8)>, Error> {
    let table = table.as_array().ok_or(Error::Invalid)?;
    if table.is_empty() || table.len() % 2 != 0 {
        return Err(Error::Invalid);
    }
    let mut remaining = audience;
    let mut found = None;
    for pair in table.chunks_exact(2) {
        let visible = mask(&pair[0])?;
        if visible & remaining != visible {
            return Err(Error::Invalid);
        }
        remaining &= !visible;
        if visible & bit != 0 {
            found = Some((&pair[1], visible));
        }
    }
    Ok(found)
}

pub(crate) fn validate(state: &Node) -> Result<(), Error> {
    fn walk(value: &Node, audience: u8) -> Result<(), Error> {
        if let Some(items) = value.as_array() {
            for item in items {
                walk(item, audience)?;
            }
        }
        if let Some(fields) = value.as_object() {
            if fields.len() == 1 && fields[0].0.as_ref() == "$v" {
                let table = &fields[0].1;
                select(table, audience, 0)?;
                for pair in table.as_array().ok_or(Error::Invalid)?.chunks_exact(2) {
                    walk(&pair[1], mask(&pair[0])?)?;
                }
            } else {
                for (key, item) in fields {
                    if matches!(key.as_ref(), "$v" | "__proto__") {
                        return Err(Error::Invalid);
                    }
                    walk(item, audience)?;
                }
            }
        }
        Ok(())
    }
    let (board, audience) = board(state, 1)?;
    walk(board, audience)
}

fn owned(state: &Node, bit: u8) -> Result<Json, Error> {
    let (root, audience) = board(state, bit)?;
    materialize(root, audience, bit)?.ok_or(Error::Invalid)
}

impl crate::Position {
    /// Private engine and administrative use only. Includes deck order.
    pub fn trusted_omni(&self) -> Result<Json, Error> {
        owned(&self.state, 4)
    }

    /// The TS engine recorded per-account changes only in the corresponding
    /// audience's resource ledger. Read just that decision's entries during
    /// trusted recovery, without rebuilding the board or a transcript.
    pub fn recorded_resources(&self, viewer: crate::Viewer) -> Result<Option<Json>, Error> {
        let bit = viewer as u8;
        let (root, audience) = board(&self.state, bit)?;
        match root.get("resources") {
            Some(rows) => materialize(rows, audience, bit),
            None => Ok(None),
        }
    }
}

fn materialize(node: &Node, audience: u8, bit: u8) -> Result<Option<Json>, Error> {
    if let Some(items) = node.as_array() {
        let mut values = Vec::with_capacity(items.len());
        for child in items {
            if let Some(item) = materialize(child, audience, bit)? {
                values.push(item);
            }
        }
        return Ok(Some(Json::Array(values)));
    }
    let Some(fields) = node.as_object() else {
        return Ok(Some(node.to_json()));
    };
    if fields.len() == 1 && fields[0].0.as_ref() == "$v" {
        return match select(&fields[0].1, audience, bit)? {
            Some((child, visible)) => materialize(child, visible, bit),
            None => Ok(None),
        };
    }
    let mut values = serde_json::Map::new();
    for (key, child) in fields {
        if matches!(key.as_ref(), "$v" | "__proto__") {
            return Err(Error::Invalid);
        }
        if let Some(item) = materialize(child, audience, bit)? {
            values.insert(key.to_string(), item);
        }
    }
    Ok(Some(Json::Object(values)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(key: &str, value: Node) -> Node {
        Node::object(vec![(key.into(), value)])
    }

    fn state(board: Node, audience: i64) -> Node {
        obj(
            "facts",
            Node::object(vec![
                ("audience".into(), audience.into()),
                ("board".into(), board),
            ]),
        )
    }

    #[test]
    fn hidden_entries_and_shared_subtrees_are_seat_specific() {
        let hand = Node::array(vec![
            obj("$v", Node::array(vec![1i64.into(), "secret".into()])),
            Node::null(),
            (-1i64).into(),
        ]);
        let board = state(obj("hand", hand), 3);
        assert_eq!(
            owned(&board, 2).unwrap()["hand"],
            serde_json::json!([null, -1])
        );
        assert_eq!(
            owned(&board, 1).unwrap()["hand"],
            serde_json::json!(["secret", null, -1])
        );
    }

    #[test]
    fn recovery_reads_only_the_payers_recorded_account_handles() {
        use crate::{Position, Viewer};
        let account = obj("$v", Node::array(vec![2i64.into(), "bank".into()]));
        let rows = Node::array(vec![obj("bankUid", account)]);
        let position = Position {
            rev: 1,
            parent: 0,
            state: state(obj("resources", rows), 3),
            playback: Node::null(),
            offer: None,
        };
        let read = |seat| position.recorded_resources(seat);
        assert_eq!(
            read(Viewer::Runner),
            Ok(Some(serde_json::json!([{"bankUid":"bank"}])))
        );
        assert_eq!(read(Viewer::Corp), Ok(Some(serde_json::json!([{}]))));
        assert_eq!(read(Viewer::Spectator), Err(Error::MissingPerspective));
    }

    #[test]
    fn rejects_overlapping_and_out_of_scope_masks_even_on_shared_nodes() {
        let board = obj(
            "card",
            obj("$v", Node::array(vec![5i64.into(), "private".into()])),
        );
        assert!(validate(&state(board.clone(), 7)).is_ok());
        assert_eq!(validate(&state(board, 3)), Err(Error::Invalid));

        let board = obj(
            "card",
            obj(
                "$v",
                Node::array(vec![1i64.into(), "one".into(), 3i64.into(), "both".into()]),
            ),
        );
        assert_eq!(validate(&state(board, 3)), Err(Error::Invalid));
    }
}

#[cfg(test)]
mod observables;

/// Private checkpoint input. It deliberately cannot be serialized, cloned or
/// dereferenced as a wire board. Card references identify physical copies
/// in the engine image and must never be used as viewer-local handles.
///
/// ```compile_fail,E0277
/// fn reply(checkpoint: &trace7_archive::Recovery) {
///     let _ = serde_json::to_vec(checkpoint);
/// }
/// ```
pub struct Recovery {
    seat: &'static str,
    player: Json,
    decision: Option<String>,
    phase: Option<String>,
}

impl Recovery {
    pub fn seat(&self) -> &'static str {
        self.seat
    }

    pub fn decision(&self) -> Option<&str> {
        self.decision.as_deref()
    }

    pub fn phase(&self) -> Option<&str> {
        self.phase.as_deref()
    }

    pub fn balance(&self, key: &str) -> Result<i64, Error> {
        match key {
            "credits" | "clicks" | "points" => self.player[key].as_i64(),
            "deck" | "tags" | "badPub" => self.player[key].as_i64().filter(|&n| n >= 0),
            _ => None,
        }
        .ok_or(Error::Invalid)
    }

    /// Only these piles could be stored as a "board" link in an engine
    /// image. Other zones must be recovered from the engine itself.
    pub fn pile(
        &self,
        zone: &str,
    ) -> Result<impl ExactSizeIterator<Item = Result<&str, Error>>, Error> {
        if !matches!(zone, "hand" | "scored" | "discard") {
            return Err(Error::Invalid);
        }
        let cards = self.player[zone].as_array().ok_or(Error::Invalid)?;
        Ok(cards
            .iter()
            .map(|card| card["uid"].as_str().ok_or(Error::Invalid)))
    }

    pub(crate) fn verify_grip(&self, shown: &[Json]) -> Result<Json, Error> {
        if self.seat != "runner" {
            return Err(Error::Invalid);
        }
        let hand = self.player["hand"].as_array().ok_or(Error::Invalid)?;
        seat::recorded_grip(shown, hand).ok_or(Error::Invalid)
    }
}

/// Compact recovery reads only the designated seat's own state and the
/// public decision boundary, without copying the full transcript per step.
pub(crate) fn recovery(state: &Node, viewer: Viewer) -> Result<Recovery, Error> {
    let seat = match viewer {
        Viewer::Corp => "corp",
        Viewer::Runner => "runner",
        Viewer::Spectator => return Err(Error::MissingPerspective),
    };
    let bit = viewer as u8;
    let (root, audience) = board(state, bit)?;
    let read = |key| match root.get(key) {
        Some(value) => materialize(value, audience, bit),
        None => Ok(None),
    };
    let text = |key| -> Result<Option<String>, Error> {
        Ok(read(key)?.and_then(|value| value.as_str().map(str::to_owned)))
    };
    Ok(Recovery {
        seat,
        player: read(seat)?.filter(Json::is_object).ok_or(Error::Invalid)?,
        decision: text("decision")?,
        phase: text("phase")?,
    })
}

#[cfg(any(test, feature = "replay-audit"))]
mod parity;

#[cfg(feature = "replay-audit")]
pub use parity::verify_replay_expansion;
