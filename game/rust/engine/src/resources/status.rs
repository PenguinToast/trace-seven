use super::Result;

// A cost bypasses the next-tag shield without spending it. A shield
// outside its two-turn lifetime remains available for ordinary expiry.
pub(super) fn tags(words: &mut [f64]) -> Result {
    let [n, cost, attempts, serial, shield_turn, shields] = *words else {
        return Err(());
    };
    let consume = n != 0. && cost == 0. && serial <= shield_turn + 1.;
    words[0] = if n != 0. { attempts + 1. } else { 0. };
    words[1] = if consume { (n - shields).max(0.) } else { n };
    words[2] = f64::from(consume);
    words[3] = f64::from(cost == 0.);
    Ok(())
}

pub(super) fn take_tags(words: &mut [f64]) -> Result {
    let [n, offered, observes, tags, additional, tagged] = *words else {
        return Err(());
    };
    let avoided = n < offered && observes != 0.;
    // Emit on complete avoidance. Partial avoidance belongs in the same
    // payment reaction window as the tags that were actually taken.
    words[..5].copy_from_slice(&[
        f64::from(avoided && n <= 0.),
        f64::from(avoided && n > 0.),
        tags + additional,
        tags + n.max(0.),
        tagged + f64::from(n > 0.),
    ]);
    Ok(())
}

pub(super) fn remove_tags(words: &mut [f64]) -> Result {
    let [requested, tags, removed] = *words else {
        return Err(());
    };
    let amount = requested.min(tags).max(0.);
    words.copy_from_slice(&[amount, tags - amount, removed + f64::from(amount > 0.)]);
    Ok(())
}

// Mode 0 applies a direct change, 1 starts a gain, 2 resumes a gain,
// 3 removes and optionally transfers to a host. Only a positive gain
// opens a reaction, and setup skips both windows on current recordings.
pub(super) fn publicity(words: &mut [f64]) -> Result {
    let [
        mode,
        n,
        balance,
        initial,
        legacy,
        observes,
        prevented,
        hosted,
    ] = *words
    else {
        return Err(());
    };
    let (amount, before, after) = match mode as u8 {
        0 => (n, false, false),
        1 if initial != 0. && legacy == 0. => (n, false, false),
        1 if n > 0. && observes != 0. => (0., true, false),
        1 => (n, false, n > 0.),
        2 if prevented != 0. => (0., false, false),
        2 => (n, false, n > 0.),
        3 => (-n.max(0.), false, false),
        _ => return Err(()),
    };
    let amount = amount.max(-balance);
    words[..5].copy_from_slice(&[
        amount,
        balance + amount,
        f64::from(before),
        f64::from(after),
        hosted + (-amount).max(0.),
    ]);
    Ok(())
}
