//! Read T7 deltas in parent order. [MatchHistory] keeps every verified
//! revision for native recovery. The worker streams one branch and
//! perspective with the same cursor, retaining only its latest state and
//! current response. The engine still validates moves and captions.
mod ffi;
mod history;
mod moves;
pub mod native;
pub mod packed;
pub mod pieces;
mod project;
mod reader;
pub mod resolution;
mod runtime;
mod seat;
mod state;
pub mod timing;
mod visibility;
pub mod wire;

pub use history::{MatchHistory, Position, Viewer};
use project::Projector;
pub use reader::{Error, digest, digest_bytes};
use reader::{Read, Reader, Verification};
pub use runtime::Runtime;
pub use state::Node;
use std::io::Write;

#[derive(Clone, Copy)]
enum Purpose {
    Recover,
    Playback { viewer_bit: u8 },
}

/// A streaming reader for one authorized perspective or trusted recovery.
/// Discard it on error. Never send recovery output to a player.
pub struct Branch {
    purpose: Purpose,
    reader: Reader,
    generation: u32,
    output: Vec<u8>,
}

const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Decode one CBOR or Postcard envelope without advancing a branch.
/// Recovery still checks the logical v3 delta and the position digest.
pub fn unpack_row(frame: &[u8]) -> Option<Vec<u8>> {
    if frame.len() > MAX_BYTES || !matches!(frame, [b'T', b'7', 4 | 5, ..]) {
        return None;
    }
    let node = Reader::new().inflate(frame).ok()?;
    let mut bytes = Vec::with_capacity(frame.len());
    node.write(&mut bytes);
    (bytes.len() <= MAX_BYTES).then_some(bytes)
}

/// Portable recordings skip timing controls. A report only needs this bit
/// from the row header, never a reconstructed board or private move details.
pub fn is_preference(frame: &[u8]) -> Result<bool, Error> {
    Reader::new()
        .inflate(frame)?
        .get("playback")
        .and_then(|p| p.get("kind"))
        .and_then(Node::as_str)
        .map(|kind| kind == "preference")
        .ok_or(Error::Invalid)
}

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
    pub fn recovery() -> Self {
        Self::new(Purpose::Recover)
    }

    pub fn playback(viewer: Viewer) -> Self {
        Self::new(Purpose::Playback {
            viewer_bit: viewer as u8,
        })
    }

    fn new(purpose: Purpose) -> Self {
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
            let rev = int(&mut input)?;
            let parent = int(&mut input)?;
            let size = int(&mut input)? as usize;
            let (frame, rest) = input.split_at_checked(size).ok_or(Error::Invalid)?;
            input = rest;
            let head = projector.is_none() && last && input.is_empty();
            let mode = if projector.is_some() {
                Read::Playback
            } else {
                Read::Recovery { head }
            };
            let row = self.reader.advance(rev, parent, frame, mode, &mut stats)?;
            self.output.push(b'[');
            header(&row.header, &mut self.output, head);
            if let Some(position) = row.position {
                if let Some(p) = &mut projector {
                    let id = p.push(&position.state)?;
                    write!(&mut self.output, ",{id}").unwrap();
                    if let Some(at) = position.state.get("recordedAt") {
                        self.output.push(b',');
                        at.write(&mut self.output);
                    }
                } else {
                    self.output.push(b',');
                    position.state.write(&mut self.output);
                    if let Some(image) = position.engine() {
                        // Build links from the checked image only. They travel
                        // outside the persisted data and never reach playback.
                        let graph = Runtime::load(image)?;
                        // JavaScript enumerates integer keys first, in order.
                        // A rearranged image must fall back to lookup by key.
                        if !graph
                            .pieces
                            .iter()
                            .map(|piece| state::index(piece.key).unwrap_or(u32::MAX))
                            .is_sorted()
                        {
                            return Err(Error::Unsupported);
                        }
                        self.output.push(b',');
                        serde_json::to_writer(&mut self.output, &graph.pieces.bindings())
                            .map_err(|_| Error::Invalid)?;
                    }
                }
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
    fn history_retains_the_last_verified_head_on_a_corrupt_or_unrelated_step() {
        let mut history = MatchHistory::new();
        assert!(matches!(history.head(), Err(Error::MissingRevision)));
        history.push(0, -1, &row(0, -1, |_| {})[12..]).unwrap();
        let corrupt = row(4, 0, |f| f["reversible"] = false.into());
        assert_eq!(history.push(4, 0, &corrupt[12..]), Err(Error::Invalid));
        assert_eq!(history.head().unwrap().revision(), 0);
        history.push(4, 0, &row(4, 0, |_| {})[12..]).unwrap();
        assert_eq!(
            history.push(5, 0, &row(5, 0, |_| {})[12..]),
            Err(Error::Invalid)
        );
        assert!(matches!(history.position(1), Err(Error::MissingRevision)));
        assert_eq!(history.position(0).unwrap().parent(), -1);
        assert_eq!(history.head().unwrap().parent(), 0);
        assert!(history.head().unwrap().engine().is_none());
        assert_eq!(
            history.head().unwrap().project(Viewer::Spectator),
            Err(Error::MissingPerspective)
        );
        assert_eq!(
            history.head().unwrap().trusted_omni(),
            Err(Error::MissingPerspective)
        );
        assert_eq!(
            history
                .positions()
                .map(Position::revision)
                .collect::<Vec<_>>(),
            [0, 4]
        );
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
