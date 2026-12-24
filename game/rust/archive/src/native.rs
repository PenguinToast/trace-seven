//! A postcard header followed by playback, an optional caption and a patch.
//! Each tree is a stream of typed tokens in preorder. No recursive Serde
//! allocations are allowed before the decoder checks the length and depth.
//! Field and variant order are part of the on-disk format.
use crate::{
    Error, Node,
    wire::{self, Budget, MAX_SAFE, NAMES},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use std::rc::Rc;

#[cfg(any(test, feature = "repack"))]
mod encode;
#[cfg(any(test, feature = "repack"))]
pub use encode::native_frame;

#[derive(Deserialize)]
#[cfg_attr(any(test, feature = "repack"), derive(serde::Serialize))]
struct Header<'a> {
    base: Option<u32>,
    #[serde(borrow)]
    build: Option<&'a str>,
    offer: Option<[u8; 16]>,
    reversible: bool,
    hash: [u8; 32],
    has_caption: bool,
}

#[derive(Deserialize)]
#[cfg_attr(any(test, feature = "repack"), derive(serde::Serialize))]
enum Value<'a> {
    Null,
    False,
    True,
    Int(i64),
    Float(f64),
    Text(&'a str),
    Array(u32),
    Object(u32),
}

#[derive(Deserialize)]
#[cfg_attr(any(test, feature = "repack"), derive(serde::Serialize))]
enum Patch {
    Same,
    Delete,
    Replace,
    // A fixed little-endian count lets the writer backfill after diffing.
    Fields([u8; 2]),
    Splice { at: i32, remove: u32, insert: u32 },
}

/// Rebuild the logical v3 envelope for the existing delta and hash checks.
pub fn decode(raw: &[u8]) -> Result<Node, Error> {
    NAMES.with(|names| {
        let mut reader = Decoder {
            raw,
            budget: Budget::new(raw.len(), names)?,
        };
        let row = reader.row()?;
        reader.budget.finish(row, reader.raw)
    })
}

struct Decoder<'a> {
    raw: &'a [u8],
    budget: Budget<'a>,
}

impl<'a> Decoder<'a> {
    fn take<T: Deserialize<'a>>(&mut self) -> Result<T, Error> {
        let (token, remaining) = postcard::take_from_bytes(self.raw).map_err(|_| Error::Invalid)?;
        self.raw = remaining;
        Ok(token)
    }

    fn row(&mut self) -> Result<Node, Error> {
        let header: Header = self.take()?;
        let mut fields = Vec::with_capacity(9);
        let mut field = |key: &str, value| {
            fields.push((Rc::<str>::from(key), value));
            fields.len() - 1
        };
        field("formatVersion", Node::Int(3));
        if let Some(base) = header.base {
            field("base", Node::Int(base.into()));
        }
        if let Some(build) = header.build {
            field("build", Node::from(build));
        }
        let playback = field("playback", Node::Null);
        let caption = header.has_caption.then(|| field("caption", Node::Null));
        if let Some(offer) = header.offer {
            field("offer", Node::Text(URL_SAFE_NO_PAD.encode(offer).into()));
        }
        field("reversible", Node::Bool(header.reversible));
        field(
            "hash",
            Node::Text(URL_SAFE_NO_PAD.encode(header.hash).into()),
        );
        let delta = field("delta", Node::Null);

        // Prepay the root and each slot, including the three tree roots.
        self.budget.container(0, fields.len())?;
        for (name, value) in &fields {
            self.budget
                .charge(name.len() + value.weight() - size_of::<Node>())?;
        }
        fields[playback].1 = self.value(1)?;
        if let Some(i) = caption {
            fields[i].1 = self.value(1)?;
        }
        fields[delta].1 = self.patch(1)?;
        Ok(Node::object(fields))
    }

    fn key(&mut self) -> Result<Rc<str>, Error> {
        let (&index, rest) = self.raw.split_first().ok_or(Error::Invalid)?;
        self.raw = rest;
        if index == 255 {
            let key: &str = self.take()?;
            self.budget.charge(key.len())?;
            Ok(key.into())
        } else {
            self.budget.indexed_key(index.into())
        }
    }

    fn fields(&mut self, depth: usize, n: usize, patch: bool) -> Result<Node, Error> {
        let mut fields = self.budget.fields(depth, n, self.raw.len())?;
        for _ in 0..n {
            let name = self.key()?;
            fields.push(name, || {
                if patch {
                    self.patch(depth + 1)
                } else {
                    self.value(depth + 1)
                }
            })?;
        }
        Ok(fields.finish())
    }

    fn value(&mut self, depth: usize) -> Result<Node, Error> {
        Ok(match self.take::<Value>()? {
            Value::Null => Node::Null,
            Value::False => Node::Bool(false),
            Value::True => Node::Bool(true),
            Value::Int(n) if (-MAX_SAFE..=MAX_SAFE).contains(&n) => Node::Int(n),
            Value::Int(_) => return Err(Error::Invalid),
            Value::Float(n) => return wire::float(n),
            Value::Text(s) => {
                self.budget.charge(s.len())?;
                Node::from(s)
            }
            Value::Array(count) => {
                let n = count as usize;
                let mut items = self.budget.array(depth, n, self.raw.len())?;
                for _ in 0..n {
                    items.push(self.value(depth + 1)?);
                }
                Node::array(items)
            }
            Value::Object(n) => return self.fields(depth, n as usize, false),
        })
    }

    fn patch(&mut self, depth: usize) -> Result<Node, Error> {
        Ok(match self.take::<Patch>()? {
            Patch::Same => {
                self.budget.container(depth, 0)?;
                Node::array(Vec::new())
            }
            Patch::Delete => Node::Null,
            Patch::Replace => {
                self.budget.container(depth, 1)?;
                Node::array(vec![self.value(depth + 1)?])
            }
            Patch::Fields(bytes) => {
                return self.fields(depth, u16::from_le_bytes(bytes).into(), true);
            }
            Patch::Splice { at, remove, insert } => {
                let n = insert as usize;
                if at < -1 || n > self.raw.len() {
                    return Err(Error::Invalid);
                }
                self.budget.container(depth, n + 2)?;
                let mut items = Vec::with_capacity(n + 2);
                items.push(Node::Int(at.into()));
                items.push(Node::Int(remove.into()));
                for _ in 0..n {
                    items.push(self.value(depth + 1)?);
                }
                Node::array(items)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MAX_BYTES,
        wire::{MAX_DEPTH, MAX_ROW},
    };
    use serde_json::json;

    fn append<T: serde::Serialize + ?Sized>(out: &mut Vec<u8>, item: &T) {
        *out = postcard::to_extend(item, std::mem::take(out)).unwrap();
    }

    fn header() -> Header<'static> {
        Header {
            base: None,
            build: None,
            offer: None,
            reversible: true,
            hash: [0; 32],
            has_caption: false,
        }
    }

    fn start(header: Header) -> Vec<u8> {
        let mut row = vec![];
        append(&mut row, &header);
        append(&mut row, &Value::Object(1));
        row.push(0); // "kind"
        append(&mut row, &Value::Text("opening"));
        row
    }

    fn literal(row: &mut Vec<u8>, name: &str) {
        row.push(255);
        append(row, name);
    }

    #[test]
    fn opening_layout_and_every_truncation() {
        let mut row = start(header());
        append(&mut row, &Patch::Replace);
        append(&mut row, &Value::Object(0));
        let mut expected = vec![0, 0, 0, 1];
        expected.extend_from_slice(&[0; 32]);
        expected.extend_from_slice(b"\x00\x07\x01\x00\x05\x07opening\x02\x07\x00");
        assert_eq!(row, expected);
        let opening = decode(&row).unwrap();
        assert_eq!(
            opening.to_json(),
            json!({"formatVersion":3, "playback":{"kind":"opening"}, "reversible":true,
                   "hash":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "delta":[{}]})
        );
        for i in 0..row.len() {
            assert!(decode(&row[..i]).is_err(), "truncation at {i}");
        }
        row.push(0);
        assert!(matches!(decode(&row), Err(Error::Invalid)));
    }

    #[test]
    fn native_rows_verify_against_the_logical_position_digest() {
        use crate::MatchHistory;
        use flate2::{Compression, write::ZlibEncoder};
        use sha2::{Digest, Sha256};
        use std::io::Write;

        let position = br#"{"formatVersion":3,"playback":{"kind":"opening"},"rev":0,"reversible":true,"state":{"facts":{"audience":3,"board":{"turn":1}}}}"#;
        let mut row = start(Header {
            hash: Sha256::digest(position).into(),
            ..header()
        });
        append(&mut row, &Patch::Replace);
        append(&mut row, &Value::Object(1));
        literal(&mut row, "facts");
        append(&mut row, &Value::Object(2));
        literal(&mut row, "audience");
        append(&mut row, &Value::Int(3));
        literal(&mut row, "board");
        append(&mut row, &Value::Object(1));
        literal(&mut row, "turn");
        append(&mut row, &Value::Int(1));
        let mut compressed = ZlibEncoder::new(b"T7\x05\x01".to_vec(), Compression::fast());
        compressed.write_all(&row).unwrap();
        let compressed = compressed.finish().unwrap();
        MatchHistory::new().push(0, -1, &compressed).unwrap();
        let mut raw = b"T7\x05\x00".to_vec();
        raw.extend_from_slice(&row);
        MatchHistory::new().push(0, -1, &raw).unwrap();
        let converted = native_frame(&raw).unwrap();
        assert!(converted.starts_with(b"T7\x05\x01"));
        assert_eq!(native_frame(&compressed).unwrap(), converted);
        assert_eq!(native_frame(&converted).unwrap(), converted);
        // A different turn is still valid postcard, but fails integrity.
        *raw.last_mut().unwrap() ^= 2;
        assert_eq!(MatchHistory::new().push(0, -1, &raw), Err(Error::Invalid));
        assert_eq!(native_frame(&raw), Err(Error::Invalid));
    }

    #[test]
    fn fields_splices_and_header_tokens_reconstruct_the_checked_position() {
        let mut row = vec![];
        append(
            &mut row,
            &Header {
                base: Some(32_000),
                build: Some("build"),
                offer: Some([255; 16]),
                has_caption: true,
                ..header()
            },
        );
        append(&mut row, &Value::Object(1));
        row.push(0);
        append(&mut row, &Value::Text("keep"));
        append(&mut row, &Value::Text("λ🍎"));
        append(&mut row, &Patch::Fields(4u16.to_le_bytes()));
        literal(&mut row, "stable");
        append(&mut row, &Patch::Same);
        literal(&mut row, "removed");
        append(&mut row, &Patch::Delete);
        literal(&mut row, "new");
        append(&mut row, &Patch::Replace);
        append(&mut row, &Value::Array(4));
        for token in [Value::False, Value::True, Value::Null, Value::Float(0.125)] {
            append(&mut row, &token);
        }
        literal(&mut row, "events");
        append(
            &mut row,
            &Patch::Splice {
                at: -1,
                remove: 1,
                insert: 2,
            },
        );
        append(&mut row, &Value::Int(-MAX_SAFE));
        append(&mut row, &Value::Float(-0.));
        let decoded = decode(&row).unwrap();
        let names: Vec<&str> = decoded
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, _)| key.as_ref())
            .collect();
        assert_eq!(
            names,
            [
                "formatVersion",
                "base",
                "build",
                "playback",
                "caption",
                "offer",
                "reversible",
                "hash",
                "delta"
            ]
        );
        assert_eq!(decoded.get("base").unwrap().as_i64(), Some(32_000));
        assert_eq!(decoded.get("caption").unwrap().as_str(), Some("λ🍎"));
        assert_eq!(
            decoded.get("offer").unwrap().as_str(),
            Some("_____________________w")
        );
        let old = serde_json::from_str(r#"{"stable":42,"removed":true,"events":[1,2]}"#).unwrap();
        let state = crate::state::apply(Some(&old), decoded.get("delta").unwrap()).unwrap();
        assert_eq!(
            state.to_json(),
            json!({"stable":42, "new":[false,true,null,0.125], "events":[2,-MAX_SAFE,0]})
        );
    }

    #[test]
    fn invalid_counts_aliases_numbers_and_lengths_are_rejected() {
        for token in [
            Value::Array(u32::MAX),
            Value::Object(2049),
            Value::Int(MAX_SAFE + 1),
            Value::Int(i64::MIN),
            Value::Float(f64::INFINITY),
            Value::Float(f64::NAN),
        ] {
            let mut row = start(header());
            append(&mut row, &Patch::Replace);
            append(&mut row, &token);
            assert!(decode(&row).is_err());
        }
        for token in [
            Patch::Fields(2049u16.to_le_bytes()),
            Patch::Splice {
                at: -2,
                remove: 0,
                insert: 0,
            },
            Patch::Splice {
                at: 0,
                remove: 0,
                insert: u32::MAX,
            },
        ] {
            let mut row = start(header());
            append(&mut row, &token);
            assert!(decode(&row).is_err());
        }
        let mut row = start(header());
        append(&mut row, &Patch::Fields(2u16.to_le_bytes()));
        row.push(0);
        append(&mut row, &Patch::Same);
        literal(&mut row, "kind");
        append(&mut row, &Patch::Delete);
        assert!(matches!(decode(&row), Err(Error::Invalid)));
        let mut row = start(header());
        append(&mut row, &Patch::Replace);
        append(
            &mut row,
            &Value::Array((MAX_BYTES / size_of::<Node>()) as u32),
        );
        row.resize(row.len() + MAX_BYTES / size_of::<Node>(), 0);
        assert!(matches!(decode(&row), Err(Error::Unsupported)));
        row.resize(MAX_ROW + 1, 0);
        assert!(matches!(decode(&row), Err(Error::Unsupported)));
    }

    #[test]
    fn depth_limit_includes_the_envelope_and_patch_wrappers() {
        let mut row = start(header());
        append(&mut row, &Patch::Replace);
        for _ in 2..MAX_DEPTH {
            append(&mut row, &Value::Array(1));
        }
        append(&mut row, &Value::Null);
        decode(&row).unwrap();
        row.pop();
        append(&mut row, &Value::Object(0));
        assert!(matches!(decode(&row), Err(Error::Unsupported)));
    }
}
