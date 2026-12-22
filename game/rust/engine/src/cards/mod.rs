//! Shared card effects. Derive the next instruction from saved choices on
//! every resume, without holding pointers to the game or private bids.
mod credits;
mod psi;
mod selection;
mod trace;

fn amount(n: f64) -> Option<u32> {
    (n >= 0. && n <= u32::MAX as f64 && n.fract() == 0.).then_some(n as u32)
}

fn bid(n: f64) -> Option<Option<u32>> {
    if n == -1. {
        Some(None)
    } else {
        Some(Some(amount(n)?))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Side {
    Corp = 0,
    Runner = 1,
}

impl Side {
    fn other(self) -> Self {
        match self {
            Self::Corp => Self::Runner,
            Self::Runner => Self::Corp,
        }
    }
}

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    if words.len() > 1040 {
        return 0;
    }
    let result = match op {
        1 => psi::next(words),
        2 => trace::next(words),
        3 => psi::award(words),
        4 => selection::targets(words),
        5 => selection::modes(words),
        6 => credits::resolve(words),
        _ => None,
    };
    u32::from(result.is_some())
}
