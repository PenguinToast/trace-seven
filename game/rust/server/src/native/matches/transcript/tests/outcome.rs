use super::{Binding, Events, ManualMatch, SIDES, Value, board, json, perspective};
use trace7_live::manual::{Action, Activity, Side::Corp};

/// Reload a completed checkpoint with its journal. Give the seats distinct
/// event counts to test each receipt against its own ordinal space.
fn finish(card: &str, score: bool) -> [Value; 2] {
    finish_after(card, score, 17, [5, 18])
}

pub(super) fn finish_after(
    card: &str,
    score: bool,
    captions: usize,
    counts: [usize; 2],
) -> [Value; 2] {
    let target = if card == "boom" { "flatline" } else { "points" };
    let hand = if score { json!([]) } else { json!([card]) };
    let servers = if score {
        json!([{"id":"remote1","root":[{"id":card,"counters":{"advancement":4}}]}])
    } else {
        json!([])
    };
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"result", "side":"corp", "clicks":3, "target":{"kind":target},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"hand":hand,
            "scored":["offworld_office","offworld_office","offworld_office"],
            "deck":["hedge_fund","palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":2,
            "hand":["sure_gamble"]},
        "servers":servers
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        if game
            .menu(actor)
            .iter()
            .any(|a| matches!(a, Action::Score(_)))
        {
            break;
        }
        let Some(i) = game.menu(actor).iter().position(|a| *a == Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    let mut before = SIDES.map(|seat| board::view(&game, seat));
    for (i, v) in before.iter_mut().enumerate() {
        v["logCount"] = captions.into();
        v["eventCount"] = counts[i].into();
    }
    let index = game
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Play { .. } | Action::Score(_)))
        .unwrap_or_else(|| panic!("No play or score for {card} in {:?}", game.menu(Corp)));
    let kind = if score { "score" } else { "play" };
    let slots = super::Slots::capture(&game);
    game.begin_recording();
    game.apply(Corp, game.revision(), index).unwrap();
    assert!(game.trusted_game().winner.is_some());
    let binding = Binding {
        key: &[8; 32],
        id: "result",
        seed: "puzzle/result",
        formats: ["puzzle"; 2],
        step: game.revision() as u32,
    };
    let (_, frame) = binding
        .save_step(&game, game.trusted_game().activity(), None)
        .unwrap();
    let (game, journal) = binding.read_step::<Activity>(&frame).unwrap();
    let mut views = SIDES.map(|seat| board::view(&game, seat));
    let mut events = Events::derive(&game, &journal);
    events.bind_slots(&slots);
    events.offsets(&before);
    for seat in SIDES {
        events.project(&game, seat, Corp, kind, &mut views[seat as usize]);
    }
    views
}

fn reference(view: &Value, _seat: usize, event: &str) -> (String, u64, Value) {
    let row = view["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == event)
        .unwrap();
    (
        row["eventId"].as_str().unwrap().to_owned(),
        row["at"].as_u64().unwrap(),
        row.clone(),
    )
}

#[test]
fn a_scored_agenda_and_an_operation_added_to_score_have_distinct_receipts() {
    for (i, v) in finish("offworld_office", true).iter().enumerate() {
        let (event, at, _) = reference(v, i, "score");
        let remote = v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "remote1")
            .expect("winning position retains the scoring site");
        assert_eq!(remote["root"], json!([]));
        let result = v["logMessages"].as_array().unwrap().last().unwrap();
        assert_eq!(result["kind"], "result");
        assert_eq!(result["cause"], json!({"kind":"event","event":event}));
        assert_eq!(result["raw"], "corp wins · Agenda points");
        assert_eq!(
            v["agendaWin"],
            json!({"source":"offworld_office","previous":6,"from":"remote1","at":at,"event":event})
        );
        assert_eq!(v["resultCause"], json!({"kind":"event","event":event}));
    }
    for (i, v) in finish("backroom_machinations", false).iter().enumerate() {
        let (event, _, addition) = reference(v, i, "addToScore");
        let (_, _, play) = reference(v, i, "play");
        assert!(v.get("agendaWin").is_none());
        assert_eq!(v["resultCause"], json!({"kind":"event","event":event}));
        assert_eq!(v["resultAction"]["kind"], "play");
        assert_eq!(addition["action"], play["action"]);
        assert_eq!(v["resultAction"], play["action"]);
    }
}

#[test]
fn an_impossible_draw_keeps_the_attempted_amount_and_its_actual_play() {
    let views = finish("sprint", false);
    for (i, v) in views.iter().enumerate() {
        let (event, _, play) = reference(v, i, "play");
        assert_eq!(v["failedDraw"], 3);
        assert_eq!(
            v["resultCause"],
            json!({"kind":"card","id":"sprint","uid":play["uid"],"playEvent":event})
        );
        assert_eq!(v["resultAction"], play["action"]);
    }
    // A spectator cannot use unaligned private ordinals as a public link.
    let public = perspective::project(&views, "public").unwrap();
    assert_eq!(public["failedDraw"], 3);
    assert!(public.get("resultAction").is_none());
}

#[test]
fn a_lethal_hit_records_grip_before_sampling_and_uses_the_damage_event() {
    for (i, v) in finish("boom", false).iter().enumerate() {
        let (event, _, _) = reference(v, i, "damage");
        assert_eq!(v["resultCause"], json!({"kind":"event","event":event}));
        assert_eq!(v["resultAction"]["id"], "boom");
        assert_eq!(
            v["flatline"],
            json!({"kind":"damage","amount":7,"type":"meat","grip":1,"tags":2,"source":"boom"})
        );
    }
}
