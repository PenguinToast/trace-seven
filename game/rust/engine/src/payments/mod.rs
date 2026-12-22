//! Exact credit accounting. The caller supplies stable account indices
//! and card predicates on the live board. No card ID, hidden modifier name
//! or mutable game reference crosses this boundary.
mod advice;
mod allocation;
mod debit;

// Shared account facts, mirrored by nativePayments.ts.
const RUN: u32 = 1;
const POOL: u32 = 2;
const STEALTH: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Error {
    Payment = 1,
    Sources = 2,
    Source = 3,
    Commitment = 4,
    Decision = 5,
    Unpayable = 6,
    Answer = 7,
    Invalid = 8,
}

type Result<T = ()> = std::result::Result<T, Error>;

fn credit(n: f64) -> bool {
    (0.0..=9_007_199_254_740_991.0).contains(&n) && n.fract() == 0.0
}

fn index(value: f64, end: usize) -> Result<usize> {
    if credit(value) && value < end as f64 {
        Ok(value as usize)
    } else {
        Err(Error::Invalid)
    }
}

// Apply increases before discounts. A single anonymous net adjustment is
// clipped last, so the number and order of hidden sources stay private.
fn quote(words: &mut [f64]) -> Result {
    let [base, floor, hidden, parts @ ..] = words else {
        return Err(Error::Invalid);
    };
    let (parts, tail) = parts.as_chunks_mut::<2>();
    if !tail.is_empty() {
        return Err(Error::Invalid);
    }
    *hidden = 0.0;
    let mut paid = *base;
    for [visible, amount] in parts.iter_mut() {
        if *visible == 0.0 {
            *hidden += *amount;
            *amount = 0.0;
        } else if *amount > 0.0 {
            paid += *amount;
        }
    }
    paid += hidden.max(0.0);
    for amount in parts
        .iter_mut()
        .map(|p| &mut p[1])
        .chain(std::iter::once(hidden))
    {
        if *amount != 0.0 {
            *amount = amount.max(*floor - paid);
            paid += amount.min(0.0);
        }
    }
    *base = paid;
    Ok(())
}

pub(super) const INVALID: u32 = Error::Invalid as u32;

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    match op {
        1 => quote(words),
        2 => allocation::plan(words),
        3 => allocation::allocate(words),
        4 => advice::suggest(words),
        5 => debit::apply(words),
        _ => Err(Error::Invalid),
    }
    .map_or_else(|e| e as u32, |()| 0)
}

#[cfg(test)]
mod tests;
