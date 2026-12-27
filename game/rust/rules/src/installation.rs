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
    pub(crate) incarnation: u32,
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
