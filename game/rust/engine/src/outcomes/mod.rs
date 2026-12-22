//! Resolve both scores and the server checkpoint together. A terminal award
//! observes the original server list. A vanishing run during a paid window
//! waits for priority to return, but its queued movement is already void.
mod mission;

const HEADER: usize = 10;
const CENTRAL: u32 = 1;
const ICE: u32 = 2;
const ROOT: u32 = 4;
const INSTALL_PENDING: u32 = 8;
const RUN_TARGET: u32 = 16;

const CLEAR_MOVEMENT: u32 = 1;
const MARK_VANISHED: u32 = 2;
const END_RUN: u32 = 4;

fn checkpoint(w: &mut [f64]) -> bool {
    let Some((header, slots)) = w.split_first_chunk_mut::<HEADER>() else {
        return false;
    };
    let [
        mut corp,
        mut runner,
        goal,
        target,
        blocked,
        corp_count,
        runner_count,
        live_run,
        completed,
        window,
    ] = *header;
    let (corp_cards, runner_cards) = (corp_count as usize, runner_count as usize);
    // Printed points and bonus points form a pair. When card callbacks
    // adjust special agendas, the worker supplies adjusted totals instead.
    let mut values = slots.chunks_exact(2);
    if corp_cards > values.len() || runner_cards > values.len() - corp_cards {
        return false;
    }
    for card in values.by_ref().take(corp_cards) {
        corp += card[0] + card[1];
    }
    for card in values.take(runner_cards) {
        runner += card[0] + card[1];
    }
    let won = u32::from(corp >= goal && blocked == 0.) | (u32::from(runner >= target) << 1);
    header[0] = corp;
    header[1] = runner;
    header[2] = won.into();
    if won != 0 {
        return true;
    }

    let start = 2 * (corp_cards + runner_cards);
    let mut lost_target = live_run != 0.;
    let mut kept = 0;
    for i in start..slots.len() {
        let flags = slots[i] as u32;
        if flags & (CENTRAL | ICE | ROOT | INSTALL_PENDING) != 0 {
            slots[kept] = (i - start) as f64;
            kept += 1;
            if flags & RUN_TARGET != 0 {
                lost_target = false
            }
        }
    }
    let mut effects = 0;
    if lost_target {
        effects |= CLEAR_MOVEMENT;
        if completed == 0. {
            effects |= MARK_VANISHED
        }
        if window == 0. {
            effects |= END_RUN
        }
    }
    header[3] = kept as f64;
    header[4] = effects.into();
    true
}

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    let ok = match op {
        1 => checkpoint(words),
        2 => mission::resolve(words),
        _ => false,
    };
    u32::from(!ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_points_and_black_file_change_the_winner_before_server_cleanup() {
        let mut w = [4., 6., 7., 8., 0., 1., 1., 1., 0., 0., 2., 1., 3., -1., 16.];
        let mut blocked = w;
        assert!(checkpoint(&mut w));
        assert_eq!(w[..3], [7., 8., 3.]);
        blocked[4] = 1.;
        assert!(checkpoint(&mut blocked));
        assert_eq!(blocked[..3], [7., 8., 2.]);
    }

    #[test]
    fn pending_install_keeps_remote_and_window_delays_run_end() {
        let mut w = [0., 0., 7., 7., 0., 0., 0., 1., 0., 1., 1., 0., 8., 16., 2.];
        let mut ended = w;
        assert!(checkpoint(&mut w));
        assert_eq!(w[3..5], [3., 3.]);
        assert_eq!(w[10..13], [0., 2., 4.]);
        ended[9] = 0.;
        ended[8] = 1.;
        assert!(checkpoint(&mut ended));
        assert_eq!(ended[4], 5.);
    }
}
