//! A recorded pause names the resulting setting. Replaying a line after
//! an edit must never invert a stop that is already enabled.
use super::super::Control;
use super::{Command, ManualMatch, Result, Side, Step, Timing, UNAVAILABLE};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Pause {
    Next,
    All,
    Program,
    Funding,
}

impl Pause {
    fn key(self) -> &'static str {
        match self {
            Self::Next => "hold",
            Self::All => "windows",
            Self::Program => "review-programs",
            Self::Funding => "funding",
        }
    }
}

pub(super) fn record(timing: &Timing, actor: Side, key: &str) -> Option<Value> {
    if key == "cancel-order" {
        return Some(json!({"kind":"cancel-order","actor":actor}));
    }
    if let Some((window, policy)) = key.strip_prefix("stop/").and_then(|s| s.split_once('/')) {
        return Some(json!({"kind":"timing","actor":actor,"window":window,"policy":policy}));
    }
    let when = [Pause::Next, Pause::All, Pause::Program, Pause::Funding]
        .into_iter()
        .find(|p| p.key() == key)?;
    let enabled = !timing.paused(actor, key)?;
    Some(json!({"kind":"pause","actor":actor,"when":when,"enabled":enabled}))
}

impl Step {
    pub(in super::super) fn control(&self, game: &ManualMatch) -> Result<Option<Control>> {
        if self.actor != game.trusted_game().side || game.trusted_game().is_finished() {
            return Err(UNAVAILABLE.into());
        }
        let selected = match &self.command {
            _ if self.bundle.is_some() => return Ok(None),
            Command::Pause { when, enabled } => Control::Preference {
                key: when.key().to_owned(),
                enabled: Some(*enabled),
            },
            Command::Timing { window, policy } => Control::Preference {
                key: format!("stop/{window}/{policy}"),
                enabled: None,
            },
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
