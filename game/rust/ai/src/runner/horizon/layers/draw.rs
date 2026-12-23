//! Value the best affordable route in each possible sample of the stack.
//! A single Mayfly, for example, can enable several routes but only counts
//! once. The planner considers no more than four distinct tool titles.
use crate::{PrintId, prizes::combinations};

pub(super) const TITLES: usize = 4;

#[derive(Default)]
pub(super) struct Outcomes {
    titles: Vec<(PrintId, u16)>,
    values: [f64; 1 << TITLES],
}

impl Outcomes {
    pub(super) fn offer(&mut self, needs: impl Iterator<Item = (PrintId, u16)>, value: f64) {
        let mut mask = 0;
        for (id, count) in needs {
            let bit = self
                .titles
                .iter()
                .position(|&(p, _)| p == id)
                .unwrap_or_else(|| {
                    self.titles.push((id, count));
                    self.titles.len() - 1
                });
            mask |= 1 << bit;
        }
        self.values[mask] = self.values[mask].max(value);
    }

    pub(super) fn expected(mut self, deck: usize, draws: usize) -> f64 {
        if self.titles.is_empty() || draws == 0 {
            return self.values[0];
        }
        let draws = draws.min(deck);
        let total = combinations(deck, draws);
        let mut mass = [0.; 1 << TITLES];
        let size = 1 << self.titles.len();
        // First compute the probability of seeing *only* titles from the
        // given set, plus any irrelevant cards. Duplicates occupy real slots.
        for (set, probability) in mass[..size].iter_mut().enumerate() {
            let excluded: usize = self
                .titles
                .iter()
                .enumerate()
                .filter(|(i, _)| set & (1 << i) == 0)
                .map(|(_, &(_, n))| usize::from(n))
                .sum();
            *probability = combinations(deck.saturating_sub(excluded), draws) / total;
        }
        // Remove smaller subsets to obtain the probability of each exact
        // set. A better line requiring a subset is still available.
        for i in 0..self.titles.len() {
            let bit = 1 << i;
            for set in 0..size {
                if set & bit != 0 {
                    mass[set] -= mass[set ^ bit];
                    self.values[set] = self.values[set].max(self.values[set ^ bit]);
                }
            }
        }
        mass.into_iter().zip(self.values).map(|(p, v)| p * v).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flexible_draw_can_use_the_best_single_or_pair_but_not_both() {
        let wall = (trace7_rules::id("corroder").unwrap(), 2);
        let gate = (trace7_rules::id("gordian_blade").unwrap(), 1);
        let any = (trace7_rules::id("mayfly").unwrap(), 1);
        let mut hits = Outcomes::default();
        hits.offer([wall, gate].into_iter(), 10.);
        hits.offer([any].into_iter(), 7.);
        hits.offer([wall].into_iter(), 2.);
        // Four samples contain Mayfly, two contain both specialists,
        // three have only Corroder, and the last one misses.
        assert!((hits.expected(5, 2) - 5.4).abs() < 1e-12);
    }
}
