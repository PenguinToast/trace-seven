//! Read a prior job's flat route descriptor when its owner advances or
//! abandons a Heist. Never redeal or modify the prior board.
use super::{ARCHIVE, Result};
use serde::Deserialize;
use serde_json::Value;
use trace7_heist::{Attempt, EDITION, Response, Route, loadout::Loadout, opponent::Opponent};

/// Missing editions predate the first numbered Heist. Unknown future or
/// malformed editions must not silently unlock a replacement attempt.
pub(in crate::native::matches) fn retired(h: &Value) -> bool {
    h.is_object()
        && h.get("edition").is_none_or(|value| {
            value
                .as_u64()
                .is_some_and(|n| (1..u64::from(EDITION)).contains(&n))
        })
}

pub(in crate::native::matches) fn restore(h: &Value) -> Result<Attempt> {
    if h["edition"] != EDITION {
        return Err(ARCHIVE.into());
    }
    let route = Route::deserialize(h).map_err(|_| ARCHIVE)?;
    let loadout = Loadout::deserialize(h).map_err(|_| ARCHIVE)?;
    let opponent = Opponent::deserialize(h).map_err(|_| ARCHIVE)?;
    if !opponent.corp.divisions().contains(&opponent.division)
        || !(1..=9_007_199_254_740_991).contains(&route.attempt)
        || (route.job == trace7_heist::Job::Hq) != (route.stage == 4)
        || route.stage != 4 && route.current().is_none()
    {
        return Err(ARCHIVE.into());
    }
    let security = u8::deserialize(&h["security"]).map_err(|_| ARCHIVE)?;
    let mut attempt = Attempt::new(route, loadout, opponent, security).map_err(|_| ARCHIVE)?;
    attempt.response = match &h["response"] {
        Value::Null => None,
        n if n == 1 => Some(Response::First),
        n if n == 2 => Some(Response::Triggered),
        s if s == "late" => Some(Response::Late),
        _ => return Err(ARCHIVE.into()),
    };
    attempt.bonus = h
        .get("bonus")
        .map(bool::deserialize)
        .transpose()
        .map_err(|_| ARCHIVE)?
        .unwrap_or(false);
    attempt.system_scored = h
        .get("systemScored")
        .map(bool::deserialize)
        .transpose()
        .map_err(|_| ARCHIVE)?
        .unwrap_or(false);
    attempt.caches = u8::deserialize(&h["caches"]).map_err(|_| ARCHIVE)?;
    attempt.intel = Vec::deserialize(&h["intel"]).map_err(|_| ARCHIVE)?;
    attempt.payload = Option::deserialize(&h["payload"]).map_err(|_| ARCHIVE)?;
    if let Some(scouts) = h.get("scouts") {
        attempt.scouts = Deserialize::deserialize(scouts).map_err(|_| ARCHIVE)?;
    }
    if let Some(report) = h.get("dossier") {
        attempt.dossier = Deserialize::deserialize(report).map_err(|_| ARCHIVE)?;
    }
    Ok(attempt)
}
