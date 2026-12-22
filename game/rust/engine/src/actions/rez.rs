//! Rez decisions before and after the Corp commits to a payment.
//! Additional costs survive a credit waiver. Only a free rez skips them.
use super::Result;

#[repr(u8)]
enum Restriction {
    Available,
    EmptyHq,
    Blocked,
    Locked,
    Printed,
    Short,
}

// Both the public quote and a hypothetical shortfall hint use the same
// minimum. A discount can reduce the printed cost, never the surcharge.
pub(super) fn assess(words: &mut [f64]) -> Result {
    let [
        ice,
        hand,
        random_trash,
        outer,
        block_outer,
        blocked,
        remaining,
        turn,
        score_lock,
        through,
        until_turn,
        printed,
        quoted,
        surcharge,
        discount,
        exchange,
        available,
        reason,
        short,
    ] = words
    else {
        return Err(());
    };
    let ice = *ice != 0.;
    let free = *discount == f64::INFINITY;
    *quoted = if free {
        0.
    } else {
        (*quoted - *discount - *exchange).max(*surcharge)
    };
    *short = *quoted - *available;
    let rule = if !ice && !free && *hand == 0. && *random_trash != 0. {
        Restriction::EmptyHq
    } else if *blocked != 0. || (ice && (*remaining == 0. || (*outer != 0. && *block_outer != 0.)))
    {
        Restriction::Blocked
    } else if *score_lock == *turn || *through >= *turn || *until_turn != 0. {
        Restriction::Locked
    } else if *printed != 0. {
        Restriction::Printed
    } else if *short > 0. {
        Restriction::Short
    } else {
        Restriction::Available
    };
    *reason = f64::from(rule as u8);
    Ok(())
}

#[repr(u8)]
enum Next {
    Stop,
    ChooseAdditional,
    Fund,
    PayAdditional,
    TrashHq,
    Reveal,
}

// An exchange or additional cost can interrupt this sequence. Do not
// charge twice on resume or reveal a card removed by its own payment.
pub(super) fn advance(words: &mut [f64]) -> Result {
    let [
        phase,
        cost,
        surcharge,
        free,
        available,
        ice,
        random_trash,
        additional,
        installed,
        rezzed,
        hand,
        next,
    ] = words
    else {
        return Err(());
    };
    let step = match *phase {
        // The quoted price may have changed in a voluntary exchange.
        0. => {
            if *free != 0. {
                *surcharge = 0.;
            }
            *cost += *surcharge;
            *random_trash = f64::from(*free == 0. && *ice == 0. && *random_trash != 0.);
            if *cost < 0. || *cost > *available {
                Next::Stop
            } else if *additional != 0. && *free == 0. {
                Next::ChooseAdditional
            } else {
                Next::Fund
            }
        }
        // Pay the selected non-credit cost after paying credits.
        1. if *additional != 0. => Next::PayAdditional,
        2. if *installed == 0. || *rezzed != 0. => Next::Stop,
        1. | 2. if *random_trash != 0. => {
            if *hand > 0. {
                Next::TrashHq
            } else {
                Next::Stop
            }
        }
        1. | 2. => Next::Reveal,
        _ => return Err(()),
    };
    *next = f64::from(step as u8);
    Ok(())
}

// The paid-window forecast consumes the same per-run allowance but
// does not write marks on the live card. A missing allowance is unlimited.
pub(super) fn ice(words: &mut [f64]) -> Result {
    let [count, remaining, turn, tracks_turn, tracks_order] = words else {
        return Err(());
    };
    *count += 1.;
    if *remaining > 0. {
        *remaining -= 1.;
    }
    *tracks_turn = if *tracks_turn != 0. { *turn } else { -1. };
    *tracks_order = if *tracks_order != 0. { *count } else { 0. };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_discount_waives_only_the_printed_cost_and_locks_beat_shortfalls() {
        let mut quote = [
            1., 0., 0., 1., 0., 0., 1., 7., -1., 7., 0., 0., 8., 2., 5., 6., 1., 0., 0.,
        ];
        assess(&mut quote).unwrap();
        assert_eq!([quote[12], quote[18]], [2., 1.]);
        assert_eq!(quote[17], Restriction::Locked as u8 as f64);
        quote[9] = 6.;
        assess(&mut quote).unwrap();
        assert_eq!(quote[17], Restriction::Short as u8 as f64);
        quote[14] = f64::INFINITY;
        assess(&mut quote).unwrap();
        assert_eq!(quote[17], Restriction::Available as u8 as f64);
    }

    #[test]
    fn pay_credits_before_the_in_kind_cost_then_check_hq_and_installation() {
        let mut state = [0., 2., 1., 0., 3., 0., 1., 1., 1., 0., 1., 0.];
        let mut free = state;
        free[3] = 1.;
        free[1] = 0.;
        advance(&mut free).unwrap();
        assert_eq!(
            [free[1], free[6], free[11]],
            [0., 0., Next::Fund as u8 as f64]
        );
        advance(&mut state).unwrap();
        assert_eq!(state[1], 3.);
        assert_eq!(state[11], Next::ChooseAdditional as u8 as f64);
        state[0] = 1.;
        advance(&mut state).unwrap();
        assert_eq!(state[11], Next::PayAdditional as u8 as f64);
        state[0] = 2.;
        state[8] = 0.;
        advance(&mut state).unwrap();
        assert_eq!(state[11], Next::Stop as u8 as f64);
        state[8] = 1.;
        advance(&mut state).unwrap();
        assert_eq!(state[11], Next::TrashHq as u8 as f64);
        state[6] = 0.;
        advance(&mut state).unwrap();
        assert_eq!(state[11], Next::Reveal as u8 as f64);
        assert_eq!(state[1], 3.);
    }
}
