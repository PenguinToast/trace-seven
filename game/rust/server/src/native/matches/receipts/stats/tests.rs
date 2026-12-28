use crate::native::matches::{
    SIDES, board,
    events::{Audience, Events, Slots},
    perspective,
};
use serde_json::{Value, json};
use trace7_live::manual::{
    Action, ManualMatch,
    Side::{Corp, Runner},
};

fn fixture(runner: Value, rig: Value, servers: Value) -> ManualMatch {
    with_tags(runner, rig, servers, 0)
}

fn with_tags(runner: Value, rig: Value, servers: Value, tags: u8) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"receipts","target":{"kind":"points"},"side":"runner","clicks":4,
        "runner":{"identity":"the_catalyst_convention_breaker","credits":12,"hand":runner,"tags":tags},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "rig":rig,"servers":servers
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    game
}

fn act(game: &mut ManualMatch, index: usize, kind: &str) -> [Value; 2] {
    let before = Slots::capture(game);
    game.begin_recording();
    game.apply(Runner, game.revision(), index).unwrap();
    let mut events = Events::capture(game);
    events.bind_slots(&before);
    SIDES.map(|s| {
        let mut v = board::view(game, s);
        events.project(game, s, Runner, kind, &mut v);
        v
    })
}
#[test]
fn identity_suppression_is_owned_by_the_public_play_for_every_viewer() {
    let mut game = fixture(
        json!(["direct_access"]),
        json!(["pelangi"]),
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]),
    );
    let g = game.trusted_game();
    let identities = [g.handle(&g.corp.identity), g.handle(&g.runner.identity)];
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    let views = act(&mut game, index, "play");
    for seat in ["corp", "runner", "public", "omni"] {
        let v = perspective::project(&views, seat).unwrap();
        let play = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "play" && e["id"] == "direct_access")
            .unwrap();
        assert_eq!(play["action"]["kind"], "play");
        let changes: Vec<_> = v["statChanges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["stat"] == "suppression")
            .collect();
        assert_eq!(changes.len(), identities.len());
        for (row, uid) in changes.into_iter().zip(&identities) {
            assert_eq!(row["uid"], uid.as_str());
            assert_eq!(row["action"], play["action"]);
            assert_eq!(
                row["cause"],
                json!({"kind":"card","id":"direct_access",
                "uid":play["uid"],"playEvent":play["eventId"]})
            );
        }
    }
}

#[test]
fn delayed_unblank_keeps_the_play_receipt_through_the_post_run_choice() {
    use trace7_rules::runner::Choice;
    let mut game = fixture(json!(["direct_access"]), json!([]), json!([]));
    let mut anchors = Default::default();
    let mut previous = SIDES.map(|seat| board::view(&game, seat));
    let mut played = None;
    for _ in 0..16 {
        let g = game.trusted_game();
        let actor = g.side;
        let options = game.menu(actor);
        let index = options
            .iter()
            .position(|a| match a {
                Action::Play { .. } => played.is_none(),
                Action::Runner(Choice::Run(site)) => site == "archives",
                Action::Answer(true) | Action::Continue => true,
                _ => false,
            })
            .unwrap_or_else(|| panic!("unexpected run choice {options:?}"));
        let kind = match options[index] {
            Action::Play { .. } => "play",
            Action::Continue => "continue",
            _ => "choice",
        };
        let before = Slots::capture(&game);
        game.begin_recording();
        game.apply(actor, game.revision(), index).unwrap();
        let mut events = Events::capture(&game);
        events.bind_slots(&before);
        events.anchors = anchors;
        events.offsets(&previous);
        let mut views = SIDES.map(|seat| board::view(&game, seat));
        anchors = std::array::from_fn(|i| {
            events
                .project(&game, SIDES[i], actor, kind, &mut views[i])
                .anchors
        });
        let v = &views[Runner as usize];
        if kind == "play" {
            played = Some(
                v["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|e| e["kind"] == "play")
                    .unwrap()
                    .clone(),
            );
        } else if let Some(removed) = v["statChanges"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["stat"] == "suppression" && c["to"] == 0)
        {
            let play = played.unwrap();
            assert_eq!(removed["cause"]["playEvent"], play["eventId"]);
            assert_eq!(removed["action"], play["action"]);
            for view in &views {
                let shuffle = view["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|e| e["kind"] == "shuffle")
                    .unwrap();
                assert_eq!(
                    shuffle["cause"],
                    json!({"kind":"card","id":"direct_access"})
                );
                assert!(shuffle.get("action").is_none());
                assert!(shuffle.get("uid").is_none());
            }
            assert!(game.trusted_game().resolving_plays().next().is_none());
            return;
        }
        previous = views;
    }
    panic!("Direct Access did not stop suppressing identities");
}

#[test]
fn an_install_and_core_damage_have_independent_receipts() {
    let mut game = fixture(
        json!(["marrow", "mayfly", "sure_gamble"]),
        json!([]),
        json!([]),
    );
    let card = game.trusted_game().runner.hand[0].uid;
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Install { uid, .. } if *uid == card))
        .unwrap();
    let views = act(&mut game, index, "play");
    for seat in ["corp", "runner", "public", "omni"] {
        let v = perspective::project(&views, seat).unwrap();
        let (entries, stats) = (
            v["events"].as_array().unwrap(),
            v["statChanges"].as_array().unwrap(),
        );
        let install = entries.iter().find(|e| e["kind"] == "install").unwrap()["eventId"]
            .as_str()
            .unwrap();
        let damage = entries.iter().find(|e| e["kind"] == "damage").unwrap()["eventId"]
            .as_str()
            .unwrap();
        assert!(
            v["boardReceipts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|receipt| {
                    receipt["kind"] == "clickCost"
                        && receipt["amount"] == -1
                        && receipt["event"] == install
                })
        );
        assert_eq!(
            stats[0],
            json!({"stat":"handSize","side":"runner","from":5,"to":8,"cause":{"kind":"event","event":install}})
        );
        assert_eq!(stats[1]["from"], 8);
        assert_eq!(stats[1]["to"], 7);
        assert_eq!(stats[1]["cause"], json!({"kind":"event","event":damage}));
        assert_eq!(stats[1]["action"]["id"], "marrow");
        assert_eq!(
            stats[2],
            json!({"stat":"maxMemory","side":"runner","from":4,"to":5,"cause":{"kind":"event","event":install}})
        );
    }
}

#[test]
fn the_run_toll_belongs_to_the_charging_copy() {
    let mut game = fixture(
        json!(["sure_gamble"]),
        json!(["beatriz_friere_gonzalez"]),
        json!([{"id":"hq","root":[{"id":"cold_site_server","rezzed":true,"counters":{"power":2}}]},
            {"id":"rd","root":[{"id":"cold_site_server","rezzed":true,"counters":{"power":2}}]}]),
    );
    let g = game.trusted_game();
    let card = &g.rig[0];
    let tax = &g.server("hq").unwrap().root[0];
    let source = |p: &trace7_live::manual::Piece| json!({"uid":g.handle(p),"id":p.id.name()});
    let first = source(card);
    let second = source(tax);
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| matches!(a,Action::Ability{uid,..} if *uid==card.uid))
        .unwrap();
    let start = act(&mut game, index, "ability");
    let spectator = perspective::project(&start, "public").unwrap();
    assert_eq!(
        spectator["clickChanges"],
        start[Corp as usize]["clickChanges"]
    );
    assert_eq!(
        start[Corp as usize]["clickChanges"],
        json!([{"side":"runner","before":4,"amount":-2,"source":first}])
    );
    let paid = act(&mut game, 0, "choice");
    for seat in ["corp", "runner", "public", "omni"] {
        let view = perspective::project(&paid, seat).unwrap();
        assert_eq!(view["runner"]["clicks"], 0);
        assert_eq!(view["runSource"]["uid"], first["uid"]);
        assert_eq!(
            view["clickChanges"],
            json!([{"side":"runner","before":2,"amount":-2,"source":second}])
        );
    }
    // A still-running instruction can outlive its source. The new slot
    // must stay hidden, even if both players knew the previous print.
    let mut g = game.trusted_game().clone();
    let mut source = g.rig.remove(0);
    assert_eq!(g.run.as_ref().unwrap().source, Some(source.uid));
    g.rotate(&mut source);
    g.runner.hand.push(source);
    let after = SIDES.map(|seat| trace7_live::manual::view::recorded(&g, seat));
    assert!(after.iter().all(|v| v.get("runSource").is_none()));
    let shared = perspective::project(&after, "public").unwrap();
    assert!(shared.get("runSource").is_none());
}

#[test]
fn removing_a_tag_does_not_publish_a_hidden_agenda_requirement() {
    let mut game = with_tags(
        json!([]),
        json!([]),
        json!([{"id":"remote1","root":["freedom_of_information"]}]),
        1,
    );
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::RemoveTag)
        .unwrap();
    let g = game.trusted_game();
    let agenda = g.handle(&g.server("remote1").unwrap().root[0]);
    let before = Slots::capture(&game);
    let views = act(&mut game, index, "remove-tag");
    // A playback observer is projected from either seat's base state.
    // Both must be safe even before combining the two seat projections.
    let mut events = Events::capture(&game);
    events.bind_slots(&before);
    for base in SIDES {
        for (audience, permitted) in [(Audience::Public, false), (Audience::Omniscient, true)] {
            events.audience = audience;
            let mut observed = json!({});
            events.project(&game, base, Runner, "remove-tag", &mut observed);
            let changes = observed["statChanges"].as_array().unwrap();
            assert_eq!(changes.len(), usize::from(permitted));
            if permitted {
                assert_eq!(changes[0]["cause"]["id"], "freedom_of_information");
            }
        }
    }
    for seat in ["corp", "omni"] {
        let v = perspective::project(&views, seat).unwrap();
        let change = &v["statChanges"][0];
        assert_eq!(change["stat"], "advancement");
        assert_eq!(change["uid"], agenda);
        assert_eq!(change["cause"]["kind"], "card");
        assert_eq!(change["from"], 3);
        assert_eq!(change["to"], 4);
        assert_eq!(change["cause"]["id"], "freedom_of_information");
    }
    for seat in ["runner", "public"] {
        assert_eq!(
            perspective::project(&views, seat).unwrap()["statChanges"],
            json!([])
        );
    }
}

#[test]
fn an_attachment_owns_the_loss_of_ice_text() {
    for (ice, site) in [("palisade", "remote1"), ("winchester", "hq")] {
        let mut game = fixture(
            json!(["hush"]),
            json!([]),
            json!([{"id":site,"ice":[{"id":ice,"rezzed":true}]}]),
        );
        let g = game.trusted_game();
        let target = g.handle(&g.server(site).unwrap().ice[0]);
        let index = game
            .menu(Runner)
            .iter()
            .position(|a| matches!(a, Action::Install { .. }))
            .unwrap();
        let mut views = act(&mut game, index, "play");
        if game.trusted_game().rig.is_empty() {
            let pick = game
                .menu(Runner)
                .iter()
                .position(|a| matches!(a, Action::Runner(_)))
                .unwrap();
            views = act(&mut game, pick, "choice");
        }
        let g = game.trusted_game();
        let source = g.handle(&g.rig[0]);
        for seat in ["corp", "runner", "public"] {
            let v = perspective::project(&views, seat).unwrap();
            let mut changes = v["statChanges"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["uid"] == target);
            let change = changes.next().unwrap();
            assert!(changes.next().is_none());
            assert_eq!(
                change["cause"],
                json!({"kind":"card","id":"hush","uid":source})
            );
            if ice == "palisade" {
                assert_eq!(change["stat"], "strength");
                assert_eq!(change["from"], 4);
                assert_eq!(change["to"], 2);
            } else {
                assert_eq!(change["stat"], "subroutines");
                let prior = change["from"].as_array().unwrap();
                assert_eq!(prior.len(), 3);
                assert_eq!(change["to"], Value::Array(prior[..2].to_vec()));
                assert_eq!(change["previousRows"], json!([0, 1]));
            }
        }
    }
}

#[test]
fn moving_advancement_names_the_ability_without_exposing_its_hidden_donor() {
    let opening = ManualMatch::from_puzzle(&json!({
        "id":"counter-donor","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[
            {"id":"remote1","root":[{"id":"hearts_and_minds","rezzed":true}]},
            {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":1}}]},
            {"id":"remote3","root":["urtica_cipher"]}
        ]
    }))
    .unwrap();
    let mut g = opening.trusted_game().clone();
    let [hearts, donor, target] =
        ["remote1", "remote2", "remote3"].map(|id| g.server(id).unwrap().root[0].uid);
    g.phase = trace7_rules::Phase::Start;
    g.objective = None;
    let mut game = ManualMatch::opened(g);
    let before = Slots::capture(&game);
    game.begin_recording();
    for _ in 0..10 {
        let g = game.trusted_game();
        if g.piece(target).unwrap().advancement == 2 {
            break;
        }
        let side = g.side;
        let menu = game.menu(side);
        let index = [
            Action::Select(target),
            Action::Select(donor),
            Action::Answer(true),
            Action::Continue,
        ]
        .iter()
        .find_map(|pick| menu.iter().position(|a| a == pick))
        .unwrap_or_else(|| panic!("unexpected start choice {menu:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    let g = game.trusted_game();
    assert_eq!(g.piece(target).unwrap().advancement, 2);
    assert_eq!(g.piece(donor).unwrap().advancement, 0);
    let mut events = Events::capture(&game);
    events.bind_slots(&before);
    for side in SIDES {
        let mut view = board::view(&game, side);
        events.project(&game, side, Corp, "choice", &mut view);
        let mut from = json!({"uid":g.uid(donor)});
        if side == Corp {
            from["id"] = "offworld_office".into();
        } else {
            assert!(!view["logMessages"].to_string().contains("offworld_office"));
        }
        assert_eq!(
            view["advancements"],
            json!([
                {"uid":g.uid(target),"amount":1,"source":from},
                {"uid":g.uid(target),"amount":1,"source":{"uid":g.uid(hearts),"id":"hearts_and_minds"}}
            ])
        );
        let moved: Vec<_> = view["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["counter"] == "advancement")
            .collect();
        assert_eq!(moved.len(), 3);
        assert_eq!(moved[0]["action"]["id"], "hearts_and_minds");
        assert_ne!(moved[0]["event"], moved[2]["event"]);
        for (row, uid, amount) in [(moved[0], target, 1), (moved[1], donor, -1)] {
            assert_eq!(
                row,
                &json!({"kind":"counter","counter":"advancement","uid":g.uid(uid),"amount":amount,
                    "event":moved[0]["event"],"at":moved[0]["at"],"action":moved[0]["action"]})
            );
        }
    }
}

#[test]
fn basic_tag_removal_and_a_triggered_refund_have_separate_owners() {
    let mut game = with_tags(
        json!([]),
        json!(["valentina_ferreira_carvalho"]),
        json!([]),
        1,
    );
    let index = game
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::RemoveTag)
        .unwrap();
    let g = game.trusted_game();
    let refund = &g.rig[0];
    let handle = g.handle(refund);
    let title = refund.id.card().title.as_str();
    let views = act(&mut game, index, "remove-tag");
    for v in views {
        let [paid, removed, gain] = v["resources"].as_array().unwrap().as_slice() else {
            panic!("unexpected ledger {}", v["resources"])
        };
        for (row, kind, amount) in [
            (paid, "credits", -2),
            (removed, "tags", -1),
            (gain, "credits", 1),
        ] {
            assert_eq!(row["kind"], kind);
            assert_eq!(row["amount"], amount);
            assert_eq!(row["side"], "runner");
            assert_eq!(row["cause"]["kind"], "event");
            let event = v["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["eventId"] == row["cause"]["event"])
                .unwrap();
            assert_eq!(event["at"], row["owner"]);
            assert_eq!(event["action"], row["action"]);
        }
        for row in [paid, removed] {
            assert_eq!(row["source"], "Remove tag");
            assert_eq!(row["sourceMessage"], json!({"key":"Remove tag"}));
            assert_eq!(row["owner"], v["events"][0]["at"]);
            assert_eq!(row["cause"]["event"], v["events"][0]["eventId"]);
        }
        assert_eq!(v["log"][0], "Runner removes 1 tag · 1 click and 2 credits");
        assert_eq!(paid["reason"], "paid");
        assert_eq!(gain["sourceId"], "valentina_ferreira_carvalho");
        assert_eq!(gain["sourceUid"], handle);
        assert_eq!(gain["source"], title);
        assert_eq!(
            gain["sourceMessage"],
            json!({"key":"@card","args":{"0":title}})
        );
        assert_eq!(gain["owner"], v["events"][1]["at"]);
        assert_ne!(gain["owner"], removed["owner"]);
        assert_eq!(v["log"][1], format!("Runner gains 1 credit · {title}"));
    }
}

#[test]
fn retained_modifier_names_a_play_only_when_its_invocation_is_unambiguous() {
    use super::super::{Link, Writer};
    use trace7_live::manual::{Activity, Cause, EventId, Origin, Receipt, Source};
    let game = fixture(json!(["direct_access"]), json!([]), json!([]));
    let g = game.trusted_game();
    let source = Source::from(&g.runner.hand[0]);
    let activation = |invocation| Origin {
        invocation,
        public_slot: true,
        cause: Cause::Play(source),
        face: 0,
    };
    let activity = Activity::default();
    let mut events = Events::derive(&game, &activity);
    events.after.plays.push(activation(7));
    for invocation in [7, 8] {
        // The same observed play in both samples is one invocation. A
        // second play of that copy must not borrow the first anchor.
        events.after.plays.push(activation(invocation));
        let mut writer = Writer::new(g, "choice", &events, Runner);
        let link = Link {
            id: EventId::from_raw(4),
            at: 2,
            ordinal: 3,
        };
        writer
            .report
            .links
            .active
            .insert(Receipt::Invocation(7), link);
        let mut row = json!({});
        let cause = writer.stat_source(&mut row, source);
        assert_eq!(cause["uid"], g.journal_handle(source));
        if invocation == 7 {
            assert_eq!(cause["playEvent"], link.reference(g));
            assert_eq!(row["action"]["key"], g.journal_action(7));
        } else {
            assert!(cause.get("playEvent").is_none());
            assert!(row.get("action").is_none());
        }
    }
}
