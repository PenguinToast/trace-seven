//! Private, authenticated decision checkpoints. A wire revision
//! is monotone across rewinds, while the interpreter's decision number can go
//! backwards. Bind the immutable step ID, never the mutable wire revision.
//! Independent named CBOR positions are the ground truth. The step codec
//! applies binary deltas to their exact bytes without invoking the game.
mod patch;
mod step;
use super::{Action, ArchiveOffer, Game, ManualMatch};
use flate2::{Compress, Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fmt, io::Write, sync::Arc};
pub use step::{Frame, MAX_DELTAS};
use subtle::ConstantTimeEq;
use trace7_entropy::tag;

/// A projected board can only be joined to controls from its own materialized
/// game. Two forks can have the same deal, decision number and active player.
/// Give each load and clone its own identity, allocated only on first use.
#[derive(Default)]
pub(super) struct Instance(std::sync::OnceLock<Arc<()>>);

impl Clone for Instance {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// Local to a read or write transaction. Neither serialized nor client-visible.
pub struct ProjectionSource {
    instance: Arc<()>,
    revision: u64,
}

impl ProjectionSource {
    pub fn matches(&self, game: &ManualMatch) -> bool {
        self.revision == game.revision()
            && game
                .instance
                .0
                .get()
                .is_some_and(|id| Arc::ptr_eq(id, &self.instance))
    }
}

impl ManualMatch {
    pub fn projection_source(&self) -> ProjectionSource {
        ProjectionSource {
            instance: self.instance.0.get_or_init(|| Arc::new(())).clone(),
            revision: self.revision(),
        }
    }

    /// Canonicalize both sets without changing the order used for play.
    pub fn archive_terms(cards: &[Option<(u32, ArchiveOffer)>]) -> Vec<u8> {
        let mut terms: Vec<_> = cards
            .iter()
            .flatten()
            .map(|(uid, offer)| (*uid, offer.terms()))
            .collect();
        terms.sort_unstable_by_key(|(uid, _)| *uid);
        let mut bytes = Vec::new();
        ciborium::into_writer(&terms, &mut bytes).expect("typed Archives offers");
        bytes
    }

    /// Encode private authorization terms in the caller's reusable scratch.
    /// A decision is encoded once per menu, then each option independently.
    pub fn write_decision(&self, out: &mut Vec<u8>) {
        out.clear();
        ciborium::into_writer(&self.trusted_game().decision_scope(), out).expect("typed decision");
    }

    /// An edited draft can have a different position at the same revision.
    /// Bind author choices to the game, excluding menu order and projections.
    pub fn write_position(&self, out: impl Write) {
        ciborium::into_writer(self.trusted_game().author_position().as_ref(), out)
            .expect("typed position");
    }

    pub fn write_offer(&self, action: &Action, out: &mut Vec<u8>) {
        out.clear();
        write_offer(self.trusted_game(), action, out);
    }

    pub fn write_repeat(&self, action: &Action, out: &mut Vec<u8>) -> Option<()> {
        let terms = self.trusted_game().repeat_terms(action)?;
        out.clear();
        ciborium::into_writer(&terms, out).expect("repeat comparison");
        Some(())
    }

    pub fn write_execution_terms(&self, action: &Action, removals: usize, out: &mut Vec<u8>) {
        out.clear();
        let terms = self.trusted_game().execution_terms_after(action, removals);
        ciborium::into_writer(&terms, out).expect("bound offer");
    }

    /// Persist only the elected commitment, independently of live menu
    /// identity and presentation fields.
    pub fn write_payment_v1(&self, out: impl Write) -> Option<()> {
        let terms = self.trusted_game().payment_v1()?;
        ciborium::into_writer(&terms, out).expect("typed payment commitment");
        Some(())
    }

    pub fn write_payment_v2(&self, out: impl Write) -> Option<()> {
        let terms = self.trusted_game().payment_v2()?;
        ciborium::into_writer(&terms, out).expect("typed payment commitment");
        Some(())
    }
}

/// Private previews of paid windows use the exact same encoding as live
/// menu offers. Write directly into a digest or the caller's byte buffer.
pub fn write_offer(g: &Game, action: &Action, out: impl Write) {
    ciborium::into_writer(&g.offer_terms(action), out).expect("typed offer");
}

/// Commit an action, whether it will run immediately or after another
/// seat passes. Only a pass over alternatives uses the bare offer above.
pub fn write_execution_terms(g: &Game, action: &Action, out: impl Write) {
    ciborium::into_writer(&g.execution_terms(action), out).expect("bound offer");
}

const MAX: usize = 2 * 1024 * 1024;
const HEADER: usize = 4 + 4 + 32;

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
    decision: u64,
    game: G,
    annotation: A,
}

fn snapshot<'a, A>(game: &'a ManualMatch, annotation: &'a A) -> Position<&'a Game, &'a A> {
    Position {
        requires: capabilities(game.trusted_game()),
        decision: game.revision(),
        game: game.trusted_game(),
        annotation,
    }
}

// Bound the writer too, including large serialized seat annotations.
struct Buffer(Vec<u8>);
impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX - self.0.len() {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn cbor(position: &impl Serialize) -> Result<Vec<u8>, Failure> {
    let mut raw = Buffer(Vec::with_capacity(8192));
    ciborium::into_writer(position, &mut raw).map_err(|e| match e {
        ciborium::ser::Error::Io(_) => Failure::Limit,
        ciborium::ser::Error::Value(_) => Failure::Corrupt,
    })?;
    Ok(raw.0)
}

fn compress(prefix: Vec<u8>, compressor: Compress, raw: &[u8]) -> Result<Vec<u8>, Failure> {
    let mut encoder = ZlibEncoder::new_with_compress(prefix, compressor);
    encoder.write_all(raw).map_err(|_| Failure::Corrupt)?;
    encoder.finish().map_err(|_| Failure::Corrupt)
}

fn decompress(mut d: Decompress, body: &[u8], len: usize) -> Result<Vec<u8>, Failure> {
    if len > MAX || body.len() > MAX {
        return Err(Failure::Limit);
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

// An older reader must not silently discard a victory condition or a
// player's approved ordering when resuming an interrupted choice.
fn capabilities(g: &Game) -> u64 {
    u64::from(g.objective.is_some())
        | (u64::from(g.mission.is_some()) << 1)
        | (u64::from(g.requires_schedule_reader()) << 2)
        | (u64::from(g.queued_start().is_some()) << 3)
        | (u64::from(g.runner_state.installation_ids) << 4)
        | (u64::from(g.runner_state.paid_moves) << 5)
        | (u64::from(g.runner_state.interface_payments) << 6)
        | (u64::from(g.has_bound_break()) << 7)
        | (u64::from(g.has_bound_exposure()) << 8)
        | (u64::from(g.has_scoped_turn_pumps()) << 9)
        | (u64::from(g.has_paid_exception()) << 10)
        | (u64::from(g.has_trash_destination()) << 11)
        | (u64::from(g.has_bound_protection()) << 12)
        | (u64::from(g.has_resolution_frames()) << 13)
        | (u64::from(g.has_access_grant()) << 14)
        | (u64::from(g.has_encounter_terms()) << 15)
        | (u64::from(g.has_window_terms()) << 16)
}

pub struct Binding<'a> {
    pub key: &'a [u8; 32],
    pub id: &'a str,
    pub seed: &'a str,
    pub formats: [&'a str; 2],
    pub step: u32,
}

pub use trace7_rules::DecisionMode as Mode;

impl Binding<'_> {
    fn scope(&self) -> [&[u8]; 4] {
        [
            self.id.as_bytes(),
            self.seed.as_bytes(),
            self.formats[0].as_bytes(),
            self.formats[1].as_bytes(),
        ]
    }

    fn decode<A: DeserializeOwned>(
        &self,
        mut input: &[u8],
        mode: Mode,
    ) -> Result<(ManualMatch, A), Failure> {
        let mut p: Position<Box<Game>, A> =
            ciborium::from_reader(&mut input).map_err(|_| Failure::Corrupt)?;
        if !input.is_empty() {
            return Err(Failure::Corrupt);
        }
        if p.requires != capabilities(&p.game) || p.decision != p.game.generation {
            return Err(Failure::Unsupported);
        }
        match mode {
            Mode::Resume => p.game.bind(self.seed, self.formats),
            Mode::Playback | Mode::ConcedeOnly(_) => p.game.bind_recording(self.seed, self.formats),
        }
        .map_err(|_| Failure::Unsupported)?;
        let game = ManualMatch {
            point: super::DecisionPoint::with_mode(*p.game, mode),
            instance: Default::default(),
        };
        if mode == Mode::Resume
            && !game.trusted_game().is_finished()
            && game.point.menu().is_empty()
        {
            return Err(Failure::Corrupt);
        }
        Ok((game, p.annotation))
    }
}

#[test]
fn old_archives_signatures_survive_reordered_menus() {
    use super::{ArchiveTool, id};
    #[derive(Serialize)]
    struct PreviousTool {
        source: u32,
        print: super::PrintId,
        price: i16,
        replace: bool,
        remove: bool,
        safe: bool,
    }
    #[derive(Serialize)]
    struct Previous {
        safe: bool,
        steal: bool,
        tools: Vec<PreviousTool>,
    }
    let tool = |source| PreviousTool {
        source,
        print: id("cupellation").unwrap(),
        price: 1,
        replace: false,
        remove: false,
        safe: true,
    };
    let mut old = Vec::new();
    ciborium::into_writer(
        &[
            (
                3u32,
                Previous {
                    safe: true,
                    steal: false,
                    tools: vec![tool(1), tool(4)],
                },
            ),
            (
                5u32,
                Previous {
                    safe: false,
                    steal: true,
                    tools: vec![],
                },
            ),
        ],
        &mut old,
    )
    .unwrap();
    let game = ManualMatch::from_puzzle(&serde_json::json!({
        "id":"quick","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "rig":["cupellation"]
    }))
    .unwrap();
    let host = |uid| {
        let mut piece = game.trusted_game().rig[0].clone();
        piece.uid = uid;
        ArchiveTool::host(&piece, 1, true)
    };
    let current = ManualMatch::archive_terms(&[
        Some((
            5,
            ArchiveOffer {
                safe: false,
                steal: true,
                tools: vec![],
            },
        )),
        None,
        Some((
            3,
            ArchiveOffer {
                safe: true,
                steal: false,
                tools: vec![host(4), host(1)],
            },
        )),
    ]);
    assert_eq!(current, old);
}
