use super::{Side, amount, bid};

pub(super) fn next(words: &mut [f64]) -> Option<()> {
    use Side::*;
    let &[
        base,
        corp,
        runner,
        reversed,
        no_link,
        current_link,
        repeat_at,
    ] = &*words
    else {
        return None;
    };
    let (corp, runner) = (bid(corp)?, bid(runner)?);
    let first = if reversed != 0. { Runner } else { Corp };
    let (opening, responding) = if first == Corp {
        (corp, runner)
    } else {
        (runner, corp)
    };
    let (next, paid) = match (opening, responding) {
        (None, None) => (first, None),
        (Some(_), None) => (first.other(), Some(first)),
        (Some(_), Some(_)) => (first, Some(first.other())),
        (None, Some(_)) => return None,
    };
    // In a reversed trace the Runner payment can fund the Corp's reply.
    // Only the most recent payer generates income, even after a suspension.
    let income_bid = if paid == Some(Runner) {
        runner.unwrap_or(0)
    } else {
        0
    };
    let link = if no_link != 0. { 0. } else { current_link };
    let strength = amount(base)? as f64 + f64::from(corp.unwrap_or(0));
    let resistance = link + f64::from(runner.unwrap_or(0));
    let complete = responding.is_some();
    let success = complete && strength > resistance;
    // The additional instruction on strength-threshold traces can fire
    // even on a tie or failure. It never generates a successfulTrace event.
    let bonus = complete && repeat_at >= 0. && strength >= repeat_at;
    words[0] = next as u8 as f64;
    words[1] = paid.map_or(-1., |side| side as u8 as f64);
    words[2] = f64::from(income_bid);
    words[3] = strength;
    words[4] = resistance;
    words[5] = if !complete {
        0.
    } else if success {
        1.
    } else if bonus {
        2.
    } else {
        3.
    };
    words[6] = u8::from(bonus) as f64;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::next;

    #[test]
    fn runner_first_income_is_available_before_the_reply_and_paid_only_once() {
        let mut runner = [4., -1., 4., 1., 1., 3., -1.];
        next(&mut runner).unwrap();
        assert_eq!(runner[..3], [0., 1., 4.]);
        let mut corp = [4., 1., 4., 1., 1., 3., -1.];
        next(&mut corp).unwrap();
        assert_eq!(corp[1..3], [0., 0.]);
        // The first trace on Net Quarantine ignores the three printed link.
        assert_eq!(corp[3..], [5., 4., 1., 0.]);
    }

    #[test]
    fn strength_threshold_is_independent_of_trace_success() {
        let mut tied = [3., 2., 4., 0., 0., 1., 5.];
        next(&mut tied).unwrap();
        assert_eq!(tied[3..], [5., 5., 2., 1.]);
        let mut won = [3., 2., 3., 0., 0., 1., 5.];
        next(&mut won).unwrap();
        assert_eq!(won[3..], [5., 4., 1., 1.]);
    }
}
