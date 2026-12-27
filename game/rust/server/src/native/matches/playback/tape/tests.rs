use super::*;

fn playback() -> Tape {
    Tape::new(Format::Playback, &Value::Null, &Value::Null).unwrap()
}

fn position(rev: i32, view: Value, movement: Value) -> Position {
    Position {
        rev,
        view: Recorded {
            grant: View::Seat(Side::Corp),
            value: view,
        },
        movement,
        label: String::new(),
        at: None,
    }
}

// playbackBoard:13
#[test]
fn live_actions_and_host_selection_do_not_survive_or_cross_replay_readers() {
    let host = json!({"uid":"host","selected":true,"hosted":[{"uid":"child","selected":true}]});
    let mut live = json!({"turn":1,"corp":{"identityAbility":{"caption":"Private action","clickCost":1}},"runner":{},
        "focus":host,"servers":[{"root":[host]}],"log":[],"actions":[{"key":"not for playback"}]});
    let first = compact(live.clone()).unwrap();
    assert_eq!(first["servers"][0]["root"][0], first["focus"]);
    assert_eq!(
        first["focus"],
        json!({"uid":"host","hosted":[{"uid":"child"}]})
    );
    assert!(first.get("actions").is_none());
    assert!(first["corp"].get("identityAbility").is_none());
    let mut reader = playback();
    reader
        .push(
            "corp",
            position(0, first.clone(), json!({"kind":"opening"})),
        )
        .unwrap();
    live["turn"] = 2.into();
    reader
        .push(
            "corp",
            position(
                1,
                compact(live.clone()).unwrap(),
                json!({"kind":"credit","actor":"corp"}),
            ),
        )
        .unwrap();
    let patch = &reader.entries[1]["board"];
    assert_eq!(patch["turn"], 2);
    assert!(patch.get("corp").is_none() && patch.get("servers").is_none());

    live["focus"]["hosted"][0]["id"] = "revealed".into();
    let mut another = playback();
    another
        .push(
            "corp",
            position(0, compact(live).unwrap(), json!({"kind":"opening"})),
        )
        .unwrap();
    assert_eq!(
        another.entries[0]["board"]["focus"]["hosted"][0]["id"],
        "revealed"
    );
    assert_eq!(reader.entries[0]["board"], first);
    assert!(first["focus"]["hosted"][0].get("id").is_none());
}

// playbackBoard:35
#[test]
fn expansion_budget_counts_multibyte_cards_actions_and_escaped_messages() {
    let id = json!({"title":"牌🎴\"\n","counters":{"power":12}});
    let corp = json!({"identity":id,"hand":[],"goal":7});
    let events = json!([null, {"message":"これはテスト"}, false,true,0,1e-8,null]);
    for mut view in [
        json!({}),
        json!({"corp":corp,"events":events}),
        json!({"corp":corp,"events":&events.as_array().unwrap()[1..],"actions":[1]}),
        json!({"corp":{"identity":id,"hand":[id],"goal":7},"events":events,"🀄":"漢".repeat(300)}),
    ] {
        let size = expanded_bytes(view.as_object().unwrap()).unwrap();
        view["actions"] = json!([]);
        assert_eq!(size, serde_json::to_vec(&view).unwrap().len());
    }
}

// playbackBoard:45
#[test]
fn replay_rejects_large_reconstruction_and_oversized_moves_independently() {
    let message = json!({"key":"牌".repeat(8192)});
    let mut expanded = playback();
    let large = json!({"corp":{},"runner":{},"logMessages":vec![json!({"kind":"other","message":message});43]});
    let size = expanded_bytes(large.as_object().unwrap()).unwrap();
    let repeat = || position(1, large.clone(), json!({"kind":"credit","actor":"corp"}));
    // Exercise the last two complete positions with only those bytes left.
    expanded.expanded = MAX_BYTES - size * 2;
    expanded
        .push(
            "corp",
            position(0, large.clone(), json!({"kind":"opening"})),
        )
        .unwrap();
    expanded.push("corp", repeat()).unwrap();
    assert!(expanded.encoded < MAX_BYTES / 16);
    assert_eq!(expanded.push("corp", repeat()).unwrap_err(), TOO_LARGE);

    let mut encoded = playback();
    let small = json!({"corp":{},"runner":{}});
    encoded
        .push(
            "corp",
            position(0, small.clone(), json!({"kind":"opening"})),
        )
        .unwrap();
    let movement = json!({"kind":"legacy","actor":"corp","message":message});
    let step = || position(1, small.clone(), movement.clone());
    let wire = byte_len(&json!({"move":movement,"board":{}})).unwrap() + 1;
    encoded.encoded = MAX_BYTES - wire;
    encoded.push("corp", step()).unwrap();
    assert_eq!(encoded.encoded, MAX_BYTES);
    assert!(encoded.expanded < MAX_BYTES / 16);
    assert_eq!(encoded.push("corp", step()).unwrap_err(), TOO_LARGE);
}
