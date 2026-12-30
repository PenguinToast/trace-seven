//! Version, decoded CBOR length, MAC, logical parent step, payload.
//! Integers are big-endian u32. Both versions authenticate the parent
//! step. An opening is an independently readable V3 zlib key. Subsequent
//! positions are V4 patches bound to the exact parent MAC.
use super::*;

#[cfg(test)]
mod tests;

const KEY: &[u8] = b"T7R\x03";
const DELTA: &[u8] = b"T7R\x04";
const RAW: u8 = 0;
const DEFLATE: u8 = 1;
const PREFIX: usize = HEADER + 4;
const NO_PARENT: u32 = u32::MAX;

/// Bound recovery work even for local games with no move quota. This covers
/// the hosted limit of 4,000 decisions plus a final concession without any
/// extra full frames. A longer local branch starts a fresh chain at the cap.
pub const MAX_DELTAS: u32 = 4096;

/// Private authenticated bytes, shared across a transaction. Never include
/// them in annotations, projections or logs. A frame retains no ancestors.
#[derive(Clone)]
pub struct Frame(Arc<Verified>);

struct Verified {
    step: u32,
    parent: Option<u32>,
    depth: u32,
    scope: [u8; 32],
    signature: [u8; 32],
    base_signature: Option<[u8; 32]>,
    raw: Vec<u8>,
}

impl Frame {
    /// Prefix for archive queries that walk only the physical delta chain.
    pub const DELTA_PREFIX: &'static [u8] = DELTA;

    /// Maximum size of a single stored record, including its header.
    pub const MAX_ENCODED_BYTES: usize = HEADER + MAX;

    /// Retained bytes for cache budgeting. Each clone shares the same
    /// allocation and its capacity, including the two Arc counters.
    pub fn heap_size(&self) -> usize {
        size_of::<Verified>() + 2 * size_of::<usize>() + self.0.raw.capacity()
    }

    /// Check the exact match, deal, formats, key and step before using a
    /// cached frame. Storage still has to verify the row has not changed.
    pub fn matches_scope(&self, binding: &Binding<'_>) -> bool {
        self.step() == binding.step && bool::from(binding.frame_scope().ct_eq(&self.0.scope))
    }

    /// Authenticate a cached position against its current stored bytes.
    /// Retaining the immediate base MAC lets us check the complete patch
    /// without walking the branch or inflating its payload a second time.
    pub fn matches_wire(&self, binding: &Binding<'_>, bytes: &[u8]) -> bool {
        let Some((header, body)) = bytes.split_at_checked(HEADER) else {
            return false;
        };
        let base = self.0.base_signature.as_ref();
        let version = if base.is_some() { DELTA } else { KEY };
        if body.len() > MAX
            || &header[..4] != version
            || !bool::from(self.0.signature.ct_eq(&header[8..]))
            || !self.matches_scope(binding)
        {
            return false;
        }
        let signature = binding.signature(&header[4..8], body, base);
        bool::from(self.0.signature.ct_eq(&signature))
    }

    pub fn step(&self) -> u32 {
        self.0.step
    }

    /// Logical history link, including at a physical key frame.
    pub fn parent(&self) -> Option<u32> {
        self.0.parent
    }

    /// Routing hint only. The version is authenticated by the reader.
    pub fn is_delta(bytes: &[u8]) -> bool {
        bytes.starts_with(DELTA)
    }
}

fn key(raw: &[u8]) -> Result<Vec<u8>, Failure> {
    compress(
        vec![0; PREFIX],
        Compress::new(Compression::fast(), true),
        raw,
    )
}

fn delta(parent: &Frame, raw: &[u8]) -> Result<Vec<u8>, Failure> {
    let patch = patch::encode(&parent.0.raw, raw);
    // Match the reader's bound on the expanded instruction stream, even
    // when a large literal replacement would compress down to a few bytes.
    if patch.len() > MAX {
        return Err(Failure::Limit);
    }
    let mut bytes = vec![0; PREFIX];
    // Small patches are usually offsets and a few changed counters.
    if patch.len() >= 128 {
        bytes.push(DEFLATE);
        bytes.extend_from_slice(&(patch.len() as u32).to_be_bytes());
        bytes = compress(bytes, Compress::new(Compression::fast(), false), &patch)?;
        if bytes.len() < PREFIX + 1 + patch.len() {
            return Ok(bytes);
        }
        bytes.truncate(PREFIX);
    }
    bytes.push(RAW);
    bytes.extend_from_slice(&patch);
    Ok(bytes)
}

fn apply(parent: &Frame, body: &[u8], len: usize) -> Result<Vec<u8>, Failure> {
    let (&codec, patch) = body.split_first().ok_or(Failure::Corrupt)?;
    let inflated;
    let patch = match codec {
        RAW => patch,
        DEFLATE => {
            let (size, stream) = patch.split_at_checked(4).ok_or(Failure::Corrupt)?;
            let size = u32::from_be_bytes(size.try_into().unwrap()) as usize;
            inflated = decompress(Decompress::new(false), stream, size)?;
            &inflated
        }
        _ => return Err(Failure::Unsupported),
    };
    patch::apply(&parent.0.raw, patch, len).ok_or(Failure::Corrupt)
}

impl Binding<'_> {
    fn frame_scope(&self) -> [u8; 32] {
        tag(self.key, b"checkpoint-frame", &self.scope())
    }

    fn check_parent(&self, parent: &Frame) -> Result<(), Failure> {
        if parent.step() >= self.step || !bool::from(self.frame_scope().ct_eq(&parent.0.scope)) {
            return Err(Failure::Corrupt);
        }
        Ok(())
    }

    fn signature(&self, len: &[u8], body: &[u8], base: Option<&[u8; 32]>) -> [u8; 32] {
        let [id, seed, corp, runner] = self.scope();
        let step = self.step.to_be_bytes();
        match base {
            None => tag(
                self.key,
                b"checkpoint",
                &[KEY, id, seed, corp, runner, &step, len, body],
            ),
            Some(signature) => tag(
                self.key,
                b"checkpoint",
                &[DELTA, id, seed, corp, runner, &step, len, body, signature],
            ),
        }
    }

    fn frame(
        &self,
        raw: Vec<u8>,
        signature: [u8; 32],
        parent: Option<u32>,
        base: Option<&Frame>,
    ) -> Frame {
        Frame(Arc::new(Verified {
            step: self.step,
            parent,
            depth: base.map_or(0, |f| f.0.depth + 1),
            scope: base.map_or_else(|| self.frame_scope(), |f| f.0.scope),
            signature,
            base_signature: base.map(|f| f.0.signature),
            raw,
        }))
    }

    /// Pass None for an opening. Save every child as a patch against its
    /// actual parent until the recovery safety bound is reached.
    pub fn save_step<A: Serialize>(
        &self,
        game: &ManualMatch,
        annotation: &A,
        parent: Option<&Frame>,
    ) -> Result<(Vec<u8>, Frame), Failure> {
        self.save_periodic_step(game, annotation, parent, MAX_DELTAS)
    }

    /// Opt in to shorter chains when comparing storage and seek costs.
    /// A limit of 16 permits 16 consecutive patches, then a full position.
    /// A limit of zero writes independent positions throughout.
    pub fn save_periodic_step<A: Serialize>(
        &self,
        game: &ManualMatch,
        annotation: &A,
        parent: Option<&Frame>,
        max_deltas: u32,
    ) -> Result<(Vec<u8>, Frame), Failure> {
        if max_deltas > MAX_DELTAS {
            return Err(Failure::Limit);
        }
        trace7_rules::pay::validate_commitment(game.trusted_game())
            .map_err(|_| Failure::Corrupt)?;
        self.seal(cbor(&snapshot(game, annotation))?, parent, max_deltas)
    }

    fn seal(
        &self,
        raw: Vec<u8>,
        parent: Option<&Frame>,
        max_deltas: u32,
    ) -> Result<(Vec<u8>, Frame), Failure> {
        if let Some(parent) = parent {
            self.check_parent(parent)?;
        }
        // Rewinds can skip many step IDs. Count only authenticated ancestors.
        let base = parent.filter(|frame| frame.0.depth < max_deltas);
        let mut out = match base {
            Some(frame) => delta(frame, &raw)?,
            None => key(&raw)?,
        };
        if out.len() > Frame::MAX_ENCODED_BYTES {
            return Err(Failure::Limit);
        }
        let parent = parent.map(Frame::step);
        out[HEADER..PREFIX].copy_from_slice(&parent.unwrap_or(NO_PARENT).to_be_bytes());
        let len = (raw.len() as u32).to_be_bytes();
        let signature = self.signature(&len, &out[HEADER..], base.map(|f| &f.0.signature));
        out[..4].copy_from_slice(if base.is_some() { DELTA } else { KEY });
        out[4..8].copy_from_slice(&len);
        out[8..HEADER].copy_from_slice(&signature);
        Ok((out, self.frame(raw, signature, parent, base)))
    }

    /// Verify and reconstruct exact CBOR bytes. Intermediate steps need no
    /// game decoding or projected menus, including on a recovery branch.
    pub fn open_step(&self, bytes: &[u8], parent: Option<&Frame>) -> Result<Frame, Failure> {
        let (header, body) = bytes.split_at_checked(HEADER).ok_or(Failure::Corrupt)?;
        let len = u32::from_be_bytes(header[4..8].try_into().unwrap()) as usize;
        if len > MAX || body.len() > MAX {
            return Err(Failure::Limit);
        }
        let base = match &header[..4] {
            KEY => None,
            DELTA => {
                let parent = parent.ok_or(Failure::Corrupt)?;
                self.check_parent(parent)?;
                if parent.0.depth >= MAX_DELTAS {
                    return Err(Failure::Limit);
                }
                Some(parent)
            }
            _ => return Err(Failure::Unsupported),
        };
        let signature = self.signature(&header[4..8], body, base.map(|f| &f.0.signature));
        if !bool::from(signature.ct_eq(&header[8..])) {
            return Err(Failure::Corrupt);
        }
        let (link, payload) = body.split_at_checked(4).ok_or(Failure::Corrupt)?;
        let link = u32::from_be_bytes(link.try_into().unwrap());
        let logical = (link != NO_PARENT).then_some(link);
        if logical.is_some_and(|step| step >= self.step)
            || base.is_some_and(|frame| logical != Some(frame.step()))
        {
            return Err(Failure::Corrupt);
        }
        let raw = match base {
            None => decompress(Decompress::new(true), payload, len)?,
            Some(frame) => apply(frame, payload, len)?,
        };
        Ok(self.frame(raw, signature, logical, base))
    }

    /// The caller establishes head and seat authority. Every mode still
    /// authenticates the branch and binds the recorded position.
    pub fn load_step<A: DeserializeOwned>(
        &self,
        frame: &Frame,
        mode: Mode,
    ) -> Result<(ManualMatch, A), Failure> {
        if !frame.matches_scope(self) {
            return Err(Failure::Corrupt);
        }
        self.decode(&frame.0.raw, mode)
    }

    /// Resume a live decision after binding its legal move menu.
    pub fn resume_step<A: DeserializeOwned>(
        &self,
        frame: &Frame,
    ) -> Result<(ManualMatch, A), Failure> {
        self.load_step(frame, Mode::Resume)
    }

    /// Restore the recorded board for historical playback. The returned
    /// state has no move menu and must not be used to continue a game.
    pub fn read_step<A: DeserializeOwned>(
        &self,
        frame: &Frame,
    ) -> Result<(ManualMatch, A), Failure> {
        self.load_step(frame, Mode::Playback)
    }
}
