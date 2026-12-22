use super::Result;

const NET: u8 = 1;
const MEAT: u8 = 2;
const CORE: u8 = 3;

// A zero attempt still creates a new damage batch. Payable damage skips
// interrupts and increases, but can consume a first-core-damage marker.
// Unpreventable Corp meat damage applies mandatory increases up front.
pub(super) fn announce(words: &mut [f64]) -> Result {
    let [
        kind,
        amount,
        cost,
        preventable,
        corp,
        meat_bonus,
        batch,
        track_net,
        attempt,
        track_attempt,
        attempted_core,
        track_core,
        core_bonus,
    ] = *words
    else {
        return Err(());
    };
    let kind = kind as u8;
    let corp_meat = cost == 0. && kind == MEAT && amount > 0. && corp != 0.;
    let mut n = amount;
    if corp_meat && preventable == 0. {
        n += meat_bonus;
    }
    let first_net = n > 0. && kind == NET && cost == 0. && corp != 0. && track_net != 0.;
    let core = n > 0. && kind == CORE && track_core != 0.;
    let next_attempt = if n > 0. && track_attempt != 0. {
        attempt + 1.
    } else {
        0.
    };
    if core && cost == 0. && attempted_core == 0. {
        n += core_bonus;
    }
    words[..7].copy_from_slice(&[
        n,
        batch + 1.,
        f64::from(corp_meat),
        f64::from(first_net),
        next_attempt,
        f64::from(core),
        f64::from(cost == 0. && preventable != 0.),
    ]);
    Ok(())
}

// Chronos Protocol consumes the first suffered net damage even if the
// identity is currently blank or the hit exceeds the grip.
pub(super) fn inspection(words: &mut [f64]) -> Result {
    let [n, kind, printed, suffered, hand] = *words else {
        return Err(());
    };
    let first = n > 0. && kind as u8 == NET && printed != 0. && suffered == 0.;
    words[0] = f64::from(first);
    words[1] = f64::from(first && n <= hand);
    Ok(())
}

// A lethal hit takes no random cards. A flatline prohibition instead caps
// the hit at the grip. Corp-selected damage precedes Runner selection.
pub(super) fn loss(words: &mut [f64]) -> Result {
    let [n, grip, protected, selected, chosen, select, core, kind] = *words else {
        return Err(());
    };
    let n = if protected != 0. { n.min(grip) } else { n };
    let choose = selected == 0. && n > chosen && n < grip && select != 0.;
    let after_core = core + if kind as u8 == CORE { n } else { 0. };
    words[..4].copy_from_slice(&[n, f64::from(n > grip), f64::from(choose), after_core]);
    Ok(())
}

// Each rank addresses the current, shrinking hand. Stable removal keeps
// the exact prior random stream and trash order. The caller supplies the
// first forced rank (if any) and samples the rest before any card moves.
// Layout is [loss count, ranks..., scratch for each original hand slot].
pub(super) fn sample(words: &mut [f64]) -> Result {
    let [count, rest @ ..] = words else {
        return Err(());
    };
    let (ranks, hand) = rest.split_at_mut_checked(*count as usize).ok_or(())?;
    if ranks.len() > hand.len() {
        return Err(());
    }
    for (i, slot) in hand.iter_mut().enumerate() {
        *slot = i as f64;
    }
    let mut left = hand.len();
    for rank in ranks {
        if *rank < 0. || rank.fract() != 0. || *rank >= left as f64 {
            return Err(());
        }
        let index = *rank as usize;
        *rank = hand[index];
        hand.copy_within(index + 1..left, index);
        left -= 1;
    }
    Ok(())
}

// Hit-count effects increment once per instance. Point effects count
// every suffered card and belong to the next paid ability window.
pub(super) fn history(words: &mut [f64]) -> Result {
    let [
        n,
        kind,
        cost,
        corp,
        count,
        tracks_count,
        points,
        tracks_points,
        depth,
        tracks_meat,
    ] = *words
    else {
        return Err(());
    };
    let kind = kind as u8;
    let actor_corp = cost == 0. && corp != 0.;
    words[..7].copy_from_slice(&[
        if tracks_count != 0. { count + 1. } else { 0. },
        if tracks_points != 0. { points + n } else { 0. },
        if tracks_points != 0. { depth + 1. } else { 0. },
        f64::from(kind == MEAT && tracks_meat != 0.),
        f64::from(kind == NET),
        f64::from(kind == CORE),
        f64::from(actor_corp),
    ]);
    Ok(())
}
