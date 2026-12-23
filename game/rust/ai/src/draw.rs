//! Value one best plan per hand. Sampling is over physical copies, so a
//! guaranteed card can satisfy only one occurrence of a requirement.
use crate::{List, PrintId, prizes::combinations};

pub(crate) struct Line {
    pub needs: Vec<PrintId>,
    pub value: f64,
}

pub(crate) struct Odds {
    pub probability: f64,
    pub score: f64,
    /// Probability of *winning* the hand, in the caller's original order.
    pub probable: Vec<f64>,
}

pub(crate) fn odds(
    pool: &List,
    unknown: usize,
    draws: usize,
    fixed: &[PrintId],
    lines: &[Line],
    fallback: f64,
) -> Odds {
    let draws = draws.min(unknown);
    let mut probable = vec![0.; lines.len()];
    let mut order: Vec<_> = (0..lines.len()).collect();
    order.sort_by(|&a, &b| lines[b].value.total_cmp(&lines[a].value));
    let hands = combinations(unknown, draws);
    if lines.iter().all(|l| l.needs.len() <= 1) {
        // For singletons, credit the drop in the chance of missing every
        // better title. A second copy of the same plan cannot win.
        let mut seen = Vec::new();
        let mut remaining = unknown;
        let mut miss = hands;
        for i in order {
            let next = match lines[i].needs.first() {
                Some(id) if !fixed.contains(id) => {
                    if seen.contains(id) {
                        continue;
                    }
                    seen.push(*id);
                    remaining = remaining
                        .saturating_sub(usize::from(pool.get(id).copied().unwrap_or_default()));
                    combinations(remaining, draws)
                }
                _ => 0.,
            };
            probable[i] = (miss - next) / hands;
            miss = next;
            if miss == 0. {
                break;
            }
        }
    } else {
        let mut titles = Vec::new();
        let mut candidates = Vec::new();
        for i in order {
            let mut left = lines[i].needs.clone();
            for id in fixed {
                if let Some(k) = left.iter().position(|p| p == id) {
                    left.swap_remove(k);
                }
            }
            if left.len() > draws {
                continue;
            }
            let mut need = List::new();
            for id in left {
                *need.entry(id).or_default() += 1;
            }
            if need.iter().any(|(id, n)| pool.get(id).unwrap_or(&0) < n) {
                continue;
            }
            let mut required = vec![];
            for (id, n) in need {
                let slot = titles.iter().position(|&p| p == id).unwrap_or_else(|| {
                    titles.push(id);
                    titles.len() - 1
                });
                required.push((slot, usize::from(n)));
            }
            let guaranteed = required.is_empty();
            candidates.push((i, required));
            if guaranteed {
                break;
            }
        }
        let counts: Vec<_> = titles.iter().map(|id| usize::from(pool[id])).collect();
        let filler = unknown.saturating_sub(counts.iter().sum());
        let mut have = vec![0; counts.len()];
        visit(&counts, &mut have, draws, 1., &mut |sample, rest, ways| {
            if rest <= filler
                && let Some((i, _)) = candidates
                    .iter()
                    .find(|(_, need)| need.iter().all(|&(slot, n)| sample[slot] >= n))
            {
                probable[*i] += ways * combinations(filler, rest);
            }
        });
        for mass in &mut probable {
            *mass /= hands;
        }
    }
    let probability = probable.iter().sum::<f64>().clamp(0., 1.);
    let score = probable
        .iter()
        .zip(lines)
        .fold((1. - probability) * fallback, |sum, (p, line)| {
            sum + p * line.value
        });
    Odds {
        probability,
        score,
        probable,
    }
}

/// Enumerate count vectors over the small set of relevant titles, never
/// subsets of individual cards. All unneeded titles share one filler bucket.
fn visit(
    counts: &[usize],
    sample: &mut [usize],
    draws: usize,
    ways: f64,
    on_sample: &mut impl FnMut(&[usize], usize, f64),
) {
    let Some((&count, rest)) = counts.split_first() else {
        on_sample(sample, draws, ways);
        return;
    };
    let slot = sample.len() - counts.len();
    for n in 0..=draws.min(count) {
        sample[slot] = n;
        visit(
            rest,
            sample,
            draws - n,
            ways * combinations(count, n),
            on_sample,
        );
    }
}

#[cfg(test)]
mod tests;
