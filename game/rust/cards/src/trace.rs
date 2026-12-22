//! Card-owned stakes. Save only the source row and committed bids, never
//! labels, executable handlers, or derived link and payment balances.
use crate::{Effect, ability::Text};
use serde::{Deserialize, Serialize};

pub type Consequence = fn(i32) -> Result<Effect, &'static str>;

#[derive(Clone, Copy, Debug)]
pub struct Trace {
    pub base: i16,
    pub consequence: Text,
    pub success: &'static [Effect],
    /// Additional consequence depending on the amount by which the trace won.
    pub on_success: Option<Consequence>,
    pub failure: &'static [Effect],
}

impl Trace {
    pub const fn new(base: i16, consequence: Text, success: &'static [Effect]) -> Self {
        Self {
            base,
            consequence,
            success,
            on_success: None,
            failure: &[],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Bid {
    /// Printed row, independent of granted rows and the current firing index.
    pub row: Option<u16>,
    pub corp: Option<i16>,
    pub base: i16,
    pub ignore_link: bool,
}

impl Bid {
    pub const ABILITY: Self = Self {
        row: None,
        base: 0,
        ignore_link: false,
        corp: None,
    };
}
