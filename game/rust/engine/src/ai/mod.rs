//! Numeric kernels for the seat-local AI. Inputs contain only projected values,
//! counts and local title indices. No player data is retained between calls.

mod agenda;
mod defenses;
mod draws;
mod ice;
mod psi;
mod replies;
mod route;

/// Read a non-negative integer from the shared numeric buffer. Each caller
/// supplies a bound on its work and scratch space. Unsupported shapes fall back
/// to the TypeScript reference, which also runs in the browser.
fn integer(n: f64, max: usize) -> Option<usize> {
    (n >= 0. && n <= max as f64 && n.fract() == 0.).then_some(n as usize)
}

fn solve(op: u32, words: &mut [f64]) -> Option<()> {
    match op {
        1 => draws::evaluate(words),
        2 => agenda::breach(words),
        3 => agenda::dive(words),
        4 => ice::assignments(words),
        5 => psi::mix(words),
        6 => route::allocate(words),
        7 => replies::exposure(words),
        8 => defenses::enumerate(words),
        _ => None,
    }
}

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    if words.len() > 2048 {
        return 0;
    }
    u32::from(solve(op, words).is_some())
}

#[cfg(test)]
mod tests;
