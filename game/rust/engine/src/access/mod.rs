//! Breach cursors and access actions. The caller retains actual card
//! identities, private display data, RNG and any suspended effects.
//! Every reply refers to slots in this call only.
mod breach;
mod choices;
#[cfg(test)]
mod tests;

type Result = std::result::Result<(), ()>;

// One synchronous call per operation, with the same numeric representation
// as nativeAccess.ts. Flags are 0/1 and missing indices are -1.
fn dispatch(op: u32, words: &mut [f64]) -> Result {
    match op {
        1 => breach::quota(words),
        2 => breach::candidates(words),
        3 => breach::order(words),
        4 => breach::select(words),
        5 => breach::advance(words),
        6 => choices::steal(words),
        7 => choices::trash(words),
        8 => choices::mandatory(words),
        9 => choices::outcome(words),
        10 => choices::archives(words),
        _ => Err(()),
    }
}

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    u32::from(dispatch(op, words).is_err())
}
