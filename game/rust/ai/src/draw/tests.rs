use super::*;
use trace7_rules::id;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-11, "{actual} != {expected}");
}

#[test]
fn stronger_pairs_supersede_singletons_and_consume_each_known_copy_once() {
    let [biotic, agenda, hedge] =
        ["biotic_labor", "project_vitruvius", "hedge_fund"].map(|name| id(name).unwrap());
    let pool = List::from([(biotic, 1), (agenda, 1), (hedge, 1)]);
    let lines = [
        Line {
            needs: vec![agenda],
            value: 9.,
        },
        Line {
            needs: vec![biotic, agenda],
            value: 21.,
        },
        Line {
            needs: vec![biotic, biotic, agenda],
            value: 30.,
        },
    ];
    let two = odds(&pool, 3, 2, &[biotic], &lines, -3.);
    close(two.probability, 2. / 3.);
    close(two.score, 16.);
    assert_eq!(two.probable, [0., 1. / 3., 1. / 3.]);
    let one = odds(&pool, 3, 1, &[biotic], &lines, 2.);
    close(one.probability, 1. / 3.);
    close(one.score, 25. / 3.);
    assert!(two.score > one.score);
}

#[test]
fn overlapping_plans_match_every_physical_hand_with_and_without_guaranteed_cards() {
    let cards = [
        "biotic_labor",
        "hedge_fund",
        "project_vitruvius",
        "offworld_office",
        "spin_doctor",
        "palisade",
        "tithe",
        "greenmail",
        "send_a_message",
        "ice_wall",
    ]
    .map(|name| id(name).unwrap());
    let prints = |text: &str| {
        text.bytes()
            .map(|c| cards[usize::from(c - b'a')])
            .collect::<Vec<_>>()
    };
    let deck = prints("aaabbcdefghii");
    let mut pool = List::new();
    for &card in &deck {
        *pool.entry(card).or_default() += 1;
    }
    let mut lines: Vec<_> = ["a", "d", "a", "f", "h"]
        .iter()
        .enumerate()
        .map(|(i, names)| Line {
            needs: prints(names),
            value: (6 + i) as f64,
        })
        .collect();
    for combos in [false, true] {
        if combos {
            lines.extend(
                ["ae", "ae", "bgg", "abc", "ba", "aaa", "bb", "bd", "j"]
                    .iter()
                    .enumerate()
                    .map(|(i, names)| Line {
                        needs: prints(names),
                        value: (20 - i / 2) as f64,
                    }),
            );
        }
        for fixed in [vec![], prints("bgd")] {
            let mut totals = vec![(vec![0; lines.len()], 0., 0, 0); deck.len() + 1];
            for bits in 0u32..(1 << deck.len()) {
                let drawn: Vec<_> = deck
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| bits & (1 << i) != 0)
                    .map(|(_, &p)| p)
                    .collect();
                let (mass, score, hands, found) = &mut totals[drawn.len()];
                let mut best: Option<usize> = None;
                for (i, line) in lines.iter().enumerate() {
                    if best.is_some_and(|n| lines[n].value >= line.value) {
                        continue;
                    }
                    let mut hand = fixed.clone();
                    hand.extend_from_slice(&drawn);
                    if line.needs.iter().all(|id| {
                        hand.iter()
                            .position(|p| p == id)
                            .map(|k| hand.swap_remove(k))
                            .is_some()
                    }) {
                        best = Some(i);
                    }
                }
                *hands += 1;
                if let Some(i) = best {
                    mass[i] += 1;
                    *found += 1;
                    *score += lines[i].value;
                } else {
                    *score -= 2.;
                }
            }
            for (draws, (mass, score, hands, found)) in totals.into_iter().enumerate() {
                let actual = odds(&pool, deck.len(), draws, &fixed, &lines, -2.);
                close(actual.score, score / f64::from(hands));
                close(actual.probability, f64::from(found) / f64::from(hands));
                for (i, n) in mass.iter().enumerate() {
                    close(actual.probable[i], f64::from(*n) / f64::from(hands));
                }
            }
        }
    }
}
