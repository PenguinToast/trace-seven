use super::{Error, Result, credit, index};

// A plan may be in any order, but must specify each open account exactly
// once, including explicit zero spends. Write the original plan indices in
// saved account order. Previously committed credits cannot be reassigned.
pub(super) fn plan(words: &mut [f64]) -> Result {
    let [cost, count, words @ ..] = words else {
        return Err(Error::Invalid);
    };
    let count = index(*count, words.len() / 3 + 1)?;
    let (accounts, choices) = words.split_at_mut(count * 3);
    let (accounts, _) = accounts.as_chunks_mut::<3>();
    let (choices, tail) = choices.as_chunks::<2>();
    if !tail.is_empty() || !credit(*cost) {
        return Err(Error::Invalid);
    }
    let mut owed = *cost;
    for [total, assigned, order] in accounts.iter_mut() {
        if !credit(*total) {
            return Err(Error::Source);
        }
        *order = -1.0;
        if *assigned != -1.0 {
            if !credit(*assigned) || *assigned > *total {
                return Err(Error::Commitment);
            }
            owed -= *assigned;
        }
    }
    for (i, [source, amount]) in choices.iter().enumerate() {
        let row = index(*source, accounts.len())?;
        let [total, assigned, order] = &mut accounts[row];
        if *assigned != -1.0 || *order != -1.0 || !credit(*amount) || *amount > *total {
            return Err(Error::Commitment);
        }
        *order = i as f64;
        owed -= *amount;
    }
    if owed != 0.0
        || accounts
            .iter()
            .any(|[_, assigned, order]| *assigned == -1.0 && *order == -1.0)
    {
        return Err(Error::Unpayable);
    }
    Ok(())
}

// The open account must have at least two legal amounts. A saved prefix
// can contain zero assignments, but cannot already have paid the whole cost.
pub(super) fn allocate(words: &mut [f64]) -> Result {
    let [
        cost,
        prefix,
        settle,
        answer,
        owed,
        available,
        at,
        min,
        max,
        rows @ ..,
    ] = words
    else {
        return Err(Error::Invalid);
    };
    let (rows, tail) = rows.as_chunks_mut::<4>();
    if !tail.is_empty() {
        return Err(Error::Sources);
    }
    if !credit(*cost) || *cost == 0.0 {
        return Err(Error::Payment);
    }
    let restored = *prefix != -1.0;
    let start = if restored {
        index(*prefix, rows.len()).map_err(|_| Error::Sources)?
    } else {
        0
    };
    *owed = *cost;
    *available = 0.0;
    for (i, &[total, fixed, source, used]) in rows.iter().enumerate() {
        if !credit(total) || total == 0.0 {
            return Err(Error::Source);
        }
        if restored {
            // The event, temporary run credits and pool have fixed slots.
            // Ordinary cards may appear in a different order after restore.
            if index(source, rows.len()).is_err()
                || fixed != 0.0 && source != i as f64
                || rows[..i].iter().any(|row| row[2] == source)
            {
                return Err(Error::Source);
            }
        }
        if i < start {
            if !credit(used) || used > total || used >= *owed {
                return Err(Error::Commitment);
            }
            *owed -= used;
        } else {
            *available += total;
        }
    }
    if restored && (rows.len() - start < 2 || *available <= *owed) {
        return Err(Error::Decision);
    }
    if *available < *owed {
        return Err(Error::Unpayable);
    }
    *at = start as f64;
    for (i, [total, _, _, used]) in rows.iter_mut().enumerate().skip(start) {
        *min = (*owed - (*available - *total)).max(0.0);
        *max = owed.min(*total);
        if *settle == 0.0 {
            break;
        }
        // Consume one explicit answer, then only forced spends. The first
        // flexible account opens the next question or automatic split.
        if i == start && *settle == 2.0 {
            if !credit(*answer) || *answer < *min || *answer > *max {
                return Err(Error::Answer);
            }
            *used = *answer;
        } else if *min == *max {
            *used = *max;
        } else {
            break;
        }
        *available -= *total;
        *owed -= *used;
        *at += 1.0;
        if *owed == 0.0 {
            break;
        }
    }
    Ok(())
}
