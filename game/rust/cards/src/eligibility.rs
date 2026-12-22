//! The cost determines what must be paid. The card determines when the
//! ability is legal. Query expensive or private target conditions lazily.
mod timing;
pub use timing::{Pass, Timing, Window};

/// Only abilities with a paid predicate participate in general paid
/// windows. Other activations (for example, an encounter-only break)
/// are offered by their own windows even when they have identical costs.
pub type Paid = fn(usize, &dyn Facts) -> bool;

pub fn always(_: usize, _: &dyn Facts) -> bool {
    true
}

pub trait Facts {
    fn has_heap(&self) -> bool;
    fn has_stack(&self) -> bool;
    fn can_charge(&self) -> bool;
    fn attacking_other_server(&self) -> bool;
    fn can_swap(&self) -> bool;
}
