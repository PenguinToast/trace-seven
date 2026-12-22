use super::Result;

const PAID: u8 = 1;
const PENDING: u8 = 2;
const ASKED: u8 = 4;
const CORP_MEAT_BONUS: u8 = 8;

// CR 9.2.9. Conditional interrupts are bound to the installation at
// announcement. Paid interrupts can become eligible on a later pass.
// Keep stable card order when presenting simultaneous prevention.
pub(super) fn eligible(words: &mut [f64]) -> Result {
    let [initial, corp_meat, slots @ ..] = words else {
        return Err(());
    };
    for slot in slots {
        let facts = *slot as u8;
        let available = if *initial != 0. {
            *corp_meat != 0. || facts & CORP_MEAT_BONUS == 0
        } else {
            facts & ASKED == 0 && facts & (PAID | PENDING) != 0
        };
        *slot = f64::from(available);
    }
    Ok(())
}

// 0 closes the window, 1 resolves a single interrupt, 2 asks for
// ordering, 3 passes control and clears the prior side's asked set.
pub(super) fn priority(words: &mut [f64]) -> Result {
    let [remaining, passes, corp, available] = *words else {
        return Err(());
    };
    let step = if remaining <= 0. || passes >= 2. {
        0.
    } else if available == 1. {
        1.
    } else if available > 1. {
        2.
    } else {
        3.
    };
    words[0] = step;
    if step == 3. {
        words[1] = passes + 1.;
        words[2] = f64::from(corp == 0.);
    }
    Ok(())
}

// Declining leaves priority and any prior pass unchanged. An actual
// increase expands the announced total, preserving prior prevention.
pub(super) fn settle(words: &mut [f64]) -> Result {
    let [before, remaining, incoming, passes] = *words else {
        return Err(());
    };
    let prevented = (before - remaining).max(0.);
    let changed = before != remaining;
    words[..4].copy_from_slice(&[
        f64::from(changed),
        prevented,
        incoming + (remaining - before).max(0.),
        if changed { 0. } else { passes },
    ]);
    Ok(())
}
