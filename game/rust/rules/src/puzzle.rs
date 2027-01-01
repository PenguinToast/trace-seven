//! Objectives observe resolved game events. The position is consumed at deal
//! time. No solution moves, hints, or authored setup go into the checkpoint.
pub mod address;
mod history;
mod position;
mod question;
use crate::{EventRef, Game, PrintId, Side, Uid};
pub use history::valid_history_count;
pub use position::{Position, analysis};
use serde::{Deserialize, Serialize};

/// Direct table piles, nested children and overall inventories have
/// separate bounds. A stored card counts only toward its pile and total.
pub mod limits {
    pub const TOTAL: usize = 200;
    pub const INSTALLED: usize = 50;
    pub const TABLE_PILE: usize = 30;
    pub const CHILDREN: usize = 50;
    pub const HOST_DEPTH: usize = 4;
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Score,
    Steal,
    Trash,
    Points,
    Flatline,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Target {
    kind: Kind,
    card: Option<PrintId>,
    server: Option<String>,
    #[serde(default = "one")]
    count: u16,
}
fn one() -> u16 {
    1
}

/// Before edition 13, copied abilities used the donor's selector. Both
/// playback and live scripted replies must keep that meaning. Only playback
/// also needs the exact windows in which the author recorded explicit passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum GrantPlayback {
    /// Original saved attempts have no edition marker.
    #[default]
    LegacyAttempt,
    LegacyRecording,
    Current,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Objective {
    pub solver: Side,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    grant_playback: GrantPlayback,
    /// One number per priority window. Several opponent offers can
    /// belong to the same approach even across a checkpoint.
    #[serde(default)]
    pub(crate) approach: u32,
    target: Target,
    progress: u16,
    last_turn: u32,
}

impl Objective {
    pub(crate) fn accepts(&self, reason: &str) -> bool {
        reason == "puzzleSolved"
            || matches!(
                (self.target.kind, reason),
                (Kind::Flatline, "flatline") | (Kind::Points, "points")
            )
    }

    pub fn progress(&self, seat: Side) -> Option<u16> {
        (seat == self.solver && self.target.count > 1)
            .then_some(self.progress.min(self.target.count))
    }

    fn record(&mut self, kind: Kind, card: PrintId, server: Option<&str>) -> bool {
        let t = &self.target;
        if t.kind != kind
            || t.card.is_some_and(|id| id != card)
            || t.server.as_deref().is_some_and(|s| Some(s) != server)
        {
            return false;
        }
        self.progress = self.progress.saturating_add(1);
        self.progress >= t.count
    }
}

impl Game {
    pub(crate) fn grant_playback(&self) -> GrantPlayback {
        self.objective
            .as_ref()
            .map_or(GrantPlayback::Current, |o| o.grant_playback)
    }

    /// An editor key identifies the playable position and offer. Which
    /// explicit passes an old recording needs to reach it is playback
    /// policy. Persist that policy in saves but keep it out of this key.
    pub fn author_position(&self) -> std::borrow::Cow<'_, Self> {
        use std::borrow::Cow;
        if self
            .objective
            .as_ref()
            .is_some_and(|o| o.grant_playback != GrantPlayback::default())
        {
            let mut current = self.clone();
            if let Some(o) = current.objective.as_mut() {
                o.grant_playback = GrantPlayback::default();
            }
            Cow::Owned(current)
        } else {
            Cow::Borrowed(self)
        }
    }

    pub(crate) fn check_puzzle_expiry(&mut self) {
        if self
            .objective
            .as_ref()
            .is_some_and(|o| o.solver == self.active && self.turn >= o.last_turn)
        {
            self.win(self.active.other(), "turnEnded");
        }
    }

    pub(crate) fn collected_for_puzzle(
        &mut self,
        side: Side,
        id: PrintId,
        from: Option<&str>,
    ) -> bool {
        let kind = if side == Side::Corp {
            Kind::Score
        } else {
            Kind::Steal
        };
        self.objective
            .as_mut()
            .is_some_and(|o| o.solver == side && o.record(kind, id, from))
    }

    /// Only a direct trash by the solver counts. Lost hosts, damage, paid
    /// costs and deck trashes are deliberately not credited to either seat.
    pub(crate) fn trash_target(&self, actor: Side, uid: Uid) -> Option<PrintId> {
        self.objective
            .as_ref()
            .filter(|o| o.solver == actor && o.target.kind == Kind::Trash)
            .and_then(|_| {
                self.installed()
                    .find(|p| p.uid == uid && p.id.card().side != actor)
            })
            .map(|p| p.id)
    }
    pub(crate) fn trashed_objective(
        &mut self,
        actor: Side,
        target: Option<PrintId>,
        movement: Option<EventRef>,
    ) {
        if let (Some(id), Some(o)) = (target, &mut self.objective)
            && o.record(Kind::Trash, id, None)
        {
            self.solve(actor, movement);
        }
    }
}

#[cfg(test)]
mod tests;

impl crate::Game {
    pub fn puzzle_approach(&self, seat: Side) -> Option<u32> {
        let objective = self.objective.as_ref()?;
        (seat != objective.solver
            && self.side == seat
            && self.paid_window() == Some(crate::priority::PaidWindow::ApproachIce)
            && objective.approach > 0)
            .then_some(objective.approach)
    }
}

/// A printed host can provide an empty pile. During play, actual
/// attachments are still counted even if the host has lost its abilities.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HostPile {
    Installed,
    Held,
}

impl HostPile {
    pub fn setup(id: PrintId, rezzed: Option<bool>) -> Option<Self> {
        Self::from_print(id, || {
            let active = crate::definition(id).filter(|_| rezzed.unwrap_or(true));
            crate::abilities::accepts_hosted_program(active)
        })
    }

    fn from_print(id: PrintId, permits_program: impl FnOnce() -> bool) -> Option<Self> {
        use trace7_cards::Modifier;
        let d = crate::definition(id)?;
        if id.card().kind == crate::Kind::Ice {
            return permits_program().then_some(Self::Installed);
        }
        if d.storage.is_some() {
            return Some(Self::Held);
        }
        (d.program_host.is_some()
            || d.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::HostAssets { .. } | Modifier::HostIceSubtype(_)))
            || id.card().has_subtype("icebreaker"))
        .then_some(Self::Installed)
    }
}

impl Game {
    /// Resolve one path component in authored conditions. An empty legal
    /// hosting area still has a count. A hidden print cannot supply its
    /// hosting rule, though its already visible attachments remain public.
    pub fn puzzle_hosted<'a>(
        &'a self,
        p: &crate::Piece,
        installed_only: bool,
        known: bool,
    ) -> Option<Vec<&'a crate::Piece>> {
        let board = crate::visibility::Board {
            g: self,
            seat: self.side,
        };
        let mut children: Vec<_> = board.installed_children(p).collect();
        if !installed_only {
            children.extend(board.held_children(p));
        }
        if !children.is_empty() {
            return Some(children);
        }
        if !known {
            return None;
        }
        let pile = HostPile::from_print(p.id, || self.accepts_hosted_program(p))?;
        (!installed_only || pile == HostPile::Installed).then_some(children)
    }
}
