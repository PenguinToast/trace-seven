//! Objectives observe resolved game events. The position is consumed at deal
//! time. No solution moves, hints, or authored setup go into the checkpoint.
mod history;
mod position;
use crate::{EventRef, Game, PrintId, Side, Uid};
pub use position::Position;
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Objective {
    pub solver: Side,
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
    pub(crate) fn check_puzzle_expiry(&mut self) {
        if self
            .objective
            .as_ref()
            .is_some_and(|o| o.solver == self.active && self.turn >= o.last_turn)
        {
            self.win(self.active.other(), "turnEnded");
        }
    }

    /// Capture the physical origin before moving the agenda. A run may
    /// access cards from a different server than the one it targeted.
    pub(crate) fn collected_for_puzzle(&mut self, side: Side, uid: Uid) -> bool {
        if !self.objective.as_ref().is_some_and(|o| o.solver == side) {
            return false;
        }
        let Some(id) = self.piece(uid).map(|p| p.id) else {
            return false;
        };
        let in_zone = |zone: &[crate::Piece]| zone.iter().any(|p| p.uid == uid);
        let from = if in_zone(&self.corp.deck) {
            Some("rd")
        } else if in_zone(&self.corp.hand) {
            Some("hq")
        } else if in_zone(&self.corp.discard) {
            Some("archives")
        } else {
            self.servers
                .iter()
                .find(|s| in_zone(&s.root))
                .map(|s| s.id.as_str())
        };
        let kind = if side == Side::Corp {
            Kind::Score
        } else {
            Kind::Steal
        };
        self.objective
            .as_mut()
            .is_some_and(|o| o.record(kind, id, from))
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
            && self.window() == Some("approach-ice")
            && objective.approach > 0)
            .then_some(objective.approach)
    }
}
