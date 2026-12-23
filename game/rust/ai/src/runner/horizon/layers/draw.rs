//! Value the best affordable route in each possible sample of the stack.
//! A single Mayfly, for example, can enable several routes but only counts
//! once. The planner considers no more than four distinct tool titles.
use crate::{
    PrintId,
    draw::{Line, odds},
    prizes::combinations,
};

pub(super) const TITLES: usize = 4;

#[derive(Default)]
pub(super) struct Outcomes {
    titles: Vec<(PrintId, u16)>,
    values: [f64; 1 << TITLES],
    repeated: Vec<Line>,
}

impl Outcomes {
    pub(super) fn offer(&mut self, needs: impl Iterator<Item = (PrintId, u16)>, value: f64) {
        let mut mask = 0;
        let mut repeated: Option<Vec<PrintId>> = None;
        for (id, count) in needs {
            let bit = self
                .titles
                .iter()
                .position(|&(p, _)| p == id)
                .unwrap_or_else(|| {
                    self.titles.push((id, count));
                    self.titles.len() - 1
                });
            if mask & (1 << bit) != 0 && repeated.is_none() {
                repeated = Some(self.titles_in(mask).collect());
            }
            if let Some(ids) = &mut repeated {
                ids.push(id);
            }
            mask |= 1 << bit;
        }
        if let Some(needs) = repeated {
            self.repeated.push(Line { needs, value });
        } else {
            self.values[mask] = self.values[mask].max(value);
        }
    }

    fn titles_in(&self, mask: usize) -> impl Iterator<Item = PrintId> + '_ {
        self.titles
            .iter()
            .enumerate()
            .filter(move |(i, _)| mask & (1 << i) != 0)
            .map(|(_, &(id, _))| id)
    }

    pub(super) fn expected(mut self, deck: usize, draws: usize) -> f64 {
        if self.titles.is_empty() || draws == 0 {
            return self.values[0];
        }
        // Keep the allocation-free subset transform for the common case.
        // A mask alone cannot express a route requiring a title twice.
        if !self.repeated.is_empty() {
            let mut lines = std::mem::take(&mut self.repeated);
            for (mask, value) in self.values.into_iter().enumerate().skip(1) {
                if value > self.values[0] {
                    lines.push(Line {
                        needs: self.titles_in(mask).collect(),
                        value,
                    });
                }
            }
            lines.retain(|l| l.value > self.values[0]);
            let pool = self.titles.into_iter().collect();
            let result = odds(&pool, deck, draws, &[], &lines, self.values[0]);
            debug_assert!((result.probable.iter().sum::<f64>() - result.probability).abs() < 1e-10);
            return result.score;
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
    fn a_second_copy_requires_another_drawn_card() {
        let copy = (trace7_rules::id("corroder").unwrap(), 2);
        let mut hits = Outcomes::default();
        hits.offer([copy, copy].into_iter(), 9.);
        hits.offer([copy].into_iter(), 3.);
        // One of three two-card samples has both copies.
        assert!((hits.expected(3, 2) - 5.).abs() < 1e-12);
    }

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
