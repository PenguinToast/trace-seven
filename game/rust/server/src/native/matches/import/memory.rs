//! Keep the old policy checkpoint private to the authenticated AI seat.
//! Only an ancestor's own notes may be supplied when importing a fork.
use super::{ARCHIVE, Match, Result, SIDES};
use serde::Deserialize;
use serde_json::Value;
use trace7_ai::{
    Memory,
    legacy::{Board, Checkpoint},
};
use trace7_archive::{Position, Viewer};

pub(super) fn decode(
    m: &Match,
    legacy: &Value,
    position: &Position,
) -> Result<Option<Box<Memory>>> {
    let [corp, runner] = SIDES.map(|s| m.owner(s) == "AI");
    let (side, viewer) = match (corp, runner) {
        (true, false) => (SIDES[0], Viewer::Corp),
        (false, true) => (SIDES[1], Viewer::Runner),
        (false, false) => return Ok(None),
        (true, true) => return Err(ARCHIVE.into()),
    };
    // Old Adaptive decision checkpoints wrapped the policy state separately
    // from the retired difficulty estimator.
    let notes = if legacy.get("adaptive").is_some() {
        legacy.get("bot").ok_or(ARCHIVE)?
    } else {
        legacy
    };
    if notes.is_null() || notes.as_object().is_some_and(|record| record.is_empty()) {
        return Ok(None);
    }
    let saved = Checkpoint::deserialize(notes).map_err(|_| ARCHIVE)?;
    let own: Board = serde_json::from_value(position.project(viewer).map_err(|_| ARCHIVE)?)
        .map_err(|_| ARCHIVE)?;
    let memory = saved.recover(side, own).ok_or(ARCHIVE)?;
    Ok(Some(Box::new(memory)))
}
