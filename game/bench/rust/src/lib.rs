//! Native manual engine, shared with differential replay and training.
pub mod approach;
#[cfg(any(feature = "training", test))]
pub mod batch;
pub mod breakers;
#[cfg(any(feature = "training", test))]
pub mod captions;
pub mod catalog;
pub mod corp;
pub mod deal;
pub mod effects;
pub mod encounter;
pub mod game;
pub mod identity;
#[cfg(any(feature = "training", test))]
pub mod live;
pub mod menu;
pub mod project;
pub(crate) mod reactions;
pub mod rig;
pub mod run;
pub mod servers;
#[cfg(any(feature = "training", test))]
pub mod tensor;
#[cfg(any(feature = "training", test))]
pub mod verify;
