//! Reproducible exploration of partial break plans. The base offers stay in
//! teacher order. All additional actions bind the exact quoted row handles.
use std::collections::VecDeque;
use trace7_rules::{
    Side,
    observation::{Consequence, Observation, ObservedBreak, Offer},
    terms::BreakCost,
};

const LIMIT: usize = 64;

#[derive(Debug, PartialEq)]
pub struct Selection<'a> {
    /// Ordinal of the original offer *in this observation only*.
    pub offer: usize,
    pub ice: &'a str,
    pub handles: Vec<&'a str>,
    pub rows: Vec<usize>,
    pub cost: BreakCost,
    pub prevented: Consequence,
    /// Training feature only. Never used to select or replay a move.
    pub mode: i16,
}

pub fn selections(seat: &Observation) -> Vec<Selection<'_>> {
    let mut out = Vec::new();
    let Some(ice) = seat.run.as_ref().and_then(|r| r.ice.as_ref()) else {
        return out;
    };
    if seat.side != Side::Runner {
        return out;
    }
    for (offer, action) in seat.offers.iter().enumerate() {
        let Some(q) = action.break_quote.as_deref() else {
            continue;
        };
        if q.ice != ice.uid
            || q.eligible.len() != q.rows.len()
            || q.eligible.last().is_some_and(|i| *i >= ice.subs.len())
            || q.eligible.windows(2).any(|pair| pair[0] >= pair[1])
            || q.rate.capacity(q.max) == 0
        {
            continue;
        }
        if q.eligible.len() == 1 && action.direct_break().is_some() {
            continue;
        }
        let full = has_full_break(&seat.offers, action);
        let start = out.len();
        for rows in subsets(q) {
            if full && rows.len() == q.eligible.len() {
                continue;
            }
            let Some(cost) = q.cost(&rows) else { continue };
            let ordinal = out.len() - start;
            let mode = if rows.last().is_some_and(|i| *i < 15) {
                rows.iter().fold(0, |mask, i| mask | (1 << i))
            } else {
                -(ordinal as i16) - 1
            };
            let mut prevented = Consequence::default();
            let mut handles = Vec::with_capacity(rows.len());
            for &i in &rows {
                let Some(row) = ice.subs.get(i) else { break };
                let effect = &row.effect;
                prevented.end = prevented.end.or(effect.end);
                prevented.core |= effect.core;
                prevented.trash |= effect.trash;
                prevented.no_steal |= effect.no_steal;
                prevented.tag |= effect.tag;
                if let Some(n) = effect.damage {
                    *prevented.damage.get_or_insert(0) += n
                }
                if let Some(n) = effect.credit_loss {
                    *prevented.credit_loss.get_or_insert(0) += n
                }
                let Ok(at) = q.eligible.binary_search(&i) else {
                    break;
                };
                handles.push(q.rows[at].as_str());
            }
            if handles.len() == rows.len() {
                out.push(Selection {
                    offer,
                    ice: &q.ice,
                    handles,
                    rows,
                    cost,
                    prevented,
                    mode,
                });
            }
            if out.len() - start == LIMIT {
                break;
            }
        }
    }
    out
}

fn has_full_break(offers: &[Offer], action: &Offer) -> bool {
    action.card.is_some() && offers.iter().any(|a| a.auto_break && a.card == action.card)
}

/// All legal cardinalities share the sampling budget. For each size, enumerate
/// only feasible splits between capped printed rows and unrestricted rows.
/// This never scans the power set to find one legal large selection.
fn subsets(q: &ObservedBreak) -> impl Iterator<Item = Vec<usize>> + '_ {
    let (printed, other): (Vec<_>, Vec<_>) = q
        .eligible
        .iter()
        .copied()
        .partition(|i| q.printed.contains(i));
    let cap = q.limit.min(printed.len());
    let max = q.max.min(cap + other.len());
    let mut sizes = VecDeque::new();
    for i in 0..max {
        let n = if i % 2 == 0 { 1 + i / 2 } else { max - i / 2 };
        if q.accepts_count(n) {
            sizes.push_back(Split::new(n, other.len(), cap));
            if sizes.len() == LIMIT {
                break;
            }
        }
    }
    std::iter::from_fn(move || {
        while let Some(mut split) = sizes.pop_front() {
            if let Some(indices) = split.next(&printed, &other) {
                sizes.push_back(split);
                return Some(indices);
            }
        }
        None
    })
}

struct Split {
    size: usize,
    cap: usize,
    printed: Vec<usize>,
    other: Vec<usize>,
    done: bool,
}

impl Split {
    fn new(size: usize, free: usize, cap: usize) -> Self {
        let n = size.saturating_sub(free);
        Self {
            size,
            cap: size.min(cap),
            printed: (0..n).collect(),
            other: (0..size - n).collect(),
            done: false,
        }
    }
    fn next(&mut self, printed: &[usize], other: &[usize]) -> Option<Vec<usize>> {
        if self.done {
            return None;
        }
        let mut rows = Vec::with_capacity(self.size);
        rows.extend(self.printed.iter().map(|&i| printed[i]));
        rows.extend(self.other.iter().map(|&i| other[i]));
        rows.sort_unstable();
        if !advance(&mut self.other, other.len()) {
            if !advance(&mut self.printed, printed.len()) {
                if self.printed.len() == self.cap {
                    self.done = true;
                } else {
                    let n = self.printed.len() + 1;
                    self.printed.clear();
                    self.printed.extend(0..n);
                    self.other.pop();
                }
            }
            for (i, x) in self.other.iter_mut().enumerate() {
                *x = i;
            }
        }
        Some(rows)
    }
}

fn advance(indices: &mut [usize], total: usize) -> bool {
    for i in (0..indices.len()).rev() {
        if indices[i] < total - indices.len() + i {
            indices[i] += 1;
            for j in i + 1..indices.len() {
                indices[j] = indices[j - 1] + 1;
            }
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests;
