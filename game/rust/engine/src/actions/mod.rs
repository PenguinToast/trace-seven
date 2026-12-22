//! Action selection is independent of labels, card handles and callbacks.
//! Keep indices in offer order. Saved choices can distinguish two abilities
//! of the same card, or discounted and full-price trash on the same target.
mod accounting;
mod clicks;
mod execute;
mod programs;
mod rez;
mod server;
mod windows;

type Result = std::result::Result<(), ()>;

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    let result = match op {
        1 => clicks::basics(words),
        2 => clicks::target(words),
        3 => clicks::select(words),
        4 => windows::priority(words),
        5 => windows::rez(words),
        6 => windows::shortcut(words),
        7 => programs::funding(words),
        8 => programs::validate(words),
        9 => server::replacements(words),
        10 => server::discount(words),
        11 => server::ice(words),
        12 => execute::start(words),
        13 => accounting::clicks(words),
        14 => accounting::pool(words),
        15 => execute::advancement(words),
        16 => execute::purge(words),
        17 => accounting::refunds(words),
        18 => accounting::finish(words),
        19 => rez::assess(words),
        20 => rez::advance(words),
        21 => rez::ice(words),
        _ => Err(()),
    };
    u32::from(result.is_err())
}
