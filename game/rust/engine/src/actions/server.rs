//! Corp installs. These checks happen before any click, card or credit
//! leaves play. Both replayed and live plans use the same ordered slots.
use super::Result;

fn index(value: f64, count: usize) -> std::result::Result<usize, ()> {
    if value >= 0. && value.fract() == 0. && value < count as f64 {
        Ok(value as usize)
    } else {
        Err(())
    }
}

// Return a 1-based rank for every selected slot. Mandatory conflicts go
// first in root order. Voluntary trashes retain the player's chosen order.
pub(super) fn replacements(words: &mut [f64]) -> Result {
    let [count, minimum, required, reason, words @ ..] = words else {
        return Err(());
    };
    let (ranks, rest) = words.split_at_mut(index(*count, words.len() + 1)?);
    let (mandatory, choices) = rest.split_at(index(*required, rest.len() + 1)?);
    ranks.fill(0.);
    if (choices.len() as f64) < *minimum {
        *reason = 1.;
        return Ok(());
    }
    let mut invalid = false;
    for &slot in choices {
        match index(slot, ranks.len()) {
            Ok(i) if ranks[i] == 0. => ranks[i] = -1.,
            _ => invalid = true,
        }
    }
    for (position, &slot) in mandatory.iter().enumerate() {
        let Some(rank) = index(slot, ranks.len()).ok().map(|i| &mut ranks[i]) else {
            *reason = 2.;
            return Ok(());
        };
        if *rank != -1. {
            *reason = 2.;
            return Ok(());
        }
        *rank = (position + 1) as f64;
    }
    if invalid {
        *reason = 3.;
        return Ok(());
    }
    let mut rank = mandatory.len();
    for &i in choices {
        let slot = &mut ranks[i as usize];
        if *slot < 0. {
            rank += 1;
            *slot = rank as f64;
        }
    }
    *reason = 0.;
    Ok(())
}

// Splitting a discount cannot reduce additional install costs. Reserve
// enough for rez when local install funds are available. The remaining
// legal allocations form a contiguous range, without repricing each value.
pub(super) fn discount(words: &mut [f64]) -> Result {
    let [
        total,
        full,
        remaining,
        protected,
        available,
        pool,
        rez,
        preferred,
        minimum,
    ] = words
    else {
        return Err(());
    };
    let hosted = *available - *pool;
    let saving = if *protected != 0. {
        *full - *remaining
    } else {
        *full
    };
    *preferred = total
        .min(saving)
        .min((*full - hosted).max(*total - *rez).max(0.));
    *minimum = if *remaining > *available {
        *total + 1.
    } else {
        (*full - *available).max(0.)
    };
    Ok(())
}

// The last defender removes the outer-ice tax. An additional charge on
// the server itself survives, and the base positional charge can be waived.
pub(super) fn ice(words: &mut [f64]) -> Result {
    let [
        fee,
        count,
        removable,
        free,
        tax,
        floor,
        available,
        cheapest,
        minimum,
        empty,
    ] = words
    else {
        return Err(());
    };
    let saving = if *free != 0. { 0. } else { *removable };
    *cheapest = (*fee - saving - if removable == count { *tax } else { 0. }).max(*floor);
    *minimum = (*fee - *available).max(0.);
    if *minimum > *count && *minimum <= *count + *tax {
        *minimum = *count;
    }
    *empty = (*fee - *count - *tax).max(*floor);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mandatory_conflicts_precede_voluntary_trash_and_duplicate_slots_fail() {
        let mut words = [4., 0., 1., 0., 0., 0., 0., 0., 1., 3., 1., 0.];
        replacements(&mut words).unwrap();
        assert_eq!(words[3..8], [0., 3., 1., 0., 2.]);
        words[11] = 3.;
        replacements(&mut words).unwrap();
        assert_eq!(words[3], 3.);
        words[10] = 2.;
        replacements(&mut words).unwrap();
        assert_eq!(words[3], 2.);
    }

    #[test]
    fn installed_funds_preserve_the_rez_allowance_and_the_unavoidable_cost() {
        let mut words = [5., 4., 2., 1., 3., 0., 3., 0., 0.];
        discount(&mut words).unwrap();
        assert_eq!(words[7..], [2., 1.]);
        words[5] = 3.;
        words[3] = 0.;
        discount(&mut words).unwrap();
        assert_eq!(words[7..], [4., 1.]);
    }

    #[test]
    fn final_ice_removes_outer_tax_but_never_the_server_charge() {
        let mut words = [4., 2., 2., 0., 1., 1., 1., 0., 0., 0.];
        ice(&mut words).unwrap();
        assert_eq!(words[7..], [1., 2., 1.]);
        words[2] = 1.;
        ice(&mut words).unwrap();
        assert_eq!(words[7], 3.);
    }
}
