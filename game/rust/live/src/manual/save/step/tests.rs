use super::*;
use crate::manual::{Side, board, tests::starter};

fn at(step: u32) -> Binding<'static> {
    Binding {
        key: &[13; 32],
        id: "match",
        seed: "test",
        formats: ["starter"; 2],
        step,
    }
}

fn resign(binding: &Binding, bytes: &mut [u8], parent: Option<&Frame>) {
    let mac = binding.signature(&bytes[4..8], &bytes[HEADER..], parent);
    bytes[8..HEADER].copy_from_slice(&mac);
}

#[test]
fn replay_and_resume_follow_the_selected_fork_after_a_mulligan() {
    let mut game = starter("test");
    let seats = |m: &ManualMatch| [Side::Corp, Side::Runner].map(|seat| board(m, seat));
    let (opening, _) = at(0).save_step(&game, &"opening", None).unwrap();
    let base = at(0).open_step(&opening, None).unwrap();
    assert_eq!(base.parent(), None);
    let mut abandoned = game.clone();
    abandoned.apply(Side::Corp, 0, 0).unwrap();
    let (_, other) = at(3).save_step(&abandoned, &"keep", Some(&base)).unwrap();
    game.apply(Side::Corp, 0, 1).unwrap();
    let views = seats(&game);
    let (bytes, _) = at(9).save_step(&game, &"mulligan", Some(&base)).unwrap();
    assert!(Frame::is_delta(&bytes));
    assert!(at(9).open_step(&bytes, Some(&other)).is_err());
    let frame = at(9).open_step(&bytes, Some(&base)).unwrap();
    assert_eq!(frame.parent(), Some(0));
    assert_eq!(frame.0.raw, cbor(&snapshot(&game, &"mulligan")).unwrap());
    let (replay, recorded): (_, String) = at(9).read_step(&frame).unwrap();
    assert_eq!(recorded, "mulligan");
    assert!(replay.menu(Side::Runner).is_empty());
    let mut historical = game.clone();
    historical.menu.clear();
    assert_eq!(seats(&replay), seats(&historical));
    let (mut live, _): (_, String) = at(9).resume_step(&frame).unwrap();
    assert_eq!(seats(&live), views);
    live.apply(Side::Runner, 1, 1).unwrap();
    game.apply(Side::Runner, 1, 1).unwrap();
    assert_eq!(seats(&live), seats(&game));
}

#[test]
fn keyframes_follow_actual_ancestry_across_sparse_branch_ids() {
    let game = starter("test");
    let (_, mut parent) = at(0).save_step(&game, &0, None).unwrap();
    let opening = parent.clone();
    for depth in 1..=MAX_DELTAS {
        let id = at(depth * (MAX_DELTAS + 1));
        let (bytes, _) = id.save_step(&game, &depth, Some(&parent)).unwrap();
        assert!(Frame::is_delta(&bytes));
        assert_eq!(bytes[PREFIX], RAW);
        parent = id.open_step(&bytes, Some(&parent)).unwrap();
        assert_eq!(parent.0.depth, depth);
    }
    let next = at(parent.step() + 1);
    let (mut bytes, written) = next.save_step(&game, &(), Some(&parent)).unwrap();
    assert!(bytes.starts_with(KEY));
    assert_eq!(written.parent(), Some(parent.step()));
    let independent = next.open_step(&bytes, None).unwrap();
    assert_eq!(independent.parent(), Some(parent.step()));
    next.resume_step::<()>(&independent).unwrap();
    bytes[HEADER..PREFIX].copy_from_slice(&next.step.to_be_bytes());
    assert_eq!(next.open_step(&bytes, None).err(), Some(Failure::Corrupt));
    resign(&next, &mut bytes, None);
    assert_eq!(next.open_step(&bytes, None).err(), Some(Failure::Corrupt));
    // A fork from the opening has not exhausted the budget.
    let (fork, _) = next.save_step(&game, &0, Some(&opening)).unwrap();
    assert!(Frame::is_delta(&fork));
    assert_eq!(
        next.open_step(&fork, Some(&parent)).err(),
        Some(Failure::Limit)
    );
}

#[test]
fn parent_mac_scope_and_explicit_parent_id_all_bind() {
    let game = starter("test");
    let (_, base) = at(5).save_step(&game, &"opening", None).unwrap();
    let (_, different) = at(5).save_step(&game, &"changed", None).unwrap();
    let (mut delta, frame) = at(6).save_step(&game, &"child", Some(&base)).unwrap();
    assert!(at(6).open_step(&delta, None).is_err());
    assert!(at(6).open_step(&delta, Some(&different)).is_err());
    assert!(at(5).save_step(&game, &(), Some(&base)).is_err());
    for wrong in [
        at(7),
        Binding {
            id: "other",
            ..at(6)
        },
        Binding {
            seed: "other",
            ..at(6)
        },
        Binding {
            formats: ["open"; 2],
            ..at(6)
        },
        Binding {
            key: &[0; 32],
            ..at(6)
        },
    ] {
        assert!(wrong.open_step(&delta, Some(&base)).is_err());
        assert!(wrong.resume_step::<String>(&frame).is_err());
    }
    // A valid MAC cannot cause a link to a different SQL parent to resolve.
    delta[HEADER + 3] ^= 1;
    resign(&at(6), &mut delta, Some(&base));
    assert!(at(6).open_step(&delta, Some(&base)).is_err());
}

#[test]
fn authenticate_before_expanding_and_require_complete_bounded_streams() {
    let game = starter("test");
    let (mut key, parent) = at(0).save_step(&game, &(), None).unwrap();
    key.push(0);
    resign(&at(0), &mut key, None);
    assert_eq!(at(0).open_step(&key, None).err(), Some(Failure::Corrupt));
    let (mut bytes, _) = at(1)
        .save_step(&game, &"a".repeat(1500), Some(&parent))
        .unwrap();
    assert_eq!(bytes[PREFIX], DEFLATE);
    assert!(at(1).open_step(&bytes, Some(&parent)).is_ok());
    bytes[PREFIX + 1..PREFIX + 5].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(
        at(1).open_step(&bytes, Some(&parent)).err(),
        Some(Failure::Corrupt)
    );
    resign(&at(1), &mut bytes, Some(&parent));
    assert_eq!(
        at(1).open_step(&bytes, Some(&parent)).err(),
        Some(Failure::Limit)
    );
    assert_eq!(
        at(1).save_step(&game, &"z".repeat(MAX), None).err(),
        Some(Failure::Limit)
    );
}

#[test]
fn optional_fields_survive_patching_and_required_semantics_fail_closed() {
    let game = starter("test");
    let mut saved = snapshot(&game, &());
    let mut future = ciborium::Value::serialized(&saved).unwrap();
    let extra = ("future".into(), ciborium::Value::Bytes(vec![0xff; 256]));
    future.as_map_mut().unwrap().push(extra);
    let (key, _) = at(3).seal(cbor(&future).unwrap(), None).unwrap();
    let base = at(3).open_step(&key, None).unwrap();
    future
        .as_map_mut()
        .unwrap()
        .push(("extra".into(), true.into()));
    let raw = cbor(&future).unwrap();
    let (delta, _) = at(4).seal(raw.clone(), Some(&base)).unwrap();
    assert!(Frame::is_delta(&delta));
    let child = at(4).open_step(&delta, Some(&base)).unwrap();
    assert_eq!(child.0.raw, raw);
    let (resumed, ()) = at(4).resume_step(&child).unwrap();
    assert_eq!(resumed.menu(Side::Corp), game.menu(Side::Corp));

    saved.requires |= 1 << 63;
    let (bytes, _) = at(5).seal(cbor(&saved).unwrap(), Some(&child)).unwrap();
    let newer = at(5).open_step(&bytes, Some(&child)).unwrap();
    assert_eq!(
        at(5).resume_step::<()>(&newer).err(),
        Some(Failure::Unsupported)
    );
    assert_eq!(
        at(5).read_step::<()>(&newer).err(),
        Some(Failure::Unsupported)
    );
}
