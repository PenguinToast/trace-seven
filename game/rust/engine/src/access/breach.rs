use super::Result;

// Replacements can consult the quota before it is capped to the pile.
pub(super) fn quota(words: &mut [f64]) -> Result {
    let [grant, extra, run, modifier] = *words else {
        return Err(());
    };
    words[0] = 1. + grant + extra + run + modifier;
    Ok(())
}

// The input is the root, then the current central pile. Candidate facts
// never include hidden card text or costs. The visible/hidden distinction
// must be established before the caller may inspect an Archives effect.
const VISITED: u8 = 1;
const SKIP_GAME: u8 = 2;
const SKIP_RUN: u8 = 4;
const EXCLUDED: u8 = 8;
const INCLUDED: u8 = 16;
const LIMIT_SOURCE: u8 = 32;
const PROTECTED_ROOT: u8 = 64;

pub(super) fn candidates(words: &mut [f64]) -> Result {
    let [
        roots,
        archives,
        remaining,
        no_access,
        single,
        accessed,
        skip_root,
        only,
        limited,
        others,
        penalty,
        limit,
        restored,
        individual,
        manual,
        windows,
        picked,
        rows @ ..,
    ] = words
    else {
        return Err(());
    };
    let exhausted = *no_access != 0. || *single != 0. && *accessed > 0.;
    let exclusive = *limited != 0. && *others != 0.;
    for (i, row) in rows.iter_mut().enumerate() {
        let flags = *row as u8;
        let root = i < *roots as usize;
        let skip = exhausted
            || flags & (VISITED | SKIP_GAME | SKIP_RUN | EXCLUDED) != 0
            || *only != 0. && flags & INCLUDED == 0
            || exclusive && flags & LIMIT_SOURCE == 0
            || root && (*skip_root != 0. || flags & PROTECTED_ROOT != 0)
            || !root && *archives == 0. && *remaining <= 0.;
        *row = f64::from(!skip);
    }
    // A restored order has an explicit automatic tail. Never reconsider it
    // because the player's current timing preference changed.
    let flexible =
        *penalty == 0. && *restored == 0. && *limited == 0. && *limit == 0. && *single == 0.;
    let smart = *archives != 0. && flexible && *individual == 0. && *manual == 0.;
    let legacy = flexible && *individual != 0. && *windows == 0.;
    *roots = f64::from(smart);
    *archives = f64::from(legacy);
    *remaining = f64::from(smart && *picked != 0.);
    Ok(())
}

// A reduction affects the whole breach. Keep all root and pile choices
// until the number remaining is at or below that reduction. Only one
// anonymous central choice is ever offered, regardless of pile size.
pub(super) fn order(words: &mut [f64]) -> Result {
    let [
        visible,
        hidden,
        remaining,
        penalty,
        accessed,
        start,
        limited,
        limit,
        single,
        independent,
        keep_picks,
        public_first,
    ] = *words
    else {
        return Err(());
    };
    let done = accessed - start;
    let left = (visible + hidden.min(remaining.max(0.)) - penalty).max(0.);
    let end = left == 0. && penalty != 0.;
    let total = if limited != 0. || limit != 0. || single != 0. {
        -1.
    } else {
        done + left
    };
    let prompt = independent == 0.
        && (visible + f64::from(hidden > 0.) > 1. || keep_picks != 0. && public_first != 0.);
    // 0 resolves the automatic tail, 1 opens the order, 2 takes a card.
    let next = if end || visible + hidden == 0. {
        0.
    } else if prompt {
        1.
    } else {
        2.
    };
    words[..4].copy_from_slice(&[done, total, f64::from(end), next]);
    Ok(())
}

// Caller supplies only a list of previously designated HQ slots. Preserve
// a pending Corp choice (-2) and consume RNG (-1) only when required.
pub(super) fn select(words: &mut [f64]) -> Result {
    let [hq, corp, designated @ ..] = words else {
        return Err(());
    };
    if designated.is_empty() {
        return Err(());
    }
    *hq = if *hq == 0. {
        0.
    } else if *corp != 0. {
        -2.
    } else {
        designated
            .iter()
            .position(|&slot| slot != 0.)
            .map_or(-1., |i| i as f64)
    };
    Ok(())
}

// Replacement effects can finish a step without consuming an access.
// Those steps must leave the one-other-access allowance intact.
pub(super) fn advance(words: &mut [f64]) -> Result {
    let [
        accessed,
        start,
        index,
        count_other,
        stolen,
        trashed,
        observes,
        changed,
    ] = *words
    else {
        return Err(());
    };
    words[0] = f64::from(count_other != 0. && accessed >= start + index);
    words[1] = if (stolen != 0. || trashed != 0.) && observes != 0. {
        changed + 1.
    } else {
        0.
    };
    Ok(())
}
