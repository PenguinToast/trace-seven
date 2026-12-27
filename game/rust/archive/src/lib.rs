//! Verified history and authorized views for legacy T7 archives.
mod history;
mod moves;
mod native;
mod packed;
pub mod pieces;
mod project;
mod reader;
pub mod resolution;
mod runtime;
mod seat;
mod state;
pub mod timing;
mod wire;

pub use history::{MatchHistory, Position, Viewer, verify_forest};
#[cfg(any(test, feature = "repack"))]
pub use native::native_frame;
pub use project::Recovery;
#[cfg(feature = "replay-audit")]
pub use project::verify_replay_expansion;
pub use reader::{Error, digest};
pub use runtime::Runtime;
pub use seat::{CentralAliases, mask_central_access};
pub use state::Node;

/// Browser board facts shared by authenticated recordings and live observers.
/// These describe shape only. A viewer must already be authorized for each fact.
pub mod board_fields {
    pub use super::seat::{
        BOARD_FIELDS, PLAYER_FIELDS, SERVER_FIELDS, filter_face, filter_run, public_grip,
        transcript_row,
    };
}

const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Portable recordings skip timing controls. A report only needs this bit
/// from the row header, never a reconstructed board or private move details.
pub fn is_preference(frame: &[u8]) -> Result<bool, Error> {
    reader::Reader::new()
        .inflate(frame)?
        .get("playback")
        .and_then(|p| p.get("kind"))
        .and_then(Node::as_str)
        .map(|kind| kind == "preference")
        .ok_or(Error::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use serde_json::{Value, json};

    // Compute the expected hash independently from the reader. The fixture
    // uses ASCII keys, so sorting also works with Serde's preserve_order.
    fn row(rev: i32, parent: i32, change: impl FnOnce(&mut Value)) -> Vec<u8> {
        let state = json!({"facts":{"audience":3,"board":{"x":{"$v":[1,"secret",2,-3]}}}});
        let mut frame = json!({
            "formatVersion":3, "playback":if rev == 0 {json!({"kind":"opening"})}
                else {json!({"actor":"corp","kind":"keep"})},
            "rev":rev, "reversible":true, "state":state,
        });
        if parent >= 0 {
            frame["base"] = parent.into();
        }
        frame.sort_all_objects();
        let hash = digest(&serde_json::to_vec(&frame).unwrap());
        let fields = frame.as_object_mut().unwrap();
        fields.remove("rev");
        fields.remove("state");
        frame["hash"] = hash.into();
        frame["delta"] = if rev == 0 { json!([state]) } else { json!([]) };
        change(&mut frame);
        compressed(&frame)
    }

    fn compressed(frame: &Value) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(b"T7\x03".to_vec(), Compression::fast());
        serde_json::to_writer(&mut encoder, frame).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn conversion_rejects_extensions_malformed_headers_and_damaged_bytes() {
        for extra in ["extension", "requires"] {
            let bytes = row(0, -1, |f| f[extra] = json!([]));
            // Optional metadata is tolerated for reads, never erased by a rewrite.
            MatchHistory::new().push(0, -1, &bytes).unwrap();
            assert_eq!(native_frame(&bytes), Err(Error::Unsupported));
        }
        let mut trailing = row(0, -1, |_| {});
        trailing.push(0);
        for bytes in [
            trailing,
            row(0, -1, |f| f["requires"] = json!(["newer"])),
            row(0, -1, |f| f["reversible"] = false.into()),
            row(1, 0, |f| f["base"] = (-1).into()),
            row(1, 0, |f| f["offer"] = "bad".into()),
            row(1, 0, |f| f["hash"] = "A".repeat(42).into()),
            row(1, 0, |f| f["delta"] = json!({"events":[-2,0]})),
            row(1, 0, |f| f["delta"] = json!({"events":[0,-1]})),
            row(1, 0, |f| f["playback"]["actor"] = "spectator".into()),
            Vec::new(),
        ] {
            assert!(native_frame(&bytes).is_err());
        }
    }

    #[test]
    fn conversion_keeps_signed_headers_and_nested_data_across_splices() {
        let mut rows = vec![(0, -1, row(0, -1, |_| {}))];
        let mut step = |rev: i32, parent: i32, board: Value, delta: Value| {
            let mut frame = json!({
                "formatVersion":3,"rev":rev,"base":parent,"build":"old",
                "playback":{"kind":"keep","actor":"corp"},
                "caption":{"key":"Keep","args":{"0":"λ🍎"}},
                "offer":"_____________________w","reversible":false,
                "state":{"facts":{"audience":3,"board":board}},
            });
            frame.sort_all_objects();
            let hash = digest(&serde_json::to_vec(&frame).unwrap());
            let fields = frame.as_object_mut().unwrap();
            fields.remove("state");
            fields.remove("rev");
            frame["hash"] = hash.into();
            frame["delta"] = json!({"facts":{"board":delta}});
            let bytes = compressed(&frame);
            let converted = native_frame(&bytes).unwrap();
            let mut reader = reader::Reader::new();
            assert_eq!(
                reader.inflate(&converted).unwrap().to_json(),
                reader.inflate(&bytes).unwrap().to_json()
            );
            rows.push((rev, parent, converted));
        };
        step(
            1,
            0,
            json!({"x":{"$v":[1,"secret",2,-3]},"futureKey":[null,false,0.125]}),
            json!({"x":[],"futureKey":[[null,false,0.125]]}),
        );
        step(
            3,
            1,
            json!({"futureKey":[false,0.125,true,{"custom":"abc"}]}),
            json!({"x":null,"futureKey":[-1,1,true,{"custom":"abc"}]}),
        );
        verify_forest(&rows).unwrap();
    }

    #[test]
    fn retained_forks_bind_each_revision_to_its_actual_parent() {
        let mut rows = vec![
            (0, -1, row(0, -1, |_| {})),
            (1, 0, row(1, 0, |_| {})),
            (2, 1, Vec::new()),
            (4, 1, row(4, 1, |_| {})),
            (5, 0, row(5, 0, |_| {})),
            (6, 1, row(6, 1, |_| {})),
            (8, 4, row(8, 4, |_| {})),
        ];
        verify_forest(&rows).unwrap();
        for (_, _, bytes) in &mut rows {
            if !bytes.is_empty() {
                *bytes = native_frame(bytes).unwrap();
            }
        }
        verify_forest(&rows).unwrap();
        verify_forest(&[]).unwrap();
        verify_forest(&rows[2..3]).unwrap();
        for invalid in [
            (4, 1, Vec::new()), // revision 8 requires this base
            (4, 2, row(4, 2, |_| {})),
            (4, 0, rows[3].2.clone()),
            (4, 1, row(3, 1, |_| {})),
            (2, 1, row(2, 1, |_| {})),
        ] {
            let mut broken = rows.clone();
            broken[3] = invalid;
            assert_eq!(verify_forest(&broken), Err(Error::Invalid));
        }
        rows.swap(4, 5);
        assert_eq!(verify_forest(&rows), Err(Error::Invalid));
        rows.swap(4, 5);
        // A valid head cannot conceal changed digest metadata on a sibling.
        let corrupt = row(5, 0, |f| f["reversible"] = false.into());
        rows[4].2 = native_frame(&corrupt).unwrap();
        assert_eq!(verify_forest(&rows), Err(Error::Invalid));
    }

    #[test]
    fn history_retains_the_last_verified_head_on_a_corrupt_or_unrelated_step() {
        let mut history = MatchHistory::new();
        assert!(matches!(history.head(), Err(Error::MissingRevision)));
        history.push(0, -1, &row(0, -1, |_| {})).unwrap();
        let corrupt = row(4, 0, |f| f["reversible"] = false.into());
        assert_eq!(history.push(4, 0, &corrupt), Err(Error::Invalid));
        assert_eq!(history.head().unwrap().revision(), 0);
        history.push(4, 0, &row(4, 0, |_| {})).unwrap();
        assert_eq!(history.push(5, 0, &row(5, 0, |_| {})), Err(Error::Invalid));
        assert!(matches!(history.position(1), Err(Error::MissingRevision)));
        assert_eq!(history.position(0).unwrap().parent(), -1);
        assert_eq!(history.head().unwrap().parent(), 0);
        assert!(history.head().unwrap().engine().is_none());
        assert_eq!(
            history.head().unwrap().project(Viewer::Spectator),
            Err(Error::MissingPerspective)
        );
        assert_eq!(
            history.head().unwrap().trusted_omni(),
            Err(Error::MissingPerspective)
        );
        assert_eq!(
            history
                .positions()
                .map(Position::revision)
                .collect::<Vec<_>>(),
            [0, 4]
        );
    }

    #[test]
    fn recovery_checks_headers_parents_timestamps_and_destination_digest() {
        let opening = row(0, -1, |_| {});
        let bad = [
            row(1, 0, |f| f["offer"] = "bad".into()),
            row(1, 0, |f| f["reversible"] = false.into()),
            row(1, 0, |f| f["base"] = 1.into()),
            row(1, 0, |f| f["requires"] = json!(["future"])),
            row(1, 0, |f| f["playback"]["kind"] = "preference".into()),
            row(1, 0, |f| {
                f["delta"] = json!({"recordedAt":[8_640_000_000_000_001i64]})
            }),
            row(1, 0, |f| f["delta"] = json!({"engine":[{}]})),
            row(1, 0, |f| f["delta"] = json!({"facts":[{}]})),
            row(1, 0, |f| f["delta"] = json!({"playbackOnly":[false]})),
            vec![0; 3],
        ];
        let mut history = MatchHistory::new();
        history.push(0, -1, &opening).unwrap();
        for bytes in bad {
            assert_eq!(history.push(1, 0, &bytes), Err(Error::Invalid));
            assert_eq!(history.head().unwrap().revision(), 0);
        }
        history.push(1, 0, &row(1, 0, |_| {})).unwrap();
    }
}
