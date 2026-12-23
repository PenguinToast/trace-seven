//! A recorded pause names the resulting setting. Replaying a line after
//! an edit must never invert a stop that is already enabled.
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

pub(super) fn apply(step: &Step, timing: &mut Timing, game: &mut ManualMatch) -> Result<bool> {
    let actor = step.actor;
    if actor != game.trusted_game().side || game.trusted_game().winner.is_some() {
        return Err(UNAVAILABLE.into());
    }
    let key = match &step.command {
        _ if step.bundle.is_some() => return Ok(false),
        Command::Pause { when, enabled } => {
            if timing.paused(actor, when.key()).ok_or(UNAVAILABLE)? == *enabled {
                return Err(UNAVAILABLE.into());
            }
            when.key().to_owned()
        }
        Command::Timing { window, policy } => {
            if timing.paused(actor, "windows") == Some(true) {
                return Err(UNAVAILABLE.into());
            }
            format!("stop/{window}/{policy}")
        }
        Command::CancelOrder {} => {
            game.cancel_order(actor)?;
            return Ok(true);
        }
        _ => return Ok(false),
    };
    if step.credits.is_some() || step.clicks.is_some() {
        return Err(UNAVAILABLE.into());
    }
    timing.update(actor, &key)?;
    timing.reconfigure(game, &key);
    Ok(true)
}
