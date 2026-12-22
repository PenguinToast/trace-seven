//! Program installs are quoted before any trash. A retained program can
//! contribute both stored credits and an install discount. A trashed host
//! takes all its installed descendants with it.
use super::Result;

// memory, credits, discount, host (-1 if outside the row set), selected,
// is the incoming host, eligible (output). No game handles cross the ABI.
type Row = [f64; 7];

fn programs(words: &mut [f64]) -> std::result::Result<&mut [Row], ()> {
    let (rows, rest) = words.as_chunks_mut::<7>();
    if !rest.is_empty()
        || rows.iter().any(|&[size, _, _, host, ..]| {
            size < 0.
                || size.fract() != 0.
                || host < -1.
                || host >= rows.len() as f64
                || host.fract() != 0.
        })
    {
        return Err(());
    }
    Ok(rows)
}

fn removals(rows: &[Row], selected: &mut [bool], extra: Option<usize>) {
    for (i, row) in rows.iter().enumerate() {
        selected[i] = row[4] != 0. || Some(i) == extra;
    }
    // The rig is in install order, not necessarily host order after a move.
    // Each successful pass marks at least one previously unmarked program.
    loop {
        let mut changed = false;
        for (i, row) in rows.iter().enumerate() {
            if !selected[i] && row[3] >= 0. && selected[row[3] as usize] {
                selected[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

// A backwards pass uses each account at most once, including a program
// using zero ordinary MU. Reuse the same table across all proposed trashes.
fn fundable(rows: &[Row], selected: &[bool], needed: f64, best: &mut [f64]) -> bool {
    if rows
        .iter()
        .zip(selected)
        .any(|(row, &gone)| gone && row[5] != 0.)
    {
        return false;
    }
    if needed <= 0. {
        return true;
    }
    best.fill(0.);
    for (&[size, credits, discount, ..], &gone) in rows.iter().zip(selected) {
        let value = credits + discount;
        if gone || value == 0. {
            continue;
        }
        let size = size as usize;
        for n in (size..best.len()).rev() {
            best[n] = best[n].max(best[n - size] + value);
        }
        if best[best.len() - 1] >= needed {
            return true;
        }
    }
    false
}

pub(super) fn funding(words: &mut [f64]) -> Result {
    let [available, shortfall, review, valid, words @ ..] = words else {
        return Err(());
    };
    let rows = programs(words)?;
    if *available < 0. || available.fract() != 0. {
        return Err(());
    }
    // The initial shortfall still includes the stored credits but does
    // not yet include any per-program discounts.
    let needed = rows.iter().fold(*shortfall, |n, row| n + row[1]);
    let occupied = rows
        .iter()
        .filter(|row| row[1] != 0. || row[2] != 0.)
        .map(|r| r[0])
        .sum();
    let capacity = available.min(occupied) as usize;
    let mut best = vec![0.; capacity.checked_add(1).ok_or(())?];
    let mut selected = vec![false; rows.len()];
    if *review == 0. {
        removals(rows, &mut selected, None);
        *valid = f64::from(fundable(rows, &selected, needed, &mut best));
    } else {
        for i in 0..rows.len() {
            rows[i][6] = 0.;
            if rows[i][4] != 0. || rows[i][5] != 0. {
                continue;
            }
            removals(rows, &mut selected, Some(i));
            rows[i][6] = f64::from(fundable(rows, &selected, needed, &mut best));
        }
    }
    Ok(())
}

// A submitted plan is final. Unlike the picker, it cannot assume any
// further programs will be trashed. Discounts reverse before flooring.
pub(super) fn validate(words: &mut [f64]) -> Result {
    let [memory, limit, cost, credits, valid, words @ ..] = words else {
        return Err(());
    };
    let rows = programs(words)?;
    let mut removed = vec![false; rows.len()];
    removals(rows, &mut removed, None);
    for (&[size, stored, discount, _, _, host, _], gone) in rows.iter().zip(removed) {
        if !gone {
            continue;
        }
        if host != 0. {
            *valid = 0.;
            return Ok(());
        }
        *memory -= size;
        *cost += discount;
        *credits -= stored;
    }
    *valid = f64::from(*memory <= *limit && cost.max(0.) <= *credits);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_trashes_leaving_enough_funding_within_memory_are_offered() {
        // One ordinary MU left. Need three contributions, including the
        // zero-MU source. Neither two-MU program can supply that last one.
        let mut words = [
            1., 1., 1., 0., 0., 1., 0., -1., 0., 0., 0., 1., 1., 1., -1., 0., 0., 0., 2., 0., 3.,
            -1., 0., 0., 0.,
        ];
        funding(&mut words).unwrap();
        assert_eq!([words[10], words[17], words[24]], [0., 0., 1.]);
    }

    #[test]
    fn grouped_removal_rechecks_host_and_descendants_once_in_any_order() {
        let mut words = [
            5., 4., -1., 2., 0., 1., 1., 2., 1., 1., 0., 0., 1., 0., 0., 2., 0., 0., 0., 1., 0.,
            0., -1., 1., 0., 0.,
        ];
        let mut protected = words;
        protected[17] = 1.;
        validate(&mut protected).unwrap();
        assert_eq!(protected[4], 0.);
        validate(&mut words).unwrap();
        assert_eq!(words[..5], [2., 4., 1., 1., 1.]);
    }
}
