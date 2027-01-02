//! A copy can leave the rig and return in the same turn with the same
//! public handle. Its installation ends on departure, even during a pause.
use crate::{Game, Piece, Uid};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// An effect can retain a fact about an installation after that installation
/// has left play. Retiring its reference preserves the slot (and therefore
/// row ordinals, pass counts and target locks) without a selectable target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InstallationRef {
    Live(NonZeroU32),
    Retired,
}

impl InstallationRef {
    pub(crate) fn bind(uid: Uid) -> Self {
        Self::Live(NonZeroU32::new(uid).expect("an installation cannot be the Corp identity"))
    }

    pub(crate) fn uid(self) -> Option<Uid> {
        match self {
            Self::Live(uid) => Some(uid.get()),
            Self::Retired => None,
        }
    }

    pub(crate) fn retire(&mut self, uid: Uid) {
        if self.uid() == Some(uid) {
            *self = Self::Retired;
        }
    }
}

// Named saves encode a retired reference as zero, the Corp identity's UID.
// The identity can neither be installed nor supply an installation-bound effect.
impl Serialize for InstallationRef {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        self.uid().unwrap_or_default().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for InstallationRef {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        Ok(NonZeroU32::new(Uid::deserialize(deserializer)?).map_or(Self::Retired, Self::Live))
    }
}

/// An address for rules that require the original installation. Physical
/// references used for transfers and attribution remain valid across moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub struct InstallationId {
    pub(crate) uid: Uid,
    incarnation: u32,
}

impl InstallationId {
    pub(crate) fn original(uid: Uid) -> Self {
        Saved::Original(uid).into()
    }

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

/// Some actions can use either an installed program or a physical card
/// outside the rig. Earlier saved batches retained only a copy. Keep that
/// numeric representation distinct from an installation's first lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum CardBinding {
    Copy(Uid),
    Installed { installation: InstallationId },
}

impl From<InstallationId> for CardBinding {
    fn from(installation: InstallationId) -> Self {
        Self::Installed { installation }
    }
}

impl CardBinding {
    pub(crate) fn capture(g: &Game, uid: Uid) -> Self {
        g.rig
            .iter()
            .find(|p| p.uid == uid)
            .map_or(Self::Copy(uid), |p| p.installation_id().into())
    }

    pub(crate) fn uid(self) -> Uid {
        match self {
            Self::Copy(uid) => uid,
            Self::Installed { installation } => installation.uid,
        }
    }

    pub(crate) fn current(self, g: &Game) -> bool {
        match self {
            Self::Copy(_) => true,
            Self::Installed { installation } => installation.in_rig(g).is_some(),
        }
    }

    pub(crate) fn in_rig(self, g: &Game) -> Option<&Piece> {
        match self {
            Self::Copy(uid) => g.rig.iter().find(|p| p.uid == uid),
            Self::Installed { installation } => installation.in_rig(g),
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

/// An effect bound to one installed copy must match its original print,
/// handle and lifetime. Older Corp targets already saved the first three
/// fields (uid, print, handle). Their handles rotate on installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledTarget {
    uid: Uid,
    print: crate::PrintId,
    #[serde(flatten)]
    version: CardVersion,
}

impl From<&Piece> for InstalledTarget {
    fn from(piece: &Piece) -> Self {
        Self {
            uid: piece.uid,
            print: piece.id,
            version: piece.version(),
        }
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

/// Each use earns one point for the rest of the turn. Only the variable
/// part depends on the original source. Moving the target in play keeps
/// the entire grant, losing it removes both parts. Tuple encoding keeps
/// the existing saved pair of card numbers (zero means retired).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(Uid, InstallationRef)", into = "(Uid, InstallationRef)")]
pub(crate) struct PowerBoost {
    target: Uid,
    source: InstallationRef,
}

impl From<(Uid, InstallationRef)> for PowerBoost {
    fn from((target, source): (Uid, InstallationRef)) -> Self {
        Self { target, source }
    }
}

impl From<PowerBoost> for (Uid, InstallationRef) {
    fn from(grant: PowerBoost) -> Self {
        (grant.target, grant.source)
    }
}

impl PowerBoost {
    pub(crate) fn involves(self, uid: Uid) -> bool {
        self.target == uid || self.source.uid() == Some(uid)
    }

    pub(crate) fn new(ice: Uid, source: Uid) -> Self {
        Self {
            target: ice,
            source: InstallationRef::bind(source),
        }
    }

    pub(crate) fn forget(&mut self, uid: Uid) -> bool {
        self.source.retire(uid);
        self.target != uid
    }

    pub(crate) fn bind(&mut self, servers: &[crate::Server]) {
        if let Some(uid) = self.source.uid()
            && !servers
                .iter()
                .flat_map(crate::Server::installations)
                .any(|p| p.uid == uid)
        {
            self.source.retire(uid);
        }
    }

    pub(crate) fn bonus(self, g: &Game, target: Uid) -> i16 {
        if self.target != target {
            return 0;
        }
        let power = self
            .source
            .uid()
            .and_then(|id| g.corp_targets().find(|p| p.uid == id))
            .map_or(0, |p| p.power);
        power.saturating_add(1)
    }
}
