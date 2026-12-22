//! Exercise both introductory decks as played by two manual seats. An
//! authenticated offer commits the engine to accepting that exact input.
//! Sample alternative branches too, including effects interrupted by choices.
#![cfg(feature = "checkpoint")]

use serde_json::Value;
use trace7_live::manual::{Binding, ManualMatch, Side};

#[test]
fn offered_moves_survive_restores_and_do_not_dead_end() {
    let decks: Value = serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
    for format in ["starter", "boosted"] {
        let pair = serde_json::to_vec(&[
            &decks[format!("{format}-corp")],
            &decks[format!("{format}-runner")],
        ])
        .unwrap();
        let deals = std::env::var("TRACE7_CHOICE_DEALS")
            .map_or(2, |n| n.parse().expect("number of test deals"));
        for deal in 0..deals {
            exercise(format, &pair, deal);
        }
    }
}

fn exercise(format: &str, pair: &[u8], deal: u64) {
    let seed = format!("choices-{format}-{deal}");
    let mut m = ManualMatch::from_decks(&seed, pair).unwrap();
    let mut random = deal + 1;
    let mut binding = Binding {
        key: &[17; 32],
        id: "choices",
        seed: &seed,
        formats: [format; 2],
        step: 0,
    };
    let (opening, _) = binding.save_step(&m, &(), None).unwrap();
    let mut parent = binding.open_step(&opening, None).unwrap();
    for step in 0..400 {
        let seat = m.trusted_game().side;
        if m.trusted_game().winner.is_some() {
            assert!(m.menu(Side::Corp).is_empty() && m.menu(Side::Runner).is_empty());
            return;
        }
        if step % 47 == 13 {
            binding.step = step;
            let (bytes, _) = binding.save_step(&m, &(), Some(&parent)).unwrap();
            parent = binding.open_step(&bytes, Some(&parent)).unwrap();
            let (resumed, ()): (_, ()) = binding.resume_step(&parent).unwrap();
            assert_eq!(resumed.menu(seat), m.menu(seat));
            assert_eq!(
                resumed.trusted_game().random_index,
                m.trusted_game().random_index
            );
            for s in [seat, seat.other()] {
                assert_eq!(resumed.view(s), m.view(s));
            }
            m = resumed;
        }
        let n = m.menu(seat).len();
        assert!(n > 0);
        assert!(m.menu(seat.other()).is_empty());
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let pick = (random >> 32) as usize % n;
        for i in (0..n)
            .step_by((n / 12).max(1))
            .filter(|&i| i != pick)
            .chain([pick])
        {
            let mut branch = m.clone();
            if let Err(e) = branch.apply(seat, m.revision(), i) {
                panic!(
                    "{seed} decision {step} {seat:?} {:?} rejected {:?}: {e}",
                    m.trusted_game().phase,
                    m.menu(seat)[i]
                );
            }
            if i == pick {
                m = branch;
            }
        }
    }
}
