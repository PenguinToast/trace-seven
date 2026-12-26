use base64::{Engine, engine::general_purpose::STANDARD};
use brotli_decompressor::Decompressor;
use serde_json::Value;
use std::{collections::BTreeMap, fs::File, sync::LazyLock};
use trace7_live::{Checkpoint, Error, MatchHistory};

static FIXTURES: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let file = File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/recovery/positions.br"
    ))
    .unwrap();
    use std::io::Read;
    let mut bytes = Vec::new();
    Decompressor::new(file, 65536)
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
});

fn history(rows: &[Value]) -> MatchHistory {
    let mut history = MatchHistory::new();
    for (rev, row) in rows.iter().enumerate() {
        let frame = STANDARD.decode(row.as_str().unwrap()).unwrap();
        history.push(rev as i32, rev as i32 - 1, &frame).unwrap();
    }
    history
}

fn metadata(fixture: &Value) -> (&str, [BTreeMap<String, u32>; 2]) {
    let saved = &fixture["match"];
    let lists = ["corp", "runner"]
        .map(|seat| serde_json::from_value(saved["lists"][seat].clone()).unwrap());
    (saved["seed"].as_str().unwrap(), lists)
}

// Separately saved hand and deck order must resolve to the same physical
// copies as the omniscient playback, including hidden and moved cards.
#[test]
fn recover_private_piles_and_balances() {
    let mut checked = 0;
    for (i, fixture) in FIXTURES.iter().enumerate() {
        let Some(rows) = fixture["frames"].as_array() else {
            continue;
        };
        let h = history(rows);
        let (seed, [corp, runner]) = metadata(fixture);
        for (j, pos) in h.positions().enumerate() {
            let state =
                Checkpoint::load(pos).unwrap_or_else(|e| panic!("fixture {i}, step {j}: {e}"));
            let chance = state.resume_chance(seed, [&corp, &runner]).unwrap();
            assert_eq!(
                state.root.get("randomIndex").unwrap().as_i64(),
                Some(chance.counter() as i64)
            );
            let omni = pos.trusted_omni().unwrap();
            for (seat, pl) in [("corp", &state.corp), ("runner", &state.runner)] {
                let view = &omni[seat];
                assert_eq!(view["credits"], pl.credits);
                assert_eq!(view["clicks"], pl.clicks);
                assert_eq!(view["points"], pl.points);
                assert_eq!(view["deck"], pl.piles.deck.len());
                let order = view["deckOrder"].as_array().unwrap();
                assert_eq!(order.len(), pl.piles.deck.len());
                for (id, card) in order.iter().zip(&pl.piles.deck) {
                    assert_eq!(id.as_str(), card.get("id").unwrap().as_str());
                }
                assert_eq!(view["hand"].as_array().unwrap().len(), pl.piles.hand.len());
                for (face, card) in view["hand"].as_array().unwrap().iter().zip(&pl.piles.hand) {
                    assert_eq!(face["id"].as_str(), card.get("id").unwrap().as_str());
                }
            }
            checked += 1;
        }
    }
    assert!(checked >= 1658);
}

#[test]
fn chance_requires_the_original_seed_and_both_ordered_registrations() {
    let fixture = &FIXTURES[0];
    let h = history(&fixture["frames"].as_array().unwrap()[..1]);
    let state = Checkpoint::load(h.head().unwrap()).unwrap();
    let (seed, [mut corp, runner]) = metadata(fixture);
    assert!(matches!(
        state.resume_chance(&format!("{seed}!"), [&corp, &runner]),
        Err(Error::Invalid)
    ));
    assert!(matches!(
        state.resume_chance(seed, [&runner, &corp]),
        Err(Error::Invalid)
    ));
    *corp.values_mut().next().unwrap() += 1;
    assert!(matches!(
        state.resume_chance(seed, [&corp, &runner]),
        Err(Error::Invalid)
    ));
}

#[test]
fn resume_samples_and_shuffle_match_the_typescript_referee() {
    // Recorded using tests/recovery/continuation.mjs decision() at the SMC
    // opening, after a Mutual Favor shuffle and at the Warehouse branch head.
    // The first two domains exercise rejected 32-bit words. Compare the
    // permutation of slots so duplicate prints cannot conceal an order error.
    let check = |sample: usize, rev: usize, start, draws, next, order: &[usize]| {
        let fixture = &FIXTURES[sample];
        let h = history(&fixture["frames"].as_array().unwrap()[..=rev]);
        let state = Checkpoint::load(h.head().unwrap()).unwrap();
        let (seed, [corp, runner]) = metadata(fixture);
        let mut chance = state.resume_chance(seed, [&corp, &runner]).unwrap();
        assert_eq!(chance.counter(), start);
        let actual = [2_147_483_649, 2_147_483_649, 65_537, 37].map(|n| chance.random(n));
        assert_eq!(actual, draws);
        assert_eq!(chance.counter(), next);
        let mut slots: Vec<_> = (0..state.runner.piles.deck.len()).collect();
        chance.shuffle(&mut slots);
        assert_eq!(slots, order);
        assert_eq!(chance.counter(), next + order.len() as u64 - 1);
    };
    check(
        0,
        0,
        38,
        [1_263_049_703, 734_469_317, 8_391, 8],
        44,
        &[12, 8, 5, 6, 3, 4, 14, 0, 13, 7, 1, 2, 11, 10, 9],
    );
    check(
        350,
        0,
        134,
        [2_068_615_557, 594_245_879, 8_451, 20],
        139,
        &[
            17, 26, 10, 40, 29, 9, 20, 33, 15, 2, 5, 24, 35, 3, 14, 21, 22, 0, 23, 28, 34, 37, 6,
            19, 36, 25, 31, 7, 13, 1, 38, 39, 4, 8, 16, 32, 18, 42, 41, 27, 30, 12, 11,
        ],
    );
    check(
        6,
        166,
        79,
        [979_108_677, 885_473_385, 43_604, 34],
        85,
        &[10, 14, 12, 1, 11, 5, 2, 3, 13, 16, 17, 6, 0, 4, 7, 9, 8, 15],
    );
}

#[cfg(feature = "checkpoint")]
#[path = "recovery/frozen.rs"]
mod frozen;

#[cfg(feature = "checkpoint")]
#[path = "recovery/prefix.rs"]
mod prefix;
