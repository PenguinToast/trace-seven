use super::Result;

// The agenda's own click and damage costs may be due after access fees.
// Reserve enough resources for both. Card-specific requirements have
// already been checked against this live copy by the caller.
pub(super) fn steal(words: &mut [f64]) -> Result {
    let [
        printed,
        surcharge,
        available,
        grip,
        hand,
        clicks,
        extra_clicks,
        printed_clicks,
        net,
        damage_cost,
        prevents,
        permitted,
        before,
        label,
    ] = *words
    else {
        return Err(());
    };
    let fee = printed + surcharge;
    let damage = net + damage_cost;
    let short_damage = damage > 0. && (hand < damage + grip || prevents != 0.);
    let short_clicks = extra_clicks > 0. && clicks < extra_clicks + printed_clicks;
    let blocked = short_damage || short_clicks || permitted == 0.;
    let additional = short_damage || short_clicks || label != 0.;
    let can_steal = grip <= hand && available >= fee && !blocked;
    let optional = net != 0. || fee != 0. || grip != 0. || extra_clicks != 0. || before != 0.;
    words[..6].copy_from_slice(&[
        fee,
        f64::from(available < fee),
        f64::from(blocked),
        f64::from(additional),
        f64::from(can_steal),
        f64::from(optional),
    ]);
    Ok(())
}

// Temporary trash credits cannot pay more than the discounted price.
// A prohibition blocks ordinary trash tools as well as the basic action.
pub(super) fn trash(words: &mut [f64]) -> Result {
    let [
        discard,
        prohibited,
        grip,
        hand,
        printed,
        modifier,
        credits,
        bonus,
    ] = *words
    else {
        return Err(());
    };
    let can_trash = discard == 0. && prohibited == 0. && grip <= hand;
    let cost = (printed + modifier).max(0.);
    let bonus = bonus.min(cost);
    let available = credits + bonus;
    words[..5].copy_from_slice(&[
        f64::from(can_trash),
        cost,
        bonus,
        available,
        f64::from(can_trash && available >= cost),
    ]);
    Ok(())
}

// CR 7.1.5c–d. A mandatory free trash tool takes precedence. Neutralize
// prefers a legal basic trash. A mandatory installed-card trash may also
// use a tool, but an ability that removes or hosts a card is not a trash.
pub(super) fn mandatory(words: &mut [f64]) -> Result {
    const OTHER: u8 = 0;
    const BASIC: u8 = 1;
    const REQUIRED: u8 = 3;
    let [force, installed, options @ ..] = words else {
        return Err(());
    };
    let required = options.contains(&(REQUIRED as f64));
    let basic = *force != 0. && options.contains(&(BASIC as f64));
    let any = *installed != 0. && options.iter().any(|&opt| opt as u8 != OTHER);
    if !required && !basic && !any {
        *force = 0.;
        return Ok(());
    }
    *force = 1.;
    for option in options {
        let kind = *option as u8;
        *option = f64::from(if required {
            kind == REQUIRED
        } else if basic {
            kind == BASIC
        } else {
            kind != OTHER
        });
    }
    Ok(())
}

// Select the next obligation afresh when payment or damage resumes.
// A trash replacement can leave the card in place or hosted instead.
pub(super) fn outcome(words: &mut [f64]) -> Result {
    let [
        method,
        paid,
        net_paid,
        net,
        faceup,
        was_discard,
        discard,
        hosted,
    ] = *words
    else {
        return Err(());
    };
    let method = method as u8;
    let next = match method {
        0 => 0,                                           // completed accessTrash trigger
        1 if paid != 0. => 1,                             // stolen
        1 if net_paid == 0. && net != 0. => 2,            // pay imposed net damage
        1 => 3,                                           // transfer agenda
        2 if paid == 0. => 4,                             // resolve basic trash
        2 | 3 if was_discard == 0. && discard != 0. => 5, // emit accessTrash
        2 | 3 if hosted != 0. => 6,                       // hosted by runner
        2 | 3 => 7,                                       // accessed
        _ => return Err(()),
    };
    words[0] = next as f64;
    words[1] = f64::from(method == 2 && paid != 0. && faceup != 0.);
    Ok(())
}

// Quick picks can promise only known tools. An access replacement may
// remain safe even when ordinary access or a steal would reopen a prompt.
pub(super) fn archives(words: &mut [f64]) -> Result {
    let [
        known_before,
        bypass,
        access,
        known_after,
        observes_end,
        unknown_tool,
        agenda,
        single_steal,
        fee,
        effect,
        observes_steal,
    ] = *words
    else {
        return Err(());
    };
    let safe = known_before != 0.
        && bypass == 0.
        && access == 0.
        && known_after != 0.
        && observes_end == 0.
        && unknown_tool == 0.;
    let steal = safe
        && agenda != 0.
        && single_steal != 0.
        && fee == 0.
        && effect == 0.
        && observes_steal == 0.;
    words[0] = f64::from(safe);
    words[1] = f64::from(safe && (agenda == 0. || steal));
    words[2] = f64::from(steal);
    Ok(())
}
