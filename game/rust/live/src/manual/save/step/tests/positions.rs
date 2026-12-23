use super::*;
use crate::manual::Action;
use ciborium::Value;

fn field<'a>(node: &'a mut Value, key: &str) -> &'a mut Value {
    &mut node
        .as_map_mut()
        .unwrap()
        .iter_mut()
        .find(|(k, _)| k.as_text() == Some(key))
        .unwrap()
        .1
}

fn add(node: &mut Value, key: &str, value: Value) {
    node.as_map_mut().unwrap().push((key.into(), value));
}

fn same(left: &ManualMatch, right: &ManualMatch) {
    assert_eq!(left.revision(), right.revision());
    for seat in [Side::Corp, Side::Runner] {
        assert_eq!(board(left, seat), board(right, seat));
        assert_eq!(left.menu(seat), right.menu(seat));
    }
}

fn apply(game: &mut ManualMatch, action: Action) {
    game.begin_recording();
    let side = game.trusted_game().side;
    let menu = game.menu(side);
    let index = menu
        .iter()
        .position(|a| *a == action)
        .unwrap_or_else(|| panic!("{action:?} in {menu:?}"));
    game.apply(side, game.revision(), index).unwrap();
}

fn key(saved: &Value) -> Frame {
    let (bytes, _) = at(0).seal(cbor(saved).unwrap(), None, MAX_DELTAS).unwrap();
    at(0).open_step(&bytes, None).unwrap()
}

#[test]
fn private_future_fields_remain_authenticated_in_ancestors_only() {
    let game = starter("test");
    let mut stored = Value::serialized(&snapshot(&game, &())).unwrap();
    let position = field(&mut stored, "game");
    let secret = Value::serialized(&serde_json::json!({"hidden":"corp only"})).unwrap();
    add(position, "future", secret.clone());
    add(field(position, "corp"), "future", secret.clone());
    add(
        field(field(position, "corp"), "identity"),
        "future",
        secret.clone(),
    );
    add(
        &mut field(position, "servers").as_array_mut().unwrap()[0],
        "future",
        secret,
    );
    let base = key(&stored);
    let (mut live, ()) = at(0).resume_step(&base).unwrap();
    same(&live, &game);
    for seat in [Side::Corp, Side::Runner] {
        assert!(!board(&live, seat).to_string().contains("corp only"));
    }
    apply(&mut live, Action::Keep);
    let (bytes, _) = at(2).save_step(&live, &(), Some(&base)).unwrap();
    let child = at(2).open_step(&bytes, Some(&base)).unwrap();
    assert!(!child.0.raw.windows(9).any(|b| b == b"corp only"));
    let (resumed, ()) = at(2).resume_step(&child).unwrap();
    same(&live, &resumed);
    assert_eq!(base.0.raw, cbor(&stored).unwrap());
    let (rewound, ()) = at(0).resume_step(&base).unwrap();
    same(&rewound, &game);

    // Erasing an extension changes the parent signature even if its current
    // seat views were identical to the original deal.
    let (_, older) = at(0).save_step(&game, &(), None).unwrap();
    assert!(at(2).open_step(&bytes, Some(&older)).is_err());
}

#[test]
fn a_prior_timing_marker_never_changes_forward_play_or_the_rewind_parent() {
    let mut game = starter("test");
    for _ in 0..2 {
        apply(&mut game, Action::Keep);
    }
    while !game.menu(Side::Corp).contains(&Action::Credit) {
        assert!(game.revision() < 8);
        apply(&mut game, Action::Continue);
    }
    let mut old = Value::serialized(&snapshot(&game, &())).unwrap();
    add(field(&mut old, "game"), "timingVersion", 0u8.into());
    let base = key(&old);
    let (mut live, ()) = at(0).resume_step(&base).unwrap();
    same(&live, &game);
    apply(&mut game, Action::Credit);
    apply(&mut live, Action::Credit);
    same(&game, &live);
    let (bytes, _) = at(1).save_step(&live, &(), Some(&base)).unwrap();
    let child = at(1).open_step(&bytes, Some(&base)).unwrap();
    assert_eq!(child.0.raw, cbor(&snapshot(&game, &())).unwrap());
    let (resumed, ()) = at(1).resume_step(&child).unwrap();
    let (mut rewound, ()) = at(0).resume_step(&base).unwrap();
    assert_eq!(base.0.raw, cbor(&old).unwrap());
    apply(&mut rewound, Action::Credit);
    same(&rewound, &resumed);
}

#[test]
fn an_offered_start_window_cannot_resume_with_two_recorded_passes() {
    let mut game = starter("test");
    game.set_priority([true; 2], false, false);
    game.set_start_smart([false; 2]);
    for _ in 0..2 {
        apply(&mut game, Action::Keep);
    }
    assert_eq!(game.trusted_game().window(), Some("start-window"));
    let mut stored = Value::serialized(&snapshot(&game, &())).unwrap();
    *field(field(&mut stored, "game"), "passed") = 2u8.into();
    assert!(at(0).resume_step::<()>(&key(&stored)).is_err());
}

#[test]
fn multilingual_deltas_authenticate_the_exact_encoded_length_and_content() {
    let game = starter("test");
    let mut parent: Option<Frame> = None;
    let mut shared = serde_json::json!({"language":"雪😀\t\"\\\u{0001}","hand":[{"id":{"$v":[5,"project_atlas"]}}]});
    for step in 0..4 {
        let (mask, card) = match step {
            1 => (7, "project_atlas"),
            2 => (5, "hedge_fund"),
            _ => (5, "project_atlas"),
        };
        shared["hand"][0]["id"]["$v"] = serde_json::json!([mask, card]);
        let mut value = serde_json::json!({"rev":step,"state":shared});
        match step {
            1 => (),
            2 => value["caption"] = "é".repeat(150_000).into(),
            _ => value["keys"] = serde_json::json!({"__proto__":1,"10":2,"2":3,"01":4,"":5}),
        }
        let raw = cbor(&snapshot(&game, &value)).unwrap();
        let (mut bytes, _) = at(step).save_step(&game, &value, parent.as_ref()).unwrap();
        assert_eq!(
            u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize,
            raw.len()
        );
        let current = at(step).open_step(&bytes, parent.as_ref()).unwrap();
        assert_eq!(current.0.raw, raw);
        let (_, recorded) = at(step).read_step::<serde_json::Value>(&current).unwrap();
        assert_eq!(recorded, value);
        bytes[7] ^= 1;
        assert!(at(step).open_step(&bytes, parent.as_ref()).is_err());
        parent = Some(current);
    }
}

#[test]
fn an_invalid_funding_source_cannot_be_sealed_or_restored_for_spending() {
    let mut game=ManualMatch::from_puzzle(&serde_json::json!({
        "id":"funding", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":["mantle"]},
        "rig":[{"id":"mantle","counters":{"credit":1}},{"id":"mantle","counters":{"credit":1}},"self_modifying_code"]
    })).unwrap();
    game.set_manual_funding([true; 2]);
    let code = game.trusted_game().rig[2].uid;
    let action = Action::Ability {
        uid: code,
        index: 0,
    };
    for _ in 0..8 {
        if game.menu(Side::Runner).contains(&action) {
            break;
        }
        apply(&mut game, Action::Continue);
    }
    apply(&mut game, action);
    apply(&mut game, Action::Funding(0));
    let binding = Binding {
        seed: "puzzle/funding",
        formats: ["puzzle"; 2],
        ..at(0)
    };
    let (bytes, _) = binding.save_step(&game, &(), None).unwrap();
    let valid = binding.open_step(&bytes, None).unwrap();
    let (_, _): (ManualMatch, ()) = binding.resume_step(&valid).unwrap();
    game.game.funding.as_mut().unwrap().sources.remove(1);
    assert!(binding.save_step(&game, &(), None).is_err());
    let (bytes, _) = binding
        .seal(cbor(&snapshot(&game, &())).unwrap(), None, MAX_DELTAS)
        .unwrap();
    let invalid = binding.open_step(&bytes, None).unwrap();
    assert!(binding.resume_step::<()>(&invalid).is_err());
    assert_eq!(game.trusted_game().runner.credits, 3);
}
