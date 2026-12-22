//! Choose a break allocation across an entire known route. A layer's prices
//! include every eligible card effect. Balances belong to physical copies, so
//! a cheaper use now can prevent a much larger saving at an inner encounter.
use super::integer;
use std::collections::HashMap;

const MAX_LAYERS: usize = 16;
const MAX_BALANCES: usize = 24;
const MAX_STATES: usize = 16384;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    layer: usize,
    cards: u8,
    left: [u8; MAX_BALANCES],
}

#[derive(Clone, Copy)]
struct Quote {
    cost: f64,
    cards: u8,
    actions: usize,
    shared: u8,
    debit: [u8; MAX_BALANCES],
}

impl State {
    fn pay(mut self, q: &Quote, shared_pool: std::ops::Range<usize>) -> Option<Self> {
        self.cards = self.cards.checked_sub(q.cards)?;
        // A virus counter can pay a source-local cost or a shared one.
        // Reserve the local costs first, then spend in preservation order.
        for (i, left) in self.left[..shared_pool.end].iter_mut().enumerate() {
            *left = left.checked_sub(q.debit[i])?;
        }
        let mut pending = q.shared;
        for left in &mut self.left[shared_pool] {
            let take = pending.min(*left);
            pending -= take;
            *left -= take;
        }
        self.layer += 1;
        (pending == 0).then_some(self)
    }
}

#[derive(Clone, Copy, Default)]
struct Plan {
    cost: f64,
    cards: usize,
    actions: usize,
    index: usize,
}

struct Route<'a> {
    layers: Vec<&'a [Quote]>,
    shared_pool: std::ops::Range<usize>,
    memo: HashMap<State, Plan>,
}

impl Route<'_> {
    fn solve(&mut self, state: State) -> Option<Plan> {
        if state.layer == self.layers.len() {
            return Some(Plan::default());
        }
        if let Some(&best) = self.memo.get(&state) {
            return Some(best);
        }
        if self.memo.len() >= MAX_STATES {
            return None;
        }
        let menu = self.layers[state.layer];
        let mut best: Option<Plan> = None;
        for (index, quote) in menu.iter().enumerate() {
            let Some(next) = state.pay(quote, self.shared_pool.clone()) else {
                continue;
            };
            let inner = self.solve(next)?;
            let plan = Plan {
                cost: quote.cost + inner.cost,
                cards: quote.cards as usize + inner.cards,
                actions: quote.actions + inner.actions,
                index,
            };
            // On an impassable route minimize just the current payment.
            // Preserve input order when all relevant criteria tie.
            if best.is_none_or(|b| {
                if plan.cost != b.cost {
                    plan.cost < b.cost
                } else if plan.cost.is_finite() {
                    (plan.cards, plan.actions) < (b.cards, b.actions)
                } else {
                    quote.cost < menu[b.index].cost
                }
            }) {
                best = Some(plan);
            }
        }
        let best = best?;
        if state.layer != 0 {
            self.memo.insert(state, best);
        }
        Some(best)
    }
}

fn byte(n: f64) -> Option<u8> {
    integer(n, u8::MAX as usize).map(|v| v as u8)
}

pub(super) fn allocate(words: &mut [f64]) -> Option<()> {
    let &[depth, grip, uses, sources, ref data @ ..] = &*words else {
        return None;
    };
    let depth = integer(depth, MAX_LAYERS)?;
    let uses = integer(uses, MAX_BALANCES)?;
    let width = uses + integer(sources, MAX_BALANCES - uses)?;
    if depth == 0 {
        return None;
    }
    let mut initial = State {
        layer: 0,
        cards: byte(grip)?,
        left: [0; MAX_BALANCES],
    };
    let mut fields = data.iter().copied();
    for left in &mut initial.left[..width] {
        *left = byte(fields.next()?)?;
    }
    let mut sizes = [0; MAX_LAYERS];
    let mut quotes = Vec::with_capacity(fields.len() / (4 + width));
    for n in &mut sizes[..depth] {
        *n = integer(fields.next()?, fields.len() / (4 + width))?;
        for _ in 0..*n {
            let cost = fields.next()?;
            if cost.is_nan() || cost < 0. {
                return None;
            }
            let mut q = Quote {
                cost,
                cards: byte(fields.next()?)?,
                actions: integer(fields.next()?, u16::MAX as usize)?,
                shared: byte(fields.next()?)?,
                debit: [0; MAX_BALANCES],
            };
            for amount in &mut q.debit[..width] {
                *amount = byte(fields.next()?)?;
            }
            quotes.push(q);
        }
    }
    if fields.next().is_some() {
        return None;
    }
    let mut remaining = quotes.as_slice();
    let mut layers = Vec::with_capacity(depth);
    for &n in &sizes[..depth] {
        let (menu, rest) = remaining.split_at(n);
        layers.push(menu);
        remaining = rest;
    }
    let mut route = Route {
        layers,
        shared_pool: uses..width,
        memo: HashMap::new(),
    };
    words[0] = route.solve(initial)?.index as f64;
    Some(())
}
