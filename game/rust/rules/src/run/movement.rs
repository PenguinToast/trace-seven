//! A Smart movement choice combines the Runner's pass and their decision
//! after the paid window. It is private and conditional until both pass.
use super::{Action, Choice, Game, Result, Run, Side, Window, combined_movement, current};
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

impl Run {
    /// A child borrows the window, not the Runner's answer. Keep the
    /// interrupted offer on the run so a redirect can cancel it once.
    /// A queued answer is never carried through a new interruption.
    pub(super) fn borrowing_movement(&self) -> bool {
        matches!(
            self.moving,
            Some(MovementChoice::Open | MovementChoice::Interrupted { .. })
        ) && self.redirecting.is_none()
            && self.borrowed_window() == Some(Window::Movement)
    }
}

impl Game {
    /// Menu-level window shared by seat projections and recorded puzzle
    /// addresses. Keep window() unchanged for canonical policy evaluation.
    pub fn decision_window(&self) -> Option<&'static str> {
        self.window().filter(|_| !combined_movement(self))
    }

    /// Continue can pass paid priority or commit to the next approach.
    /// A standalone jack-out decision and a combined Smart decision both
    /// require consent to the destination, including the next ice.
    pub fn continue_approaches(&self) -> bool {
        self.phase == crate::Phase::Run
            && self.side == Side::Runner
            && self.funding.is_none()
            && self.prevention.is_none()
            && self
                .run
                .as_ref()
                .is_some_and(|r| r.phase == Window::JackOut || combined_movement(self))
    }

    pub fn movement_choice(&self, seat: Side) -> Option<MovementChoice> {
        if seat != Side::Runner || self.is_finished() {
            return None;
        }
        let r = self.run.as_ref()?;
        if r.phase != Window::Movement || r.displaced() || self.server(&r.server).is_none() {
            return None;
        }
        match r.moving {
            // Keep an open intent across a payment or target prompt without
            // displaying it until the combined decision resumes.
            None | Some(MovementChoice::Open) => {
                combined_movement(self).then_some(MovementChoice::Open)
            }
            other => other,
        }
    }

    pub fn movement_queued(&self, seat: Side) -> bool {
        matches!(
            self.movement_choice(seat),
            Some(MovementChoice::Queued { .. })
        )
    }
}

pub(super) fn record(g: &mut Game, a: &mut Action) -> Result<()> {
    if g.side == Side::Runner {
        let combined = combined_movement(g);
        let run = current(g)?;
        let choice = match *a {
            Action::Continue if combined => Some(Movement::Continue),
            Action::Encounter(Choice::JackOut) if combined => Some(Movement::JackOut),
            _ => None,
        };
        if let Some(choice) = choice {
            run.moving = Some(MovementChoice::Queued { choice });
            *a = Action::Continue;
        } else if *a != Action::Continue && (combined || run.moving.is_some()) {
            // Acting on a held return to priority also clears a canceled
            // answer. It must not be reinstated after the action resolves.
            run.moving = Some(MovementChoice::Open);
        }
    } else if *a != Action::Continue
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
