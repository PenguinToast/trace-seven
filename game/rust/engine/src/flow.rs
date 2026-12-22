//! Live turn sequencing. Ask for a fresh transition only after the current
//! window has settled. Interruptions can change the active side, credits,
//! restrictions or victory before control returns to this machine.
#[derive(PartialEq, Debug)]
#[repr(u32)]
enum Step {
    Invalid,
    DealRunner,
    OfferCorp,
    Raid,
    RaidWithMulligan,
    OfferRunner,
    Setup,
    Begin,
    Draw,
    DrawAndStop,
    Actions,
    Stop,
    AfterDraw,
    Exit,
    Play,
    EndActions,
    Settle,
    Priority,
    Combined,
    Distinct,
    Flatline,
    Pick,
    Discard,
    EndWindow,
    Extract,
    Expired,
    Corp,
    Runner,
    Prompt,
    Select,
}

// Bits correspond to the live facts in engine/turnFlow.ts. These never
// appear in saves. A paused game retains the named mechanic and its state.
const RUNNER: u32 = 1;
const HEIST: u32 = 2;
const RAID: u32 = 4;
const FIXED: u32 = 8;
const ISOLATED: u32 = 16;
const OBSERVED: u32 = 32;
const TERMINAL: u32 = 64;
const PENDING: u32 = 128;
const SPLIT: u32 = 256;
const DISTINCT: u32 = 512;
const SKIP: u32 = 1024;
const SAFE: u32 = 2048;
const EXPIRES: u32 = 4096;
const EXTRA: u32 = 8192;
const REVIEW: u32 = 16384;
const REPLACEMENT: u32 = 32768;
const SERVER: u32 = 65536;
const MANUAL: u32 = 131072;

// Private resume points. Keep the values stable across worker restarts.
mod phase {
    pub(super) const DEALT: u32 = 0;
    pub(super) const MULLIGAN: u32 = 1;
    pub(super) const STARTED: u32 = 2;
    pub(super) const DRAWN: u32 = 3;
    pub(super) const ACTIONS: u32 = 4;
    pub(super) const RESUMED: u32 = 5;
    pub(super) const CLEANUP: u32 = 6;
    pub(super) const WINDOW: u32 = 7;
    pub(super) const DISCARDING: u32 = 8;
    pub(super) const CONTINUING_DISCARD: u32 = 9;
    pub(super) const EXTRACTION: u32 = 10;
    pub(super) const ENDING: u32 = 11;
    pub(super) const FORCED: u32 = 12;
}

fn next(point: u32, facts: u32, hand: f64, limit: f64) -> Step {
    use Step::*;
    use phase::*;
    let has = |mask| facts & mask != 0;
    match point {
        // Both hands are dealt before either player chooses. Raids skip the
        // Corp mulligan and only prompt if part of the Runner hand is fixed.
        DEALT if !has(RUNNER) => DealRunner,
        DEALT if !has(RAID) => OfferCorp,
        DEALT if has(FIXED) => RaidWithMulligan,
        DEALT => Raid,
        MULLIGAN if !has(RUNNER) => OfferRunner,
        MULLIGAN if has(RAID) => Begin,
        MULLIGAN => Setup,
        STARTED => match (has(RUNNER), has(ISOLATED)) {
            (true, true) => Stop,
            (true, false) => Actions,
            (false, true) => DrawAndStop,
            (false, false) => Draw,
        },
        DRAWN if has(OBSERVED) => AfterDraw,
        DRAWN => Actions,
        ACTIONS if has(HEIST) && has(RUNNER) => Exit,
        ACTIONS => Play,
        // Memory checks and the heist exit offer have already resolved.
        // CR 5.4.3 suppresses even a final score window on a terminal play.
        RESUMED if has(TERMINAL) => EndActions,
        RESUMED | CLEANUP if has(PENDING) => Settle,
        RESUMED | CLEANUP => Play,
        WINDOW if !has(SPLIT) => Combined,
        WINDOW if has(DISTINCT) => Distinct,
        WINDOW => Priority,
        DISCARDING if has(SKIP) => EndWindow,
        DISCARDING if has(RUNNER) && limit < 0. && !has(SAFE) => Flatline,
        DISCARDING | CONTINUING_DISCARD if !has(SKIP) && hand > limit.max(0.) => Pick,
        CONTINUING_DISCARD if has(PENDING) => Discard,
        DISCARDING | CONTINUING_DISCARD => EndWindow,
        EXTRACTION if has(HEIST) && has(RUNNER) => Extract,
        EXTRACTION | ENDING if has(EXPIRES) => Expired,
        EXTRACTION | ENDING if has(ISOLATED) => Stop,
        EXTRACTION | ENDING if !has(RUNNER) || has(EXTRA) => Runner,
        EXTRACTION | ENDING => Corp,
        // Called only for a single forced selection. Manual or consequential
        // decisions always keep their prompt, even with only one option.
        FORCED if has(REVIEW | REPLACEMENT | SERVER | MANUAL) => Prompt,
        FORCED => Select,
        _ => Invalid,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trace7_turn(point: u32, facts: u32, hand: f64, limit: f64) -> u32 {
    next(point, facts, hand, limit) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use Step::*;
    use phase::*;

    #[test]
    fn terminal_payment_and_paid_ability_windows_keep_their_relative_order() {
        assert_eq!(next(RESUMED, TERMINAL | PENDING, 0., 0.), EndActions);
        assert_eq!(next(RESUMED, PENDING, 0., 0.), Settle);
        assert_eq!(next(WINDOW, SPLIT | DISTINCT, 0., 0.), Distinct);
        assert_eq!(next(WINDOW, SPLIT, 0., 0.), Priority);
    }

    #[test]
    fn a_negative_limit_flatlines_only_at_discard_entry() {
        assert_eq!(next(DISCARDING, RUNNER, 0., -1.), Flatline);
        assert_eq!(next(DISCARDING, RUNNER | SKIP, 3., -1.), EndWindow);
        assert_eq!(next(DISCARDING, RUNNER | SAFE, 3., -1.), Pick);
        assert_eq!(next(CONTINUING_DISCARD, RUNNER | PENDING, 0., -1.), Discard);
    }

    #[test]
    fn an_extra_turn_does_not_extend_a_puzzle_deadline() {
        assert_eq!(next(ENDING, RUNNER | EXTRA, 0., 0.), Runner);
        assert_eq!(next(ENDING, RUNNER | EXTRA | EXPIRES, 0., 0.), Expired);
        assert_eq!(next(EXTRACTION, RUNNER | HEIST, 0., 0.), Extract);
        assert_eq!(next(ENDING, RUNNER | HEIST, 0., 0.), Corp);
    }
}
