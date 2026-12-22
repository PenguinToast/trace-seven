//! Live breaker commands share the numeric layout in engine/nativeBreakers.ts.
//! Prices and limits are JS numbers, including infinity for absent limits.
//! Boolean flags use 0/1. A call may overwrite its own input, never a card.
mod planning;
mod quote;
#[cfg(test)]
mod tests;

type Result = std::result::Result<(), ()>;

// These predicates use current board facts, evaluated only for the target
// on this card. Copy identity and card-specific hooks stay with the caller.
fn target(words: &mut [f64]) -> Result {
    let [kind, a, b] = *words else { return Err(()) };
    let allowed = match kind as u32 {
        1 => a != 0.0 || b == 0.0, // chosen server, or no installation restriction
        2 => a <= 0.0,             // ice at strength zero or below
        3 => a == b,               // equal strengths
        4 => a >= 0.0 && a + 1.0 == b, // outermost
        5 => a == 0.0,             // innermost
        6 => a >= 0.0,             // server appears in the central server list
        7 => a <= b,               // meets the strength threshold
        _ => return Err(()),
    };
    words[0] = f64::from(allowed);
    Ok(())
}

fn dispatch(op: u32, words: &mut [f64]) -> Result {
    match op {
        1 => planning::plan(words),
        2 => planning::activate(words),
        3 => quote::limits(words),
        4 => quote::offer(words),
        5 => quote::available(words),
        6 => quote::select(words),
        7 => quote::cost(words),
        8 => quote::resolve(words),
        9 => target(words),
        _ => Err(()),
    }
}

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    u32::from(dispatch(op, words).is_err())
}
