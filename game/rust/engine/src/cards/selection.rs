//! One pass over the submitted order and the current candidate pool. Only
//! local indices cross this boundary. A Runner arranging R&D never receives
//! a handle to a private copy, even when two prints have the same title.
use super::amount;

const MAX_POOL: usize = 512;

#[derive(Clone, Copy)]
enum Task {
    Select {
        distinct: bool,
        minimum: usize,
        optional: bool,
    },
    Arrange {
        include_last: bool,
    },
    Sabotage {
        deck: usize,
    },
}

fn index(value: f64) -> Option<usize> {
    Some(amount(value)? as usize)
}

pub(super) fn targets(words: &mut [f64]) -> Option<()> {
    let (&[kind, size, picked, count, option, extra, flag], data) = words.split_first_chunk()?;
    let size = index(size)?;
    let picked = index(picked)?;
    let count = index(count)?;
    if size > MAX_POOL || picked > size || data.len() != size + picked {
        return None;
    }
    let task = match amount(kind)? {
        0 => Task::Select {
            distinct: flag != 0.,
            minimum: index(extra)?,
            optional: option != 0.,
        },
        1 => Task::Arrange {
            include_last: option != 0.,
        },
        2 => Task::Sabotage {
            deck: index(extra)?,
        },
        _ => return None,
    };

    let (chosen, titles) = data.split_at(picked);
    let distinct = matches!(task, Task::Select { distinct: true, .. });
    let mut present = [false; MAX_POOL];
    let mut used = [false; MAX_POOL];
    let mut groups = [0; MAX_POOL];
    let mut available = 0;
    for (i, &title) in titles.iter().enumerate() {
        let group = if distinct { index(title)? } else { i };
        if group >= size {
            return None;
        }
        groups[i] = group;
        if !present[group] {
            present[group] = true;
            available += 1;
        }
    }
    for &choice in chosen {
        let group = *groups[..size].get(index(choice)?)?;
        if used[group] {
            return None;
        }
        used[group] = true;
    }

    // A sabotage can exhaust R&D before HQ. The exact shortfall is
    // mandatory. Never expose the unseen cards while offering the choice.
    let (limit, required, may_stop, complete, from_deck) = match task {
        Task::Select {
            minimum, optional, ..
        } => {
            let limit = count.min(available);
            (
                limit,
                minimum.saturating_sub(picked),
                optional && picked >= minimum,
                picked >= limit,
                0,
            )
        }
        Task::Arrange { include_last } => {
            let complete = size - picked <= usize::from(!include_last);
            (size, 0, false, complete, 0)
        }
        Task::Sabotage { deck } => {
            let remaining = count.saturating_sub(picked);
            let required = remaining.saturating_sub(deck).min(size - picked);
            (
                count.min(size.saturating_add(deck)),
                required,
                required == 0,
                remaining == 0 || picked == size,
                remaining.min(deck),
            )
        }
    };

    // For ordering, output a full permutation. This also supplies the
    // unplaced suffix when the printed effect updates R&D after each pick.
    let mut end = if matches!(task, Task::Arrange { .. }) {
        picked
    } else {
        0
    };
    for (i, &group) in groups[..size].iter().enumerate() {
        if !used[group] {
            words[7 + end] = i as f64;
            end += 1;
        }
    }
    words[0] = limit as f64;
    words[1] = required as f64;
    words[2] = u8::from(may_stop) as f64;
    words[3] = u8::from(complete) as f64;
    words[4] = from_deck as f64;
    words[5] = end as f64;
    Some(())
}

// Mode identity is the position in the rebuilt printed rule, never a
// translated label or the order of the currently displayed options.
pub(super) fn modes(words: &mut [f64]) -> Option<()> {
    let (&[count, size, picked, repeat, optional, manual], data) = words.split_first_chunk()?;
    let size = index(size)?;
    let picked = index(picked)?;
    if size > MAX_POOL || data.len() < picked.max(size * 2) {
        return None;
    }
    let repeat = repeat != 0.;
    let count = index(count)?;
    let limit = if repeat { count } else { count.min(size) };
    let mut counts = [0; MAX_POOL];
    let mut valid = picked <= limit;
    for &choice in &data[..picked] {
        if choice == -1. {
            valid = false;
            continue;
        }
        let n = counts[..size].get_mut(index(choice)?)?;
        *n += 1;
        if !repeat && *n > 1 {
            valid = false;
        }
    }
    let mut available = 0;
    for (i, &n) in counts[..size].iter().enumerate() {
        words[6 + i] = n as f64;
        if repeat || n == 0 {
            words[6 + size + available] = i as f64;
            available += 1;
        }
    }
    // Manual timing retains the last confirmation. A suspended effect
    // can own the final slot even though an open question cannot.
    let automatic =
        picked > 0 && picked < limit && available == 1 && optional == 0. && manual == 0.;
    words[0] = limit as f64;
    words[1] = (picked + 1) as f64;
    words[2] = u8::from(valid && picked < limit) as f64;
    words[3] = u8::from(valid && picked > 0) as f64;
    words[4] = u8::from(automatic) as f64;
    words[5] = available as f64;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_titles_hide_all_copies_but_keep_other_physical_choices() {
        // The first and third entries share one title, the rest another.
        let mut pool = [0., 4., 1., 3., 1., 2., 1., 2., 0., 1., 0., 1.];
        targets(&mut pool).unwrap();
        assert_eq!(&pool[..6], &[2., 1., 0., 0., 0., 2.]);
        assert_eq!(&pool[7..9], &[1., 3.]);
    }

    #[test]
    fn order_places_the_selected_copies_then_uses_the_untouched_suffix() {
        for (include_last, complete) in [(0., 1.), (1., 0.)] {
            let mut rd = [
                1.,
                4.,
                3.,
                4.,
                include_last,
                0.,
                0.,
                3.,
                1.,
                2.,
                0.,
                0.,
                0.,
                0.,
            ];
            targets(&mut rd).unwrap();
            assert_eq!(&rd[7..11], &[3., 1., 2., 0.]);
            assert_eq!(rd[3], complete);
        }
    }

    #[test]
    fn sabotage_requires_hq_for_a_short_deck_and_stops_at_exhaustion() {
        let mut need_hq = [2., 3., 1., 4., 0., 2., 0., 1., 0., 0., 0.];
        targets(&mut need_hq).unwrap();
        assert_eq!(&need_hq[..6], &[4., 1., 0., 0., 2., 2.]);
        assert_eq!(&need_hq[7..9], &[0., 2.]);
        let mut may_stop = [2., 3., 2., 4., 0., 2., 0., 1., 0., 0., 0., 0.];
        targets(&mut may_stop).unwrap();
        assert_eq!(&may_stop[..6], &[4., 0., 1., 0., 2., 1.]);
        let mut empty_hq = [2., 1., 1., 4., 0., 1., 0., 0., 0.];
        targets(&mut empty_hq).unwrap();
        assert_eq!(&empty_hq[..6], &[2., 0., 1., 1., 1., 0.]);
    }

    #[test]
    fn final_mode_requires_a_question_in_manual_or_optional_play() {
        for (manual, optional, automatic) in [(0., 0., 1.), (1., 0., 0.), (0., 1., 0.)] {
            let mut menu = [3., 2., 1., 0., optional, manual, 0., 0., 0., 0.];
            modes(&mut menu).unwrap();
            assert_eq!(&menu[..6], &[2., 2., 1., 1., automatic, 1.]);
            assert_eq!(&menu[6..9], &[1., 0., 1.]);
        }
    }

    #[test]
    fn repeated_mode_on_last_slot_can_resume_an_effect_but_never_a_menu() {
        for (repeat, resolving) in [(0., 0.), (1., 1.)] {
            let mut menu = [2., 2., 2., repeat, 0., 0., 1., 1., 0., 0.];
            modes(&mut menu).unwrap();
            assert_eq!(&menu[2..5], &[0., resolving, 0.]);
            assert_eq!(&menu[6..8], &[0., 2.]);
        }
    }
}
