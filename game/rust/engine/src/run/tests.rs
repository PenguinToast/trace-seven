use super::{Point::*, Run, Step};

#[test]
fn a_redirect_finishes_forced_encounters_before_restarting_and_cancels_queued_movement() {
    let mut r = Run {
        position: 2,
        ..Run::default()
    };
    assert_eq!(r.next(Outside { forced: true }), Step::Defer);
    assert_eq!(r.next(MovementWindow { queued: true }), Step::Commit);
    r.redirected = true;
    assert_eq!(r.next(Encounter), Step::Advance);
    assert_eq!(r.next(MovementWindow { queued: true }), Step::Advance);
    r.ended = true;
    assert_eq!(r.next(MovementWindow { queued: true }), Step::Finish);
}

#[test]
fn a_removed_innermost_ice_has_no_pass_triggers() {
    let r = Run {
        position: 1,
        ..Run::default()
    };
    assert_eq!(r.next(Passing { installed: false }), Step::Leave);
    assert_eq!(r.next(Passing { installed: true }), Step::PassAll);
    assert_eq!(r.next(Continue), Step::ServerWindow);
}

#[test]
fn a_success_replacement_rechecks_the_new_server_then_allows_a_neutral_breach() {
    let r = Run::default();
    assert_eq!(
        r.next(Reach {
            blocked: false,
            hq: true,
            rd: false
        }),
        Step::Hq
    );
    assert_eq!(r.next(Retargeted { blocked: true }), Step::Suppress);
    assert_eq!(r.next(ReplaceBreach { no_breach: false }), Step::Breach);
    let end = |reached, present| Finish {
        successful: false,
        reached,
        present,
        heist: false,
    };
    assert_eq!(r.next(end(true, true)), Step::Neutral);
    assert_eq!(r.next(end(false, false)), Step::Neutral);
    assert_eq!(r.next(end(false, true)), Step::Failure);
}
