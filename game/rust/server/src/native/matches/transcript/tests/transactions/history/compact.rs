//! Exercise the public replay adapter, including old caption-based records.
//! Only projected copies reach it. The journal and live board stay intact.
use super::*;
use playback::{compact, messages::expand};

fn recorded(mut view: Value) -> Value {
    view["corp"] = json!({});
    view["runner"] = json!({});
    view["side"] = "runner".into();
    if view.get("log").is_none() {
        view["log"] = json!([]);
    }
    compact(view).unwrap()
}
fn read(mut encoded: Value) -> Value {
    expand(&mut encoded).unwrap();
    encoded
}

fn line(cause: &Value) -> Value {
    let mut entry = json!({"kind":"other","raw":"Card ability","message":{"key":"Card ability"}});
    if !cause.is_null() {
        entry["cause"] = cause.clone()
    }
    entry
}

// recordedMessages:202
#[test]
fn an_effect_can_borrow_a_print_without_claiming_the_credit_source_or_the_cost() {
    let original = json!({"log":["Card ability","Card ability"],"logCount":2,
        "logMessages":[line(&json!({"kind":"card","id":"funhouse","uid":"ice1"})),line(&json!({"kind":"entry","at":1}))],
        "events":[
            {"kind":"draw","side":"runner","count":1,"source":"funhouse","at":1},
            {"kind":"trash","side":"corp","at":2,"role":"cost","owner":1},
            {"kind":"shuffle","side":"corp","at":2,"offset":1,"cause":{"kind":"hidden"}}],
        "resources":[{"side":"runner","kind":"storedCredits","amount":-2,"reason":"paid","owner":1,
            "sourceId":"funhouse","source":"Funhouse","sourceMessage":{"key":"@card","args":{"0":"Funhouse"}},
            "bankUid":"cezve1","bank":"Cezve","bankMessage":{"key":"@card","args":{"0":"Cezve"}}}]});
    let mut packed = recorded(original.clone());
    assert!(packed["events"][0].get("source").is_none());
    assert!(packed["events"][1].get("owner").is_none());
    assert!(packed["resources"][0].get("sourceId").is_none());
    assert_eq!(packed["resources"][0]["bankUid"], "cezve1");
    let restored = read(packed.clone());
    assert_eq!(restored["events"], original["events"]);
    assert_eq!(restored["resources"], original["resources"]);
    packed["logMessages"].as_array_mut().unwrap().remove(0);
    assert!(expand(&mut packed).is_err());
}

// recordedMessages:233
#[test]
fn borrowing_the_breach_caption_cannot_change_the_run_or_identify_another_copy() {
    let source = json!({"id":"chastushka","uid":"runner1"});
    let replacement = json!({"server":"hq","source":source});
    let mut original = json!({"logCount":1,"log":["Card ability"],
        "logMessages":[line(&json!({"kind":"card","id":"chastushka","uid":"runner1"}))],
        "run":{"server":"hq","phase":"breach","position":0,"replacement":replacement},
        "events":[{"kind":"run","side":"runner","at":1,"replacement":replacement}]});
    let encoded = recorded(original.clone());
    assert_eq!(encoded["run"]["replacement"]["source"], source);
    assert_eq!(
        encoded["events"][0],
        json!({"kind":"run","side":"runner","at":1,"replacement":{"server":"hq","source":{"via":"copy"}}})
    );
    assert_eq!(read(encoded)["events"], original["events"]);
    original["logMessages"][0]["cause"]["uid"] = "runner2".into();
    assert_eq!(recorded(original.clone())["events"], original["events"]);
}

// recordedMessages:252
#[test]
fn counted_events_keep_their_own_source_when_the_caption_or_prior_play_is_clipped() {
    let cause = json!({"kind":"card","id":"jailbreak","uid":"event1","playAt":1});
    let original = json!({"logCount":81,"log":[],"logMessages":[],"eventCount":3,
        "events":[
            {"kind":"play","side":"runner","id":"jailbreak","uid":"event1","at":1},
            {"kind":"draw","side":"runner","count":1,"source":"jailbreak","at":2,"cause":cause},
            {"kind":"trash","side":"corp","role":"result","owner":2,"at":3,"cause":{"kind":"entry","at":2}}]});
    let mut packed = recorded(original.clone());
    assert!(packed["events"][1].get("source").is_none());
    assert!(packed["events"][2].get("owner").is_none());
    assert_eq!(read(packed.clone())["events"], original["events"]);
    packed["events"].as_array_mut().unwrap().remove(0);
    packed["logCount"] = 3.into();
    packed["logMessages"] = recorded(json!({
        "logCount":3, "log":["Card ability","Card ability","Card ability"],
        "logMessages":[line(&Value::Null), line(&cause), line(&Value::Null)]
    }))["logMessages"]
        .take();
    assert_eq!(
        read(packed.clone())["events"],
        json!(&original["events"].as_array().unwrap()[1..])
    );
    packed["events"][0].as_object_mut().unwrap().remove("cause");
    assert!(expand(&mut packed).is_err());
}

// recordedMessages:325
#[test]
fn event_owned_payments_never_borrow_a_caption_or_the_public_action() {
    let cause = json!({"kind":"card","id":"cezve","uid":"rig1"});
    let id = "T7aaa00000cccc";
    for owner in [json!(4), json!(id)] {
        let mut charge = json!({"kind":"effect","type":"payment","at":1,"cause":cause});
        if owner.is_string() {
            charge["eventId"] = owner.clone();
        }
        let mut original = json!({"log":["Cost"],"logMessages":[{"kind":"other","message":{"key":"Cost"},"cause":cause}],
            "logCount":1,"eventCount":4,"events":[charge],"resources":[{
                "kind":"credits","side":"runner","amount":-1,"owner":1,"cause":{"kind":"event","event":owner},
                "fundingEvent":if owner.is_string(){json!("T7aaa00000bbbd")}else{json!(3)},
                "sourceId":"cezve","source":"Cezve","sourceMessage":{"key":"@card","args":{"0":"Cezve"}}}]});
        let packed = recorded(original.clone());
        assert!(packed["resources"][0].get("sourceId").is_none());
        let mut clipped = packed.clone();
        clipped["logMessages"] = json!([]);
        let restored = read(clipped);
        assert!(restored["resources"][0].get("sourceUid").is_none());
        assert_eq!(restored["resources"], original["resources"]);
        original["events"] = json!([]);
        assert_eq!(
            recorded(original.clone())["resources"][0]["sourceId"],
            "cezve"
        );
        let mut hidden = charge.clone();
        hidden["cause"] = json!({"kind":"hidden"});
        for events in [json!([]), json!([hidden])] {
            let mut v = packed.clone();
            v["events"] = events;
            assert!(expand(&mut v).is_err());
        }
        if owner.is_string() {
            let mut duplicate = packed.clone();
            duplicate["events"] = json!([charge, charge]);
            assert!(expand(&mut duplicate).is_err());
        }
        let action = json!({"kind":"play","key":"public-run-key","id":"jailbreak","uid":"run1"});
        original["events"] = json!([hidden]);
        let fee = &mut original["resources"][0];
        fee.as_object_mut().unwrap().remove("sourceId");
        fee["source"] = "Access".into();
        fee["sourceMessage"] = json!({"key":"Access"});
        fee["action"] = action.clone();
        let mut anonymous = recorded(original);
        let restored = read(anonymous.clone());
        let row = &restored["resources"][0];
        assert_eq!(row["action"], action);
        assert!(row.get("sourceId").is_none() && row.get("sourceUid").is_none());
        anonymous["resources"][0]["via"] = "copy".into();
        assert!(expand(&mut anonymous).is_err());
    }
}

// recordedMessages:99
#[test]
fn old_captions_use_current_messages_and_competing_or_inconsistent_turns_are_rejected() {
    let entries = [
        json!({"kind":"other","turn":8,"side":"runner","raw":"Turn 8 · runner","message":{"key":"@join","args":{"0":{"key":"Turn {0}","args":{"0":8}},"1":{"key":"Runner"},"separator":" · "}}}),
        json!({"kind":"result","side":"corp","raw":"corp concedes","message":{"key":"Corp concedes"}}),
        json!({"kind":"other","raw":"Runner removes 2 tags","message":{"key":"Runner loses {0} tags","args":{"0":2}}}),
        json!({"kind":"other","raw":"Spent 2 from Cezve","message":{"key":"Spent {0} credits from {1}","args":{"0":2,"1":{"key":"@card","args":{"0":"Cezve"}}}}}),
        json!({"kind":"other","raw":"Corp places 2 advancement on Ice Wall","message":{"key":"Corp places {0} advancement counters on {1}","args":{"0":2,"1":{"key":"@card","args":{"0":"Ice Wall"}}}}}),
    ];
    for (entry, current) in entries.into_iter().zip([
        "Turn 8 · Runner",
        "Corp concedes",
        "Runner loses 2 tags",
        "Spent 2 credits from Cezve",
        "Corp places 2 advancement counters on Ice Wall",
    ]) {
        let packed = recorded(json!({"log":[entry["raw"]],"logMessages":[entry]}));
        let saved = &packed["logMessages"][0];
        assert!(saved.get("raw").is_none() && saved.get("variant").is_none());
        let mut expected = entry.clone();
        expected["raw"] = current.into();
        assert_eq!(playback::messages::line(saved.clone()).unwrap(), expected);
        for (field, value) in [("raw", entry["raw"].clone()), ("variant", json!("unknown"))] {
            let mut bad = saved.clone();
            bad[field] = value;
            assert!(playback::messages::line(bad).is_err());
        }
        if entry.get("turn").is_some() {
            for (field, value) in [("turn", json!(9)), ("message", json!({"key":"{missing}"}))] {
                let mut bad = saved.clone();
                bad[field] = value;
                assert!(playback::messages::line(bad).is_err());
            }
        }
    }
}

// recordedMessages:44
#[test]
fn caption_and_payment_reference_the_exact_play_with_duplicate_titles() {
    let original = json!({"log":["Cost"],"logCount":1,
        "logMessages":[{"message":{"key":"Cost"},"kind":"other","raw":"Cost","cause":{"kind":"event","event":"bbbbbbbbbbbbbb"}}],
        "events":[{"kind":"play","side":"runner","id":"deep_dive","uid":"copy1","at":0,"eventId":"zzzzzzzzzzzzzz"},
        {"kind":"play","side":"runner","id":"deep_dive","uid":"copy2","at":0,"eventId":"aaaaaaaaaaaaaa"},
        {"kind":"effect","type":"payment","at":0,"eventId":"bbbbbbbbbbbbbb","cause":{"kind":"card","id":"deep_dive","uid":"copy1","playEvent":"zzzzzzzzzzzzzz"}}],"eventCount":3});
    let restored = read(recorded(original.clone()));
    assert_eq!(restored["logMessages"], original["logMessages"]);
    assert_eq!(restored["events"], original["events"]);
    let charge = &restored["events"][2];
    assert_eq!(
        charge["cause"]["playEvent"],
        restored["events"][0]["eventId"]
    );
    assert_eq!(
        restored["logMessages"][0]["cause"]["event"],
        charge["eventId"]
    );
}

// recordedMessages:117
#[test]
fn a_clipped_ancestor_can_precede_a_receipt_with_no_visible_event_ordinal() {
    let original = json!({"logCount":40,"log":["Draw a card"],
        "logMessages":[{"message":{"key":"Draw a card"},"kind":"other","raw":"Draw a card","cause":{"kind":"entry","at":4}}],
        "events":[{"kind":"transfer","side":"corp","from":"deck","destination":"hand","at":40,"offset":1,"cause":{"kind":"entry","at":40}}],
        "statChanges":[{"stat":"handSize","side":"corp","from":5,"to":7,"cause":{"kind":"entry","at":40}}],
        "resources":[{"side":"corp","kind":"credits","amount":1,"source":"Gain credit","sourceMessage":{"key":"Gain credit"},
            "owner":"unannounced","cause":{"kind":"rule","rule":"credit"}}]});
    let restored = read(recorded(original.clone()));
    for field in ["logMessages", "events", "statChanges", "resources"] {
        assert_eq!(restored[field], original[field]);
    }
}

// recordedMessages:156
#[test]
fn a_public_play_keeps_its_action_when_its_grantor_was_private() {
    let action = json!({"kind":"play","id":"deep_dive","uid":"runner1","key":"first-play-key"});
    let cause = json!({"kind":"card","id":"deep_dive","uid":"runner1","playAt":1});
    let original = json!({"logCount":1,"log":["Card ability"],"eventCount":2,
        "logMessages":[{"message":{"key":"Card ability"},"raw":"Card ability","kind":"other","cause":{"kind":"hidden"},"action":action}],
        "events":[{"kind":"play","at":1,"side":"runner","id":"deep_dive","uid":"runner1","cause":{"kind":"hidden"},"action":action},
            {"kind":"aside","at":1,"offset":1,"side":"corp","from":"deck","ids":["offworld_office"],"cause":cause,"action":action}],
        "boardReceipts":[{"kind":"clickCost","at":1,"side":"runner","amount":-1,"action":action}],
        "statChanges":[{"stat":"points","side":"runner","from":5,"to":7,"cause":cause,"action":action}],
        "resources":[{"kind":"credits","side":"runner","amount":-2,"owner":"payment","cause":cause,"action":action,
            "source":"Deep Dive","sourceMessage":{"key":"@card","args":{"0":"Deep Dive"}},"sourceId":"deep_dive","sourceUid":"runner1"}],
        "winner":"runner","resultAction":action});
    let mut packed = recorded(original.clone());
    let restored = read(packed.clone());
    for field in [
        "logMessages",
        "events",
        "boardReceipts",
        "statChanges",
        "resources",
        "resultAction",
    ] {
        assert_eq!(restored[field], original[field]);
    }
    let caption = &packed["logMessages"][0];
    for patch in [
        json!({"kind":"hidden"}),
        json!({"kind":"ability"}),
        json!({"uid":null}),
        json!({"id":"unknown"}),
        json!({"key":"short"}),
        json!({"key":"first/play/key"}),
        json!({"private":"original copy"}),
    ] {
        let mut bad = caption.clone();
        bad["action"]
            .as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        assert!(playback::messages::line(bad).is_err());
    }
    let mut bad = caption.clone();
    bad["cause"]["action"] = action;
    assert!(playback::messages::line(bad).is_err());
    packed["logMessages"] = json!([]);
    packed["events"] = json!([]);
    let clipped = read(packed);
    for field in ["boardReceipts", "statChanges", "resources", "resultAction"] {
        assert_eq!(clipped[field], original[field]);
    }
}

// recordedMessages:285
#[test]
fn winning_the_agenda_preserves_the_exact_payment_and_play_in_a_clipped_window() {
    let original = json!({"logCount":0,"log":[],"logMessages":[],"eventCount":14,
        "events":[{"kind":"play","side":"runner","at":0,"id":"deep_dive","uid":"copy1"},
            {"kind":"play","side":"runner","at":0,"id":"deep_dive","uid":"copy2"},
            {"kind":"effect","type":"payment","at":0,"cause":{"kind":"card","id":"deep_dive","uid":"copy2","playEvent":12}},
            {"kind":"steal","side":"runner","at":0,"id":"offworld_office","cause":{"kind":"event","event":13}}],
        "boardReceipts":[{"kind":"clickCost","side":"runner","amount":-1,"event":12,"at":0}],
        "agendaWin":{"source":"offworld_office","previous":5,"event":14},
        "winner":"runner","resultCause":{"kind":"event","event":14}});
    for skip in [0, 2, 4] {
        let mut tail = recorded(original.clone());
        tail["events"].as_array_mut().unwrap().drain(..skip);
        let restored = read(tail);
        assert_eq!(
            restored["events"],
            json!(&original["events"].as_array().unwrap()[skip..])
        );
        for field in ["agendaWin", "resultCause", "boardReceipts"] {
            assert_eq!(restored[field], original[field])
        }
    }
}

// recordedMessages:13
#[test]
fn disclosure_links_keep_their_explicit_event_id_across_clipping_and_legacy_playback() {
    let reveal = json!({"kind":"reveal","side":"runner","at":1,"ids":["mayfly"],"from":"deck","eventId":"zzzzzzzzzzzzzz"});
    let transfer = json!({"kind":"transfer","side":"runner","at":2,"from":"deck","destination":"hand","revealed":true,
        "eventId":"aaaaaaaaaaaaaa","revealEvent":reveal["eventId"]});
    let original = json!({"events":[reveal,transfer],"eventCount":2});
    let restored = read(recorded(original.clone()));
    assert_eq!(restored["events"], original["events"]);
    assert_eq!(
        restored["events"][1]["revealEvent"],
        restored["events"][0]["eventId"]
    );
    let mut expired = transfer.clone();
    expired["revealEvent"] = "bbbbbbbbbbbbbb".into();
    expired["revealAt"] = 1.into();
    let clipped = read(recorded(json!({"events":[reveal,expired],"eventCount":3})));
    assert_eq!(clipped["events"][1], expired);
    assert_ne!(
        clipped["events"][0]["eventId"],
        clipped["events"][1]["revealEvent"]
    );
    let mut legacy = original;
    for e in legacy["events"].as_array_mut().unwrap() {
        e.as_object_mut().unwrap().remove("eventId");
    }
    legacy["events"][1]["revealEvent"] = 1.into();
    assert_eq!(read(recorded(legacy.clone()))["events"], legacy["events"]);
}

// recordedMessages:66
#[test]
fn each_perspective_compacts_its_own_captions_without_exposing_live_controls() {
    let t = ledger::table(
        SYNDICATE,
        json!(["ice_wall"]),
        json!([]),
        json!([{"id":"hq","ice":[{"id":"karuna","rezzed":true}]}]),
        8,
        0,
    );
    let mut seat_views = SIDES.map(|side| board::view(&t.game, side));
    for v in &mut seat_views {
        v["log"] = json!([]);
        v["logCount"] = 0.into();
    }
    let mut views =
        ["corp", "runner", "omni", "public"].map(|s| perspective::project(&seat_views, s).unwrap());
    let corp = &mut views[0];
    let ice = corp["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap()["ice"][0]
        .clone();
    corp["focus"] = ice;
    corp["promptMessage"] =
        json!({"key":"Access {0}","args":{"0":{"key":"@card","args":{"0":"Karunā"}}}});
    corp["prompt"] = "Access Karunā".into();
    let private = "Retired private Corp wording";
    corp["log"] = json!([private]);
    corp["logCount"] = 1.into();
    corp.as_object_mut().unwrap().remove("logMessages");
    let before = views.clone();
    for (i, v) in views.iter().enumerate() {
        let packed = playback::compact(v.clone()).unwrap();
        assert!(
            packed.get("actions").is_none()
                && packed.get("prompt").is_none()
                && packed.get("promptMessage").is_none()
        );
        assert!(packed.get("log").is_none());
        assert!(
            packed["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m.get("raw").is_none())
        );
        if i == 0 {
            assert_eq!(packed["logMessages"][0]["message"]["key"], "@legacy");
            let hq = packed["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "hq")
                .unwrap();
            assert_eq!(hq["label"], "HQ");
            for ice in [&packed["focus"], &hq["ice"][0]] {
                let sub = &ice["subs"][0];
                assert!(
                    sub.get("label").is_none() && sub["labelMessage"].is_object(),
                    "{ice}"
                );
            }
        } else {
            assert!(!packed.to_string().contains(private));
        }
        let restored = read(packed);
        assert_eq!(restored["log"], v["log"]);
        assert_eq!(restored["logCount"], v["logCount"]);
        assert_eq!(restored["actions"], json!([]));
    }
    assert_eq!(views, before);
}

// recordedMessages:366
#[test]
fn a_joint_charge_keeps_one_hidden_member_without_linking_it_to_a_copy() {
    let cause = json!({"kind":"sources","sources":[{"kind":"card","id":"fransofia_ward","uid":"copy1"},{"kind":"hidden"}]});
    let packed =
        recorded(json!({"log":["Card ability"],"logCount":1,"logMessages":[line(&cause)]}));
    assert_eq!(read(packed.clone())["logMessages"][0]["cause"], cause);
    let known = &cause["sources"][0];
    let hidden = &cause["sources"][1];
    for bad in [
        json!([known, hidden, hidden]),
        json!([known,{"kind":"hidden","uid":"secret"}]),
        json!([known,{"kind":"card","id":"fransofia_ward","uid":"copy1","face":99}]),
        json!([known, cause]),
        json!([known]),
    ] {
        let mut line = packed["logMessages"][0].clone();
        line["cause"]["sources"] = bad;
        assert!(playback::messages::line(line).is_err());
    }
}

// spectatorProjection:109
#[test]
fn a_retained_caption_does_not_share_copy_identity_with_another_branch_or_audience() {
    let cause = |uid: &str| json!({"kind":"card","id":"hedge_fund","uid":uid});
    let hidden = json!({"kind":"hidden"});
    let mut entry = line(&cause("first"));
    let snapshot = |private: &Value| {
        ["corp", "runner", "public"].map(|seat| {
            let row = if seat == "corp" {
                private.clone()
            } else {
                line(&hidden)
            };
            recorded(json!({"logCount":1,"log":["Card ability"],"logMessages":[row]}))
        })
    };
    let opening = snapshot(&entry);
    let left = snapshot(&entry);
    entry["cause"] = cause("second");
    let right = snapshot(&entry);
    entry["cause"] = cause("not a valid token");
    // Reject the bad branch at publication. A previously written, corrupt
    // archive must also fail independently when it is opened.
    let invalid = json!({"logCount":1,"log":["Card ability"],"logMessages":[entry],
                         "side":"corp","corp":{},"runner":{}});
    assert!(compact(invalid).is_err());
    let mut bad = right[0].clone();
    bad["logMessages"][0]["cause"] = entry["cause"].clone();
    assert!(expand(&mut bad).is_err());
    for (branch, uid) in [(left, "first"), (right, "second"), (opening, "first")] {
        for (i, board) in branch.into_iter().enumerate() {
            let restored = read(board);
            assert_eq!(
                restored["logMessages"][0]["cause"],
                if i == 0 { cause(uid) } else { hidden.clone() }
            );
        }
    }
}
