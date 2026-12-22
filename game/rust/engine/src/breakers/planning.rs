use super::Result;

// Compute the manual grip preview and the credit/counter shortcut together.
// Trashing grip cards can trigger reactions, so it never prepays a break.
pub(super) fn plan(words: &mut [f64]) -> Result {
    let [
        diff,
        left,
        max,
        money,
        pump,
        pump_cost,
        breaks,
        break_cost,
        can_target,
        counter_cost,
        counters,
        boost_strength,
        boost_balance,
        grip_pump,
        hand,
    ] = *words
    else {
        return Err(());
    };
    // Output: grip cards (zero if unavailable), charges, credit pumps
    // (-1 if unavailable), spend, affordable batches, boost counters, and
    // a full-break price (-1 if unavailable; a price of zero is legal).
    words[..7].copy_from_slice(&[0., 0., -1., 0., 0., 0., -1.]);
    let charges = if counter_cost > 0. {
        (counters / counter_cost).floor()
    } else {
        f64::INFINITY
    };
    if charges < 1. || breaks <= 0. {
        return Ok(());
    }
    if grip_pump > 0. && diff > 0. {
        let cards = (diff / grip_pump).ceil();
        if cards <= hand {
            words[0] = cards;
            words[1] = charges;
        }
    }
    if can_target == 0. {
        return Ok(());
    }
    let times = if diff <= 0. {
        0.
    } else if pump > 0. {
        (diff / pump).ceil()
    } else if boost_strength > 0. {
        let count = (diff / boost_strength).ceil();
        if boost_balance < count {
            return Ok(());
        }
        words[5] = count;
        0.
    } else {
        return Ok(());
    };
    let spend = times * pump_cost;
    if money < spend + break_cost {
        return Ok(());
    }
    let affordable = charges.min(if break_cost > 0. {
        ((money - spend) / break_cost).floor()
    } else {
        left
    });
    words[2..5].copy_from_slice(&[times, spend, affordable]);
    let batches = (left / breaks).ceil();
    let total = spend + batches * break_cost;
    if left <= max && batches <= affordable && money >= total {
        words[6] = total;
    }
    Ok(())
}

// Recheck unpaid terms after each interrupt. A counter ability may offer
// a smaller final batch. Older saved games charge the tax separately.
pub(super) fn activate(words: &mut [f64]) -> Result {
    let [
        quoted_count,
        quoted_price,
        count,
        price,
        counter,
        taxed,
        pending,
    ] = *words
    else {
        return Err(());
    };
    let batch = quoted_count.min(pending);
    let valid = if counter >= 0. {
        counter == quoted_count
            && count >= batch
            && (taxed < 0. || taxed == 0. && price == quoted_price)
    } else {
        count == quoted_count && price == quoted_price
    };
    words[0] = if valid { batch } else { 0. };
    Ok(())
}
