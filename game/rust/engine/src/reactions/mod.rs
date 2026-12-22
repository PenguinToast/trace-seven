//! Pending occurrences keep their identities in the live game. The policy
//! here only needs current facts and indices into a single frozen menu.
mod order;
use order::{Hint, Window};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Request {
    Schedule { count: usize, selected: Vec<isize> },
    Resolve(Window),
    Preview { manual: bool, hints: Vec<Hint> },
}

pub fn run(input: &[u8]) -> serde_json::Result<Vec<u8>> {
    match serde_json::from_slice(input)? {
        Request::Resolve(window) => serde_json::to_vec(&window.resolve()),
        Request::Preview { manual, hints } => serde_json::to_vec(
            &hints
                .iter()
                .enumerate()
                .filter_map(|(i, hint)| hint.ready(manual).then_some(i))
                .collect::<Vec<_>>(),
        ),
        Request::Schedule { count, selected } => serde_json::to_vec(&permutation(count, &selected)),
    }
}

fn permutation(count: usize, selected: &[isize]) -> bool {
    if selected.len() != count {
        return false;
    }
    let mut used = vec![false; count];
    selected.iter().all(|&index| {
        used.get_mut(index as usize)
            .is_some_and(|slot| !std::mem::replace(slot, true))
    })
}

fn closed(event: u32, data: &[f64]) -> Option<bool> {
    let &[
        no_breach,
        prevent_end,
        position,
        bypass,
        rezzed,
        ended,
        redirected,
    ] = data
    else {
        return None;
    };
    let interrupted = ended != 0.0 || redirected != 0.0;
    Some(match event {
        1 => no_breach != 0.0,
        2 => prevent_end != 0.0,
        3 => interrupted || position > 0.0,
        4 => interrupted || bypass != 0.0 || rezzed == 0.0,
        5 | 6 => interrupted,
        _ => return None,
    })
}

// CR 9.6.10. A moved access card loses only the printed access ability.
// A zone change replaces marks. Re-rezzing cannot revive a prior epoch.
fn sources(words: &mut [f64]) -> bool {
    let (rows, tail) = words.as_chunks_mut::<9>();
    if !tail.is_empty() {
        return false;
    }
    for row in rows {
        let [
            access,
            moved,
            tracked,
            same,
            epoch,
            muted,
            suppressed,
            required,
            active,
        ] = *row;
        let valid = !(access != 0.0 && moved != 0.0)
            && (tracked == 0.0
                || (same != 0.0
                    && epoch != 0.0
                    && muted == 0.0
                    && suppressed == 0.0
                    && (required == 0.0 || active != 0.0)));
        row[0] = f64::from(valid);
    }
    true
}

pub(super) fn execute(op: u32, words: &mut [f64]) -> u32 {
    if op == 7 {
        return u32::from(!sources(words));
    }
    let Some(done) = closed(op, words) else {
        return 1;
    };
    words[0] = f64::from(done);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_movement_and_reactivation_invalidate_only_their_own_triggers() {
        let mut rows = [
            // The moved card's printed access ability.
            [1., 1., 0., 0., 0., 0., 0., 0., 0.],
            // An independent observer remains active.
            [0., 0., 1., 1., 1., 0., 0., 1., 1.],
            // The same physical copy after a reinstall, then after a re-rez.
            [0., 0., 1., 0., 1., 0., 0., 1., 1.],
            [0., 0., 1., 1., 0., 0., 0., 1., 1.],
            // An inactive-zone ability does not require an active source.
            [0., 0., 1., 1., 1., 0., 0., 0., 0.],
        ];
        assert!(sources(rows.as_flattened_mut()));
        assert_eq!(rows.map(|row| row[0]), [0., 1., 0., 0., 1.]);
    }
}
