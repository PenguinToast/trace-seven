//! A Smart movement choice combines the Runner's pass and their decision
//! after the paid window. It is private and conditional until both pass.
use super::{Action, Choice, Game, Result, Side, Window, combined_movement, current};
use crate::PrintId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Movement {
    Continue,
    JackOut,
}

impl Movement {
    pub(super) fn action(self) -> Action {
        match self {
            Self::Continue => Action::Continue,
            Self::JackOut => Action::Encounter(Choice::JackOut),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum MovementChoice {
    Open,
    Queued {
        choice: Movement,
    },
    Interrupted {
        choice: Movement,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<PrintId>,
    },
}

impl Game {
    pub fn movement_choice(&self, seat: Side) -> Option<MovementChoice> {
        if seat != Side::Runner || self.winner.is_some() {
            return None;
        }
        let r = self.run.as_ref()?;
        if r.phase != Window::Movement || self.server(&r.server).is_none() {
            return None;
        }
        r.moving
            .or_else(|| combined_movement(self).then_some(MovementChoice::Open))
    }

    pub fn movement_queued(&self, seat: Side) -> bool {
        matches!(
            self.movement_choice(seat),
            Some(MovementChoice::Queued { .. })
        )
    }
}

pub(super) fn record(g: &mut Game, a: &mut Action) -> Result<()> {
    if combined_movement(g) {
        let choice = match *a {
            Action::Continue => Some(Movement::Continue),
            Action::Encounter(Choice::JackOut) => Some(Movement::JackOut),
            _ => None,
        };
        current(g)?.moving = choice.map(|choice| MovementChoice::Queued { choice });
        if choice.is_some() {
            *a = Action::Continue;
        }
    } else if *a != Action::Continue
        && g.side == Side::Corp
        && let Some(MovementChoice::Queued { choice }) = current(g)?.moving
    {
        // Resolve visibility before paying costs. The source may leave play
        // or a private hand before the Corp's target picker is opened.
        let id = match *a {
            Action::Ability { uid, .. } | Action::Rez { uid, .. } => {
                g.public_piece(uid).map(|p| p.id)
            }
            _ => None,
        };
        current(g)?.moving = Some(MovementChoice::Interrupted { choice, id });
    }
    Ok(())
}
