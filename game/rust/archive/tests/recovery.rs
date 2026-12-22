use base64::{Engine, engine::general_purpose::STANDARD};
use brotli_decompressor::Decompressor;
use serde_json::Value;
use std::fs::File;
use trace7_archive::{Error, MatchHistory, Viewer};

#[test]
fn frozen_playable_positions() {
    let file = File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/recovery/positions.br"
    ))
    .unwrap();
    let fixtures: Value = serde_json::from_reader(Decompressor::new(file, 64 * 1024)).unwrap();
    let mut counts = [0; 3];
    for (sample, fixture) in fixtures.as_array().unwrap().iter().enumerate() {
        let Some(frames) = fixture["frames"].as_array() else {
            continue;
        };
        let mut history = MatchHistory::new();
        counts[0] += 1;
        for (i, frame) in frames.iter().enumerate() {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            history
                .push(i as i32, i as i32 - 1, &frame)
                .unwrap_or_else(|e| panic!("fixture {sample} step {i}: {e}"));
        }
        for p in history.positions() {
            counts[1] += 1;
            assert_eq!(p.engine().unwrap().get("schema").unwrap().as_i64(), Some(2));
            let omni = p.trusted_omni().unwrap();
            for viewer in [Viewer::Corp, Viewer::Runner, Viewer::Spectator] {
                let board = match p.project(viewer) {
                    Ok(board) => board,
                    Err(Error::MissingPerspective) if viewer == Viewer::Spectator => continue,
                    Err(error) => panic!("fixture {sample} {} {viewer:?}: {error}", p.revision()),
                };
                if viewer == Viewer::Spectator {
                    counts[2] += 1;
                }
                assert_eq!(board["turn"], omni["turn"]);
                for seat in ["corp", "runner"] {
                    assert!(board[seat].get("deckOrder").is_none());
                    assert_eq!(
                        board[seat]["hand"].as_array().unwrap().len(),
                        omni[seat]["hand"].as_array().unwrap().len()
                    );
                }
                for key in [
                    "engine", "state", "facts", "offer", "playback", "decklist", "actions",
                    "prompt",
                ] {
                    assert!(board.get(key).is_none());
                }
            }
        }
    }
    assert_eq!(counts, [1412, 1658, 41]);
}
