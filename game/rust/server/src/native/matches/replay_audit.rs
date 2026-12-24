//! Offline replay conformance for the frozen corpus. No database or writer.
use super::{ManualMatch, Match, Result, SIDES, Side};
use trace7_archive::{MatchHistory, Viewer};

mod metadata;
mod recover;
mod timing;

const UNSUPPORTED: &str = "Unsupported historical position";

struct Step {
    rev: i32,
    game: ManualMatch,
    timing: super::Timing,
}
