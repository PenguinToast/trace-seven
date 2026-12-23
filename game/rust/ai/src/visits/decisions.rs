//! Cycle decisions use the public action and current board, independent of
//! renewed action signatures, text and transcript offsets.
use super::*;
use crate::{ARCHITECT, Context, Memory, decide, tests::position};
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
        kind,
        ..Offer::default()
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
    v.offers = vec![
        Offer {
            card: Some("income".into()),
            id: Some(print),
            ..offer("ability")
        },
        offer("continue"),
    ];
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
        v.offers = vec![
            Offer {
                card: Some("asset".into()),
                id: Some(print),
                ..offer("ability")
            },
            offer(exit),
        ];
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
                pick_purpose: Some("optional"),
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
                pick_purpose: Some("optional"),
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
