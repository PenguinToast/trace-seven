//! A copy can leave the rig and return in the same turn with the same
//! public handle. Its installation ends on departure, even during a pause.
use crate::{Game, Piece, Uid};
use serde::{Deserialize, Serialize};

/// An address for rules that require the original installation. Physical
/// references used for transfers and attribution remain valid across moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub struct InstallationId {
    pub(crate) uid: Uid,
    incarnation: u32,
}

impl InstallationId {
    pub fn in_rig(self, g: &Game) -> Option<&Piece> {
        g.rig.iter().find(|p| p.installation_id() == self)
    }
}

impl Piece {
    pub fn installation_id(&self) -> InstallationId {
        InstallationId {
            uid: self.uid,
            incarnation: self.incarnation,
        }
    }

    pub(crate) fn version(&self) -> CardVersion {
        CardVersion {
            handle: self.handle,
            incarnation: self.incarnation,
        }
    }
}

/// A choice already naming a physical copy may require *both* its original
/// public handle and its lifetime. Corp installs rotate the handle. A Runner
/// leaving play increments the incarnation even if the handle stays put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CardVersion {
    handle: u64,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    incarnation: u32,
}

impl CardVersion {
    pub(crate) fn in_rig(self, g: &Game, uid: Uid) -> Option<&Piece> {
        InstallationId {
            uid,
            incarnation: self.incarnation,
        }
        .in_rig(g)
        .filter(|p| p.handle == self.handle)
    }
}

/// Signed interface payments and saved boosts use the older field name.
#[derive(Serialize, Deserialize)]
#[serde(remote = "CardVersion")]
pub(crate) struct BreakerVersion {
    #[serde(rename = "installation")]
    handle: u64,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    incarnation: u32,
}

// Existing prompts sign a single numeric target. Keep those exact bytes
// through recovery. New lifetimes also identify which installation it was.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Saved {
    Original(Uid),
    Later(Uid, u32),
}

impl From<Saved> for InstallationId {
    fn from(saved: Saved) -> Self {
        match saved {
            Saved::Original(uid) => Self {
                uid,
                incarnation: 0,
            },
            Saved::Later(uid, incarnation) => Self { uid, incarnation },
        }
    }
}

impl From<InstallationId> for Saved {
    fn from(id: InstallationId) -> Self {
        match id.incarnation {
            0 => Self::Original(id.uid),
            n => Self::Later(id.uid, n),
        }
    }
}
