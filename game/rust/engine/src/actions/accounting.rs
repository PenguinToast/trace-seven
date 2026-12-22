//! Click and credit transitions are shared by basic actions and printed
//! effects. The host delivers the emitted reactions in resolution order.
use super::Result;

const BEFORE_ACTIONS: u32 = 1;
const RUN_LOSS: u32 = 2;
const TRACK_LOSS: u32 = 4;
const FIRST_RUN_LOSS: u32 = 8;
const FIRST_SPEND: u32 = 16;
const CLICK_LOSS: u32 = 32;
const REFUND_LOSS: u32 = 64;
const GAIN_IN_RUN: u32 = 128;

pub(super) fn clicks(words: &mut [f64]) -> Result {
    let [
        balance,
        amount,
        runner,
        own_turn,
        paid,
        before,
        run,
        in_run,
        track_run,
        lost_in_run,
        first_loss,
        first_spend,
        track_spend,
        eligible,
        losses,
        genetics,
        gained,
        effects,
    ] = words
    else {
        return Err(());
    };
    *balance += *amount;
    let spent = *amount < 0. && *paid != 0. && *own_turn != 0.;
    let mut flags = if spent && *before != 0. {
        BEFORE_ACTIONS
    } else {
        0
    };
    if *runner != 0. {
        if *amount < 0. {
            if *run != 0. {
                flags |= RUN_LOSS;
            }
            if *in_run != 0. {
                if *track_run != 0. {
                    *lost_in_run -= *amount;
                    flags |= TRACK_LOSS;
                }
                if *first_loss == 0. {
                    flags |= FIRST_RUN_LOSS;
                }
            }
            if spent && *first_spend == 0. && *track_spend != 0. {
                flags |= FIRST_SPEND;
            }
            // Lost clicks count once per event, never once per click.
            if *paid == 0. && *eligible != 0. {
                *losses += 1.;
                flags |= CLICK_LOSS;
                if *losses == 1. || (*losses == 2. && *genetics != 0.) {
                    flags |= REFUND_LOSS;
                }
            }
        } else if *amount > 0. && *in_run != 0. {
            *gained += 1.;
            flags |= GAIN_IN_RUN;
        }
    }
    *effects = f64::from(flags);
    Ok(())
}

const CORP_DEMAND: u32 = 1;
const POOL_EMPTY: u32 = 2;
const CORP_LOSS: u32 = 4;
const FIRST_CORP_INCOME: u32 = 8;
const CARD_INCOME: u32 = 16;

pub(super) fn pool(words: &mut [f64]) -> Result {
    let [
        balance,
        amount,
        runner,
        frozen,
        corp_effect,
        card,
        first,
        self_income,
        effects,
    ] = words
    else {
        return Err(());
    };
    if *runner != 0. && *amount < 0. && *frozen != 0. {
        *effects = -1.;
        return Ok(());
    }
    let previous = *balance;
    *balance = (previous + *amount).max(0.);
    *amount = *balance - previous;
    let mut flags: u32 = 0;
    if *amount < 0. {
        if *runner != 0. {
            if *corp_effect != 0. {
                flags |= CORP_DEMAND;
            }
            if *balance == 0. {
                flags |= POOL_EMPTY;
            }
        } else {
            flags |= CORP_LOSS;
        }
    } else if *amount > 0. && *runner == 0. && *card != 0. {
        if *first == 0. {
            flags |= FIRST_CORP_INCOME;
        }
        if *self_income == 0. {
            flags |= CARD_INCOME;
        }
    }
    *effects = f64::from(flags);
    Ok(())
}

// Refunds resolve before the selected action begins. Count only the
// clicks observed by each active copy and stop once that copy pays out.
pub(super) fn refunds(words: &mut [f64]) -> Result {
    let [cost, rows @ ..] = words else {
        return Err(());
    };
    let (rows, tail) = rows.as_chunks_mut::<3>();
    if !tail.is_empty() {
        return Err(());
    }
    for [spent, threshold, award] in rows {
        *spent += *cost;
        if *spent < *threshold {
            *award = 0.;
        }
    }
    Ok(())
}

// Action history changes once, after every nested payment, choice or
// reaction completes. Paid options in the same window do not reach here.
pub(super) fn finish(words: &mut [f64]) -> Result {
    let [repeat, count, distinct, expend, ability, resource] = words else {
        return Err(());
    };
    *repeat += 1.;
    *count += 1.;
    if *repeat == 1. {
        *distinct += 1.;
    }
    *expend = f64::from(*expend != 0.);
    *resource = f64::from(*ability != 0. && *resource != 0.);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runner_loss_and_spend_share_run_effects_but_only_losses_trigger_refunds() {
        let mut loss = [
            4., -2., 1., 1., 0., 1., 1., 1., 1., 0., 0., 0., 1., 1., 1., 1., 0., 0.,
        ];
        let mut spend = loss;
        spend[4] = 1.;
        clicks(&mut loss).unwrap();
        clicks(&mut spend).unwrap();
        let shared = RUN_LOSS | TRACK_LOSS | FIRST_RUN_LOSS;
        assert_eq!([loss[0], loss[9], loss[14]], [2., 2., 2.]);
        assert_eq!(loss[17], f64::from(shared | CLICK_LOSS | REFUND_LOSS));
        assert_eq!([spend[0], spend[9], spend[14]], [2., 2., 1.]);
        assert_eq!(spend[17], f64::from(shared | BEFORE_ACTIONS | FIRST_SPEND));
    }

    #[test]
    fn frozen_pool_suppresses_income_for_demands_and_losses_are_capped() {
        let mut loss = [2., -5., 1., 1., 1., 0., 0., 0., 0.];
        pool(&mut loss).unwrap();
        assert_eq!([loss[0], loss[8]], [2., -1.]);
        loss[3] = 0.;
        pool(&mut loss).unwrap();
        assert_eq!(
            [loss[0], loss[1], loss[8]],
            [0., -2., f64::from(CORP_DEMAND | POOL_EMPTY)]
        );
    }
}
