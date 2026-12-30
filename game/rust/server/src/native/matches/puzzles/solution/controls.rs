//! A recorded pause names the resulting setting. Replaying a line after
//! an edit must never invert a stop that is already enabled.
use super::super::Control;
use super::{Command, ManualMatch, Result, Side, Step, Timing, UNAVAILABLE};
use crate::native::matches::timing::Preference;

pub(super) fn record(timing: &Timing, actor: Side, key: &str) -> Result<Option<Step>> {
    let command = if key == "cancel-order" {
        Command::CancelOrder {}
    } else {
        match timing.preference(actor, key)? {
            Some(Preference::Pause(when, enabled)) => Command::Pause { when, enabled },
            Some(Preference::Timing(window, policy)) => Command::Timing { window, policy },
            None => return Ok(None),
        }
    };
    Ok(Some(Step::new(actor, command)))
}

impl Step {
    pub(in super::super) fn control(&self, game: &ManualMatch) -> Result<Option<Control>> {
        if self.actor != game.trusted_game().side || game.trusted_game().is_finished() {
            return Err(UNAVAILABLE.into());
        }
        let selected = match &self.command {
            _ if self.bundle.is_some() => return Ok(None),
            Command::Pause { when, enabled } => {
                Control::Preference(Preference::Pause(*when, *enabled))
            }
            Command::Timing { window, policy } => {
                Control::Preference(Preference::Timing(*window, *policy))
            }
            Command::CancelOrder {} => Control::CancelOrder,
            _ => return Ok(None),
        };
        if self.credits.is_some() || self.clicks.is_some() {
            return Err(UNAVAILABLE.into());
        }
        Ok(Some(selected))
    }
}

pub(super) fn apply(step: &Step, timing: &mut Timing, game: &mut ManualMatch) -> Result<bool> {
    let Some(control) = step.control(game)? else {
        return Ok(false);
    };
    control.apply(game, timing)?;
    Ok(true)
}
