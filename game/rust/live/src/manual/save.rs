//! Private, authenticated decision checkpoints. A wire revision
//! is monotone across rewinds, while the interpreter's decision number can go
//! backwards. Bind the immutable step ID, never the mutable wire revision.
//! V1 is independent. V2 needs just the immutable V1 opening, never a chain
//! of previous moves or abandoned branches.
use super::{Game, ManualMatch, card};
use flate2::{Compress, Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fmt,
    io::Write,
    sync::{Arc, LazyLock},
};
use subtle::ConstantTimeEq;
use trace7_entropy::tag;

const V1: &[u8] = b"T7G\x01";
const V2: &[u8] = b"T7G\x02";
const WINDOW: usize = 32 * 1024;
const MAX: usize = 2 * 1024 * 1024;
const HEADER: usize = 4 + 4 + 32;

// Numeric print references are positions in the simulator's sorted registry.
// Refuse a registry mismatch, even when two versions have the same length.
static PRINTS: LazyLock<[u8; 32]> = LazyLock::new(|| {
    let ids = (1..=trace7_sim::catalog::count())
        .map(|i| card(i as u16).id.as_bytes())
        .collect::<Vec<_>>();
    tag(b"", b"print-order", &ids)
});

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Limit,
    Corrupt,
    Unsupported,
}
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Limit => "Checkpoint limit exceeded",
            Self::Corrupt => "Invalid checkpoint",
            Self::Unsupported => "Unsupported checkpoint version or print registry",
        })
    }
}
impl std::error::Error for Failure {}

// Named maps let older readers skip new metadata. New interpretation rules
// require a bit in 'requires' or a new envelope version.
#[derive(Serialize, Deserialize)]
struct Position<G, A> {
    #[serde(default)]
    requires: u64,
    prints: [u8; 32],
    decision: u64,
    game: G,
    annotation: A,
}

pub struct Binding<'a> {
    pub key: &'a [u8; 32],
    pub id: &'a str,
    pub seed: &'a str,
    pub formats: [&'a str; 2],
    pub step: u32,
}

/// The authenticated opening's last DEFLATE window. Keep these private
/// bytes inside the server. No keys or seed are retained.
#[derive(Clone)]
pub struct Anchor {
    dictionary: Arc<[u8]>,
    signature: [u8; 32],
    scope: [u8; 32],
}

impl Binding<'_> {
    fn scope(&self) -> [&[u8]; 4] {
        [
            self.id.as_bytes(),
            self.seed.as_bytes(),
            self.formats[0].as_bytes(),
            self.formats[1].as_bytes(),
        ]
    }

    fn sign(&self, len: &[u8], body: &[u8], base: Option<&Anchor>) -> [u8; 32] {
        let [id, seed, corp, runner] = self.scope();
        let step = self.step.to_be_bytes();
        match base {
            None => tag(
                self.key,
                b"checkpoint",
                &[V1, id, seed, corp, runner, &step, len, body],
            ),
            Some(a) => tag(
                self.key,
                b"checkpoint",
                &[V2, id, seed, corp, runner, &step, len, body, &a.signature],
            ),
        }
    }

    /// Authenticate the exact opening bytes before using them as a dictionary.
    /// No decoding and re-encoding of the game or its annotation is involved.
    pub fn anchor(&self, frame: &[u8]) -> Result<Anchor, Failure> {
        if self.step != 0 {
            return Err(Failure::Corrupt);
        }
        let raw = self.inflate(frame, None)?;
        Ok(Anchor {
            dictionary: Arc::from(&raw[raw.len().saturating_sub(WINDOW)..]),
            signature: frame[8..HEADER].try_into().unwrap(),
            scope: tag(self.key, b"checkpoint-anchor", &self.scope()),
        })
    }

    pub fn save<A: Serialize>(
        &self,
        game: &ManualMatch,
        annotation: &A,
    ) -> Result<Vec<u8>, Failure> {
        self.encode(game, annotation, None)
    }

    /// Write an independently seekable frame against the original opening.
    pub fn save_with<A: Serialize>(
        &self,
        game: &ManualMatch,
        annotation: &A,
        base: &Anchor,
    ) -> Result<Vec<u8>, Failure> {
        // Do not persist an unreadable step if a caller mixed up two matches.
        if self.step == 0
            || !bool::from(
                base.scope
                    .ct_eq(&tag(self.key, b"checkpoint-anchor", &self.scope())),
            )
        {
            return Err(Failure::Corrupt);
        }
        self.encode(game, annotation, Some(base))
    }

    fn encode<A: Serialize>(
        &self,
        game: &ManualMatch,
        annotation: &A,
        base: Option<&Anchor>,
    ) -> Result<Vec<u8>, Failure> {
        self.pack(
            &Position {
                requires: 0,
                prints: *PRINTS,
                decision: game.revision,
                game: &game.game,
                annotation,
            },
            base,
        )
    }

    fn pack(&self, position: &impl Serialize, base: Option<&Anchor>) -> Result<Vec<u8>, Failure> {
        let mut raw = Vec::with_capacity(8192);
        ciborium::into_writer(position, &mut raw).map_err(|_| Failure::Corrupt)?;
        if raw.len() > MAX {
            return Err(Failure::Limit);
        }
        // V2 uses raw DEFLATE. The authenticated envelope already binds
        // the complete stream and dictionary, including its original length.
        let mut compressor = Compress::new(Compression::fast(), base.is_none());
        if let Some(a) = base {
            compressor
                .set_dictionary(&a.dictionary)
                .map_err(|_| Failure::Corrupt)?;
        }
        let mut encoder = ZlibEncoder::new_with_compress(vec![0; HEADER], compressor);
        encoder.write_all(&raw).map_err(|_| Failure::Corrupt)?;
        let mut out = encoder.finish().map_err(|_| Failure::Corrupt)?;
        if out.len() > MAX + HEADER {
            return Err(Failure::Limit);
        }
        let len = (raw.len() as u32).to_be_bytes();
        let mac = self.sign(&len, &out[HEADER..], base);
        out[..4].copy_from_slice(if base.is_some() { V2 } else { V1 });
        out[4..8].copy_from_slice(&len);
        out[8..HEADER].copy_from_slice(&mac);
        Ok(out)
    }

    pub fn restore<A: DeserializeOwned>(&self, frame: &[u8]) -> Result<(ManualMatch, A), Failure> {
        self.decode(&self.inflate(frame, None)?)
    }

    /// Both independent v1 and anchored v2 frames may appear on one branch.
    pub fn restore_with<A: DeserializeOwned>(
        &self,
        frame: &[u8],
        base: &Anchor,
    ) -> Result<(ManualMatch, A), Failure> {
        self.decode(&self.inflate(frame, Some(base))?)
    }

    fn inflate(&self, frame: &[u8], base: Option<&Anchor>) -> Result<Vec<u8>, Failure> {
        let (header, body) = frame.split_at_checked(HEADER).ok_or(Failure::Corrupt)?;
        let base = match &header[..4] {
            V1 => None,
            V2 if self.step != 0 => Some(base.ok_or(Failure::Unsupported)?),
            _ => return Err(Failure::Unsupported),
        };
        let len = u32::from_be_bytes(header[4..8].try_into().unwrap()) as usize;
        if len > MAX || body.len() > MAX {
            return Err(Failure::Limit);
        }
        let mac = self.sign(&header[4..8], body, base);
        if !bool::from(mac.ct_eq(&header[8..])) {
            return Err(Failure::Corrupt);
        }
        let mut d = Decompress::new(base.is_none());
        if let Some(a) = base {
            d.set_dictionary(&a.dictionary)
                .map_err(|_| Failure::Corrupt)?;
        }
        let mut raw = Vec::with_capacity(len + 1);
        let end = d
            .decompress_vec(body, &mut raw, FlushDecompress::Finish)
            .map_err(|_| Failure::Corrupt)?;
        if end != Status::StreamEnd || raw.len() != len || d.total_in() != body.len() as u64 {
            return Err(Failure::Corrupt);
        }
        Ok(raw)
    }

    fn decode<A: DeserializeOwned>(&self, mut input: &[u8]) -> Result<(ManualMatch, A), Failure> {
        let mut p: Position<Box<Game>, A> =
            ciborium::from_reader(&mut input).map_err(|_| Failure::Corrupt)?;
        if !input.is_empty() {
            return Err(Failure::Corrupt);
        }
        if p.requires != 0 || p.prints != *PRINTS {
            return Err(Failure::Unsupported);
        }
        p.game
            .bind_checkpoint(self.seed, self.formats[0], self.formats[1])
            .map_err(|_| Failure::Unsupported)?;
        let mut menu = Vec::new();
        if p.game.winner.is_none() {
            p.game.actions(&mut menu);
            if menu.is_empty() {
                return Err(Failure::Corrupt);
            }
        }
        Ok((
            ManualMatch {
                game: *p.game,
                menu,
                revision: p.decision,
            },
            p.annotation,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::{Side, registered};
    fn deal() -> ManualMatch {
        ManualMatch::new(
            "test",
            registered("built").unwrap(),
            registered("conduit").unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn anchored_steps_resume_independently_across_mulligans_and_mixed_versions() {
        let opening = Binding {
            key: &[13; 32],
            id: "a",
            seed: "test",
            formats: ["system_gateway"; 2],
            step: 0,
        };
        let mut game = deal();
        let initial = opening.save(&game, &"opening").unwrap();
        let base = opening.anchor(&initial).unwrap();
        assert_eq!(
            opening.restore_with::<String>(&initial, &base).unwrap().1,
            "opening"
        );
        let mut binding = Binding { step: 7, ..opening };
        let mut resume: Option<ManualMatch> = None;
        for kind in ["mulligan", "mulligan", "continue", "continue"] {
            let seat = game.game.side;
            let choice = game.menu.iter().position(|a| a.kind == kind).unwrap();
            game.apply(seat, game.revision, choice).unwrap();
            if let Some(mut previous) = resume.take() {
                previous.apply(seat, previous.revision, choice).unwrap();
                assert_eq!(game.view(seat), previous.view(seat));
            }
            let v1 = binding.save(&game, &kind).unwrap();
            let v2 = binding.save_with(&game, &kind, &base).unwrap();
            assert_eq!(&v2[..4], V2);
            assert!(v2.len() < v1.len());
            for frame in [&v1, &v2] {
                let (resumed, label): (_, String) = binding.restore_with(frame, &base).unwrap();
                assert_eq!(label, kind);
                assert_eq!(resumed.revision, game.revision);
                for s in [Side::Corp, Side::Runner] {
                    assert_eq!(resumed.view(s), game.view(s));
                }
                resume = Some(resumed);
            }
            binding.step += 3;
        }
    }

    #[test]
    fn opening_mac_binds_the_whole_record_even_when_dictionary_bytes_match() {
        let opening = Binding {
            key: &[13; 32],
            id: "a",
            seed: "test",
            formats: ["system_gateway"; 2],
            step: 0,
        };
        let next = Binding { step: 1, ..opening };
        let game = deal();
        // Different authenticated annotations, identical last 32 KiB.
        let tail = "data".repeat(WINDOW / 4);
        let mut initial = opening.save(&game, &(1, &tail)).unwrap();
        let base = opening.anchor(&initial).unwrap();
        let other = opening
            .anchor(&opening.save(&game, &(2, &tail)).unwrap())
            .unwrap();
        assert_eq!(base.dictionary.len(), WINDOW);
        assert_eq!(base.dictionary, other.dictionary);
        assert!(next.anchor(&initial).is_err());
        initial[8] ^= 1;
        assert!(opening.anchor(&initial).is_err());
        assert!(opening.save_with(&game, &(), &base).is_err());
        let wrong = Binding { id: "b", ..next };
        assert!(wrong.save_with(&game, &(), &base).is_err());
        let mut v2 = next.save_with(&game, &(), &base).unwrap();
        assert!(next.restore_with::<()>(&v2, &base).is_ok());
        assert!(next.restore::<()>(&v2).is_err());
        assert!(opening.anchor(&v2).is_err());
        assert!(opening.restore_with::<()>(&v2, &base).is_err());
        assert!(wrong.restore_with::<()>(&v2, &base).is_err());
        assert!(next.restore_with::<()>(&v2, &other).is_err());
        v2[..4].copy_from_slice(V1);
        assert_eq!(
            next.restore_with::<()>(&v2, &base).err(),
            Some(Failure::Corrupt)
        );
    }
    #[test]
    fn additive_fields_are_ignored_but_required_semantics_and_substitution_fail() {
        let binding = Binding {
            key: &[13; 32],
            id: "a",
            seed: "test",
            formats: ["system_gateway"; 2],
            step: 3,
        };
        let mut game = deal();
        game.apply(Side::Corp, 0, 1).unwrap();
        let snapshot = game.game.clone();
        let saved = Position {
            requires: 0,
            prints: *PRINTS,
            decision: 1,
            game: &snapshot,
            annotation: (),
        };
        let mut extended = ciborium::Value::serialized(&saved).unwrap();
        extended
            .as_map_mut()
            .unwrap()
            .push(("future".into(), ciborium::Value::Array(vec![true.into()])));
        let mut bytes = binding.pack(&extended, None).unwrap();
        let (mut resumed, ()) = binding.restore(&bytes).unwrap();
        for s in [Side::Corp, Side::Runner] {
            assert_eq!(game.view(s), resumed.view(s));
        }
        resumed.apply(Side::Runner, 1, 1).unwrap();
        game.apply(Side::Runner, 1, 1).unwrap();
        assert_eq!(game.view(Side::Runner), resumed.view(Side::Runner));
        for wrong in [
            Binding { step: 4, ..binding },
            Binding { id: "b", ..binding },
            Binding {
                seed: "other",
                ..binding
            },
        ] {
            assert_eq!(wrong.restore::<()>(&bytes).err(), Some(Failure::Corrupt));
        }
        *bytes.last_mut().unwrap() ^= 1;
        assert_eq!(binding.restore::<()>(&bytes).err(), Some(Failure::Corrupt));
        let newer = binding
            .pack(
                &Position {
                    requires: 1,
                    ..saved
                },
                None,
            )
            .unwrap();
        assert_eq!(
            binding.restore::<()>(&newer).err(),
            Some(Failure::Unsupported)
        );
    }
}
