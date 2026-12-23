//! Offline decision sampling over the production rules. Candidate builders
//! see exactly one seat's observation. Only the executor receives a game.
pub mod decks;
pub mod milestones;
pub mod run_audit;
pub mod selection;
pub mod worlds;

pub mod curriculum;
pub mod expert;
pub mod features;
pub mod hypotheses;
pub mod priors;
pub mod refine;
