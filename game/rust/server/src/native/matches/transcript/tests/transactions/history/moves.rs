use super::*;
use crate::native::matches::playback;

// historicalAgendas: Glenn Station holds and returns a private HQ card
// independently of a public condition. Reopen at every priority and pick.
#[test]
fn scored_host_receipt_discloses_only_the_matching_private_hand_slot() {
    for secret in ["mca_informant", "ice_wall"] {
        check_private_storage(secret);
    }
}

fn check_private_storage(secret: &str) {
    let mut t = Table::position(json!({
        "id":"scored-storage","target":{"kind":"points"},"side":"runner","turns":2,"clicks":1,
        "corp":{"identity":SYNDICATE,"hand":[secret,secret],"scored":["glenn_station"],
                "deck":["hedge_fund","hedge_fund"],"credits":5},
        "runner":{"identity":CATALYST,"hand":["political_graffiti"],"credits":5}
    }));
    t.smart();
    let station = t.game.trusted_game().corp.scored[0].uid;
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::EndTurn);
    assert_eq!(t.game.trusted_game().corp.points, 1);
    assert_eq!(t.game.trusted_game().hosted[0].host, Some(station));
    for seat in ["corp", "runner", "public", "omni"] {
        // Moving a card onto the host and changing the host's score have
        // distinct causes, even when they happen during the same play.
        let changes = history(&t, seat, "statChanges");
        let penalty = changes.iter().find(|s| s["stat"] == "points").unwrap();
        assert_eq!(
            penalty["cause"],
            json!({"kind":"card","id":"political_graffiti"})
        );
        assert_eq!(penalty["from"], 2);
        assert_eq!(penalty["to"], 1);
        let events = history(&t, seat, "events");
        let movements = history(&t, seat, "boardReceipts");
        let hosting = movements.iter().find(|m| m["kind"] == "move").unwrap();
        let announcement = events
            .iter()
            .find(|e| e["eventId"] == hosting["event"])
            .unwrap();
        assert_eq!(announcement["cause"]["id"], "glenn_station");
        assert!(announcement.get("action").is_none());
    }
    let activate = |a: &Action| matches!(a, Action::Ability { uid, .. } if *uid == station);
    t.choose(activate);
    let g = t.game.trusted_game();
    let selected = &g.corp.hand[1];
    let old = g.handle(selected);
    let uid = selected.uid;
    t.step(Action::Select(uid));
    let g = t.game.trusted_game();
    let slot = g.handle(g.piece(uid).unwrap());
    assert_ne!(slot, old);
    for seat in ["corp", "runner", "public", "omni"] {
        let frame = t.frames.last().unwrap().view(seat);
        for board in [&frame, &playback::compact(frame.clone()).unwrap()] {
            let agenda = &board["corp"]["scored"][0];
            assert_eq!(agenda["points"], 1);
            let conditions = agenda["hosted"].as_array().unwrap();
            assert_eq!(conditions.len(), 2);
            let graffiti = conditions
                .iter()
                .find(|f| f["id"] == "political_graffiti")
                .unwrap();
            assert_eq!(graffiti["hostedCondition"], true);
            assert_eq!(graffiti["pointsModifier"], -1);
            let held = conditions.iter().find(|f| f["uid"] == slot).unwrap();
            assert_eq!(held["hostedState"], "held");
            assert!(held.get("hostedCondition").is_none() && held.get("pointsModifier").is_none());
            let movement = board["boardReceipts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["kind"] == "move" && r["uid"] == slot)
                .unwrap();
            assert_eq!(movement["host"], agenda["uid"]);
            let event = board["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["eventId"] == movement["event"])
                .unwrap();
            assert_eq!(event["type"], "board");
            assert_eq!(event["cause"]["uid"], agenda["uid"]);
            if matches!(seat, "corp" | "omni") {
                assert_eq!(held["id"], secret);
                assert_eq!(movement["fromHand"], json!({"side":"corp","uid":old}));
            } else {
                assert_eq!(held["hostedSide"], "corp");
                assert!(movement.get("fromHand").is_none());
                assert!(!board.to_string().contains(&old) && !board.to_string().contains(secret));
            }
        }
    }
    t.choose(activate);
    let g = t.game.trusted_game();
    let hand = g.handle(g.corp.hand.iter().find(|p| p.uid == uid).unwrap());
    assert!(hand != slot && hand != old);
    for seat in ["corp", "runner", "public", "omni"] {
        let frame = t.frames.last().unwrap().view(seat);
        for board in [&frame, &playback::compact(frame.clone()).unwrap()] {
            let returned = board["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["kind"] == "return")
                .unwrap();
            assert_eq!(returned["uid"], slot);
            assert_eq!(returned["destination"], "hand");
            assert_eq!(returned["cause"]["id"], "glenn_station");
            assert_eq!(returned["action"]["kind"], "ability");
            let caption = board["logMessages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["message"]["key"] == "{card} returned {card2} to {server}")
                .unwrap();
            assert_eq!(caption["action"], returned["action"]);
            if matches!(seat, "corp" | "omni") {
                assert_eq!(returned["id"], secret);
                assert_eq!(returned["handUid"], hand);
            } else {
                assert!(returned.get("id").is_none() && returned.get("handUid").is_none());
                assert_eq!(
                    caption["message"]["args"]["card2"]["key"],
                    "a facedown card"
                );
                assert!(!board.to_string().contains(&hand) && !board.to_string().contains(secret));
            }
        }
    }
    assert_eq!(g.corp.points, 1);
    assert_eq!(
        t.last()[0]["corp"]["scored"][0]["hosted"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn private_grip_host_preserves_the_selected_slot_across_the_replacement_draw() {
    let mut t = Table::position(json!({
        "id":"grip-storage","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":SYNDICATE,"credits":5},
        "runner":{"identity":CATALYST,"hand":["read_write_share","diesel","diesel"],
                  "deck":["sure_gamble"],"credits":5}
    }));
    t.choose(|a| matches!(a, Action::Install { .. }));
    let g = t.game.trusted_game();
    let target = g.runner.hand.last().unwrap();
    let old = g.handle(target);
    let selected = target.uid;
    t.step(Action::Runner(Choice::Pick(selected)));
    let g = t.game.trusted_game();
    let held = g.handle(g.piece(selected).unwrap());
    assert_ne!(held, old);
    assert_eq!(g.runner.hand.last().unwrap().id.name(), "sure_gamble");
    for seat in ["runner", "corp", "public", "omni"] {
        let frame = t.frames.last().unwrap().view(seat);
        let receipt = frame["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == "move" && r["uid"] == held)
            .unwrap();
        let events = frame["events"].as_array().unwrap();
        let at = events
            .iter()
            .position(|e| e["eventId"] == receipt["event"])
            .unwrap();
        assert!(events[at + 1..].iter().any(|e| e["kind"] == "draw"));
        if matches!(seat, "runner" | "omni") {
            assert_eq!(receipt["fromHand"], json!({"side":"runner","uid":old}));
        } else {
            assert!(receipt.get("fromHand").is_none());
            assert!(!frame.to_string().contains(&old) && !frame.to_string().contains("diesel"));
        }
    }
}

// playbackMove:11
#[test]
fn hosted_install_uses_the_new_copy_handle_and_keeps_the_source_hand_private() {
    const HOST: &str = "full_immersion_recstudio";
    const ASSET: &str = "hostile_takeover";
    let mut t = Table::position(json!({
        "id":"hosted-replay","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":SYNDICATE,"hand":[ASSET],"deck":["hedge_fund"],"credits":10},
        "runner":{"identity":CATALYST,"hand":[],"credits":5},
        "servers":[{"id":"remote1","root":[{"id":HOST,"rezzed":true}]}]
    }));
    while !t
        .game
        .menu(Corp)
        .iter()
        .any(|a| matches!(a, Action::Install { .. }))
    {
        t.apply(Action::Continue);
    }
    let g = t.game.trusted_game();
    let p = &g.corp.hand[0];
    let old = g.handle(p);
    let child = p.uid;
    let host = &g.server("remote1").unwrap().root[0];
    let holder = g.handle(host);
    let parent = host.uid;
    t.choose(|a| matches!(a,Action::Install{uid,server:Some(key),..} if *uid==child && *key == format!("host/{holder}")));
    let g = t.game.trusted_game();
    let installed = g.piece(child).unwrap();
    assert_eq!(installed.host, Some(parent));
    let current = g.handle(installed);
    assert_ne!(current, old);
    for seat in ["corp", "runner", "public", "omni"] {
        let frame = t.frames.last().unwrap().view(seat);
        let event = frame["events"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|e| e["kind"] == "install")
            .unwrap();
        let owner = matches!(seat, "corp" | "omni");
        assert_eq!(event["uid"], current, "{seat} {event}");
        assert_eq!(event["host"], holder, "{seat} {event}");
        assert_eq!(event["zone"], "hand");
        assert_eq!(event["handUid"].as_str(), owner.then_some(old.as_str()));
        assert_eq!(event["id"].as_str(), owner.then_some(ASSET));
        if !owner {
            assert!(!frame.to_string().contains(&old) && !frame.to_string().contains(ASSET));
            let compact = playback::compact(frame).unwrap();
            let host = compact["servers"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["root"].as_array().into_iter().flatten())
                .find(|c| c["uid"] == holder)
                .unwrap();
            let hidden = &host["hosted"][0];
            assert_eq!(hidden["hostedSide"], "corp");
            assert!(hidden.get("id").is_none() && hidden.get("seenId").is_none());
        }
    }
}
