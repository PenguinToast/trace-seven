use super::Result;

const END: u32 = 1;
const DRAW: u32 = 2;
const REMOVE: u32 = 4;
const PURGE: u32 = 8;

// A server's basic run costs one click in addition to the quoted toll.
// An agenda toll is collected by the run and isn't a credit or click cost.
pub(super) fn basics(words: &mut [f64]) -> Result {
    let [
        runner,
        clicks,
        hand,
        limit,
        postpone,
        deck,
        draws,
        tags,
        remove,
        money,
        run_money,
        menu,
        discard,
        sites @ ..,
    ] = words
    else {
        return Err(());
    };
    let (sites, tail) = sites.as_chunks_mut::<3>();
    if !tail.is_empty() {
        return Err(());
    }
    *discard = 0.;
    if *clicks <= 0. {
        *menu = f64::from(END);
        // No discard commitment across intervening action-end effects.
        if *postpone == 0. && *limit >= 0. && *hand > *limit {
            *discard = *hand - *limit;
        }
        return Ok(());
    }
    let mut options = 0;
    if *deck > 0. && (*runner == 0. || *draws != 0.) {
        options |= DRAW;
    }
    if *runner != 0. {
        if *tags > 0. && *money >= *remove {
            options |= REMOVE;
        }
    } else if *clicks >= 3. {
        options |= PURGE;
    }
    *menu = f64::from(options);
    for [extra, fee, blocked] in sites {
        *blocked = f64::from(
            *runner == 0. || *blocked != 0. || *clicks < 1. + *extra || *fee > *run_money,
        );
    }
    Ok(())
}

// Preserve the reason shown on a disabled target. Clicks take precedence
// over credits, and a missing card from HQ is checked last.
pub(super) fn target(words: &mut [f64]) -> Result {
    let [
        clicks,
        money,
        hand,
        hq,
        full,
        discount,
        price,
        reason,
        alternative,
    ] = words
    else {
        return Err(());
    };
    *price = (*full - *discount).max(0.);
    *reason = if *clicks < 1. {
        1.
    } else if *money < *price {
        2.
    } else if *hand < *hq {
        3.
    } else {
        0.
    };
    *alternative = f64::from(*reason == 0. && *full > *price && *money >= *full);
    Ok(())
}

// The first-run obligation only applies if a legal run remains *after*
// removing repeated actions. Both printed Run events from grip and basic
// runs count. Discard abilities that initiate runs do not.
const USED: u32 = 1;
const BASIC_RUN: u32 = 2;
const RUN_EVENT: u32 = 4;

pub(super) fn select(words: &mut [f64]) -> Result {
    let [different, first_run, candidates @ ..] = words else {
        return Err(());
    };
    let mut has_run = false;
    for item in candidates.iter_mut() {
        let flags = *item as u32;
        if *different != 0. && flags & USED != 0 {
            *item = 0.;
        } else if flags & (BASIC_RUN | RUN_EVENT) != 0 {
            has_run = true;
            *item = 2.;
        } else {
            *item = 1.;
        }
    }
    if has_run && *first_run != 0. {
        for item in candidates {
            *item = f64::from(*item == 2.);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_does_not_force_an_illegal_or_repeated_action() {
        let mut no_run = [1., 1., 0., 3., 5.];
        select(&mut no_run).unwrap();
        assert_eq!(no_run[2..], [1., 0., 0.]);
        let mut run = [1., 1., 0., 3., 4., 2., 0.];
        select(&mut run).unwrap();
        assert_eq!(run[2..], [0., 0., 1., 1., 0.]);
    }

    #[test]
    fn run_tolls_consume_both_the_remaining_click_and_the_correct_credits() {
        let mut menu = [
            1., 2., 3., 5., 0., 1., 0., 1., 2., 1., 2., 0., 0., 1., 2., 0., 2., 0., 0., 0., 3., 0.,
            0., 0., 1.,
        ];
        basics(&mut menu).unwrap();
        assert_eq!(menu[11], 0.);
        assert_eq!([menu[15], menu[18], menu[21], menu[24]], [0., 1., 1., 1.]);
    }

    #[test]
    fn the_optional_full_price_requires_funds_and_the_additional_hq_cost() {
        let mut trash = [1., 2., 1., 2., 2., 1., 0., 0., 0.];
        target(&mut trash).unwrap();
        assert_eq!(trash[6..], [1., 3., 0.]);
        trash[2] = 2.;
        target(&mut trash).unwrap();
        assert_eq!(trash[6..], [1., 0., 1.]);
        trash[1] = 1.;
        target(&mut trash).unwrap();
        assert_eq!(trash[6..], [1., 0., 0.]);
    }
}
