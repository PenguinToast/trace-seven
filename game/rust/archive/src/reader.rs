use crate::state::{Node, apply};
use crate::{history::Position, wire::MAX_ROW};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::{Decompress, FlushDecompress, Status};
use std::cell::Cell;
use std::time::{Duration, Instant};

pub fn digest(json: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(digest_bytes(json))
}

pub fn digest_bytes(json: &[u8]) -> [u8; 32] {
    #[cfg(target_os = "macos")]
    if let Ok(len) = u32::try_from(json.len()) {
        unsafe extern "C" {
            fn CC_SHA256(src: *const u8, len: u32, dest: *mut u8) -> *mut u8;
        }
        let mut bytes = [0; 32];
        // Source and digest buffers live for this synchronous call.
        unsafe {
            CC_SHA256(json.as_ptr(), len, bytes.as_mut_ptr());
        }
        return bytes;
    }
    use sha2::{Digest, Sha256};
    Sha256::digest(json).into()
}

fn canonical_position(
    rev: i64,
    saved: &Node,
    state: &Node,
    out: &mut Vec<u8>,
    budget: &Cell<usize>,
) {
    out.clear();
    out.push(b'{');
    for field in crate::wire::POSITION_FIELDS {
        let value = match field {
            "rev" => None,
            "state" => Some(state),
            _ => {
                let Some(v) = saved.get(field) else {
                    continue;
                };
                Some(v)
            }
        };
        if out.len() > 1 {
            out.push(b',');
        }
        out.push(b'"');
        out.extend_from_slice(field.as_bytes());
        out.extend_from_slice(b"\":");
        if let Some(v) = value {
            v.canonical(out, budget);
        } else {
            serde_json::to_writer(&mut *out, &rev).unwrap();
        }
    }
    out.push(b'}');
}

// Limits on native scratch space, not on the on-disk format. A caller can
// retry a branch with the old reader when a historic row exceeds them.
const MAX_STATE: usize = 8 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum Error {
    Invalid,
    Unsupported,
    MissingPerspective,
    MissingRevision,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid or incomplete recording",
            Self::Unsupported => "unsupported recording representation or size",
            Self::MissingPerspective => "recording lacks this perspective",
            Self::MissingRevision => "revision is absent from this branch",
        })
    }
}
impl std::error::Error for Error {}

pub(crate) enum Read {
    History,
    Playback,
    Recovery { head: bool },
}

pub(crate) struct Step {
    pub header: Node,
    pub position: Option<Position>,
}

#[derive(Default)]
pub struct Verification {
    pub count: usize,
    pub elapsed: Duration,
    pub digest: Duration,
}

pub struct Reader {
    prev: Option<(i64, Node)>,
    inflater: Decompress,
    raw: Vec<u8>,
    canonical: Vec<u8>,
    cache_budget: Cell<usize>,
}

struct Row {
    pub saved: Node,
    pub state: Node,
    pub preference: bool,
}

fn token(v: &Node, size: usize) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == size
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    })
}

impl Reader {
    pub fn new() -> Self {
        Self {
            prev: None,
            inflater: Decompress::new(true),
            raw: vec![0; 32768],
            canonical: Vec::new(),
            cache_budget: Cell::new(8 * 1024 * 1024),
        }
    }

    pub(crate) fn inflate(&mut self, frame: &[u8]) -> Result<Node, Error> {
        let saved = self.decode_frame(frame)?;
        // Optional envelope metadata is opaque. No mandatory extensions
        // exist yet. Never ignore a requirement, even for skipped revisions.
        if saved.get("formatVersion").and_then(Node::as_i64) != Some(3)
            || saved
                .get("requires")
                .is_some_and(|v| !matches!(v.as_array(), Some([])))
        {
            return Err(Error::Invalid);
        }
        Ok(saved)
    }

    fn decode_frame(&mut self, frame: &[u8]) -> Result<Node, Error> {
        let (bytes, version) = match frame {
            [b'T', b'7', 3, bytes @ ..] => (bytes, 3),
            [b'T', b'7', 4, 0, raw @ ..] => return crate::packed::decode(raw),
            [b'T', b'7', 5, 0, raw @ ..] => return crate::native::decode(raw),
            [b'T', b'7', v @ (4 | 5), 1, bytes @ ..] => (bytes, *v),
            _ => return Err(Error::Invalid),
        };
        self.inflater.reset(true);
        loop {
            let start = self.inflater.total_in() as usize;
            let written = self.inflater.total_out() as usize;
            let status = self
                .inflater
                .decompress(
                    &bytes[start..],
                    &mut self.raw[written..],
                    FlushDecompress::None,
                )
                .map_err(|_| Error::Invalid)?;
            let len = self.inflater.total_out() as usize;
            if status == Status::StreamEnd {
                if version != 3 {
                    if self.inflater.total_in() != bytes.len() as u64 {
                        return Err(Error::Invalid);
                    }
                    if version == 5 {
                        return crate::native::decode(&self.raw[..len]);
                    }
                    return crate::packed::decode(&self.raw[..len]);
                }
                // Older JavaScript strings may include isolated UTF-16
                // surrogates unsupported by Serde. Let the original checked
                // reader handle those or report malformed JSON.
                return serde_json::from_slice(&self.raw[..len]).map_err(|_| Error::Unsupported);
            }
            if len == self.raw.len() {
                if len >= MAX_ROW {
                    return Err(Error::Unsupported);
                }
                self.raw.resize(len * 2, 0);
            } else if self.inflater.total_in() as usize == start && len == written {
                return Err(Error::Invalid);
            }
        }
    }

    /// Advance only after all requested checks succeed. The native history
    /// verifies every revision. A streaming consumer can skip positions it
    /// never exposes, but receives no state for such steps.
    pub fn advance(
        &mut self,
        rev: i32,
        parent: i32,
        frame: &[u8],
        mode: Read,
        stats: &mut Verification,
    ) -> Result<Step, Error> {
        let row = self.read(rev.into(), parent.into(), frame)?;
        let selected = match mode {
            Read::History => true,
            Read::Playback => !row.preference,
            Read::Recovery { head } => head,
        };
        if selected {
            self.verify(&row, rev.into(), stats)?;
        }
        if matches!(mode, Read::History) {
            crate::history::validate(&row.saved, &row.state)?;
        }
        // Retain only the move, never the entire delta or private caption.
        let playback = row.saved.get("playback").ok_or(Error::Invalid)?.clone();
        let offer = row.saved.get("offer").cloned();
        self.prev = Some((rev.into(), row.state.clone()));
        Ok(Step {
            header: row.saved,
            position: selected.then_some(Position {
                rev,
                parent,
                state: row.state,
                playback,
                offer,
            }),
        })
    }

    fn read(&mut self, rev: i64, parent: i64, frame: &[u8]) -> Result<Row, Error> {
        let saved = self.inflate(frame)?;
        let delta = saved.get("delta").ok_or(Error::Invalid)?;
        let base = saved.get("base");
        let kind = saved
            .get("playback")
            .and_then(|p| p.get("kind"))
            .and_then(Node::as_str)
            .ok_or(Error::Invalid)?;
        let preference = kind == "preference";
        if saved.get("reversible").and_then(Node::as_bool).is_none()
            || !saved.get("hash").is_some_and(|v| token(v, 43))
            || saved.get("offer").is_some_and(|v| !token(v, 22))
            || (kind == "opening") != (rev == 0)
        {
            return Err(Error::Invalid);
        }
        let old = if let Some((last, state)) = &self.prev {
            if *last != parent
                || rev <= parent
                || base.and_then(Node::as_i64) != Some(parent)
                || (delta.as_object().is_none() && !matches!(delta.as_array(), Some([])))
            {
                return Err(Error::Invalid);
            }
            Some(state)
        } else {
            if rev != 0 || parent != -1 || base.is_some() || !matches!(delta.as_array(), Some([_]))
            {
                return Err(Error::Invalid);
            }
            None
        };
        let state = apply(old, delta).map_err(|_| Error::Invalid)?;
        if state.weight() > MAX_STATE {
            return Err(Error::Unsupported);
        }
        let engine = state.get("engine").is_some();
        if state.get("facts").and_then(Node::as_object).is_none()
            || state.get("engine").is_some_and(|v| v.as_object().is_none())
            || engine && old.is_some_and(|o| o.get("engine").is_none())
            || state
                .get("playbackOnly")
                .is_some_and(|p| engine || p.as_bool() != Some(true))
            || state
                .get("recordedAt")
                .is_some_and(|v| !matches!(v.as_i64(), Some(0..=8_640_000_000_000_000)))
        {
            return Err(Error::Invalid);
        }
        Ok(Row {
            saved,
            state,
            preference,
        })
    }

    fn verify(&mut self, row: &Row, rev: i64, stats: &mut Verification) -> Result<(), Error> {
        let start = Instant::now();
        canonical_position(
            rev,
            &row.saved,
            &row.state,
            &mut self.canonical,
            &self.cache_budget,
        );
        let encoded = Instant::now();
        if row.saved.get("hash").and_then(Node::as_str) != Some(&digest(&self.canonical)) {
            return Err(Error::Invalid);
        }
        stats.count += 1;
        stats.digest += encoded.elapsed();
        stats.elapsed += start.elapsed();
        Ok(())
    }
}
