use base64::{Engine, engine::general_purpose::STANDARD};
use brotli_decompressor::Decompressor;
use serde_json::Value;
use std::fs::File;
use trace7_archive::{Error, MatchHistory, Runtime, Viewer, verify_forest};

mod recovery {
    pub mod pieces;
    pub mod resolution;
    pub mod timing;
}

#[test]
fn frozen_playable_positions() {
    let file = File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/recovery/positions.br"
    ))
    .unwrap();
    let fixtures: Value = serde_json::from_reader(Decompressor::new(file, 64 * 1024)).unwrap();
    let mut counts = [0; 3];
    let mut depth = 0;
    let mut attributed = false;
    for (sample, fixture) in fixtures.as_array().unwrap().iter().enumerate() {
        let Some(frames) = fixture["frames"].as_array() else {
            continue;
        };
        let mut history = MatchHistory::new();
        let mut verified = Vec::with_capacity(frames.len());
        counts[0] += 1;
        for (i, frame) in frames.iter().enumerate() {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            history
                .push(i as i32, i as i32 - 1, &frame)
                .unwrap_or_else(|e| panic!("fixture {sample} step {i}: {e}"));
            #[cfg(feature = "repack")]
            let frame = {
                let native = trace7_archive::native_frame(&frame)
                    .unwrap_or_else(|e| panic!("fixture {sample} step {i} conversion: {e}"));
                assert!(native.starts_with(b"T7\x05\x01"));
                native
            };
            verified.push((i as i32, i as i32 - 1, frame));
        }
        verify_forest(&verified).unwrap_or_else(|e| panic!("fixture {sample} forest: {e}"));
        for p in history.positions() {
            counts[1] += 1;
            let image = p.engine().unwrap();
            let runtime = Runtime::load(image)
                .unwrap_or_else(|e| panic!("fixture {sample} step {}: {e}", p.revision()));
            recovery::timing::check(image, &runtime.timing);
            recovery::pieces::check(image, &runtime.pieces);
            attributed |= recovery::resolution::check(image, &runtime.resolution);
            depth = depth.max(runtime.resolution.active.len());
            let omni = p.trusted_omni().unwrap();
            let full = p.full_replay(Viewer::Runner).unwrap_or_else(|error| {
                panic!("fixture {sample} {} full replay: {error}", p.revision())
            });
            assert_eq!(full["side"], "runner");
            for seat in ["corp", "runner"] {
                assert_eq!(full[seat]["deckOrder"], omni[seat]["deckOrder"]);
                assert_eq!(full[seat]["hand"], omni[seat]["hand"]);
            }
            for viewer in [Viewer::Corp, Viewer::Runner, Viewer::Spectator] {
                let action = p.visible_move(viewer).unwrap_or_else(|error| {
                    panic!("fixture {sample} {} {viewer:?} move: {error}", p.revision())
                });
                let actor = match viewer {
                    Viewer::Corp => "corp",
                    Viewer::Runner => "runner",
                    Viewer::Spectator => "spectator",
                };
                if p.revision() == 0 {
                    assert_eq!(action, serde_json::json!({"kind":"opening"}));
                } else if action["actor"] != actor {
                    assert!(matches!(
                        action["kind"].as_str(),
                        Some("private" | "preference")
                    ));
                    assert_eq!(action.as_object().unwrap().len(), 2);
                }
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
    assert!(depth > 2 && attributed);
}
