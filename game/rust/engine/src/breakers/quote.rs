use super::Result;

const PRINTED: u8 = 1;
const BROKEN: u8 = 2;
const FIRED: u8 = 4;
const END: u8 = 8;

fn live(row: u8) -> bool {
    row & (BROKEN | FIRED) == 0
}

fn eligible(row: u8, printed: f64) -> bool {
    live(row) && (printed > 0. || row & PRINTED == 0)
}

pub(super) fn limits(words: &mut [f64]) -> Result {
    let [
        cap,
        run,
        encounter,
        grip_per_row,
        hand,
        restricted,
        rows @ ..,
    ] = words
    else {
        return Err(());
    };
    let mut left = cap.min(*run).min(*encounter);
    let mut granted = 0.;
    for row in rows {
        let flags = *row as u8;
        if flags & PRINTED != 0 {
            left -= f64::from(flags & BROKEN != 0);
        } else if live(flags) {
            granted += 1.;
        }
    }
    let printed = left.max(0.);
    let total = if *restricted != 0. {
        0.
    } else if *grip_per_row > 0. {
        (printed + granted).min((*hand / *grip_per_row).floor())
    } else {
        printed + granted
    };
    *cap = printed;
    *run = total;
    Ok(())
}

// Output one mask per input row. Only include a printed-only constraint
// in the public quote if some otherwise-legal selection can exceed it.
pub(super) fn offer(words: &mut [f64]) -> Result {
    let [printed, max, affordable, per, rows @ ..] = words else {
        return Err(());
    };
    let (mut total, mut native) = (0., 0.);
    for row in rows {
        let flags = *row as u8;
        *row = if !eligible(flags, *printed) {
            0.
        } else {
            total += 1.;
            if flags & PRINTED != 0 {
                native += 1.;
                2.
            } else {
                1.
            }
        };
    }
    *max = max.min(total).min(*affordable * *per);
    *printed = f64::from(native > *printed);
    Ok(())
}

// Pending selections are looked up by reference by the caller. A row
// removed during a reaction has index -1 and must invalidate the plan.
pub(super) fn available(words: &mut [f64]) -> Result {
    let [printed, max, len, rest @ ..] = words else {
        return Err(());
    };
    let (rows, selected) = rest.split_at_checked(*len as usize).ok_or(())?;
    let mut native = 0.;
    let valid = selected.len() as f64 <= *max
        && selected.iter().all(|&idx| {
            if idx < 0. {
                return false;
            }
            let Some(&row) = rows.get(idx as usize) else {
                return false;
            };
            native += f64::from(row as u8 & PRINTED != 0);
            live(row as u8)
        });
    *printed = f64::from(valid && native <= *printed);
    Ok(())
}

pub(super) fn select(words: &mut [f64]) -> Result {
    let [
        max,
        exact,
        per,
        fixed,
        picking,
        ordered,
        limit,
        eligible_len,
        native_len,
        rest @ ..,
    ] = words
    else {
        return Err(());
    };
    let (eligible, rest) = rest.split_at_checked(*eligible_len as usize).ok_or(())?;
    let (native, selected) = rest.split_at_checked(*native_len as usize).ok_or(())?;
    let n = selected.len() as f64;
    let mut printed = 0.;
    let valid = n > 0.
        && n <= *max
        && (*exact < 0. || n == *exact)
        && (*fixed == 0. || *picking != 0. || n == *max || n % *per == 0.)
        && selected.iter().enumerate().all(|(i, row)| {
            printed += f64::from(native.contains(row));
            eligible.contains(row)
                && if *ordered != 0. {
                    i == 0 || *row > selected[i - 1]
                } else {
                    !selected[..i].contains(row)
                }
        });
    *max = f64::from(valid && printed <= *limit);
    Ok(())
}

pub(super) fn cost(words: &mut [f64]) -> Result {
    let [count, per, boost, price, clicks, counter] = *words else {
        return Err(());
    };
    let batches = (count / per).ceil();
    words[0] = if count == 0. {
        0.
    } else {
        boost + price * batches
    };
    words[1] = clicks * batches;
    words[2] = counter * batches;
    Ok(())
}

// Return a row mask and decide whether to finish (0), prompt (1), or
// break the first eligible row (2). A manual batch may be stoppable
// with only one legal row left. Exact batches cannot stop early.
pub(super) fn resolve(words: &mut [f64]) -> Result {
    let [
        printed,
        end_only,
        chosen,
        optional,
        exact,
        automatic,
        rows @ ..,
    ] = words
    else {
        return Err(());
    };
    let mut count = 0;
    for row in rows {
        let flags = *row as u8;
        let allowed = eligible(flags, *printed) && (*end_only == 0. || flags & END != 0);
        *row = f64::from(allowed);
        count += usize::from(allowed);
    }
    let can_stop = *optional != 0. || *chosen > 0. && *exact == 0.;
    *printed = if count == 0 {
        0.
    } else if *automatic == 0. && (count > 1 || can_stop) {
        1.
    } else {
        2.
    };
    Ok(())
}
