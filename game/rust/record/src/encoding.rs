//! Emit the same edits in JSON, CBOR or Postcard. The format is fixed for
//! the entire traversal. Only changed values need to be visited.
use crate::document::Value;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::io::Write;
use trace7_archive::{
    native::{Header, Patch, Value as Token, append},
    packed, wire,
};

pub const JSON: u8 = 3;
pub const CBOR: u8 = 4;
pub const POSTCARD: u8 = 5;

pub struct Output<'a, const F: u8> {
    bytes: &'a mut Vec<u8>,
    valid: bool,
}

pub struct Map {
    start: usize,
    pub fields: usize,
}

impl<'a, const F: u8> Output<'a, F> {
    pub fn new(bytes: &'a mut Vec<u8>) -> Self {
        Self { bytes, valid: true }
    }

    pub fn valid(&self) -> bool {
        self.valid
    }

    /// The physical schema is fixed. Unknown fields require the JSON
    /// fallback to avoid losing anything the canonical digest covers.
    pub fn native_header(&mut self, record: Value, hash: [u8; 32]) -> Option<()> {
        let mut header = Header {
            base: None,
            build: None,
            offer: None,
            reversible: false,
            hash,
            has_caption: false,
        };
        let mut playback = None;
        let mut caption = None;
        let mut build = None;
        let mut reversible = None;
        for i in 0..record.len() {
            let value = record.at(i);
            match record.key(i) {
                b"rev" | b"state" => {}
                b"formatVersion" if value.raw == b"3" => {}
                b"reversible" => {
                    reversible = Some(match value.raw {
                        b"true" => true,
                        b"false" => false,
                        _ => return None,
                    })
                }
                b"base" => header.base = Some(std::str::from_utf8(value.raw).ok()?.parse().ok()?),
                b"build" => build = Some(serde_json::from_slice::<String>(value.raw).ok()?),
                b"offer" => {
                    let text = serde_json::from_slice::<&str>(value.raw).ok()?;
                    let mut offer = [0; 16];
                    if URL_SAFE_NO_PAD.decode_slice(text, &mut offer).ok()? != offer.len() {
                        return None;
                    }
                    header.offer = Some(offer);
                }
                b"playback" => playback = Some(value),
                b"caption" => caption = Some(value),
                _ => return None,
            }
        }
        header.build = build.as_deref();
        header.has_caption = caption.is_some();
        header.reversible = reversible?;
        append(self.bytes, &header);
        self.value(playback?);
        if let Some(caption) = caption {
            self.value(caption);
        }
        Some(())
    }

    pub fn map(&mut self) -> Map {
        let start = self.bytes.len();
        // Both binary formats reserve two bytes for the final field
        // count. Unchanged edits can then be discarded without a second pass.
        match F {
            JSON => self.bytes.push(b'{'),
            CBOR => self.bytes.extend_from_slice(&[0xb9, 0, 0]),
            _ => append(self.bytes, &Patch::Fields([0; 2])),
        }
        Map { start, fields: 0 }
    }

    fn key(&mut self, key: &[u8]) {
        match F {
            JSON => {
                self.bytes.push(b'"');
                self.bytes.extend_from_slice(key);
                self.bytes.extend_from_slice(b"\":");
            }
            CBOR => packed::key(self.bytes, key),
            _ => {
                if let Some(i) = wire::key_index(key) {
                    self.bytes.push(i);
                } else {
                    // The document index only accepts unescaped ASCII names.
                    self.bytes.push(255);
                    append(self.bytes, std::str::from_utf8(key).expect("indexed key"));
                }
            }
        }
    }

    pub fn field(&mut self, map: &mut Map, key: &[u8], emit: impl FnOnce(&mut Self)) {
        let before = self.bytes.len();
        if F == JSON && map.fields > 0 {
            self.bytes.push(b',');
        }
        self.key(key);
        let start = self.bytes.len();
        emit(self);
        if self.bytes.len() == start {
            self.bytes.truncate(before);
        } else {
            map.fields += 1;
        }
    }

    pub fn finish_map(&mut self, map: Map) -> bool {
        if map.fields == 0 {
            self.bytes.truncate(map.start);
            return false;
        }
        if F == JSON {
            self.bytes.push(b'}');
        } else {
            self.valid &= map.fields <= wire::MAX_FIELDS;
            let count = map.fields as u16;
            let bytes = if F == CBOR {
                count.to_be_bytes()
            } else {
                count.to_le_bytes()
            };
            self.bytes[map.start + 1..map.start + 3].copy_from_slice(&bytes);
        }
        true
    }

    pub fn null(&mut self) {
        match F {
            JSON => self.bytes.extend_from_slice(b"null"),
            CBOR => self.bytes.push(0xf6),
            _ => append(self.bytes, &Patch::Delete),
        }
    }

    pub fn checksum(&mut self, hash: &str) {
        if F == CBOR {
            packed::text(self.bytes, hash);
        } else {
            self.bytes.push(b'"');
            self.bytes.extend_from_slice(hash.as_bytes());
            self.bytes.push(b'"');
        }
    }

    pub fn value(&mut self, value: Value) {
        if F == JSON {
            self.bytes.extend_from_slice(value.raw);
        } else if self.binary(value).is_none() {
            self.valid = false;
        }
    }

    pub fn replacement(&mut self, value: Option<Value>) {
        match F {
            JSON => self.bytes.push(b'['),
            CBOR => packed::array(self.bytes, usize::from(value.is_some())),
            _ => append(
                self.bytes,
                &if value.is_some() {
                    Patch::Replace
                } else {
                    Patch::Same
                },
            ),
        }
        if let Some(v) = value {
            self.value(v);
        }
        if F == JSON {
            self.bytes.push(b']');
        }
    }

    pub fn splice(&mut self, at: isize, remove: usize, row: Value, start: usize, end: usize) {
        match F {
            JSON => write!(self.bytes, "[{at},{remove}").unwrap(),
            CBOR => {
                packed::array(self.bytes, 2 + end - start);
                packed::integer(self.bytes, at as i64);
                packed::integer(self.bytes, remove as i64);
            }
            _ => append(
                self.bytes,
                &Patch::Splice {
                    at: at as i32,
                    remove: remove as u32,
                    insert: (end - start) as u32,
                },
            ),
        }
        for i in start..end {
            if F == JSON {
                self.bytes.push(b',');
            }
            self.value(row.at(i));
        }
        if F == JSON {
            self.bytes.push(b']');
        }
    }

    fn token(&mut self, token: Token) {
        let out = &mut self.bytes;
        if F == POSTCARD {
            return append(out, &token);
        }
        match token {
            Token::Array(n) => packed::array(out, n as usize),
            Token::Object(n) => packed::map(out, n as usize),
            Token::Int(i) => packed::integer(out, i),
            Token::Float(x) => packed::float(out, x),
            Token::Text(t) => packed::text(out, t),
            Token::False => out.push(0xf4),
            Token::True => out.push(0xf5),
            Token::Null => out.push(0xf6),
        }
    }

    fn binary(&mut self, v: Value) -> Option<()> {
        match v.raw[0] {
            b'[' | b'{' => {
                let object = v.raw[0] == b'{';
                let count = v.len() as u32;
                self.token(if object {
                    Token::Object(count)
                } else {
                    Token::Array(count)
                });
                for i in 0..v.len() {
                    if object {
                        self.key(v.key(i));
                    }
                    self.binary(v.at(i))?;
                }
            }
            b'"' => {
                let raw = &v.raw[1..v.raw.len() - 1];
                if raw.contains(&b'\\') {
                    self.token(Token::Text(&serde_json::from_slice::<String>(v.raw).ok()?));
                } else {
                    self.token(Token::Text(std::str::from_utf8(raw).ok()?));
                }
            }
            b'f' => self.token(Token::False),
            b't' => self.token(Token::True),
            b'n' => self.token(Token::Null),
            _ => {
                let text = std::str::from_utf8(v.raw).ok()?;
                if let Ok(n) = text.parse::<i64>()
                    && n.unsigned_abs() < 1 << 53
                {
                    self.token(Token::Int(n));
                } else {
                    let n = text.parse::<f64>().ok()?;
                    if !n.is_finite() {
                        return None;
                    }
                    self.token(Token::Float(n));
                }
            }
        }
        Some(())
    }
}
