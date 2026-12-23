//! Validate all visibility alternatives and materialize a single perspective.
use crate::{Error, Node};
use serde_json::Value as Json;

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

pub(crate) fn owned(state: &Node, bit: u8) -> Result<Json, Error> {
    let (root, audience) = board(state, bit)?;
    materialize(root, audience, bit)?.ok_or(Error::Invalid)
}

impl crate::Position {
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

/// Compact recovery reads only the designated seat's own state and the
/// public decision boundary, without copying the full transcript per step.
pub(crate) fn recovery(state: &Node, bit: u8, seat: &str) -> Result<Json, Error> {
    let (root, audience) = board(state, bit)?;
    let mut fields = serde_json::Map::new();
    for key in [seat, "decision", "phase"] {
        if let Some(value) = root.get(key)
            && let Some(value) = materialize(value, audience, bit)?
        {
            fields.insert(key.into(), value);
        }
    }
    Ok(Json::Object(fields))
}
