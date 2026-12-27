use base64::{Engine, engine::general_purpose::STANDARD};
use brotli_decompressor::Decompressor;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::Path;
use trace7_archive::{Error, MatchHistory, Runtime, Viewer, verify_forest};

mod recovery {
    pub mod pieces;
    pub mod resolution;
    pub mod timing;
}

// Independent of the code under test. A change to expected behavior must
// never silently replace the older inputs used to demonstrate compatibility.
#[test]
fn reviewed_recovery_bytes_and_print_ids_are_preserved() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (path, expected) in [
        (
            "tests/recovery/positions.br",
            "622ac95d77432b630cb4008d5f3dd8779621a15b009f5eb3469ad5ff64e183ff",
        ),
        (
            "tests/recovery/cases.json",
            "b720ede8b1e0e5f7959001bb5f61b9357d4a64e09ceb230018a4275ce2366226",
        ),
        (
            "tests/recovery/coverage.json",
            "16b86c5f08d0c789ee89dd11c3b9a9cdf8c0c731d2a752803c2f779a4cbf092d",
        ),
        (
            "rust/archive/tests/recovery/owner_forks.json",
            "75762e65500ca9db17b0a1a1c54391465eb67e7d658630fc080bc19bcbf43e72",
        ),
        (
            "tests/server/printIds.json",
            "0f05c60ae1f44c58848bb393adb9a41040b1dfe198c4f2f6c22d282ea9ef2edc",
        ),
    ] {
        let bytes = std::fs::read(root.join(path)).unwrap();
        let actual = Sha256::digest(bytes);
        assert_eq!(format!("{actual:x}"), expected, "Review changes to {path}");
    }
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
