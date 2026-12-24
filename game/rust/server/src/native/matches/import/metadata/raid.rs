//! Edition 23 saved a flat raid descriptor and a separate, private key.
//! Restore the current raid directly: never choose a new opponent, new
//! sideboard or a replacement random seed during transfer.
use super::{ManualMatch, Match, Result, Side, UNSUPPORTED};
use serde::Deserialize;
use serde_json::Value;
use trace7_heist::{
    Attempt, EDITION, Response, Route,
    loadout::Loadout,
    opponent::Opponent,
    setup::{Central, Intel},
};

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
        return Err(UNSUPPORTED.into());
    }
    let route = Route::deserialize(h).map_err(|_| UNSUPPORTED)?;
    let loadout = Loadout::deserialize(h).map_err(|_| UNSUPPORTED)?;
    let opponent = Opponent::deserialize(h).map_err(|_| UNSUPPORTED)?;
    if !opponent.corp.divisions().contains(&opponent.division)
        || !(1..=9_007_199_254_740_991).contains(&route.attempt)
        || (route.job == trace7_heist::Job::Hq) != (route.stage == 4)
        || route.stage != 4 && route.current().is_none()
    {
        return Err(UNSUPPORTED.into());
    }
    let security = u8::deserialize(&h["security"]).map_err(|_| UNSUPPORTED)?;
    let mut attempt = Attempt::new(route, loadout, opponent, security).map_err(|_| UNSUPPORTED)?;
    attempt.response = match &h["response"] {
        Value::Null => None,
        n if n == 1 => Some(Response::First),
        n if n == 2 => Some(Response::Triggered),
        s if s == "late" => Some(Response::Late),
        _ => return Err(UNSUPPORTED.into()),
    };
    attempt.bonus = h
        .get("bonus")
        .map(bool::deserialize)
        .transpose()
        .map_err(|_| UNSUPPORTED)?
        .unwrap_or(false);
    attempt.system_scored = h
        .get("systemScored")
        .map(bool::deserialize)
        .transpose()
        .map_err(|_| UNSUPPORTED)?
        .unwrap_or(false);
    attempt.caches = u8::deserialize(&h["caches"]).map_err(|_| UNSUPPORTED)?;
    attempt.intel = Vec::deserialize(&h["intel"]).map_err(|_| UNSUPPORTED)?;
    attempt.payload = Option::deserialize(&h["payload"]).map_err(|_| UNSUPPORTED)?;
    if let Some(scouts) = h.get("scouts") {
        attempt.scouts = Deserialize::deserialize(scouts).map_err(|_| UNSUPPORTED)?;
    }
    if let Some(report) = h.get("dossier") {
        attempt.dossier = Deserialize::deserialize(report).map_err(|_| UNSUPPORTED)?;
    }
    Ok(attempt)
}

pub(super) fn open(m: &Match, pool: u8) -> Result<ManualMatch> {
    let private = m
        .option("heistSeed")
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(UNSUPPORTED)?;
    let mut attempt = restore(m.option("heist"))?;
    let recorded =
        Option::<Intel>::deserialize(&m.option("setup")["heistIntel"]).map_err(|_| UNSUPPORTED)?;
    if let Some(intel) = &recorded {
        // A null scout entry means the Runner knows a central has no
        // guard. Some exports omit null fields. Recover only knowledge
        // explicitly listed by the frozen setup.
        for &central in &intel.known {
            let guard = match central {
                Central::Hq => intel.guards.hq,
                Central::Rd => intel.guards.rd,
            };
            if guard.is_none() {
                attempt.scouts.entry(central).or_insert(None);
            }
            if attempt.scouts.get(&central) != Some(&guard) {
                return Err(UNSUPPORTED.into());
            }
        }
    }
    let deal = attempt.briefing().deal(private).map_err(|_| UNSUPPORTED)?;
    // A different package can produce the same deck lists. Compare typed
    // data so an absent optional guard and a JSON null are equivalent.
    match (&recorded, &deal.setup.heist_intel) {
        (None, None) => {}
        (Some(a), Some(b))
            if a.profile.plan == b.profile.plan
                && a.profile.ice == b.profile.ice
                && a.guards == b.guards
                && a.known == b.known => {}
        _ => return Err(UNSUPPORTED.into()),
    }
    for (side, identity, cards) in [
        (Side::Corp, deal.corp.identity, &deal.corp.cards),
        (Side::Runner, deal.runner.identity, &deal.runner.cards),
    ] {
        let seat = m.deck(side);
        let expected = seat.cards.as_ref().ok_or(UNSUPPORTED)?;
        if seat.identity.as_deref() != Some(identity.name())
            || cards.len() != expected.len()
            || !cards
                .iter()
                .all(|(id, count)| expected.get(id.name()) == Some(&u32::from(*count)))
        {
            return Err(UNSUPPORTED.into());
        }
    }
    ManualMatch::from_heist_at(&m.seed, attempt, deal, pool).map_err(|_| UNSUPPORTED.into())
}

#[cfg(all(test, feature = "replay-audit"))]
pub(super) fn restore_placement(m: &mut Match) -> Result<()> {
    let private = m.option("heistSeed").as_str().ok_or(UNSUPPORTED)?;
    let deal = restore(m.option("heist"))?
        .briefing()
        .deal(private)
        .map_err(|_| UNSUPPORTED)?;
    m.settings.insert(
        "setup".into(),
        serde_json::to_value(deal.setup).map_err(|_| UNSUPPORTED)?,
    );
    Ok(())
}
