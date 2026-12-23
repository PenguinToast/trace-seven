//! Resolve competing secret bids with card-owned stakes.
use crate::{Effect, ability::Text};

#[derive(Debug)]
pub struct Psi {
    pub same: Text,
    pub different: Text,
    pub on_same: &'static [Effect],
    pub on_different: &'static [Effect],
}

impl Psi {
    pub const fn new(
        same: Text,
        different: Text,
        on_same: &'static [Effect],
        on_different: &'static [Effect],
    ) -> Self {
        Self {
            same,
            different,
            on_same,
            on_different,
        }
    }
}
