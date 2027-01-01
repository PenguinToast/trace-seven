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
fn a_reader_that_loses_a_paid_continuation_cannot_advance_the_saved_position() {
    for capability in ["paid_moves", "interface_payments"] {
        let mut game = starter("test");
        game.game.runner_state.paid_moves = capability == "paid_moves";
        game.game.runner_state.interface_payments = capability == "interface_payments";
        let mut stored = Value::serialized(&snapshot(&game, &())).unwrap();
        let (cold, ()) = at(0).resume_step(&key(&stored)).unwrap();
        assert_eq!(
            cold.game.runner_state.paid_moves,
            capability == "paid_moves"
        );
        assert_eq!(
            cold.game.runner_state.interface_payments,
            capability == "interface_payments"
        );
        field(field(&mut stored, "game"), "runner_state")
            .as_map_mut()
            .unwrap()
            .retain(|(key, _)| key.as_text() != Some(capability));
        assert!(matches!(
            at(0).resume_step::<()>(&key(&stored)),
            Err(Failure::Unsupported)
        ));
    }
}

#[test]
fn reopening_keeps_pending_reactions_and_whether_the_spend_already_triggered() {
    use serde_json::json;

    // Older checkpoints store just the list. A split stealth price also
    // remembers that its first credit already earned a spending reaction.
    let pending = json!([{
        "binding":{"id":0,"split":false}, "source":1, "event":"Emptied", "target":null
    }]);
    for group in [
        pending.clone(),
        json!({"pending":pending, "outside_spent":true}),
    ] {
        let mut game = starter("test");
        game.game.runner_state.interface_payments = group.is_object();
        let mut stored = Value::serialized(&snapshot(&game, &())).unwrap();
        let tasks = json!([{"task":{"CostObservers":group}}]);
        add(
            field(field(&mut stored, "game"), "queue"),
            "pending",
            Value::serialized(&tasks).unwrap(),
        );
        let (reopened, ()) = at(0).resume_step(&key(&stored)).unwrap();
        let saved = serde_json::to_value(snapshot(&reopened, &())).unwrap();
        assert_eq!(saved["game"]["queue"]["pending"], tasks);
    }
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
    let mut expected = game.clone();
    apply(&mut expected, Action::Credit);
    for edition in [0, 11, trace7_rules::CURRENT_TIMING] {
        let mut old = Value::serialized(&snapshot(&game, &())).unwrap();
        add(field(&mut old, "game"), "timingVersion", edition.into());
        let base = key(&old);
        let (mut live, ()) = at(0).resume_step(&base).unwrap();
        same(&live, &game);
        apply(&mut live, Action::Credit);
        same(&expected, &live);
        let (bytes, _) = at(1).save_step(&live, &(), Some(&base)).unwrap();
        let child = at(1).open_step(&bytes, Some(&base)).unwrap();
        assert_eq!(child.0.raw, cbor(&snapshot(&expected, &())).unwrap());
        let (resumed, ()) = at(1).resume_step(&child).unwrap();
        let (mut rewound, ()) = at(0).resume_step(&base).unwrap();
        assert_eq!(base.0.raw, cbor(&old).unwrap());
        apply(&mut rewound, Action::Credit);
        same(&rewound, &resumed);
    }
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

fn reconnect(game: &ManualMatch) -> ManualMatch {
    let (_, frame) = at(0).save_step(game, &(), None).unwrap();
    let (cold, ()) = at(0).resume_step(&frame).unwrap();
    same(game, &cold);
    cold
}

#[test]
fn the_last_click_preview_tracks_both_timing_controls_across_reconnect() {
    use crate::manual::Phase;
    use Side::{Corp, Runner};
    let mut g = starter("test").point.into_game();
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    g.runner.clicks = 1;
    let mut source = g.runner.deck.pop().unwrap();
    source.id = trace7_rules::id("cacophony").unwrap();
    source.faceup = true;
    source.power = 2;
    g.rig.push(source);
    let mut game = ManualMatch::interactive(g);
    for action in [Action::Credit, Action::Continue, Action::Continue] {
        apply(&mut game, action);
    }
    assert!(game.menu(Runner).contains(&Action::Answer(true)));
    let revision = game.revision();
    for direct in [false, true] {
        for smart in [false, true] {
            if direct {
                game.set_start_smart([true, smart]);
            } else {
                game.set_priority([false, !smart], false, false);
            }
            assert_eq!(game.revision(), revision);
            assert_eq!(game.trusted_game().legal_actions(), [Action::EndTurn]);
            assert!(game.menu(Corp).is_empty());
            for answer in [true, false] {
                assert_eq!(game.menu(Runner).contains(&Action::Answer(answer)), smart);
            }
            game = reconnect(&game);
        }
    }
    for (spend, remaining) in [(true, 0), (false, 2)] {
        let mut branch = game.clone();
        apply(&mut branch, Action::Answer(spend));
        assert_eq!(branch.trusted_game().rig[0].power, remaining);
    }
}

#[test]
fn forgetting_a_kept_pass_reopens_the_same_draw_offer_before_and_after_reconnect() {
    use Side::{Corp, Runner};
    let mut game = starter("test");
    for _ in 0..2 {
        apply(&mut game, Action::Keep);
    }
    let mut g = game.point.into_game();
    for (site, print, rezzed) in [
        ("remote1", "csr_campaign", true),
        ("remote2", "nico_campaign", false),
    ] {
        let mut root = g.corp.deck.pop().unwrap();
        root.id = trace7_rules::id(print).unwrap();
        root.rezzed = rezzed;
        let mut server = trace7_rules::Server::new(site.into());
        server.root.push(root);
        g.servers.push(server);
    }
    g.keep_turn_pass().unwrap();
    let mut game = reconnect(&ManualMatch::interactive(g));
    let legal = game.trusted_game().legal_actions();
    assert!(!game.menu(Corp).contains(&Action::Answer(true)));
    game.forget_turn_pass(Corp, Corp).unwrap();
    assert!(game.menu(Corp).contains(&Action::Answer(true)));
    assert_eq!(game.trusted_game().legal_actions(), legal);
    let hand = game.trusted_game().corp.hand.len();
    for (accept, draws) in [(true, 2), (false, 1)] {
        let mut branch = reconnect(&game);
        apply(&mut branch, Action::Answer(accept));
        assert_eq!(branch.trusted_game().side, Runner);
        assert_eq!(branch.trusted_game().corp.hand.len(), hand);
        apply(&mut branch, Action::Continue);
        assert_eq!(branch.trusted_game().corp.hand.len(), hand + draws);
    }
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
fn a_paid_mayfly_break_requires_the_reader_to_keep_its_follow_up() {
    use trace7_rules::run::Choice as Ice;
    let mut game = ManualMatch::from_puzzle(&serde_json::json!({
        "id":"guard", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":4},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4},
        "rig":["mayfly"],
        "servers":[{"id":"hq","ice":["zed_1_0"],"root":[{"id":"tyrs_hand","rezzed":true}]}]
    }))
    .unwrap();
    let binding = Binding {
        seed: "puzzle/guard",
        formats: ["puzzle"; 2],
        ..at(0)
    };
    let reopen = |game: &ManualMatch| {
        let saved = snapshot(game, &());
        assert_ne!(saved.requires & (1 << 7), 0);
        let (_, frame) = binding.save_step(game, &(), None).unwrap();
        let (cold, ()) = binding.resume_step(&frame).unwrap();
        same(game, &cold);
        cold
    };
    let run = Action::Run("hq".into());
    for _ in 0..16 {
        if game.menu(Side::Runner).contains(&run) {
            break;
        }
        apply(&mut game, Action::Continue);
    }
    apply(&mut game, run);
    for _ in 0..16 {
        let printed = game
            .menu(Side::Runner)
            .iter()
            .find(|a| matches!(a, Action::Encounter(Ice::Break { .. })))
            .cloned();
        if let Some(printed) = printed {
            apply(&mut game, printed);
            break;
        }
        apply(&mut game, Action::Continue);
    }
    let mut paid = reopen(&game);
    apply(&mut paid, Action::Encounter(Ice::Sub(0)));
    let mut guard = reopen(&paid);
    let mayfly = guard
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "mayfly")
        .unwrap()
        .uid;
    assert_eq!(guard.game.side, Side::Corp);

    // Model a reader that drops the new confirmation terms. The
    // authenticated envelope must no longer agree with its position.
    let mut stored = Value::serialized(&snapshot(&guard, &())).unwrap();
    let queue = field(field(&mut stored, "game"), "queue");
    let confirm = field(queue, "pending")
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .map(|entry| field(entry, "task"))
        .find(|task| {
            task.as_map()
                .is_some_and(|m| m.iter().any(|(k, _)| k.as_text() == Some("ConfirmBreak")))
        })
        .unwrap();
    field(confirm, "ConfirmBreak")
        .as_map_mut()
        .unwrap()
        .retain(|(k, _)| k.as_text() != Some("resolution"));
    let (bytes, _) = binding
        .seal(cbor(&stored).unwrap(), None, MAX_DELTAS)
        .unwrap();
    let stripped = binding.open_step(&bytes, None).unwrap();
    assert!(matches!(
        binding.resume_step::<()>(&stripped),
        Err(Failure::Unsupported)
    ));

    apply(
        &mut guard,
        Action::CorpChoice(trace7_rules::corp_extra::orders::Choice::Amount(0)),
    );
    assert_eq!(snapshot(&guard, &()).requires & (1 << 7), 0);
    assert_eq!(guard.game.runner.credits, 3);
    for _ in 0..16 {
        if guard
            .menu(Side::Runner)
            .contains(&Action::Encounter(Ice::JackOut))
        {
            break;
        }
        apply(&mut guard, Action::Continue);
    }
    apply(&mut guard, Action::Encounter(Ice::JackOut));
    // Manual timing exposes run-end priority before the delayed trash.
    for _ in 0..16 {
        if guard.game.run.is_none() {
            break;
        }
        apply(&mut guard, Action::Continue);
    }
    assert!(guard.game.run.is_none());
    assert!(guard.game.runner.discard.iter().any(|p| p.uid == mayfly));
}

#[test]
fn older_turn_boosts_survive_checkpoint_reopening_without_a_new_requirement() {
    let game = starter("test");
    let mut stored = Value::serialized(&snapshot(&game, &())).unwrap();
    let legacy = Value::serialized(&[(1u32, 2i16)]).unwrap();
    add(
        field(field(&mut stored, "game"), "runner_state"),
        "turn_pump",
        legacy.clone(),
    );
    let (cold, ()) = at(0).resume_step(&key(&stored)).unwrap();
    let mut roundtrip = Value::serialized(&snapshot(&cold, &())).unwrap();
    assert_eq!(
        field(&mut roundtrip, "requires"),
        field(&mut stored, "requires")
    );
    let state = field(field(&mut roundtrip, "game"), "runner_state");
    assert_eq!(*field(state, "turn_pump"), legacy);
}

#[test]
fn a_bank_can_pay_for_its_own_sacrifice_across_two_checkpoints() {
    use trace7_rules::{run::Choice as Ice, runner::Choice as Runner};

    let mut game = ManualMatch::from_puzzle(&serde_json::json!({
        "id":"sacrifice", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":4},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":1},
        "rig":["endless_hunger", {"id":"ghost_runner","counters":{"credit":1}}],
        "servers":[{"id":"hq","ice":["eli_1_0"],"root":[{"id":"midway_station_grid","rezzed":true}]}]
    }))
    .unwrap();
    game.set_manual_funding([true; 2]);
    let source = game.game.rig[0].uid;
    let bank = game.game.rig[1].uid;
    for action in [
        Action::Run("hq".into()),
        Action::Encounter(Ice::Interface(source)),
    ] {
        for _ in 0..16 {
            if game.menu(Side::Runner).contains(&action) {
                break;
            }
            apply(&mut game, Action::Continue);
        }
        apply(&mut game, action);
    }
    apply(&mut game, Action::Runner(Runner::Pick(bank)));
    let binding = Binding {
        seed: "puzzle/sacrifice",
        formats: ["puzzle"; 2],
        ..at(0)
    };
    let reopen = |game: &ManualMatch| {
        let (bytes, _) = binding.save_step(game, &(), None).unwrap();
        let frame = binding.open_step(&bytes, None).unwrap();
        let (cold, ()) = binding.resume_step(&frame).unwrap();
        same(game, &cold);
        cold
    };
    assert!(game.game.runner_state.interface_payments);
    assert!(game.game.runner.discard.is_empty());
    let mut paid = reopen(&game);
    apply(&mut paid, Action::Funding(1));
    assert_eq!(paid.game.runner.credits, 1);
    assert_eq!(paid.game.runner.discard.len(), 1);
    assert_eq!(paid.game.runner.discard[0].credits, 0);
    let mut selected = reopen(&paid);
    apply(&mut selected, Action::Encounter(Ice::Sub(1)));
    let subs = &selected.game.run.as_ref().unwrap().subs;
    assert!(!subs[0].broken && subs[1].broken);
    assert_eq!(selected.game.runner.credits, 1);
    assert_eq!(selected.game.runner.discard.len(), 1);
    assert_eq!(selected.game.runner.discard[0].uid, bank);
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

#[test]
fn owned_play_and_live_recovery_agree_on_entropy_passes_and_recorded_effects() {
    use trace7_rules::{
        DecisionPoint,
        priority::{self, Decision, Mode},
    };

    let mut live = starter("test");
    live.set_priority([false; 2], false, false);
    live.set_manual_funding([false; 2]);
    live.set_smart(true, [true; 2]);
    let mut branch = DecisionPoint::new(live.trusted_game().clone());
    assert!(branch.clone().play(branch.menu().len()).is_err());
    let mut automatic = 0;
    let mut random = 123u64;
    for step in 1..=120 {
        let actor = live.trusted_game().side;
        let menu = live.menu(actor);
        assert_eq!(branch.menu(), menu);
        if live.trusted_game().is_finished() {
            break;
        }
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        // Force a redraw, then exercise paid windows and interruptions.
        let index = if step == 1 {
            1
        } else {
            (random >> 32) as usize % menu.len()
        };
        live.begin_revision(step);
        branch.begin_revision(step);
        live.apply(actor, live.revision(), index).unwrap();
        let (next, counts) = branch.play(index).unwrap().settle_smart().unwrap();
        branch = next;
        let mut expected = [0; 2];
        loop {
            let g = live.trusted_game();
            let seat = g.side;
            match priority::policy(g, live.menu(seat), Mode::Smart, true) {
                Decision::Stop => break,
                Decision::Combine(responder) => {
                    assert_eq!(responder, Mode::Smart);
                    live.combine().unwrap();
                    break;
                }
                Decision::Pass(i) => {
                    expected[seat as usize] += 1;
                    automatic += 1;
                    live.apply_automatic(seat, live.revision(), i).unwrap();
                }
            }
        }
        assert_eq!(counts, expected);
        let g = live.trusted_game();
        assert_eq!(g.side, branch.game().side);
        assert_eq!(g.random_index, branch.game().random_index);
        assert_eq!(g.activity(), branch.game().activity());
        assert!(
            cbor(g).unwrap() == cbor(branch.game()).unwrap(),
            "state drift at step {step}"
        );
        if step == 31 {
            let (_, frame) = at(step).save_step(&live, &(), None).unwrap();
            (live, ()) = at(step).resume_step(&frame).unwrap();
        }
    }
    assert!(automatic > 0);
}

#[test]
fn charge_targets_reopen_with_the_same_signed_lifetime_and_decline() {
    use Side::{Corp, Runner};
    use trace7_rules::{
        Phase, id,
        runner::{Choice, Pending},
    };
    let mut g = starter("test").point.into_game();
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Runner;
    g.runner.clicks = 3;
    let source = g.runner.identity.uid;
    let mut card = g.runner.deck.pop().unwrap();
    card.faceup = true;
    card.id = id("hyperbaric").unwrap();
    card.power = 1;
    let uid = card.uid;
    let target = card.installation_id();
    assert_eq!(cbor(&target).unwrap(), cbor(&uid).unwrap());
    g.runner_pending = Some(Pending::ChargeInstalled { source, target });
    g.rig.push(card);
    let original = ManualMatch::interactive(g);
    let mut before = vec![];
    original.write_decision(&mut before);
    for incarnation in [0, 2] {
        let mut game = original.clone();
        game.game.runner_state.installation_ids = true;
        let mut stored = Value::serialized(&snapshot(&game, &())).unwrap();
        let position = field(&mut stored, "game");
        if incarnation != 0 {
            add(
                &mut field(position, "rig").as_array_mut().unwrap()[0],
                "incarnation",
                incarnation.into(),
            );
            let question = field(field(position, "runner_pending"), "ChargeInstalled");
            *field(question, "target") = Value::Array(vec![uid.into(), incarnation.into()]);
        }
        let (live, ()) = at(0).resume_step(&key(&stored)).unwrap();
        let mut signed = vec![];
        live.write_decision(&mut signed);
        assert_eq!(signed == before, incarnation == 0);
        assert!(live.menu(Corp).is_empty());
        for yes in [false, true] {
            let mut branch = reconnect(&live);
            apply(&mut branch, Action::Runner(Choice::Confirm(yes)));
            assert_eq!(branch.game.rig[0].power, 1 + i16::from(yes));
            assert!(branch.game.runner_pending.is_none());
        }
        // Simulate a reader that discarded the unknown field. The envelope
        // must prevent that reader from silently advancing this position.
        *field(
            field(field(&mut stored, "game"), "runner_state"),
            "installation_ids",
        ) = Value::Bool(false);
        assert!(matches!(
            at(0).resume_step::<()>(&key(&stored)),
            Err(Failure::Unsupported)
        ));
    }
}

#[test]
fn choosing_a_rig_protector_survives_reopen_without_repaying_the_corp_action() {
    use Side::{Corp, Runner};
    use trace7_rules::{Phase, id, runner::Choice};
    let mut g = starter("test").point.into_game();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Action;
    g.corp.clicks = 3;
    g.corp.credits = 5;
    g.runner.tags = 1;
    let [host, hosted, loose, target] = [
        "off_campus_apartment",
        "fall_guy",
        "fall_guy",
        "daily_casts",
    ]
    .map(|print| {
        let mut p = g.runner.deck.pop().unwrap();
        p.faceup = true;
        p.id = id(print).unwrap();
        let uid = p.uid;
        g.rig.push(p);
        uid
    });
    g.rig[1].host = Some(host);
    let mut game = ManualMatch::interactive(g);
    apply(&mut game, Action::trash(target));
    let pick = |uid| Action::Runner(Choice::Pick(uid));
    let signed = |game: &ManualMatch| {
        let mut bytes = Vec::new();
        game.write_decision(&mut bytes);
        bytes
    };
    let scope = signed(&game);
    assert!(game.menu(Corp).is_empty());
    assert_eq!(signed(&reconnect(&game)), scope);
    for (chosen, kept) in [(hosted, loose), (loose, hosted)] {
        let mut branch = reconnect(&game);
        apply(&mut branch, pick(chosen));
        assert!(branch.game.runner.discard.is_empty());
        assert_eq!(
            branch.menu(Runner),
            &[pick(target), Action::Runner(Choice::Pass)]
        );
        let mut resumed = reconnect(&branch);
        assert_eq!(signed(&resumed), signed(&branch));
        assert_ne!(signed(&resumed), scope);
        apply(&mut resumed, pick(target));
        let cold = reconnect(&resumed);
        assert_eq!((cold.game.corp.clicks, cold.game.corp.credits), (2, 3));
        assert_eq!(cold.game.runner.discard.len(), 1);
        assert_eq!(cold.game.runner.discard[0].uid, chosen);
        for uid in [host, kept, target] {
            assert!(cold.game.rig.iter().any(|p| p.uid == uid));
        }
        assert!(!cold.game.has_bound_protection());
    }
}

#[test]
fn a_hosted_root_access_keeps_its_signed_choice_and_returns_to_the_host_once() {
    use Side::{Corp, Runner};
    use trace7_rules::{Occurrence, Phase, id, run::Choice};
    let mut g = starter("test").point.into_game();
    g.active = Runner;
    g.side = Runner;
    g.phase = Phase::Action;
    g.runner.clicks = 4;
    g.runner.credits = 12;
    let mut parent = g.corp.deck.pop().unwrap();
    parent.id = id("full_immersion_recstudio").unwrap();
    parent.rezzed = true;
    let mut child = g.corp.deck.pop().unwrap();
    child.id = id("pad_campaign").unwrap();
    child.host = Some(parent.uid);
    let (host, guest) = (parent.uid, child.uid);
    let mut remote = g.servers[0].clone();
    remote.id = "remote1".into();
    remote.root = vec![parent, child];
    g.servers.push(remote);
    g.next_remote = 2;
    let mut game = ManualMatch::interactive(g);
    let pick = |uid| Action::Encounter(Choice::Root(uid));
    apply(&mut game, Action::Run("remote1".into()));
    for _ in 0..16 {
        if game.menu(Runner).contains(&pick(host)) {
            break;
        }
        apply(&mut game, Action::Continue);
    }
    let signed = |game: &ManualMatch| {
        let mut bytes = Vec::new();
        game.write_decision(&mut bytes);
        bytes
    };
    let original = signed(&game);
    for mut branch in [game.clone(), reconnect(&game)] {
        assert_eq!(signed(&branch), original);
        assert!(branch.menu(Corp).is_empty());
        for uid in [host, guest] {
            assert_eq!(
                branch
                    .menu(Runner)
                    .iter()
                    .filter(|a| **a == pick(uid))
                    .count(),
                1
            );
        }
        for side in [Corp, Runner] {
            let seat = board(&branch, side);
            let root = &seat["servers"][3]["root"];
            assert_eq!(root.as_array().unwrap().len(), 1);
            let child = &root[0]["hosted"][0];
            assert_eq!(child["id"] == "pad_campaign", side == Corp);
        }
        apply(&mut branch, pick(guest));
        assert_eq!(branch.game.accessed_card(), Some(guest));
        assert_ne!(signed(&branch), original);
        let mut accesses = vec![];
        for _ in 0..16 {
            for event in &branch.game.activity().events {
                if let Occurrence::Accessed {
                    card, from, direct, ..
                } = &event.fact
                {
                    assert_eq!(from, "remote1");
                    assert!(!direct);
                    accesses.push(card.uid);
                }
            }
            if branch.game.run.is_none() {
                break;
            }
            branch = reconnect(&branch);
            assert!(!branch.menu(Runner).contains(&pick(guest)));
            let next = [
                Action::Encounter(Choice::Leave),
                pick(host),
                Action::Continue,
            ]
            .into_iter()
            .find(|action| branch.menu(branch.game.side).contains(action))
            .unwrap();
            apply(&mut branch, next);
        }
        assert!(branch.game.run.is_none());
        assert_eq!(accesses, [guest, host]);
        assert_eq!(branch.game.runner.credits, 12);
        assert_eq!(branch.game.piece(guest).unwrap().host, Some(host));
    }
}

#[test]
fn a_breach_with_a_zero_reduction_must_keep_its_own_snapshot() {
    let mut game = ManualMatch::from_puzzle(&serde_json::json!({
        "id":"window", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":4},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4},
        "servers":[{"id":"remote1","root":["offworld_office","crisium_grid"]}]
    }))
    .unwrap();
    let binding = Binding {
        seed: "puzzle/window",
        formats: ["puzzle"; 2],
        ..at(0)
    };
    assert_eq!(snapshot(&game, &()).requires & (1 << 16), 0);
    let run = Action::Run("remote1".into());
    for _ in 0..16 {
        if game.game.has_window_terms() {
            break;
        }
        let next = if game.menu(Side::Runner).contains(&run) {
            run.clone()
        } else {
            Action::Continue
        };
        apply(&mut game, next);
    }
    let saved = snapshot(&game, &());
    assert_ne!(saved.requires & (1 << 16), 0);
    let (_, frame) = binding.save_step(&game, &(), None).unwrap();
    let (cold, ()) = binding.resume_step(&frame).unwrap();
    same(&game, &cold);

    // Dropping zero would allow a subsequent SYNC BRE to retroactively
    // reduce this already-open breach.
    let mut stored = Value::serialized(&saved).unwrap();
    let run = field(field(&mut stored, "game"), "run");
    let active = field(run, "active_breach");
    active
        .as_map_mut()
        .unwrap()
        .retain(|(k, _)| k.as_text() != Some("penalty"));
    let (bytes, _) = binding
        .seal(cbor(&stored).unwrap(), None, MAX_DELTAS)
        .unwrap();
    let frame = binding.open_step(&bytes, None).unwrap();
    assert!(matches!(
        binding.resume_step::<()>(&frame),
        Err(Failure::Unsupported)
    ));
}
