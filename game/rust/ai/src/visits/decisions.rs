//! Cycle decisions use the public action and current board, independent of
//! renewed action signatures, text and transcript offsets.
use super::*;
use crate::{ARCHITECT, Context, Memory, decide, tests::position};
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::{Side, id, observation::Server};

fn play(v: &Observation, memory: &mut Memory, level: u8, practice: bool) -> usize {
    let next = decide(
        v,
        memory,
        Context {
            level,
            practice,
            ..Default::default()
        },
    )
    .unwrap();
    *memory = next.memory;
    next.index
}

fn offer(kind: &'static str) -> Offer {
    Offer {
        kind: OfferKind::from_key(kind).unwrap(),
        ..Offer::default()
    }
}

fn sole_ability(print: crate::PrintId, handle: &str) -> Offer {
    let [ability] = definition(print).unwrap().abilities else {
        panic!("cycle fixture requires exactly one printed ability")
    };
    Offer {
        card: Some(handle.into()),
        id: Some(print),
        ability_id: Some(ability.id),
        ..offer("ability")
    }
}

#[test]
fn a_paid_cycle_exits_across_resume_but_power_or_a_new_turn_makes_progress() {
    let mut v = position(Side::Runner, "response");
    v.window = Some("response");
    v.runner.credits = 30;
    let print = id("coalescence").unwrap();
    v.rig = vec![Seen {
        uid: "income".into(),
        id: Some(print),
        ..Default::default()
    }];
    v.offers = vec![sole_ability(print, "income"), offer("continue")];
    let mut memory = Memory::default();
    for _ in 1..=2 {
        assert_eq!(play(&v, &mut memory, ARCHITECT, true), 0);
    }
    memory = serde_json::from_slice(&serde_json::to_vec(&memory).unwrap()).unwrap();
    assert_eq!(play(&v, &mut memory, ARCHITECT, true), 1);
    v.turn += 1;
    assert_eq!(play(&v, &mut memory, ARCHITECT, true), 0);
    for power in 5..=25 {
        v.rig[0].counters.power = power;
        assert_eq!(play(&v, &mut memory, ARCHITECT, true), 0);
    }
    assert!(memory.visits.recent.len() <= 16);
}

#[test]
fn paid_menu_mask_tracks_each_ability_and_only_the_current_board() {
    let mut v = position(Side::Runner, "response");
    v.window = Some("response");
    for ability in [1, 2] {
        v.offers.push(Offer {
            card: Some("tool".into()),
            ability_id: Some(ability),
            ..offer("ability")
        });
    }
    v.offers.push(offer("continue"));
    let mut guard = LoopGuard::default();
    guard.record(&v, 0);
    guard.record(&v, 1);
    assert_eq!(guard.allowed(&v), [true, true, true]);
    guard.record(&v, 1);
    assert_eq!(guard.allowed(&v), [true, false, true]);
    assert_eq!(guard.redirect(&v, 1), Some(2));
    v.offers.swap(0, 1);
    assert_eq!(guard.allowed(&v), [false, true, true]);
    v.runner.credits += 1;
    assert_eq!(guard.allowed(&v), [true, true, true]);
}

#[test]
fn a_combined_corp_menu_exits_a_repeated_payout_with_a_click_or_the_end_of_the_turn() {
    let mut v = position(Side::Corp, "action");
    v.window = Some("response");
    v.corp.credits = 1;
    let print = id("cybersand_harvester").unwrap();
    let mut asset = Seen {
        uid: "asset".into(),
        id: Some(print),
        rezzed: true,
        ..Default::default()
    };
    asset.counters.credit = 4;
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![asset],
        ..Default::default()
    });
    let mut memory = Memory::default();
    for (clicks, exit) in [(1, "credit"), (0, "end-turn")] {
        v.corp.clicks = clicks;
        v.offers = vec![sole_ability(print, "asset"), offer(exit)];
        for want in [0, 0, 1] {
            assert_eq!(play(&v, &mut memory, 1, true), want, "clicks={clicks}");
        }
    }
}

#[test]
fn optional_questions_are_distinct_per_seat_and_scripted_or_ambiguous_answers_are_unchanged() {
    for side in [Side::Corp, Side::Runner] {
        let mut v = position(side, "choice");
        v.offers = [true, false]
            .map(|answer| Offer {
                answer: Some(answer),
                pick_purpose: Some(PickPurpose::Optional),
                ..offer("choice")
            })
            .into();
        let mut memory = Memory::default();
        // Stable semantic prompt terms replace the localized captions in
        // the source test. Neither the English text nor a menu nonce is used.
        for mode in ["first", "second", "first", "second"] {
            for a in &mut v.offers {
                a.mode = Some(mode.into());
            }
            assert_eq!(play(&v, &mut memory, 1, true), 0);
        }
        for a in &mut v.offers {
            a.mode = Some("first".into());
        }
        assert_eq!(play(&v, &mut memory, 1, true), 1);
        assert_eq!(play(&v, &mut memory, 1, false), 0);
        for a in &mut v.offers {
            a.pick_purpose = None;
        }
        assert_eq!(play(&v, &mut memory, 1, true), 0);
    }
}

#[test]
fn a_free_choice_can_repeat_once_but_an_anonymous_priority_option_is_declined() {
    for side in [Side::Corp, Side::Runner] {
        let mut v = position(side, "movement");
        v.offers = [true, false]
            .map(|yes| Offer {
                answer: Some(yes),
                pick_purpose: Some(PickPurpose::Optional),
                ..offer("choice")
            })
            .into();
        let mut memory = Memory::default();
        assert_eq!(play(&v, &mut memory, ARCHITECT, true), 1);
        v.phase = "choice";
        assert_eq!(play(&v, &mut memory, ARCHITECT, true), 0);
        assert_eq!(play(&v, &mut memory, ARCHITECT, true), 0);
        let mut restored = serde_json::from_slice(&serde_json::to_vec(&memory).unwrap()).unwrap();
        v.offers.reverse();
        assert_eq!(play(&v, &mut restored, ARCHITECT, true), 0);
    }
}

#[test]
fn a_long_cycle_of_reordered_paid_choices_exits_without_a_turn_cap() {
    let mut v = position(Side::Runner, "response");
    v.window = Some("response");
    v.offers = vec![
        Offer {
            card: Some("tool".into()),
            ability_id: Some(1),
            ..offer("ability")
        },
        offer("continue"),
    ];
    let mut guard = LoopGuard::default();
    for i in 0..50 {
        v.runner.credits = i;
        assert_eq!(guard.choose(&v, 0), 0);
    }
    // More distinct choices than the rolling history can hold.
    for i in 0..160 {
        v.offers.reverse();
        let n = v
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Ability)
            .unwrap();
        v.offers[n].ability_order = Some(i);
        v.offers[n].ability_id = Some(usize::from(i % 19));
        if i == 57 {
            guard = serde_json::from_slice(&serde_json::to_vec(&guard).unwrap()).unwrap();
        }
        if guard.redirect(&v, n).is_some() {
            assert!(i >= 38);
            assert!(!guard.allowed(&v)[n]);
            v.offers[n].credit_cost += 1;
            assert!(guard.allowed(&v)[n]);
            return;
        }
        guard.record(&v, n);
    }
    panic!("cycle evicted all its own history")
}

#[test]
fn a_bare_no_is_not_an_exit_from_an_arbitrary_target_menu() {
    let mut v = position(Side::Corp, "choice");
    v.offers = vec![
        offer("select"),
        Offer {
            answer: Some(false),
            ..offer("choice")
        },
    ];
    let mut guard = LoopGuard::default();
    for _ in 0..6 {
        assert_eq!(guard.choose(&v, 0), 0);
    }
    assert_eq!(guard.allowed(&v), [true, true]);
}

#[test]
fn a_cancelled_second_pick_returns_to_the_repeated_layout_and_only_then_finishes() {
    use crate::corp::tests::office::Office;
    use trace7_rules::Action;
    let mut t = Office::new();
    let a = t.live("ice_wall", "hq");
    let b = t.live("tollbooth", "rd");
    let agenda = t.put("mandatory_seed_replacement", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 6;
    t.apply(Action::Score(agenda));
    for _ in 0..16 {
        if t.game.actions().contains(&Action::Select(a)) {
            break;
        }
        t.step();
    }
    let mut guard = LoopGuard::default();
    for ice in [a, b] {
        let v = t.observe();
        let i = t
            .game
            .actions()
            .iter()
            .position(|o| *o == Action::Select(ice))
            .unwrap();
        assert!(guard.allowed(&v)[i]);
        guard.record(&v, i);
        t.apply(Action::Select(ice));
        let v = t.observe();
        let cancel = t
            .game
            .actions()
            .iter()
            .position(|o| *o == Action::Answer(false))
            .unwrap();
        assert!(guard.allowed(&v).iter().all(|&ok| ok));
        guard.record(&v, cancel);
        t.apply(Action::Answer(false));
    }
    let restored: LoopGuard = serde_json::from_slice(&serde_json::to_vec(&guard).unwrap()).unwrap();
    let v = t.observe();
    let menu = t.game.actions();
    let done = menu
        .iter()
        .position(|o| *o == Action::Answer(false))
        .unwrap();
    for (i, allowed) in restored.allowed(&v).into_iter().enumerate() {
        assert_eq!(allowed, i == done);
        assert_eq!(restored.redirect(&v, i).unwrap_or(i), done);
    }
    assert_eq!(guard, restored);
    t.apply(Action::Answer(false));
    assert!(!t.game.actions().contains(&Action::Select(a)));
}

#[test]
fn either_seat_can_stop_renewed_access_without_masking_other_hq_cards() {
    use crate::corp::tests::office::Office;
    use trace7_rules::Action;

    let mut t = Office::standard();
    let first = t.put("toshiyuki_sakai", "new");
    let second = t.add("toshiyuki_sakai");
    let trap = t.add("project_junebug");
    let agenda = t.add("priority_requisition");
    t.game.active = Side::Runner;
    t.game.side = Side::Runner;
    t.apply(Action::Run("remote1".into()));
    let mut corp = LoopGuard::default();
    let mut runner = LoopGuard::default();
    for (round, target) in [second, first, second].into_iter().enumerate() {
        for _ in 0..32 {
            let menu = t.game.actions();
            if menu.contains(&Action::Select(target)) {
                break;
            }
            let pass = if menu.contains(&Action::Continue) {
                Action::Continue
            } else {
                assert_eq!(menu.len(), 1, "{menu:?}");
                menu[0].clone()
            };
            t.apply(pass);
        }
        let v = t.observe();
        let menu = t.game.actions();
        let pick = |a: Action| menu.iter().position(|o| *o == a).unwrap();
        let swap = pick(Action::Select(target));
        let done = pick(Action::Answer(false));
        let mask = corp.allowed(&v);
        assert!(
            mask[done] && mask[pick(Action::Select(trap))] && mask[pick(Action::Select(agenda))]
        );
        let repeated = round == 2;
        assert_eq!(mask[swap], !repeated, "round {round}: {:?}", v.offers);
        assert_eq!(corp.redirect(&v, swap), repeated.then_some(done));
        // Even after the limit a recorded script or human can legally swap.
        corp.record(&v, swap);
        t.apply(Action::Select(target));
        let mut v = t.observe();
        assert_eq!(v.side, Side::Runner);
        let menu = t.game.actions();
        let yes = menu
            .iter()
            .position(|a| *a == Action::Answer(true))
            .unwrap();
        let no = menu
            .iter()
            .position(|a| *a == Action::Answer(false))
            .unwrap();
        let root = v.servers.iter().position(|s| s.id == "remote1").unwrap();
        assert!(v.servers[root].root[0].id.is_none());
        let mask = runner.allowed(&v);
        assert!(mask[no]);
        assert_eq!(mask[yes], !repeated);
        if repeated {
            assert_eq!(runner.redirect(&v, yes), Some(no));
            v.runner.credits += 1;
            assert!(runner.allowed(&v)[yes], "a changed budget is progress");
            v.runner.credits -= 1;
            v.servers[root].root[0].id = Some(id("priority_requisition").unwrap());
            assert!(
                runner.allowed(&v)[yes],
                "a visible agenda is an opportunity"
            );
            t.apply(Action::Answer(false));
            return;
        }
        runner.record(&v, yes);
        t.apply(Action::Answer(true));
        for guard in [&mut corp, &mut runner] {
            *guard = serde_json::from_slice(&serde_json::to_vec(guard).unwrap()).unwrap();
        }
    }
    panic!("rotating installation handles must not perpetuate repeated accesses");
}
