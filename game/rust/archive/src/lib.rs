//! Read T7v3 deltas in parent order. A branch belongs to one request and
//! one perspective. The reader retains only the last immutable state and
//! the current response. The engine still validates every move and caption.
mod ffi;
mod project;
mod reader;
mod state;
mod visibility;

use project::Projector;
pub use reader::{Error, digest};
use reader::{Reader, Verification};
use state::Node;
use std::io::Write;

#[derive(Clone, Copy)]
pub enum Purpose {
    Recover,
    Playback { viewer_bit: u8 },
}

pub struct Branch {
    purpose: Purpose,
    reader: Reader,
    generation: u32,
    output: Vec<u8>,
}

const MAX_BYTES: usize = 8 * 1024 * 1024;

fn int(input: &mut &[u8]) -> Result<i32, Error> {
    let (b, rest) = input.split_first_chunk::<4>().ok_or(Error::Invalid)?;
    *input = rest;
    Ok(i32::from_le_bytes(*b))
}

fn header(saved: &Node, out: &mut Vec<u8>, head: bool) {
    out.push(b'{');
    for field in ["playback", "caption", "offer", "build"]
        .into_iter()
        .take(if head { 4 } else { 2 })
    {
        if let Some(value) = saved.get(field) {
            if field != "playback" {
                out.push(b',');
            }
            out.push(b'"');
            out.extend_from_slice(field.as_bytes());
            out.extend_from_slice(b"\":");
            value.write(out);
        }
    }
    out.push(b'}');
}

impl Branch {
    pub fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            reader: Reader::new(),
            generation: 0,
            output: Vec::new(),
        }
    }

    /// Input rows are little-endian (revision, parent, length, bytes).
    /// Return `[rows, board pool, verified count, verify µs, digest µs]`.
    /// Readers must discard the branch on failure, never retry in place.
    pub fn batch(&mut self, mut input: &[u8], last: bool) -> Result<&[u8], Error> {
        if input.is_empty() || self.generation >= (1 << 24) {
            return Err(Error::Invalid);
        }
        if input.len() > MAX_BYTES {
            return Err(Error::Unsupported);
        }
        let mut projector = match self.purpose {
            Purpose::Recover => None,
            Purpose::Playback { viewer_bit } => Some(Projector::new(viewer_bit, self.generation)),
        };
        self.generation += 1;
        let mut stats = Verification::default();
        self.output.clear();
        self.output.extend_from_slice(b"[[");
        while !input.is_empty() {
            let rev = i64::from(int(&mut input)?);
            let parent = i64::from(int(&mut input)?);
            let size = int(&mut input)? as usize;
            let (frame, rest) = input.split_at_checked(size).ok_or(Error::Invalid)?;
            input = rest;
            let row = self.reader.read(rev, parent, frame)?;
            let head = projector.is_none() && last && input.is_empty();
            self.output.push(b'[');
            header(&row.saved, &mut self.output, head);
            if let Some(p) = &mut projector {
                // Preference deltas advance state without becoming visible
                // replay steps. Verify each visible position before projection.
                if !row.preference {
                    self.reader.verify(&row, rev, &mut stats)?;
                    let id = p.push(&row.state).map_err(|error| match error {
                        project::MISSING => Error::MissingPerspective,
                        _ => Error::Invalid,
                    })?;
                    write!(&mut self.output, ",{id}").unwrap();
                    if let Some(at) = row.state.get("recordedAt") {
                        self.output.push(b',');
                        at.write(&mut self.output);
                    }
                }
            } else if head {
                self.reader.verify(&row, rev, &mut stats)?;
                self.output.push(b',');
                row.state.write(&mut self.output);
            }
            self.output.push(b']');
            if !input.is_empty() {
                self.output.push(b',');
            }
            if self.output.len() + projector.as_ref().map_or(0, Projector::bytes) > MAX_BYTES {
                return Err(Error::Unsupported);
            }
        }
        self.output.extend_from_slice(b"],");
        match projector.as_mut() {
            Some(p) => self.output.extend_from_slice(&p.drain()),
            None => self.output.extend_from_slice(b"[]"),
        }
        write!(
            &mut self.output,
            ",{},{},{}]",
            stats.count,
            stats.elapsed.as_micros(),
            stats.digest.as_micros()
        )
        .unwrap();
        Ok(&self.output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use serde_json::{Value, json};

    // Compute the expected hash independently from the reader. The fixture
    // uses ASCII keys, so sorting also works with Serde's preserve_order.
    fn row(rev: i32, parent: i32, change: impl FnOnce(&mut Value)) -> Vec<u8> {
        let state = json!({"facts":{"audience":3,"board":{"x":{"$v":[1,"secret",2,-3]}}}});
        let mut frame = json!({
            "formatVersion":3, "playback":if rev == 0 {json!({"kind":"opening"})}
                else {json!({"actor":"corp","kind":"keep"})},
            "rev":rev, "reversible":true, "state":state,
        });
        if parent >= 0 {
            frame["base"] = parent.into();
        }
        frame.sort_all_objects();
        let hash = digest(&serde_json::to_vec(&frame).unwrap());
        let fields = frame.as_object_mut().unwrap();
        fields.remove("rev");
        fields.remove("state");
        frame["hash"] = hash.into();
        frame["delta"] = if rev == 0 { json!([state]) } else { json!([]) };
        change(&mut frame);
        let mut encoder = ZlibEncoder::new(b"T7\x03".to_vec(), Compression::fast());
        serde_json::to_writer(&mut encoder, &frame).unwrap();
        let frame = encoder.finish().unwrap();
        let mut data = rev.to_le_bytes().to_vec();
        data.extend_from_slice(&parent.to_le_bytes());
        data.extend_from_slice(&(frame.len() as i32).to_le_bytes());
        data.extend_from_slice(&frame);
        data
    }

    #[test]
    fn each_batch_has_a_fresh_projection_pool_on_a_gapped_branch() {
        let mut branch = Branch::new(Purpose::Playback { viewer_bit: 2 });
        for (rev, parent) in [(0, -1), (4, 0), (7, 4)] {
            let bytes = branch.batch(&row(rev, parent, |_| {}), rev == 7).unwrap();
            let reply: Value = serde_json::from_slice(bytes).unwrap();
            assert_eq!(reply[1], json!([{"x":[-3]}]));
            assert_eq!(reply[2], 1);
        }
    }

    #[test]
    fn recovery_checks_headers_parents_timestamps_and_destination_digest() {
        let opening = row(0, -1, |_| {});
        let bad = [
            row(1, 0, |f| f["offer"] = "bad".into()),
            row(1, 0, |f| f["reversible"] = false.into()),
            row(2, 1, |_| {}),
            row(1, 0, |f| {
                f["delta"] = json!({"recordedAt":[8_640_000_000_000_001i64]})
            }),
            row(1, 0, |f| f["delta"] = json!({"engine":[{}]})),
            row(1, 0, |f| f["delta"] = json!({"facts":[{}]})),
            row(1, 0, |f| f["delta"] = json!({"playbackOnly":[false]})),
            vec![0; 3],
        ];
        for bytes in bad {
            let mut branch = Branch::new(Purpose::Recover);
            branch.batch(&opening, false).unwrap();
            assert_eq!(branch.batch(&bytes, true), Err(Error::Invalid));
        }
    }
}
