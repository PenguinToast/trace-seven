//! Recreate the original placement only for the offline replay audit.
use super::{ManualMatch, Match, Result, Side, UNSUPPORTED};
use crate::native::matches::heist::recorded::restore;
use serde::Deserialize;
use trace7_heist::setup::{Central, Intel};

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
