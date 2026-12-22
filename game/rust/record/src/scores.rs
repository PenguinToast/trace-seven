//! Streaming scorecards for modern T7 positions. The two views have
//! independent event cursors. An immutable checkpoint belongs to a single
//! revision, so a rollback or rewind can reuse its exact parent.
const SEAT: usize = 22;
const FIXED: usize = 2 * SEAT;
const CLICKS: usize = 2;
const CORP: usize = 6;
const RUNNER: usize = 12;
const RUNS: usize = 18;
const SUCCESS: usize = 19;
const BROKEN: usize = 20;
const FIRED: usize = 21;

// Keep this small numeric vocabulary paired with nativeScores.ts.
// Events carry no names, card identifiers or transcript fragments.
const TURN: f64 = 1.;
const DRAW: f64 = 2.;
const INSTALL: f64 = 3.;
const PLAY: f64 = 4.;
const SCORE: f64 = 5.;
const STEAL: f64 = 6.;
const RUN: f64 = 7.;
const SUCCESSFUL_RUN: f64 = 8.;
const POOL: f64 = 9.;
const NON_POOL: f64 = 10.;
const CASCADE: f64 = 11.;

// Variable data starts after the two fixed-size blocks. Only open cascade
// counters survive. Reordered or interrupted rows must not fire twice.
fn cascade(
    old: &[f64],
    out: &mut [f64],
    used: &mut usize,
    viewer: f64,
    seq: f64,
    count: f64,
) -> Option<f64> {
    for row in out[..*used].chunks_exact_mut(3) {
        if row[0] == viewer && row[1] == seq {
            let added = (count - row[2]).max(0.);
            row[2] += added;
            return Some(added);
        }
    }
    let prior = old[FIXED..]
        .chunks_exact(3)
        .find(|row| row[0] == viewer && row[1] == seq)
        .map_or(0., |row| row[2]);
    if count > 0. || prior > 0. {
        out.get_mut(*used..*used + 3)?
            .copy_from_slice(&[viewer, seq, count.max(prior)]);
        *used += 3;
    }
    Some((count - prior).max(0.))
}

fn advance(old: &[f64], input: &[f64], result: &mut [f64]) -> Option<usize> {
    let (&[click, actor], mut input) = input.split_first_chunk::<2>()?;
    let mut used = 0;
    result.get_mut(..FIXED)?.copy_from_slice(old.get(..FIXED)?);
    for viewer in [0, SEAT] {
        let (&[turn, events, retained, receipts, length], tail) = input.split_first_chunk::<5>()?;
        let (items, next) = tail.split_at_checked(length as usize)?;
        input = next;
        let (fixed, cascades) = result.split_at_mut(FIXED);
        let data = &mut fixed[viewer..viewer + SEAT];
        let from = data[0];
        let last_turn = data[1];
        data[0] = events;
        data[1] = turn;
        let i = CLICKS + 2 * usize::from(actor == 1.);
        match click {
            1. if data[i] >= 0. => data[i] += 1.,
            2. if data[i] >= 0. => data[i + 1] += 1.,
            3. => data[i] = -1., // hidden action makes this side's clicks unknown
            _ => {}
        }
        if data[CORP] < 0. || receipts == 0. || events < from || events - from > retained {
            // A gap loses detailed totals permanently, but not known clicks.
            data[CORP] = -1.;
            continue;
        }
        // The last mulligan and first mandatory draw can share a decision.
        let mut current = if items.chunks_exact(3).any(|e| e[0] == TURN) {
            last_turn
        } else {
            turn
        };
        for row in items.chunks_exact(3) {
            let (kind, side, amount) = (row[0], row[1], row[2]);
            let seat = if side == 1. { RUNNER } else { CORP };
            match kind {
                TURN => current = amount,
                DRAW if current > 0. => data[seat + 2] += amount,
                INSTALL => data[seat + 3] += 1.,
                PLAY => data[seat + 4] += 1.,
                SCORE if seat == CORP => data[seat + 5] += 1.,
                STEAL if seat == RUNNER => data[seat + 5] += 1.,
                RUN => {
                    data[RUNS] += side;
                    data[BROKEN] += amount;
                }
                SUCCESSFUL_RUN => data[SUCCESS] += 1.,
                POOL | NON_POOL if amount < 0. => {
                    data[seat] -= amount;
                    if kind == NON_POOL {
                        data[seat + 1] -= amount;
                    }
                }
                CASCADE => {
                    data[FIRED] += cascade(old, cascades, &mut used, viewer as f64, side, amount)?
                }
                _ => {}
            }
        }
    }
    input.is_empty().then_some(FIXED + used)
}

/// # Safety
/// Input slices are readable, aligned arrays with their specified lengths.
/// Output is a separate writable array. No references survive the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_counts(
    old: *const f64,
    old_len: u32,
    input: *const f64,
    len: u32,
    out: *mut f64,
    capacity: u32,
) -> u32 {
    if old.is_null()
        || input.is_null()
        || out.is_null()
        || old_len > 8192
        || len > 8192
        || capacity > 8192
    {
        return 0;
    }
    // SAFETY: these slices are owned by the caller until this synchronous call returns.
    let (old, input, out) = unsafe {
        (
            std::slice::from_raw_parts(old, old_len as usize),
            std::slice::from_raw_parts(input, len as usize),
            std::slice::from_raw_parts_mut(out, capacity as usize),
        )
    };
    advance(old, input, out).unwrap_or(0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(prior: &[f64], click: f64, corp: &[f64], runner: &[f64]) -> Vec<f64> {
        let mut input = vec![click, 0.];
        input.extend_from_slice(corp);
        input.extend_from_slice(runner);
        let mut next = vec![0.; FIXED + 24];
        let used = advance(prior, &input, &mut next).unwrap();
        next.truncate(used);
        next
    }

    #[test]
    fn a_final_mulligan_and_mandatory_draw_share_one_move() {
        let corp = [1., 3., 3., 1., 9., DRAW, 0., 5., TURN, 0., 1., DRAW, 0., 1.];
        let runner = [1., 1., 1., 1., 3., TURN, 0., 1.];
        let parent = step(&[0.; FIXED], 0., &corp, &runner);
        assert_eq!(parent[CORP + 2], 1.);
        assert_eq!(parent[SEAT + CORP + 2], 0.);
        // A gap in one seat's event window does not invalidate the other.
        let next = step(&parent, 1., &[1., 8., 1., 1., 0.], &runner);
        assert_eq!(next[CORP], -1.);
        assert_eq!(next[CLICKS], 1.);
        assert_eq!(next[SEAT + CORP], 0.);
    }

    #[test]
    fn branches_reuse_the_parent_without_repeating_cascades_or_losing_split_payments() {
        let pay = [
            1., 0., 0., 1., 9., CASCADE, 4., 1., NON_POOL, 1., -2., POOL, 1., -1.,
        ];
        let parent = step(&[0.; FIXED], 0., &pay, &pay);
        let later = [1., 0., 0., 1., 3., CASCADE, 4., 2.];
        let a = step(&parent, 0., &later, &pay);
        let b = step(&parent, 0., &pay, &later);
        assert_eq!((a[FIRED], a[SEAT + FIRED]), (2., 1.));
        assert_eq!((b[FIRED], b[SEAT + FIRED]), (1., 2.));
        assert_eq!((b[RUNNER], b[RUNNER + 1]), (6., 4.));
    }
}
