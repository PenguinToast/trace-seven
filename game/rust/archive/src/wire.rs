//! Shared archive dictionary and limits. The v4 and v5 dictionary is frozen.
//! Encode every new key as literal UTF-8 so existing readers can decode it.
use crate::{Error, MAX_BYTES, Node, state::Data};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

pub const MAX_ROW: usize = 1024 * 1024;
pub const MAX_FIELDS: usize = 2048;
pub const MAX_DEPTH: usize = 120;
pub(crate) const MAX_SAFE: i64 = 9_007_199_254_740_991;

/// Sorted as in boardStorage.positionRecord. This list is fixed for logical
/// format 3. Every field *inside* state participates, including future ones.
pub const POSITION_FIELDS: [&str; 9] = [
    "base",
    "build",
    "caption",
    "formatVersion",
    "offer",
    "playback",
    "rev",
    "reversible",
    "state",
];

pub(crate) static KEYS: LazyLock<[&str; 224]> = LazyLock::new(|| {
    let names: Vec<&str> = serde_json::from_slice(include_bytes!("../packedKeys.json"))
        .expect("archive key dictionary");
    names
        .try_into()
        .expect("the v4/v5 key dictionary is frozen")
});
static INDICES: LazyLock<HashMap<&[u8], u64>> = LazyLock::new(|| {
    KEYS.iter()
        .enumerate()
        .map(|(i, k)| (k.as_bytes(), i as u64))
        .collect()
});
thread_local! {
    // Nodes retain shared keys without allocating a string on each row.
    pub(crate) static NAMES: Vec<Rc<str>> = KEYS.iter().copied().map(Rc::from).collect();
}

pub(crate) fn index(key: &[u8]) -> Option<u64> {
    INDICES.get(key).copied()
}

/// Postcard uses one byte for a known field and 255 for a literal.
pub fn key_index(key: &[u8]) -> Option<u8> {
    u8::try_from(index(key)?).ok().filter(|&id| id != 255)
}

pub(crate) fn float(n: f64) -> Result<Node, Error> {
    if !n.is_finite() {
        return Err(Error::Invalid);
    }
    if n.fract() == 0. && n.abs() <= MAX_SAFE as f64 {
        Ok(Node::Int(n as i64))
    } else {
        Ok(Node::Float(n))
    }
}

/// Each parent prepays every child slot before allocation. A malicious
/// first child cannot reserve the same memory again for a nested array.
pub(crate) struct Budget<'a> {
    names: &'a [Rc<str>],
    remaining: usize,
}

impl<'a> Budget<'a> {
    pub fn new(bytes: usize, names: &'a [Rc<str>]) -> Result<Self, Error> {
        if bytes > MAX_ROW {
            return Err(Error::Unsupported);
        }
        Ok(Self {
            names,
            remaining: MAX_BYTES - size_of::<Node>(),
        })
    }

    pub fn finish(self, node: Node, trailing: &[u8]) -> Result<Node, Error> {
        if !trailing.is_empty() {
            return Err(Error::Invalid);
        }
        debug_assert_eq!(node.weight(), MAX_BYTES - self.remaining);
        Ok(node)
    }

    pub fn charge(&mut self, bytes: usize) -> Result<(), Error> {
        self.remaining = self
            .remaining
            .checked_sub(bytes)
            .ok_or(Error::Unsupported)?;
        Ok(())
    }

    pub fn indexed_key(&mut self, index: usize) -> Result<Rc<str>, Error> {
        let name = self.names.get(index).ok_or(Error::Invalid)?;
        self.charge(name.len())?;
        Ok(name.clone())
    }

    pub fn container(&mut self, depth: usize, count: usize) -> Result<(), Error> {
        if depth >= MAX_DEPTH {
            return Err(Error::Unsupported);
        }
        // Node::weight replaces the prepaid slot by Data and its children.
        self.charge(size_of::<Data>() - size_of::<Node>())?;
        self.charge(
            count
                .checked_mul(size_of::<Node>())
                .ok_or(Error::Unsupported)?,
        )
    }

    pub fn array(&mut self, depth: usize, n: usize, bytes: usize) -> Result<Vec<Node>, Error> {
        if n > bytes {
            return Err(Error::Invalid);
        }
        self.container(depth, n)?;
        Ok(Vec::with_capacity(n))
    }

    pub fn fields(&mut self, depth: usize, n: usize, bytes: usize) -> Result<Fields, Error> {
        if n > MAX_FIELDS {
            return Err(Error::Unsupported);
        }
        if n > bytes / 2 {
            return Err(Error::Invalid);
        }
        self.container(depth, n)?;
        Ok(Fields {
            entries: Vec::with_capacity(n),
            seen: (n > 16).then(|| HashSet::with_capacity(n)),
        })
    }
}

pub(crate) struct Fields {
    entries: Vec<(Rc<str>, Node)>,
    seen: Option<HashSet<Rc<str>>>,
}

impl Fields {
    pub fn push(
        &mut self,
        name: Rc<str>,
        read: impl FnOnce() -> Result<Node, Error>,
    ) -> Result<(), Error> {
        // Compare decoded names so literal keys cannot shadow indexed keys.
        let duplicate = match &mut self.seen {
            Some(keys) => !keys.insert(name.clone()),
            None => self.entries.iter().any(|(k, _)| k == &name),
        };
        if duplicate {
            return Err(Error::Invalid);
        }
        self.entries.push((name, read()?));
        Ok(())
    }

    pub fn finish(self) -> Node {
        Node::object(self.entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_preserves_the_wire_indices_of_existing_archives() {
        // Only the spelling of the JSON file may change.
        assert_eq!(
            crate::digest(&serde_json::to_vec(&KEYS[..]).unwrap()),
            "OTu7ww8ZVoOhwldDjrCsCk99hbB6P-0ZzaqUET0uoGU"
        );
        assert_eq!(KEYS.len(), INDICES.len());
    }
}
