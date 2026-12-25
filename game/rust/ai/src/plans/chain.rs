//! Compose already priced tactics over distinct, known point opportunities.
//! A turn is relative to the acting player's current action phase. The
//! adapters own payments, intervening replies and the validity of each quote.
use std::cmp::Reverse;

const MAX_PRIZES: usize = 6;
const WIDTH: usize = 3;

/// Only the clock and unrestricted bank are common. Expiring funds must be
/// settled by the adapter. Carry any other dependency of later steps in S.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Position<S> {
    pub turn: usize,
    pub points: i64,
    pub clicks: i64,
    pub cash: i64,
    pub state: S,
}

/// A complete sequence under the quotes' assumptions. Earlier is better.
/// This is deliberately distinct from the verifier's win and safety flags.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Finish(Reverse<u16>);

impl Finish {
    fn at(turn: usize) -> Option<Self> {
        Some(Self(Reverse(u16::try_from(turn).ok()?)))
    }

    pub(crate) fn turn(self) -> usize {
        usize::from(self.0.0)
    }
}

#[derive(Clone, Copy)]
struct Path<S> {
    at: Position<S>,
    taken: u8,
    available: i64,
}

impl<S: Eq> Path<S> {
    /// Only comparable when the same targets, clock and other balances
    /// remain. An adapter must put non-monotone dependencies in its state.
    fn covers(&self, other: &Self) -> bool {
        self.taken == other.taken
            && self.at.state == other.at.state
            && self.at.turn == other.at.turn
            && self.at.points == other.at.points
            && self.at.cash >= other.at.cash
            && self.at.clicks >= other.at.clicks
    }

    fn priority(&self) -> (Reverse<usize>, i64, i64, i64) {
        (
            Reverse(self.at.turn),
            self.at.points,
            self.at.clicks,
            self.at.cash,
        )
    }
}

/// A depth is a claimed prize, even if earning its price takes several
/// turns. The beam visits at most 6 + 3*(5+4+3+2+1) = 51 transitions.
/// None may mean pruning or incomplete information, never a proved loss.
/// Price indices must represent distinct copies in a stable visible order.
pub(crate) fn chain<S: Copy + Eq>(
    start: Position<S>,
    goal: i64,
    prizes: &[i64],
    mut step: impl FnMut(Position<S>, u8, usize) -> Option<Position<S>>,
) -> Option<Finish> {
    let available = prizes.iter().sum::<i64>();
    if prizes.len() > MAX_PRIZES
        || prizes.iter().any(|&n| n <= 0)
        || start.points >= goal
        || start.points + available < goal
        || start.cash < 0
        || start.clicks < 0
    {
        return None;
    }
    let mut best: Option<Finish> = None;
    let mut layer = [None; WIDTH];
    layer[0] = Some(Path {
        at: start,
        taken: 0,
        available,
    });
    for _ in prizes {
        let mut next: [Option<Path<S>>; WIDTH] = [None; WIDTH];
        for path in layer.into_iter().flatten() {
            if best.is_some_and(|f| path.at.turn >= f.turn()) {
                continue;
            }
            for (index, &points) in prizes.iter().enumerate() {
                let bit = 1 << index;
                if path.taken & bit != 0 {
                    continue;
                }
                let Some(at) = step(path.at, path.taken, index) else {
                    continue;
                };
                let available = path.available - points;
                if at.points <= path.at.points
                    || at.points > path.at.points + points
                    || at.turn < path.at.turn
                    || at.cash < 0
                    || at.clicks < 0
                    || at.points + available < goal
                {
                    continue;
                }
                if at.points >= goal {
                    best = best.max(Finish::at(at.turn));
                    if at.turn == start.turn {
                        return best;
                    }
                    continue;
                }
                let candidate = Path {
                    at,
                    taken: path.taken | bit,
                    available,
                };
                if next.iter().flatten().any(|old| old.covers(&candidate)) {
                    continue;
                }
                for entry in &mut next {
                    if entry.is_some_and(|old| candidate.covers(&old)) {
                        *entry = None;
                    }
                }
                let slot = next
                    .iter_mut()
                    .min_by_key(|entry| entry.map(|p| p.priority()))?;
                if slot.is_none_or(|p| candidate.priority() > p.priority()) {
                    *slot = Some(candidate);
                }
            }
        }
        if next.iter().all(Option::is_none) {
            break;
        }
        layer = next;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::Value;

    /// Two prizes have equal immediate value. Only one order can
    /// preserve the single-use waiver for the expensive third prize.
    #[test]
    fn retain_a_different_inventory_until_the_final_payment() {
        let run = |waiver: bool| {
            let start = Position {
                turn: 0,
                points: 1,
                cash: 2,
                clicks: 1,
                state: waiver,
            };
            chain(start, 7, &[2, 2, 2], |mut p, claimed, i| {
                if i == 2 && claimed != 3 {
                    return None;
                }
                if i == 0 && claimed == 0 || i == 2 {
                    if !p.state {
                        return None;
                    }
                    p.state = false;
                } else {
                    p.cash -= 1;
                }
                p.points += 2;
                p.turn += 2;
                Some(p)
            })
        };
        assert!(run(false).is_none());
        let finish = run(true).unwrap();
        assert_eq!(finish.turn(), 6);
        let conditional = Value::new(1.).follow(Some(finish));
        assert!(conditional > Value::new(1.));
        assert!(conditional < Value::new(1.01));
        assert!(conditional < Value::new(0.).win(true));
        assert!(conditional.loss(true) < Value::new(0.));
    }

    #[test]
    fn a_long_finish_can_use_every_target_but_cannot_repeat_one() {
        let p = Position {
            turn: 0,
            points: 1,
            cash: 0,
            clicks: 0,
            state: (),
        };
        let mut work = 0;
        let finish = chain(p, 7, &[1; 6], |mut p, taken, idx| {
            work += 1;
            assert_eq!(taken & (1 << idx), 0);
            p.points += 1;
            p.turn += 2;
            Some(p)
        });
        assert_eq!(finish.unwrap().turn(), 12);
        assert!(work <= 51);
        assert!(chain(p, 7, &[1; 5], |_, _, _| unreachable!()).is_none());
    }
}
