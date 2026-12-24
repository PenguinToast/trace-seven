//! Definite-length CBOR for the archive tree. Only map keys may use dictionary indices.
use crate::{
    Error, Node,
    wire::{self, Budget, MAX_SAFE, NAMES},
};
use std::rc::Rc;

/// Decode exactly one tree. Preserve input field order for recovery; the
/// existing canonical writer sorts fields independently for verification.
pub fn decode(data: &[u8]) -> Result<Node, Error> {
    NAMES.with(|names| {
        let mut reader = Decoder {
            data,
            budget: Budget::new(data.len(), names)?,
        };
        let node = reader.value(0)?;
        reader.budget.finish(node, reader.data)
    })
}

struct Decoder<'a> {
    data: &'a [u8],
    budget: Budget<'a>,
}

impl Decoder<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (bytes, rest) = self.data.split_first_chunk().ok_or(Error::Invalid)?;
        self.data = rest;
        Ok(*bytes)
    }

    // Fixed-width count placeholders in the delta writer need not use
    // the shortest encoding. Reserved and indefinite lengths are invalid.
    fn argument(&mut self, head: u8) -> Result<u64, Error> {
        Ok(match head & 31 {
            n @ 0..=23 => n.into(),
            24 => self.take::<1>()?[0].into(),
            25 => u16::from_be_bytes(self.take()?).into(),
            26 => u32::from_be_bytes(self.take()?).into(),
            27 => u64::from_be_bytes(self.take()?),
            _ => return Err(Error::Invalid),
        })
    }

    fn string(&mut self, head: u8) -> Result<Rc<str>, Error> {
        let len = usize::try_from(self.argument(head)?).map_err(|_| Error::Invalid)?;
        let (bytes, rest) = self.data.split_at_checked(len).ok_or(Error::Invalid)?;
        self.data = rest;
        self.budget.charge(len)?;
        Ok(std::str::from_utf8(bytes)
            .map_err(|_| Error::Invalid)?
            .into())
    }

    fn name(&mut self) -> Result<Rc<str>, Error> {
        let [head] = self.take()?;
        match head >> 5 {
            0 => {
                let i = usize::try_from(self.argument(head)?).map_err(|_| Error::Invalid)?;
                self.budget.indexed_key(i)
            }
            3 => self.string(head),
            _ => Err(Error::Invalid),
        }
    }

    fn count(&mut self, head: u8) -> Result<usize, Error> {
        Ok(u32::try_from(self.argument(head)?).map_err(|_| Error::Invalid)? as usize)
    }

    fn object(&mut self, head: u8, depth: usize) -> Result<Node, Error> {
        let n = self.count(head)?;
        let mut fields = self.budget.fields(depth, n, self.data.len())?;
        for _ in 0..n {
            let name = self.name()?;
            fields.push(name, || self.value(depth + 1))?;
        }
        Ok(fields.finish())
    }

    fn value(&mut self, depth: usize) -> Result<Node, Error> {
        let [head] = self.take()?;
        Ok(match head {
            0..=0x3f => {
                let n = self.argument(head)?;
                if n > MAX_SAFE as u64 || (head >= 0x20 && n == MAX_SAFE as u64) {
                    return Err(Error::Invalid);
                }
                Node::Int(if head < 0x20 { n as i64 } else { !(n as i64) })
            }
            0x60..=0x7f => Node::Text(self.string(head)?),
            0x80..=0x9f => {
                let n = self.count(head)?;
                let mut items = self.budget.array(depth, n, self.data.len())?;
                for _ in 0..n {
                    items.push(self.value(depth + 1)?);
                }
                Node::array(items)
            }
            0xa0..=0xbf => return self.object(head, depth),
            0xf4 => Node::Bool(false),
            0xf5 => Node::Bool(true),
            0xf6 => Node::Null,
            0xfb => return wire::float(f64::from_be_bytes(self.take()?)),
            _ => return Err(Error::Invalid),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MAX_BYTES,
        wire::{KEYS, MAX_DEPTH, MAX_ROW},
    };
    use std::cell::Cell;

    fn header(out: &mut Vec<u8>, kind: u8, n: u64) {
        match n {
            0..=23 => out.push(kind | n as u8),
            24..=255 => out.extend_from_slice(&[kind | 24, n as u8]),
            256..=65535 => {
                out.push(kind | 25);
                out.extend_from_slice(&(n as u16).to_be_bytes());
            }
            65536..=0xffff_ffff => {
                out.push(kind | 26);
                out.extend_from_slice(&(n as u32).to_be_bytes());
            }
            _ => {
                out.push(kind | 27);
                out.extend_from_slice(&n.to_be_bytes());
            }
        }
    }

    /// Write an unescaped UTF-8 map key, using its dictionary index if known.
    fn key(out: &mut Vec<u8>, key: &[u8]) {
        if let Some(i) = KEYS.iter().position(|name| name.as_bytes() == key) {
            header(out, 0, i as u64);
        } else {
            header(out, 0x60, key.len() as u64);
            out.extend_from_slice(key);
        }
    }

    fn text(out: &mut Vec<u8>, text: &str) {
        header(out, 0x60, text.len() as u64);
        out.extend_from_slice(text.as_bytes());
    }

    fn integer(out: &mut Vec<u8>, n: i64) {
        if !(-MAX_SAFE..=MAX_SAFE).contains(&n) {
            // Node's JSON visitor represents larger numbers as JS doubles.
            float(out, n as f64);
        } else if n < 0 {
            header(out, 0x20, !n as u64);
        } else {
            header(out, 0, n as u64);
        }
    }

    fn float(out: &mut Vec<u8>, x: f64) {
        out.push(0xfb);
        out.extend_from_slice(&x.to_be_bytes());
    }

    fn array(out: &mut Vec<u8>, count: usize) {
        header(out, 0x80, count as u64);
    }

    fn map(out: &mut Vec<u8>, count: usize) {
        header(out, 0xa0, count as u64);
    }

    #[test]
    fn raw_and_compressed_frames_verify_json_hash_and_reject_trailing_data() {
        use crate::{MatchHistory, digest};
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::Write;

        // Force multiple decompression calls, exercising total_in across
        // buffer growth rather than only the single-chunk case.
        let label = "X".repeat(32768);
        let canonical = serde_json::json!({
            "formatVersion": 3, "playback": {"kind": "opening"}, "rev": 0, "reversible": true,
            "state": {"facts": {"audience": 3, "board": {"label": label}}}
        });
        let mut row = vec![];
        map(&mut row, 5);
        key(&mut row, b"formatVersion");
        integer(&mut row, 3);
        key(&mut row, b"reversible");
        row.push(0xf5);
        key(&mut row, b"hash");
        text(&mut row, &digest(&serde_json::to_vec(&canonical).unwrap()));
        key(&mut row, b"playback");
        map(&mut row, 1);
        key(&mut row, b"kind");
        text(&mut row, "opening");
        key(&mut row, b"delta");
        array(&mut row, 1);
        map(&mut row, 1);
        key(&mut row, b"facts");
        map(&mut row, 2);
        key(&mut row, b"audience");
        integer(&mut row, 3);
        key(&mut row, b"board");
        map(&mut row, 1);
        key(&mut row, b"label");
        text(&mut row, &label);

        let mut raw = b"T7\x04\x00".to_vec();
        raw.extend_from_slice(&row);
        let mut z = ZlibEncoder::new(b"T7\x04\x01".to_vec(), Compression::fast());
        z.write_all(&row).unwrap();
        for mut frame in [raw, z.finish().unwrap()] {
            let mut history = MatchHistory::new();
            frame.push(0);
            assert_eq!(history.push(0, -1, &frame), Err(Error::Invalid));
            assert_eq!(crate::native_frame(&frame), Err(Error::Invalid));
            frame.pop();
            history.push(0, -1, &frame).unwrap();
            let native = crate::native_frame(&frame).unwrap();
            assert!(native.starts_with(b"T7\x05\x01"));
            crate::verify_forest(&[(0, -1, native)]).unwrap();
        }
    }

    #[test]
    fn order_dictionary_and_scalars_match_json_nodes() {
        let mut data = vec![];
        map(&mut data, 3);
        key(&mut data, b"delta");
        array(&mut data, 8);
        data.extend_from_slice(&[0xf4, 0xf5, 0xf6]);
        text(&mut data, "λ\n🍎");
        integer(&mut data, -MAX_SAFE);
        integer(&mut data, MAX_SAFE);
        float(&mut data, -0.);
        float(&mut data, 1e-7);
        key(&mut data, b"2");
        map(&mut data, 0);
        key(&mut data, b"unknownField");
        array(&mut data, 0);
        let input = r#"{"delta":[false,true,null,"λ\n🍎",-9007199254740991,9007199254740991,-0,1e-7],"2":{},"unknownField":[]}"#;
        let expected: Node = serde_json::from_str(input).unwrap();
        let decoded = decode(&data).unwrap();
        let (mut want, mut got) = (vec![], vec![]);
        let keys = |node: &Node| {
            node.as_object()
                .unwrap()
                .iter()
                .map(|(k, _)| k.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&decoded), keys(&expected));
        expected.canonical(&mut want, &Cell::new(0));
        decoded.canonical(&mut got, &Cell::new(0));
        assert_eq!(got, want);
        for n in 0..data.len() {
            assert!(decode(&data[..n]).is_err(), "truncated at {n}");
        }
        data.push(0);
        assert!(decode(&data).is_err());
    }

    #[test]
    fn fixed_width_counts_and_integer_boundaries() {
        let mut data = vec![0xba, 0, 0, 0, 1, 0x61, b'x', 0x99, 0, 1];
        let numbers = [
            0,
            23,
            24,
            255,
            256,
            65535,
            65536,
            0xffff_ffff,
            0x1_0000_0000,
            MAX_SAFE - 1,
        ];
        array(&mut data, 2 * numbers.len());
        for n in numbers {
            integer(&mut data, n);
            integer(&mut data, !n);
        }
        let node = decode(&data).unwrap();
        let items = node.get("x").unwrap().as_array().unwrap()[0]
            .as_array()
            .unwrap();
        for (pair, n) in items.chunks_exact(2).zip(numbers) {
            assert_eq!(pair[0].as_i64(), Some(n));
            assert_eq!(pair[1].as_i64(), Some(!n));
        }
    }

    #[test]
    fn literal_keys_cannot_shadow_indices_or_other_literals() {
        for n in [2, 32] {
            let mut data = vec![];
            map(&mut data, n);
            key(&mut data, KEYS[0].as_bytes());
            assert_eq!(*data.last().unwrap(), 0);
            integer(&mut data, 1);
            for i in 2..n {
                text(&mut data, &format!("?{i}"));
                integer(&mut data, 2);
            }
            text(&mut data, KEYS[0]);
            integer(&mut data, 3);
            assert!(decode(&data).is_err());
        }
        assert!(decode(&[0xa2, 0x60, 0, 0x60, 1]).is_err());
        let mut data = vec![0xa1];
        integer(&mut data, KEYS.len() as i64);
        data.push(0);
        assert!(decode(&data).is_err());
    }

    #[test]
    fn malformed_types_unsafe_numbers_and_excessive_allocations_fail_closed() {
        for bytes in [
            &[0x1c][..],
            &[0x40],
            &[0x61, 0xff],
            &[0x9f, 0xff],
            &[0xbf, 0xff],
            &[0xa1, 0x20, 0],
            &[0xa1, 0xf6, 0],
            &[0xc0, 0],
            &[0xf7],
            &[0xf9, 0, 0],
            &[0xfa, 0, 0, 0, 0],
            &[0x9a, 255, 255, 255, 255],
            &[0xb9, 8, 1],
        ] {
            assert!(decode(bytes).is_err(), "{bytes:?}");
        }
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut bytes = vec![];
            float(&mut bytes, x);
            assert!(decode(&bytes).is_err());
        }
        for (kind, n) in [(0, MAX_SAFE + 1), (0x20, MAX_SAFE)] {
            let mut bytes = vec![];
            header(&mut bytes, kind, n as u64);
            assert!(decode(&bytes).is_err());
        }
        let mut deep = vec![0x81; MAX_DEPTH + 1];
        deep.push(0);
        assert!(decode(&deep[1..]).is_ok());
        assert!(matches!(decode(&deep), Err(Error::Unsupported)));
        deep[MAX_DEPTH] = 0xa0;
        assert!(matches!(
            decode(&deep[..=MAX_DEPTH]),
            Err(Error::Unsupported)
        ));
        let count = MAX_BYTES / size_of::<Node>();
        let mut huge = vec![];
        array(&mut huge, count);
        huge.resize(huge.len() + count, 0);
        assert!(matches!(decode(&huge), Err(Error::Unsupported)));
        let mut text_row = vec![];
        text(&mut text_row, &"a".repeat(MAX_ROW - 5));
        assert!(decode(&text_row).is_ok());
        text_row.push(0);
        assert!(matches!(decode(&text_row), Err(Error::Unsupported)));
    }
}
