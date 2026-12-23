//! tests/engine/selectiveBreak.test.ts:259–276. Each real activation has
//! one stable action identity, including after intervening Corp reactions.
use super::*;
use crate::native::matches::selective::{binding, offered, position, rows};
use trace7_live::manual::{Action, Activity, RunChoice, view};

fn play(mut game: ManualMatch, plan: &[usize]) -> Vec<[Value; 2]> {
    let mut frames = Vec::new();
    let mut anchors = Default::default();
    for step in 0..16 {
        let g = game.trusted_game();
        let actor = g.side;
        let menu = game.menu(actor);
        let index = if step == 0 {
            offered(&game, |v| {
                if !plan.is_empty() {
                    v["breakQuote"].is_object()
                } else {
                    v["dynamic"] == "auto-pump-and-break" || v["kind"] == "runner-ability"
                }
            })
        } else if let Some(funding) = &g.funding {
            menu.iter()
                .position(|a| *a == Action::Funding(funding.cost))
                .unwrap_or_else(|| panic!("funding {} from {menu:?}", funding.cost))
        } else if actor == Side::Corp {
            menu.iter()
                .position(|a| *a == Action::Answer(false))
                .expect("decline damage")
        } else if let Some(i) = menu
            .iter()
            .position(|a| *a == Action::Encounter(RunChoice::Sub(0)))
        {
            i
        } else {
            return frames;
        };
        let action = view::action(g, &menu[index]);
        let before = Slots::capture(&game);
        game.begin_recording();
        if step == 0 && !plan.is_empty() {
            rows(&mut game, index, plan);
        } else {
            game.apply(actor, game.revision(), index).unwrap();
        }
        let at = binding(&game);
        let (_, frame) = at
            .save_step(&game, game.trusted_game().activity(), None)
            .unwrap();
        let (restored, activity) = at.resume_step::<Activity>(&frame).unwrap();
        let mut events = Events::derive(&restored, &activity);
        events.bind_slots(&before);
        events.anchors = anchors;
        if let Some(last) = frames.last() {
            events.offsets(last);
        }
        let mut views = SIDES.map(|v| board::view(&restored, v));
        anchors = std::array::from_fn(|i| {
            events
                .project(
                    &restored,
                    SIDES[i],
                    actor,
                    action["kind"].as_str().unwrap(),
                    &mut views[i],
                )
                .anchors
        });
        frames.push(views);
        game = restored;
    }
    panic!("unresolved activation")
}

fn check_activations(frames: &[[Value; 2]], print: &str, count: usize) {
    let keys = [0, 1].map(|side| {
        let stream = |field: &'static str| {
            frames.iter().flat_map(move |v| {
                v[side]
                    .get(field)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
            })
        };
        let mut uses = Vec::new();
        for event in stream("events")
            .filter(|e| e["kind"] == "run" && (e["boost"].is_object() || e["break"].is_object()))
        {
            let action = &event["action"];
            assert_eq!(action["kind"], "ability", "{event}");
            assert_eq!(action["id"], print);
            let key = action["key"].as_str().unwrap();
            assert!(!key.is_empty() && !uses.contains(&key), "{event}");
            assert!(stream("logMessages").any(|line| line["action"]["key"] == key));
            uses.push(key);
        }
        assert_eq!(uses.len(), count, "{print}");
        uses
    });
    assert_eq!(keys[0], keys[1]);
}

/// :372, :432, :569, :615 – checkActivations in each funded or click-paid sequence.
#[test]
fn both_seats_link_each_boost_and_break_to_the_same_distinct_activation() {
    for (ice, program, rig, cost, plan, count) in [
        ("pharos", "cleaver", json!(["cleaver"]), 1, vec![1, 2], 3),
        ("tyr", "tyr", json!([]), 10, vec![0, 2], 2),
        (
            "pharos",
            "propeller",
            json!([{"id":"propeller","counters":{"power":4}}]),
            10,
            vec![0, 2],
            5,
        ),
        (
            "karuna",
            "revolver",
            json!([{"id":"revolver","counters":{"power":3}}]),
            10,
            vec![],
            3,
        ),
    ] {
        let frames = play(position(ice, rig, cost, program != "tyr", false), &plan);
        check_activations(&frames, program, count);
    }
}

/// :447 – Both seats retain N-Pot as cause of the payment and the later break.
#[test]
fn saved_funding_and_targeting_keep_the_original_ice_as_the_source() {
    let game = position("n_pot", json!([]), 10, true, false);
    let g = game.trusted_game();
    let uid = g.uid(g.run.as_ref().unwrap().ice.unwrap());
    let frames = play(game, &[]);
    check_activations(&frames, "n_pot", 1);
    for seat in 0..2 {
        let cause = json!({"kind":"card","id":"n_pot","uid":uid});
        let labels = frames
            .iter()
            .flat_map(|v| v[seat]["logMessages"].as_array().into_iter().flatten())
            .filter(|line| line["cause"] == cause)
            .collect::<Vec<_>>();
        assert!(labels.len() >= 2, "{labels:?}");
        let action = &labels[0]["action"];
        assert_eq!(action["uid"], uid);
        let broken = frames
            .iter()
            .flat_map(|v| v[seat]["events"].as_array().into_iter().flatten())
            .find(|event| event["break"].is_object())
            .unwrap();
        assert_eq!(broken["action"], *action);
        assert_eq!(broken["cause"], cause);
    }
}
