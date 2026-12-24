//! Repack a verified logical envelope using the decoder's exact Postcard types.
//! Unknown fields inside the playback, caption and state are ordinary data.
//! Header extensions have no v5 representation and must stop the conversion.
use super::{Error, Header, Node, Patch, Value, wire};
use crate::reader::Reader;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::{Compression, write::ZlibEncoder};
use std::{cell::Cell, collections::HashMap, io::Write, sync::LazyLock};

static INDICES: LazyLock<HashMap<&str, u8>> = LazyLock::new(|| {
    wire::KEYS
        .iter()
        .enumerate()
        .map(|(i, key)| (*key, i as u8))
        .collect()
});

/// Convert one stored T7 frame to compressed v5 without changing its logical
/// envelope. Before committing, call [crate::verify_forest] on the result
/// for the entire match. A delta alone cannot authenticate its own base.
pub fn native_frame(frame: &[u8]) -> Result<Vec<u8>, Error> {
    let mut reader = Reader::new();
    let source = reader.for_conversion(frame)?;
    let mut writer = Writer(Vec::with_capacity(frame.len().min(wire::MAX_ROW)));
    writer.row(&source)?;
    let mut z = ZlibEncoder::new(b"T7\x05\x01".to_vec(), Compression::fast());
    z.write_all(&writer.0).map_err(|_| Error::Invalid)?;
    let converted = z.finish().map_err(|_| Error::Invalid)?;
    // Verify the actual stored bytes, including the original digest, offer
    // and fields outside the position digest. Never generate a replacement hash.
    let decoded = reader.inflate(&converted)?;
    let canonical = |node: &Node| {
        let mut bytes = Vec::new();
        node.canonical(&mut bytes, &Cell::new(0));
        bytes
    };
    if canonical(&source) != canonical(&decoded) {
        return Err(Error::Invalid);
    }
    Ok(converted)
}

fn token<const N: usize>(node: &Node) -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    let length = URL_SAFE_NO_PAD
        .decode_slice(node.as_str().ok_or(Error::Invalid)?, &mut bytes)
        .map_err(|_| Error::Invalid)?;
    (length == N).then_some(bytes).ok_or(Error::Invalid)
}

struct Writer(Vec<u8>);

impl Writer {
    fn put(&mut self, value: impl serde::Serialize) -> Result<(), Error> {
        self.0 =
            postcard::to_extend(&value, std::mem::take(&mut self.0)).map_err(|_| Error::Invalid)?;
        if self.0.len() > wire::MAX_ROW {
            return Err(Error::Unsupported);
        }
        Ok(())
    }

    fn row(&mut self, row: &Node) -> Result<(), Error> {
        for (name, _) in row.as_object().ok_or(Error::Invalid)? {
            match name.as_ref() {
                "formatVersion" | "base" | "build" | "offer" | "reversible" | "hash"
                | "playback" | "caption" | "delta" => {}
                _ => return Err(Error::Unsupported),
            }
        }
        let caption = row.get("caption");
        let base = match row.get("base") {
            None => None,
            Some(n) => {
                let rev = n.as_i64().ok_or(Error::Invalid)?;
                if !(0..i64::from(i32::MAX)).contains(&rev) {
                    return Err(Error::Invalid);
                }
                Some(rev as u32)
            }
        };
        self.put(Header {
            base,
            build: row
                .get("build")
                .map(|v| v.as_str().ok_or(Error::Unsupported))
                .transpose()?,
            offer: row.get("offer").map(token).transpose()?,
            reversible: row
                .get("reversible")
                .and_then(Node::as_bool)
                .ok_or(Error::Invalid)?,
            hash: token(row.get("hash").ok_or(Error::Invalid)?)?,
            has_caption: caption.is_some(),
        })?;
        self.value(row.get("playback").ok_or(Error::Invalid)?)?;
        if let Some(text) = caption {
            self.value(text)?;
        }
        self.patch(row.get("delta").ok_or(Error::Invalid)?)
    }

    fn fields(&mut self, object: &Node, patch: bool) -> Result<(), Error> {
        let fields = object.as_object().ok_or(Error::Invalid)?;
        if fields.len() > wire::MAX_FIELDS {
            return Err(Error::Unsupported);
        }
        if patch {
            self.put(Patch::Fields((fields.len() as u16).to_le_bytes()))?;
        } else {
            self.put(Value::Object(fields.len() as u32))?;
        }
        for (key, entry) in fields {
            if let Some(&id) = INDICES.get(key.as_ref()) {
                self.0.push(id);
            } else {
                self.0.push(255);
                self.put(key.as_ref())?;
            }
            if patch {
                self.patch(entry)?;
            } else {
                self.value(entry)?;
            }
        }
        Ok(())
    }

    fn value(&mut self, node: &Node) -> Result<(), Error> {
        match node {
            Node::Null => self.put(Value::Null),
            Node::Bool(true) => self.put(Value::True),
            Node::Bool(false) => self.put(Value::False),
            Node::Int(n) => self.put(Value::Int(*n)),
            Node::Float(n) => self.put(Value::Float(*n)),
            Node::Text(s) => self.put(Value::Text(s)),
            Node::Container(_) => match node.as_array() {
                Some(items) => {
                    self.put(Value::Array(items.len() as u32))?;
                    items.iter().try_for_each(|item| self.value(item))
                }
                None => self.fields(node, false),
            },
        }
    }

    fn patch(&mut self, node: &Node) -> Result<(), Error> {
        match node.as_array() {
            None if node.is_null() => self.put(Patch::Delete),
            None => self.fields(node, true),
            Some([]) => self.put(Patch::Same),
            Some([item]) => {
                self.put(Patch::Replace)?;
                self.value(item)
            }
            Some([at, remove, insert @ ..]) => {
                let at = at.as_i64().ok_or(Error::Invalid)?;
                if at < -1 {
                    return Err(Error::Invalid);
                }
                self.put(Patch::Splice {
                    at: at.try_into().map_err(|_| Error::Invalid)?,
                    remove: remove
                        .as_i64()
                        .ok_or(Error::Invalid)?
                        .try_into()
                        .map_err(|_| Error::Invalid)?,
                    insert: insert.len() as u32,
                })?;
                insert.iter().try_for_each(|item| self.value(item))
            }
        }
    }
}
