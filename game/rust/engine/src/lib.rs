//! Live engine rules. Numeric kernels operate on bounded slices. Complex
//! prompts cross the bridge as a single typed command, never a game image.
mod access;
mod actions;
mod ai;
mod board_move;
mod breakers;
mod cards;
mod choices;
mod flow;
mod outcomes;
mod payments;
mod priority;
mod reactions;
mod resources;
mod run;
mod timeline;
mod turns;
mod wire;
