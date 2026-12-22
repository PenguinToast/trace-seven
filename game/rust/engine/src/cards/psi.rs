use super::{Side, amount, bid};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Instruction {
    Bid {
        side: Side,
        cap: u32,
        max: u32,
        automatic: bool,
    },
    Pay(Side, u32),
    Reveal(bool),
    Resolve(bool),
}

fn instruction(words: &[f64]) -> Option<Instruction> {
    use Instruction::*;
    use Side::*;
    let &[
        corp,
        runner,
        stage,
        corp_money,
        runner_money,
        restricted,
        operation,
    ] = words
    else {
        return None;
    };
    let (corp, runner, stage) = (bid(corp)?, bid(runner)?, amount(stage)?);
    if corp.is_some_and(|n| n > 2) || runner.is_some_and(|n| n > 2) {
        return None;
    }
    match (corp, runner, stage) {
        (_, None, 0) => {
            // Government Investigations limits both players. An operation
            // automatically commits zero only if that seat has no money.
            let cap = if restricted != 0. { 1 } else { 2 };
            let (side, cash) = if corp.is_none() {
                (Corp, corp_money)
            } else {
                (Runner, runner_money)
            };
            Some(Bid {
                side,
                cap,
                max: cap.min(amount(cash)?),
                automatic: operation != 0. && cash == 0.,
            })
        }
        // No payment, observation or reveal before both bids exist.
        (Some(c), Some(_), 0) => Some(Pay(Corp, c)),
        (Some(_), Some(r), 1) => Some(Pay(Runner, r)),
        (Some(c), Some(r), 2) => Some(Reveal(c != r)),
        (Some(c), Some(r), 3) => Some(Resolve(c != r)),
        _ => None,
    }
}

pub(super) fn next(words: &mut [f64]) -> Option<()> {
    use Instruction::*;
    let response = match instruction(words)? {
        Bid {
            side,
            cap,
            max,
            automatic,
        } => [
            0.,
            side as u8 as f64,
            cap as f64,
            max as f64,
            u8::from(automatic) as f64,
        ],
        Pay(side, n) => [1., side as u8 as f64, n as f64, 0., 0.],
        Reveal(different) => [2., u8::from(different) as f64, 0., 0., 0.],
        Resolve(different) => [3., u8::from(different) as f64, 0., 0., 0.],
    };
    words[..5].copy_from_slice(&response);
    Some(())
}

// The printed instruction belongs to the original card, including for
// copied subroutines. Read the current grip and credit pool after reactions.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Effect {
    Nothing,
    EndRun,
    Draw,
    Lose,
    Net,
    Core,
    OnlySource,
    SkipSource,
    DenySteal,
    CorpSelects,
    ExtraAccess,
    Power,
    Ask,
}

pub(super) fn award(words: &mut [f64]) -> Option<()> {
    use Effect::*;
    let &[
        rule,
        different,
        credits,
        grip,
        amount_printed,
        installed,
        during_run,
    ] = &*words
    else {
        return None;
    };
    let different = different != 0.;
    let (effect, value) = match (amount(rule)?, different) {
        (1, true) => (EndRun, 0),
        (2, true) => (Draw, amount(amount_printed)?),
        (3, true) => (Lose, amount(credits)?.min(amount(amount_printed)?)),
        (4, true) => (Net, amount(grip)?),
        (5, true) => (Core, amount(amount_printed)?),
        (5, false) => (Net, amount(amount_printed)?),
        (6, true) => (OnlySource, 0),
        (6, false) => (SkipSource, 0),
        (7, true) => (DenySteal, 0),
        (8, true) => (CorpSelects, 0),
        (9, false) => (ExtraAccess, 1),
        (10, true) => (Power, 1),
        (11, _) => (Net, if different { 2 } else { 1 }),
        (12, true) => (Ask, 0),
        (13, true) if installed != 0. => (Ask, 0),
        (14, true) if during_run != 0. => (Ask, 0),
        (1..=14, _) => (Nothing, 0),
        _ => return None,
    };
    words[0] = effect as u8 as f64;
    words[1] = value as f64;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{Instruction::*, Side::*, instruction};

    #[test]
    fn first_zero_is_committed_but_neither_seat_pays_until_both_bid() {
        let mut state = [0., -1., 0., 0., 5., 1., 1.];
        assert_eq!(
            instruction(&state),
            Some(Bid {
                side: Runner,
                cap: 1,
                max: 1,
                automatic: false
            })
        );
        state[1] = 1.;
        assert_eq!(instruction(&state), Some(Pay(Corp, 0)));
        state[2] = 1.;
        assert_eq!(instruction(&state), Some(Pay(Runner, 1)));
        state[2] = 2.;
        assert_eq!(instruction(&state), Some(Reveal(true)));
        // A secretBid reaction can suspend. Never pay or reveal again.
        state[2] = 3.;
        assert_eq!(instruction(&state), Some(Resolve(true)));
    }

    #[test]
    fn only_an_operation_forces_a_zero_bid_without_a_prompt() {
        for operation in [false, true] {
            let state = [-1., -1., 0., 0., 8., 0., u8::from(operation) as f64];
            assert_eq!(
                instruction(&state),
                Some(Bid {
                    side: Corp,
                    cap: 2,
                    max: 0,
                    automatic: operation
                })
            );
        }
    }
}
