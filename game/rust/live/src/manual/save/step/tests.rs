use super::*;
use crate::manual::{Side, board, tests::starter};
mod positions;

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
    let mac = binding.signature(
        &bytes[4..8],
        &bytes[HEADER..],
        parent.map(|f| &f.0.signature),
    );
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
    let (mut replay, recorded): (_, String) = at(9).read_step(&frame).unwrap();
    assert_eq!(recorded, "mulligan");
    assert!(replay.menu(Side::Runner).is_empty());
    let mut historical = game.clone();
    historical.menu.clear();
    assert_eq!(seats(&replay), seats(&historical));
    // Changing timing while viewing a past position cannot make it live.
    replay.set_start_smart([true; 2]);
    replay.set_priority([true; 2], true, true);
    assert!(replay.menu(Side::Runner).is_empty());
    assert!(replay.apply(Side::Runner, 1, 0).is_err());
    assert!(replay.concede(Side::Runner).is_err());
    assert_eq!(replay.revision(), 1);
    // The exact same frame can be the verified head of a game that can
    // only be closed. Even the designated seat cannot play it forward.
    let (mut head, _): (_, String) = at(9)
        .load_step(&frame, Mode::ConcedeOnly(Side::Runner))
        .unwrap();
    head.set_priority([true; 2], true, true);
    assert!(head.menu(Side::Runner).is_empty());
    assert!(head.apply(Side::Runner, 1, 0).is_err());
    assert!(head.concede(Side::Corp).is_err());
    assert_eq!(head.revision(), 1);
    head.concede(Side::Runner).unwrap();
    assert_eq!(
        head.trusted_game().result(),
        Some(trace7_rules::GameResult::Won(Side::Corp))
    );
    assert!(head.concede(Side::Runner).is_err());
    assert_eq!(head.revision(), 2);
    let (mut live, _): (_, String) = at(9).resume_step(&frame).unwrap();
    assert_eq!(seats(&live), views);
    live.apply(Side::Runner, 1, 1).unwrap();
    game.apply(Side::Runner, 1, 1).unwrap();
    assert_eq!(seats(&live), seats(&game));
}

#[test]
fn repeating_the_same_move_after_rewind_creates_a_distinct_event_graph() {
    use trace7_rules::Activity;

    let game = starter("test");
    let (_, base) = at(0).save_step(&game, &(), None).unwrap();
    let play = |revision| {
        let (mut game, ()): (_, ()) = at(0).resume_step(&base).unwrap();
        game.begin_revision(revision);
        game.apply(Side::Corp, 0, 1).unwrap();
        let activity = game.trusted_game().activity();
        let (_, frame) = at(revision)
            .save_step(&game, activity, Some(&base))
            .unwrap();
        let (loaded, journal): (_, Activity) = at(revision).read_step(&frame).unwrap();
        assert_eq!(*activity, journal);
        assert!(!journal.events.is_empty());
        journal
            .events
            .iter()
            .map(|e| {
                let id = loaded.trusted_game().journal_event(e.id);
                assert_eq!(game.trusted_game().journal_event(e.id), id);
                assert_ne!(
                    id,
                    loaded.trusted_game().journal_action(e.origin.invocation)
                );
                id
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    let abandoned = play(1);
    assert_eq!(play(1), abandoned);
    assert!(abandoned.is_disjoint(&play(7)));
}

#[test]
fn opening_only_and_periodic_frames_follow_the_same_forks() {
    const PERIOD: u32 = 16;
    let game = starter("test");
    let (_, mut parent) = at(0).save_step(&game, &0, None).unwrap();
    let opening = parent.clone();
    for depth in 1..=PERIOD {
        let id = at(depth * (PERIOD + 1));
        let (bytes, _) = id.save_step(&game, &depth, Some(&parent)).unwrap();
        let (periodic, _) = id
            .save_periodic_step(&game, &depth, Some(&parent), PERIOD)
            .unwrap();
        assert_eq!(periodic, bytes);
        assert!(Frame::is_delta(&bytes));
        assert_eq!(bytes[PREFIX], RAW);
        parent = id.open_step(&bytes, Some(&parent)).unwrap();
        assert_eq!(parent.0.depth, depth);
    }
    let next = at(parent.step() + 1);
    let (patch, _) = next.save_step(&game, &(), Some(&parent)).unwrap();
    assert!(Frame::is_delta(&patch));
    let patched = next.open_step(&patch, Some(&parent)).unwrap();
    let (mut bytes, written) = next
        .save_periodic_step(&game, &(), Some(&parent), PERIOD)
        .unwrap();
    assert!(bytes.starts_with(KEY));
    assert_eq!(written.parent(), Some(parent.step()));
    let independent = next.open_step(&bytes, None).unwrap();
    assert_eq!(independent.parent(), Some(parent.step()));
    assert_eq!(independent.0.raw, patched.0.raw);
    let (full, ()) = next.resume_step(&independent).unwrap();
    let (delta, ()) = next.resume_step(&patched).unwrap();
    assert_eq!(full.menu(Side::Corp), delta.menu(Side::Corp));
    // Each chain authenticates its own bytes even for identical positions.
    let child = at(next.step + 2);
    let (link, _) = child.save_step(&game, &(), Some(&independent)).unwrap();
    assert!(child.open_step(&link, Some(&independent)).is_ok());
    assert!(child.open_step(&link, Some(&patched)).is_err());
    bytes[HEADER..PREFIX].copy_from_slice(&next.step.to_be_bytes());
    assert_eq!(next.open_step(&bytes, None).err(), Some(Failure::Corrupt));
    resign(&next, &mut bytes, None);
    assert_eq!(next.open_step(&bytes, None).err(), Some(Failure::Corrupt));
    // A fork from the opening has not exhausted the budget.
    let (fork, _) = next
        .save_periodic_step(&game, &0, Some(&opening), PERIOD)
        .unwrap();
    assert!(Frame::is_delta(&fork));
    assert!(next.open_step(&fork, Some(&opening)).is_ok());
    assert_eq!(
        next.open_step(&fork, Some(&parent)).err(),
        Some(Failure::Corrupt)
    );
}

#[test]
fn long_local_chains_reset_only_at_the_recovery_limit() {
    // Intermediate records need only valid authenticated bytes. Keep the
    // fixture small while exercising every link of the real recovery bound.
    let raw = cbor(&"a tiny authenticated position").unwrap();
    let (_, opening) = at(0).seal(raw.clone(), None, MAX_DELTAS).unwrap();
    let mut parent = opening.clone();
    for depth in 1..=MAX_DELTAS {
        let id = at(depth);
        let (bytes, _) = id.seal(raw.clone(), Some(&parent), MAX_DELTAS).unwrap();
        assert!(Frame::is_delta(&bytes));
        parent = id.open_step(&bytes, Some(&parent)).unwrap();
    }
    let next = at(MAX_DELTAS + 1);
    let game = starter("test");
    let (full, _) = next.save_step(&game, &(), Some(&parent)).unwrap();
    assert!(!Frame::is_delta(&full));
    let reopened = next.open_step(&full, None).unwrap();
    assert_eq!(reopened.parent(), Some(parent.step()));
    assert_eq!(reopened.0.depth, 0);
    next.resume_step::<()>(&reopened).unwrap();
    let (fork, _) = next.save_step(&game, &(), Some(&opening)).unwrap();
    assert!(Frame::is_delta(&fork));
    assert_eq!(
        next.open_step(&fork, Some(&parent)).err(),
        Some(Failure::Limit)
    );
    assert_eq!(
        next.save_periodic_step(&game, &(), Some(&parent), MAX_DELTAS + 1)
            .err(),
        Some(Failure::Limit)
    );
}

#[test]
fn cached_frames_authenticate_every_part_of_the_stored_row() {
    let game = starter("test");
    let (full, opening) = at(0).save_step(&game, &(), None).unwrap();
    let (delta, child) = at(2).save_step(&game, &(), Some(&opening)).unwrap();
    for (step, bytes, saved, base) in [
        (0, &full, &opening, None),
        (2, &delta, &child, Some(&opening)),
    ] {
        let binding = at(step);
        let opened = binding.open_step(bytes, base).unwrap();
        for frame in [saved, &opened] {
            assert!(frame.matches_wire(&binding, bytes));
            assert!(!frame.matches_wire(&at(step + 1), bytes));
            assert!(!frame.matches_wire(
                &Binding {
                    id: "other",
                    ..at(step)
                },
                bytes
            ));
            assert!(!frame.matches_wire(&binding, &bytes[..HEADER - 1]));
            for i in [3, 7, 8, HEADER, bytes.len() - 1] {
                let mut modified = bytes.to_vec();
                modified[i] ^= 1;
                assert!(!frame.matches_wire(&binding, &modified));
            }
        }
    }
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
    let (key, _) = at(3)
        .seal(cbor(&future).unwrap(), None, MAX_DELTAS)
        .unwrap();
    let base = at(3).open_step(&key, None).unwrap();
    future
        .as_map_mut()
        .unwrap()
        .push(("extra".into(), true.into()));
    let raw = cbor(&future).unwrap();
    let (delta, _) = at(4).seal(raw.clone(), Some(&base), MAX_DELTAS).unwrap();
    assert!(Frame::is_delta(&delta));
    let child = at(4).open_step(&delta, Some(&base)).unwrap();
    assert_eq!(child.0.raw, raw);
    let (resumed, ()) = at(4).resume_step(&child).unwrap();
    assert_eq!(resumed.menu(Side::Corp), game.menu(Side::Corp));

    saved.requires |= 1 << 63;
    let (bytes, _) = at(5)
        .seal(cbor(&saved).unwrap(), Some(&child), MAX_DELTAS)
        .unwrap();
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

#[test]
fn a_held_window_survives_policy_changes_and_both_children_of_a_fork() {
    use crate::manual::Action;
    let mut game = starter("test");
    game.set_priority([true; 2], false, false);
    for side in [Side::Corp, Side::Runner] {
        let keep = game
            .menu(side)
            .iter()
            .position(|a| *a == Action::Keep)
            .unwrap();
        game.apply(side, game.revision(), keep).unwrap();
    }
    assert_eq!(game.trusted_game().window(), Some("start-window"));
    let side = game.trusted_game().side;
    let pass = game
        .menu(side)
        .iter()
        .position(|a| *a == Action::Continue)
        .unwrap();
    game.apply(side, game.revision(), pass).unwrap();
    let next = side.other();
    let offered = game.menu(next).to_vec();
    let random_index = game.trusted_game().random_index;
    let (_, parent) = at(0).save_step(&game, &(), None).unwrap();
    let branch = |step, manual| {
        let (mut fork, ()) = at(0).resume_step(&parent).unwrap();
        fork.set_priority(manual, false, false);
        fork.set_manual_funding(manual);
        let (bytes, _) = at(step).save_step(&fork, &(), Some(&parent)).unwrap();
        let frame = at(step).open_step(&bytes, Some(&parent)).unwrap();
        let (mut restored, ()) = at(step).resume_step(&frame).unwrap();
        assert_eq!(restored.menu(next), offered);
        assert_eq!(restored.trusted_game().random_index, random_index);
        assert_eq!(restored.trusted_game().manual_windows, manual);
        assert_eq!(restored.trusted_game().manual_funding, manual);
        assert!(restored.menu(side).is_empty());
        restored.begin_recording();
        let second = offered.iter().position(|a| *a == Action::Continue).unwrap();
        restored.apply(next, restored.revision(), second).unwrap();
        let g = restored.trusted_game();
        assert_eq!(g.corp.hand.len(), 6);
        (g.activity().clone(), g.random_index, g.legal_actions())
    };
    assert_eq!(branch(1, [false, true]), branch(3, [true, false]));
}

// playback:300
#[test]
fn changing_even_unrecognized_move_metadata_invalidates_both_resume_and_replay() {
    use serde_json::json;
    let mut game = starter("test");
    let (_, parent) = at(0).save_step(&game, &(), None).unwrap();
    game.apply(Side::Corp, 0, 0).unwrap();
    let decision = json!({"kind":"keep","actor":"corp"});
    let (recorded, verified) = at(1).save_step(&game, &decision, Some(&parent)).unwrap();
    let binding = at(1);
    let patches = [
        ("kind", json!("mulligan")),
        ("actor", json!("runner")),
        ("build", json!("different")),
        ("offer", json!("a".repeat(22))),
        ("reversible", json!(true)),
        ("caption", json!({"key":"Mulligan"})),
    ];
    for (field, value) in patches {
        let mut replacement = decision.clone();
        replacement[field] = value;
        // Recompute a well-formed patch against the correct parent but
        // retain the original MAC, as a writer without the key would.
        let (mut changed, _) = binding
            .save_step(&game, &replacement, Some(&parent))
            .unwrap();
        changed[8..HEADER].copy_from_slice(&recorded[8..HEADER]);
        assert!(!verified.matches_wire(&binding, &changed), "{field}");
        assert_eq!(
            binding.open_step(&changed, Some(&parent)).err(),
            Some(Failure::Corrupt),
            "{field}"
        );
    }
    assert!(at(2).open_step(&recorded, Some(&parent)).is_err());
    assert!(at(2).read_step::<serde_json::Value>(&verified).is_err());
    assert!(at(2).resume_step::<serde_json::Value>(&verified).is_err());
}
