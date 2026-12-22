//! One transition at a time. Priority windows and triggers are separate
//! resumption points, even when the visible run phase is identical. Never
//! cache facts across an effect: it may relocate ice or start another run.

enum Point {
    RunStart,
    Initiation,
    NextIce {
        present: bool,
        direct: bool,
        rezzed: bool,
    },
    ApproachIce,
    RezWindow {
        rezzed: bool,
    },
    Encounter,
    Passing {
        installed: bool,
    },
    Passed {
        same_server: bool,
    },
    MovementWindow {
        queued: bool,
    },
    Continue,
    JackOut,
    JackedOut,
    InwardWindow,
    ServerWindow,
    BeforeApproach,
    ApproachServer {
        innermost: bool,
    },
    Reach {
        blocked: bool,
        hq: bool,
        rd: bool,
    },
    Retargeted {
        blocked: bool,
    },
    Success {
        successful: bool,
        no_breach: bool,
    },
    ReplaceBreach {
        no_breach: bool,
    },
    Finish {
        successful: bool,
        reached: bool,
        present: bool,
        heist: bool,
    },
    AfterFailure {
        heist: bool,
    },
    HeistEnd,
    RunEnd,
    Outside {
        forced: bool,
    },
}

// Each point reads just the fields prepared by nativeRun.ts. Unrelated
// fields may still hold data from a previous or nested run.
impl Point {
    fn decode(op: u32, w: &[f64]) -> Option<Self> {
        use Point::*;
        Some(match op {
            0 => RunStart,
            1 => Initiation,
            2 => NextIce {
                present: w[6] != 0.,
                direct: w[8] != 0.,
                rezzed: w[7] != 0.,
            },
            3 => ApproachIce,
            4 => RezWindow { rezzed: w[3] != 0. },
            5 => Encounter,
            6 => Passing {
                installed: w[4] != 0.,
            },
            7 => Passed {
                same_server: w[5] != 0.,
            },
            8 => MovementWindow {
                queued: w[10] != 0.,
            },
            9 => Continue,
            10 => JackOut,
            11 => JackedOut,
            12 => InwardWindow,
            13 => ServerWindow,
            14 => BeforeApproach,
            15 => ApproachServer {
                innermost: w[9] != 0.,
            },
            16 => Reach {
                blocked: w[11] != 0.,
                hq: w[12] != 0.,
                rd: w[13] != 0.,
            },
            17 => Retargeted {
                blocked: w[11] != 0.,
            },
            18 => Success {
                successful: w[14] != 0.,
                no_breach: w[15] != 0.,
            },
            19 => ReplaceBreach {
                no_breach: w[15] != 0.,
            },
            20 => Finish {
                successful: w[14] != 0.,
                reached: w[16] != 0.,
                present: w[5] != 0.,
                heist: w[17] != 0.,
            },
            21 => AfterFailure { heist: w[17] != 0. },
            22 => HeistEnd,
            23 => RunEnd,
            24 => Outside {
                forced: w[18] != 0.,
            },
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
enum Step {
    Initiate,
    Advance,
    Approach,
    Rez,
    Encounter,
    Innermost,
    Pass,
    Leave,
    PassOne,
    PassAll,
    Unprotected,
    Movement,
    Ask,
    Commit,
    JackOut,
    Inward,
    ServerWindow,
    BeforeApproach,
    ApproachServer,
    Reach,
    Hq,
    Rd,
    Suppress,
    Succeed,
    Replace,
    Breach,
    Finish,
    Neutral,
    Failure,
    Heist,
    End,
    Restore,
    Redirect,
    Defer,
}

#[derive(Default)]
struct Run {
    ended: bool,
    redirected: bool,
    position: usize,
}

impl Run {
    fn advance(&self) -> Step {
        if self.ended {
            Step::Finish
        } else {
            Step::Advance
        }
    }

    fn next(&self, point: Point) -> Step {
        use Point as P;
        use Step::*;
        match point {
            P::Outside { forced: true } => Defer,
            P::Outside { .. } => Redirect,
            P::RunStart => Initiate,
            P::Initiation => self.advance(),
            P::NextIce { present: false, .. } => Unprotected,
            P::NextIce { direct: false, .. } => Approach,
            P::NextIce { rezzed: true, .. } => Encounter,
            P::NextIce { .. } => Pass,
            P::ApproachIce => Rez,
            P::RezWindow { .. } | P::Encounter if self.ended || self.redirected => self.advance(),
            P::RezWindow { rezzed: true } => Encounter,
            P::RezWindow { .. } | P::Encounter => Pass,
            // A replacement has already taken the old ice's place here.
            // CR 6.9.4a: the innermost pass and passing all ice coincide.
            P::Passing { installed: false } => Leave,
            P::Passing { .. } if self.position == 1 => PassAll,
            P::Passing { .. } => PassOne,
            P::Passed { same_server } if self.redirected || !same_server => self.advance(),
            P::Passed { .. } => Movement,
            // Commit only after both players pass priority at 6.9.4c.
            P::MovementWindow { .. } if self.ended || self.redirected => self.advance(),
            P::MovementWindow { queued: true } => Commit,
            P::MovementWindow { .. } => Ask,
            P::JackOut => JackOut,
            P::Continue | P::JackedOut if self.ended => Finish,
            P::Continue | P::JackedOut if self.position > 1 => Inward,
            P::Continue | P::JackedOut => ServerWindow,
            P::ApproachServer { innermost: true } if !self.ended && !self.redirected => Innermost,
            P::InwardWindow | P::ServerWindow | P::BeforeApproach | P::ApproachServer { .. }
                if self.ended || self.redirected || self.position > 0 =>
            {
                self.advance()
            }
            P::InwardWindow | P::ServerWindow => BeforeApproach,
            P::BeforeApproach => ApproachServer,
            P::ApproachServer { .. } => Reach,
            // Check success suppression on the original server first, and
            // again after any substitution. Substitution never chains.
            P::Reach { blocked: true, .. } | P::Retargeted { blocked: true } => Suppress,
            P::Reach { rd: true, .. } => Rd,
            P::Reach { hq: true, .. } => Hq,
            P::Reach { .. } | P::Retargeted { .. } => Succeed,
            P::Success { no_breach, .. } | P::ReplaceBreach { no_breach }
                if self.ended || no_breach =>
            {
                Finish
            }
            P::Success {
                successful: true, ..
            } => Replace,
            P::Success { .. } | P::ReplaceBreach { .. } => Breach,
            // A vanished server or a suppressed success is not a failure.
            P::Finish {
                successful: false,
                reached,
                present,
                ..
            } if reached || !present => Neutral,
            P::Finish {
                successful: false, ..
            } => Failure,
            P::Finish { heist: true, .. } | P::AfterFailure { heist: true } => Heist,
            P::Finish { .. } | P::AfterFailure { .. } | P::HeistEnd => End,
            P::RunEnd => Restore,
        }
    }
}

pub(super) fn execute(op: u32, w: &mut [f64]) -> u32 {
    if w.len() != 19 {
        return 1;
    }
    let Some(point) = Point::decode(op, w) else {
        return 1;
    };
    let run = Run {
        ended: w[0] != 0.,
        redirected: w[1] != 0.,
        position: w[2] as usize,
    };
    w[0] = f64::from(run.next(point) as u8);
    0
}

#[cfg(test)]
mod tests;
