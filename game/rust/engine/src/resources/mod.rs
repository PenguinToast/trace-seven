//! Ordered damage, prevention, tag and bad publicity decisions. Every
//! resume reads current counters, including the outer hit's restored total.
//! The engine owns the cards, RNG stream, effect callbacks and receipts.
mod damage;
mod prevention;
mod status;
#[cfg(test)]
mod tests;

type Result = std::result::Result<(), ()>;

// See engine/nativeResources.ts. All slots are JS numbers. Flags use
// zero/one. No state, hand index or private source survives a call.
pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    let result = match op {
        1 => damage::announce(words),
        2 => prevention::eligible(words),
        3 => prevention::priority(words),
        4 => prevention::settle(words),
        5 => damage::inspection(words),
        6 => damage::loss(words),
        7 => damage::sample(words),
        8 => damage::history(words),
        9 => status::tags(words),
        10 => status::take_tags(words),
        11 => status::remove_tags(words),
        12 => status::publicity(words),
        _ => Err(()),
    };
    u32::from(result.is_err())
}
