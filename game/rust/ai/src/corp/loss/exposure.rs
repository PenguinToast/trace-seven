//! Expected points left in Archives and chance of a winning breach after
//! shuffling back the highest-value physical agendas available.

/// `known` is already committed. `unseen` lists only the prize copies in
/// the unknown pool of `size` cards, from which the mill takes `draws`.
pub(super) fn remaining(
    known: &[usize],
    unseen: &[usize],
    size: usize,
    draws: usize,
    slots: usize,
    needed: usize,
) -> (f64, f64) {
    debug_assert!(unseen.len() <= size);
    let draws = draws.min(size);
    let max_hits = draws.min(unseen.len());
    if slots >= known.len() + max_hits {
        return (0., if needed == 0 { 1. } else { 0. });
    }
    // In descending order each prize we encounter is either saved now
    // or left in the pile. A future prize cannot displace a saved one.
    let mut prizes = known
        .iter()
        .map(|&points| (points, true))
        .chain(unseen.iter().map(|&points| (points, false)))
        .collect::<Vec<_>>();
    prizes.sort_unstable_by(|a, b| b.0.cmp(&a.0));

    // State is (sampled prizes, points up to the winning threshold).
    // Keep the expectation uncapped, even for already winning samples.
    let width = needed + 1;
    let mut mass = vec![0.; (max_hits + 1) * width];
    let mut next = vec![0.; mass.len()];
    mass[0] = 1.;
    let mut expected = 0.;
    let mut certain = 0;
    for (index, (points, fixed)) in prizes.into_iter().enumerate() {
        let seen = index - certain;
        next.fill(0.);
        for hits in 0..=seen.min(max_hits) {
            let row = hits * width;
            // Conditional on previous inclusions, every remaining copy
            // has the same chance to occupy a remaining sample position.
            // Blanks are in the denominator and need no separate steps.
            let take = if fixed {
                1.
            } else {
                (draws - hits) as f64 / (size - seen) as f64
            };
            let value = if certain + hits < slots { 0 } else { points };
            for (score, &weight) in mass[row..row + width].iter().enumerate() {
                if weight == 0. {
                    continue;
                }
                let selected = weight * take;
                next[row + score] += weight - selected;
                if selected > 0. {
                    let dest = if fixed { row } else { row + width };
                    next[dest + (score + value).min(needed)] += selected;
                    expected += selected * value as f64;
                }
            }
        }
        certain += usize::from(fixed);
        std::mem::swap(&mut mass, &mut next);
    }
    let win = mass.chunks_exact(width).map(|row| row[needed]).sum();
    (expected, win)
}

#[cfg(test)]
mod tests {
    use super::remaining;

    #[test]
    fn an_unseen_large_agenda_can_displace_a_known_small_one() {
        // The unknown mill is either (3,2), (3,blank) or (2,blank).
        // One recovery slot leaves 3, 1 or 1 points respectively.
        let (expected, win) = remaining(&[1], &[2, 3], 3, 2, 1, 3);
        assert!((expected - 5. / 3.).abs() < 1e-12);
        assert!((win - 1. / 3.).abs() < 1e-12);
        // A known high-value copy consumes one slot before either
        // same-value prize in the mill can be protected.
        assert_eq!(remaining(&[3], &[2, 2], 2, 2, 2, 2), (2., 1.));
        assert_eq!(remaining(&[3, 2, 2], &[], 0, 0, 2, 3), (2., 0.));
    }

    #[test]
    fn every_physical_subset_matches_recovering_the_best_cards_after_the_mill() {
        let deck = [Some(2), None, Some(3), Some(2), None, Some(1)];
        let prizes = deck.iter().flatten().copied().collect::<Vec<_>>();
        for known in [&[][..], &[1], &[3, 1, 2]] {
            for draws in 0..=deck.len() {
                for slots in 0..=5 {
                    let mut scores = Vec::new();
                    for mask in 0usize..1 << deck.len() {
                        if mask.count_ones() as usize != draws {
                            continue;
                        }
                        let mut pile = known.to_vec();
                        for (i, prize) in deck.iter().enumerate() {
                            if mask & (1 << i) != 0 {
                                pile.extend(prize);
                            }
                        }
                        pile.sort_unstable();
                        pile.truncate(pile.len().saturating_sub(slots));
                        scores.push(pile.iter().sum::<usize>());
                    }
                    let mean = scores.iter().sum::<usize>() as f64 / scores.len() as f64;
                    for need in [1, 2, 4, 7] {
                        let wins = scores.iter().filter(|&&n| n >= need).count();
                        let odds = wins as f64 / scores.len() as f64;
                        let (expected, win) =
                            remaining(known, &prizes, deck.len(), draws, slots, need);
                        assert!(
                            (expected - mean).abs() < 1e-12 && (win - odds).abs() < 1e-12,
                            "{known:?}, draws={draws}, slots={slots}, need={need}"
                        );
                    }
                }
            }
        }
    }
}
