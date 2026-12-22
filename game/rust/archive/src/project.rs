//! Project one authorized perspective, preserving shared subtrees across
//! deltas. Only newly projected arrays and objects cross the FFI boundary.
use crate::{Error, Node};
use serde_json::Value as Json;

pub struct Projector {
    bit: u8,
    tag: u32,
    next: u32,
    pool: Vec<u8>,
    scratch: Vec<u8>,
}

enum Value<'a> {
    Hidden,
    Atom(&'a Node),
    Ref(u32),
}

const HIDDEN: u32 = u32::MAX;

impl Projector {
    // A reader owns all its nodes. The cache tag includes the current
    // batch and viewer. No board reference outlives the batch that emitted it.
    pub fn new(bit: u8, batch: u32) -> Self {
        Self {
            bit,
            tag: (batch << 8) | (u32::from(bit) << 4),
            next: 0,
            pool: vec![b'['],
            scratch: Vec::new(),
        }
    }

    pub fn push(&mut self, state: &Node) -> Result<u32, Error> {
        let (board, audience) = board(state, self.bit)?;
        match self.visit(board, audience)? {
            Value::Ref(index) => Ok(index),
            _ => Err(Error::Invalid),
        }
    }

    pub fn bytes(&self) -> usize {
        self.pool.len()
    }

    pub fn drain(&mut self) -> Vec<u8> {
        self.pool.push(b']');
        std::mem::replace(&mut self.pool, vec![b'['])
    }

    fn visit<'a>(&mut self, node: &'a Node, audience: u8) -> Result<Value<'a>, Error> {
        let tag = self.tag | u32::from(audience);
        let Some(projected) = node.projected() else {
            return Ok(Value::Atom(node));
        };
        let (cached, index) = projected.get();
        if tag == cached {
            return Ok(if index == HIDDEN {
                Value::Hidden
            } else {
                Value::Ref(index)
            });
        }

        // Build each node in the tail of scratch until all its children
        // have been emitted. Nodes have only backward references.
        let start = self.scratch.len();
        if let Some(items) = node.as_array() {
            self.scratch.push(b'[');
            for item in items {
                let value = self.visit(item, audience)?;
                if !matches!(value, Value::Hidden) {
                    self.append(start, None, value);
                }
            }
            self.scratch.push(b']');
        } else if let Some(fields) = node.as_object() {
            if fields.len() == 1 && fields[0].0.as_ref() == "$v" {
                let value = match select(&fields[0].1, audience, self.bit)? {
                    Some((child, visible)) => self.visit(child, visible)?,
                    None => Value::Hidden,
                };
                match value {
                    Value::Hidden => projected.set((tag, HIDDEN)),
                    Value::Ref(i) => projected.set((tag, i)),
                    Value::Atom(_) => {}
                }
                return Ok(value);
            }

            self.scratch.push(b'{');
            for (key, item) in fields {
                if matches!(key.as_ref(), "$v" | "__proto__") {
                    return Err(Error::Invalid);
                }
                let value = self.visit(item, audience)?;
                if !matches!(value, Value::Hidden) {
                    self.append(start, Some(key), value);
                }
            }
            self.scratch.push(b'}');
        } else {
            return Err(Error::Invalid);
        }

        let index = self.next;
        self.next = index.checked_add(1).ok_or(Error::Unsupported)?;
        if self.pool.len() > 1 {
            self.pool.push(b',');
        }
        self.pool.extend_from_slice(&self.scratch[start..]);
        self.scratch.truncate(start);
        projected.set((tag, index));
        Ok(Value::Ref(index))
    }

    fn append(&mut self, start: usize, key: Option<&str>, value: Value<'_>) {
        let buf = &mut self.scratch;
        if buf.len() > start + 1 {
            buf.push(b',');
        }
        if let Some(key) = key {
            serde_json::to_writer(&mut *buf, key).unwrap();
            buf.push(b':');
        }
        match value {
            Value::Hidden => unreachable!(),
            Value::Ref(i) => serde_json::to_writer(buf, &(-1 - i64::from(i))).unwrap(),
            Value::Atom(node) => {
                let pos = buf.len();
                node.write(buf);
                // A genuine negative scalar travels inside a singleton
                // array. All source arrays are themselves pool nodes.
                if buf[pos] == b'-' {
                    buf.insert(pos, b'[');
                    buf.push(b']');
                }
            }
        }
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

// A standalone view has no reference pool. Build just this perspective
// directly, without serializing any hidden alternatives or engine fields.
pub(crate) fn owned(state: &Node, bit: u8) -> Result<Json, Error> {
    let (root, audience) = board(state, bit)?;
    materialize(root, audience, bit)?.ok_or(Error::Invalid)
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
        let first = state(obj("hand", hand.clone()), 3);
        let mut runner = Projector::new(2, 0);
        assert_eq!(runner.push(&first), Ok(1));
        assert_eq!(runner.drain(), br#"[[null,[-1]],{"hand":-1}]"#);
        assert_eq!(runner.push(&state(obj("hand", hand), 3)), Ok(2));
        assert_eq!(runner.drain(), br#"[{"hand":-1}]"#);

        let mut corp = Projector::new(1, 0);
        assert_eq!(corp.push(&first), Ok(1));
        assert_eq!(corp.drain(), br#"[["secret",null,[-1]],{"hand":-1}]"#);
    }

    #[test]
    fn rejects_overlapping_and_out_of_scope_masks_even_on_shared_nodes() {
        let mut p = Projector::new(1, 0);
        let board = obj(
            "card",
            obj("$v", Node::array(vec![5i64.into(), "private".into()])),
        );
        assert!(p.push(&state(board.clone(), 7)).is_ok());
        assert_eq!(p.push(&state(board, 3)), Err(Error::Invalid));

        let board = obj(
            "card",
            obj(
                "$v",
                Node::array(vec![1i64.into(), "one".into(), 3i64.into(), "both".into()]),
            ),
        );
        assert_eq!(
            Projector::new(1, 0).push(&state(board, 3)),
            Err(Error::Invalid)
        );
    }
}
