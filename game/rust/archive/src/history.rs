//! A verified branch for native diagnostics and engine recovery. Positions
//! share immutable subtrees across revisions.
use crate::{Error, Node, project, reader::Reader, seat};
use serde_json::Value;

/// The caller must authorize the requested seat for this match first.
/// An omniscient projection requires a separate trusted API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Viewer {
    Corp = 1,
    Runner = 2,
    Spectator = 8,
}

/// A single branch in parent order. Use a new history for a different match
/// or fork. An invalid row never advances the cursor.
pub struct MatchHistory {
    reader: Reader,
    positions: Vec<Position>,
}

impl Default for MatchHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl MatchHistory {
    pub fn new() -> Self {
        Self {
            reader: Reader::new(),
            positions: Vec::new(),
        }
    }

    /// Append a database step, including its T7 envelope.
    pub fn push(&mut self, rev: i32, parent: i32, frame: &[u8]) -> Result<(), Error> {
        let position = self
            .reader
            .read(self.positions.last(), rev, parent, frame)?;
        self.positions.push(position);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
    pub fn head(&self) -> Result<&Position, Error> {
        self.positions.last().ok_or(Error::MissingRevision)
    }

    /// Rewinds leave gaps. Match the requested revision exactly.
    pub fn position(&self, rev: i32) -> Result<&Position, Error> {
        let i = self
            .positions
            .binary_search_by_key(&rev, Position::revision)
            .map_err(|_| Error::MissingRevision)?;
        Ok(&self.positions[i])
    }

    pub fn positions(&self) -> impl ExactSizeIterator<Item = &Position> {
        self.positions.iter()
    }
}

/// A verified state. Deliberately neither serializable nor printable.
/// Only project() produces a board suitable for an authorized seat.
pub struct Position {
    pub(crate) rev: i32,
    pub(crate) parent: i32,
    pub(crate) state: Node,
    pub(crate) playback: Node,
    pub(crate) offer: Option<Node>,
}

impl Position {
    pub fn revision(&self) -> i32 {
        self.rev
    }
    pub fn parent(&self) -> i32 {
        self.parent
    }
    pub fn recorded_at(&self) -> Option<i64> {
        self.state.get("recordedAt").and_then(Node::as_i64)
    }
    pub fn has_engine(&self) -> bool {
        self.engine().is_some()
    }

    /// Require the exact rules/1 commitment, including prices and targets.
    /// Older, uncommitted menus cannot authorize an engine migration.
    pub fn matches_offer(&self, canonical: &[u8]) -> bool {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        self.offer
            .as_ref()
            .and_then(Node::as_str)
            .is_some_and(|saved| {
                saved == URL_SAFE_NO_PAD.encode(&crate::reader::digest_bytes(canonical)[..16])
            })
    }

    /// Trusted server data. Finished or compacted games may have only facts.
    /// Restoring live rules also requires the match seed and deck metadata.
    pub fn engine(&self) -> Option<&Node> {
        self.state.get("engine")
    }

    /// Internal recovery inputs for the two registered players. This is
    /// never the payload of a client request or spectator projection.
    pub fn recovery(&self, viewer: Viewer) -> Result<Value, Error> {
        let side = match viewer {
            Viewer::Corp => "corp",
            Viewer::Runner => "runner",
            Viewer::Spectator => return Err(Error::MissingPerspective),
        };
        project::recovery(&self.state, viewer as u8, side)
    }

    /// Return the compact board with no internal move, caption, menu,
    /// engine image or other seat's alternatives.
    pub fn project(&self, viewer: Viewer) -> Result<Value, Error> {
        seat::redact(
            project::owned(&self.state, viewer as u8)?,
            viewer,
            self.engine(),
        )
    }

    /// Only for a caller who has separately authorized a full replay. Use
    /// the explicitly recorded omniscient board, never a recovered engine
    /// image or an inferred union of the two seats. Keep wire fields only.
    pub fn full_replay(&self, orientation: Viewer) -> Result<Value, Error> {
        seat::full_replay(self.trusted_omni()?, orientation)
    }

    /// Private engine and administrative use only. Includes deck order.
    pub fn trusted_omni(&self) -> Result<Value, Error> {
        project::owned(&self.state, 4)
    }
}

pub(crate) fn validate(header: &Node, state: &Node) -> Result<(), Error> {
    let playback = header.get("playback").ok_or(Error::Invalid)?;
    let kind = playback
        .get("kind")
        .and_then(Node::as_str)
        .ok_or(Error::Invalid)?;
    let actor = playback.get("actor");
    if kind == "opening" {
        if actor.is_some() {
            return Err(Error::Invalid);
        }
    } else if kind.is_empty() || !matches!(actor.and_then(Node::as_str), Some("corp" | "runner")) {
        return Err(Error::Invalid);
    }
    if let Some(engine) = state.get("engine") {
        if engine.get("schema").and_then(Node::as_i64) != Some(2) {
            return Err(Error::Unsupported);
        }
        let root = engine.get("root").ok_or(Error::Invalid)?;
        let resolution = engine.get("resolution").ok_or(Error::Invalid)?;
        if engine.get("deal").and_then(Node::as_str).is_none()
            || engine.get("pieces").and_then(Node::as_object).is_none()
            || !matches!(
                root.get("active").and_then(Node::as_str),
                Some("corp" | "runner")
            )
            || root.get("turn").and_then(Node::as_i64).is_none()
            || root.get("corp").and_then(Node::as_object).is_none()
            || root.get("runner").and_then(Node::as_object).is_none()
            || resolution.get("choice").and_then(Node::as_object).is_none()
        {
            return Err(Error::Invalid);
        }
    }
    project::validate(state)
}
