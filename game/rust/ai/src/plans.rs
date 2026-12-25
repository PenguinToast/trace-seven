//! Compare independently generated lines. Keep verifier-backed finishes
//! distinct from estimates. A payoff and a deadline delta use the same
//! units within a decision, with the acting seat's sign.
use std::cmp::Reverse;
pub(crate) mod budget;
mod chain;
pub(crate) mod goal;
pub(crate) mod window;
pub(crate) use chain::{Finish, Position, chain};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Value {
    win: bool,
    safe: bool,
    utility: i64,
    finish: Option<Finish>,
    improvements: u8,
    immediate: i64,
}

impl Value {
    pub(crate) fn new(utility: f64) -> Self {
        Self {
            win: false,
            safe: true,
            utility: Self::units(utility),
            finish: None,
            improvements: 0,
            immediate: 0,
        }
    }

    fn units(amount: f64) -> i64 {
        debug_assert!(amount.is_finite());
        (amount * 10_000.).round() as i64
    }

    pub(crate) fn win(mut self, win: bool) -> Self {
        self.win |= win;
        self
    }

    pub(crate) fn loss(mut self, loss: bool) -> Self {
        self.safe &= !loss;
        self
    }

    pub(crate) fn contest(mut self, delta: f64) -> Self {
        self.utility = self.utility.saturating_add(Self::units(delta));
        self
    }

    /// Among equally valuable tactics, prefer the position with a
    /// conditional path to the goal. Never promote a forecast to a win.
    pub(crate) fn follow(mut self, finish: Option<Finish>) -> Self {
        self.finish = finish;
        self
    }

    /// An executable improvement (e.g. a refunded run to the same
    /// room) breaks ties. It does not raise a line's estimated reward.
    pub(crate) fn improved(mut self, steps: u8) -> Self {
        self.improvements = steps;
        self
    }

    /// Break otherwise equal multi-action quotes using the immediate
    /// value of the legal step, before resorting to the canonical key.
    pub(crate) fn immediate(mut self, immediate: f64) -> Self {
        self.immediate = Self::units(immediate);
        self
    }

    /// Use only for responses under the other player's control. Chance
    /// (including a random HQ sample) belongs in the estimated payoff.
    pub(crate) fn worst(self, other: Self) -> Self {
        self.min(other)
    }
}

/// An action can lead to several voluntary continuations. Keep its best
/// achievable result. Index here is in the canonical visible menu.
#[derive(Default)]
pub(crate) struct Plans {
    lead: Option<(Value, Reverse<usize>)>,
}

impl Plans {
    pub(crate) fn add(&mut self, action: usize, value: Value) {
        let line = (value, Reverse(action));
        self.lead = Some(self.lead.map_or(line, |old| old.max(line)));
    }

    pub(crate) fn best(&self) -> Option<usize> {
        self.lead.map(|(_, Reverse(i))| i)
    }

    /// Because survival outranks utility, this also describes every
    /// submitted alternative. Widen the search before accepting the risk.
    pub(crate) fn all_exposed(&self) -> bool {
        self.lead.is_some_and(|(v, _)| !v.win && !v.safe)
    }
}
