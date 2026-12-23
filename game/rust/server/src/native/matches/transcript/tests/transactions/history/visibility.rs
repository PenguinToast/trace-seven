use super::*;
use crate::native::matches::{Match, Point, spectator::watch_for_test, timeline::test_tracks};
use trace7_live::manual::{Location, Rule};

fn watching() -> Match {
    serde_json::from_value(json!({
        "id":"quoted", "room":"room-secret","title":"Table", "at":100, "seed":"central access",
        "revision":0, "branch":0, "head":0, "score":{}, "spectators":true, "allowSpectatorChat":false,
        "messages":[{"side":"corp","text":"chat-secret","n":1,"at":1,"name":"A","owner":"owner-c"}],
        "seats":{"corp":{"name":"A","owner":"owner-c","account":true,"deck":{"format":"puzzle","cards":{"private-list":1}}},
            "runner":{"name":"B","owner":"owner-r","account":false,"deck":{"format":"puzzle","cards":{"second-list":1}}}},
        "watchKey":"board_grant"
    })).unwrap()
}

fn point(previous: &ManualMatch, game: &ManualMatch, journal: &Activity) -> Point {
    let mut events = Events::derive(game, journal);
    events.bind_slots(&Slots::capture(previous));
    let views = SIDES.map(|seat| {
        let mut v = board::view(game, seat);
        events.project(game, seat, Corp, "choice", &mut v);
        v
    });
    let (_, tracks) = test_tracks(game, events, Corp, "choice", &views, None);
    Point {
        progress: None,
        review: None,
        memory: None,
        masked: Default::default(),
        observers: Some(tracks),
        resources: Default::default(),
        cursors: Default::default(),
        anchors: Default::default(),
        frame: binding(game).save_step(game, journal, None).unwrap().1,
        timing: Timing::manual(),
        parent: -1,
        at: Some(100),
        decision: None,
        views,
    }
}

fn visible(m: &Match, game: &ManualMatch, p: &Point) -> Value {
    watch_for_test(
        m,
        game,
        p,
        &json!({"match":"quoted","watchKey":"board_grant"}),
    )
    .unwrap()
}

fn at_action(position: Value) -> Table {
    let mut t = Table::position(position);
    for _ in 0..8 {
        let side = t.game.trusted_game().side;
        let menu = t.game.menu(side);
        if side == Corp && menu.contains(&Action::Credit) {
            return Table::new(t.game);
        }
        assert!(menu.contains(&Action::Continue), "{menu:?}");
        t.apply(Action::Continue);
    }
    panic!("missing Corp action window");
}

fn private_position() -> Value {
    json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":SYNDICATE,"credits":5,"hand":["palisade","hedge_fund","hedge_fund"],"deck":["enigma"]},
        "runner":{"identity":CATALYST,"credits":5,"hand":["sure_gamble","mayfly"],"deck":["diesel"]}
    })
}

fn private_table() -> Table {
    at_action(private_position())
}

// spectatorProjection:25
#[test]
fn public_snapshot_keeps_public_losses_and_gains_while_hiding_both_private_looks() {
    let m = watching();
    let t = Table::position(private_position());
    let mut g = t.game.trusted_game().clone();
    let mut ice = g.corp.hand.remove(0);
    let grip = Source::from(&ice);
    let original = g.handle(&ice);
    g.rotate(&mut ice);
    ice.faceup = false;
    let installed = Source::from(&ice);
    let public_handle = g.handle(&ice);
    g.servers
        .iter_mut()
        .find(|s| s.id == "rd")
        .unwrap()
        .ice
        .push(ice);
    let mut lost = g.runner.hand.remove(0);
    let loss = Source::from(&lost);
    g.rotate(&mut lost);
    lost.faceup = true;
    g.runner.discard.push(lost);
    g.corp.credits += 2;
    let cause = Cause::Card(installed);
    let peek = |side| Fact::Look {
        side,
        deck: Corp,
        ids: vec![trace7_rules::id("enigma").unwrap()],
        public_count: false,
        revealed: false,
    };
    let mut journal = gain_audit::journal([
        (
            Cause::Rule(Rule::Install),
            Fact::Installed {
                card: installed,
                from: Location::Hand,
                hand: Some(grip),
                host: None,
                public: false,
                server: Some("rd".into()),
                click_cost: 0,
                swap: None,
            },
        ),
        (
            cause,
            Fact::Credits(Transaction {
                side: Corp,
                pool: Pool::Credits,
                delta: 2,
                loss: false,
                purpose: None,
            }),
        ),
        (
            cause,
            Fact::Damage {
                kind: DamageType::Net,
                amount: 1,
                lethal: false,
                lost: vec![loss],
                formula: None,
                installed_source: true,
            },
        ),
        (Cause::Rule(Rule::Action), peek(Corp)),
        (Cause::Rule(Rule::Action), peek(Runner)),
    ]);
    for e in &mut journal.events {
        e.origin.public_slot = false;
    }
    let game = ManualMatch::opened(g);
    let p = point(&t.game, &game, &journal);
    let snap = visible(&m, &game, &p);
    assert_eq!(snap["spectator"], json!({"corp":"@A","runner":"Guest · B"}));
    let v = &snap["view"];
    let wire = snap.to_string();
    for secret in [
        "central access",
        "room-secret",
        "owner-c",
        "owner-r",
        "chat-secret",
        &original,
        "palisade",
        "Palisade",
        "Enigma",
        "enigma",
    ] {
        assert!(!wire.contains(secret), "leaked {secret}: {wire}");
    }
    for (side, id, len) in [("corp", SYNDICATE, 2), ("runner", CATALYST, 1)] {
        let hand = v[side]["hand"].as_array().unwrap();
        assert_eq!(hand.len(), len);
        assert!(hand.iter().all(|f|f.get("id").is_none()&&f["uid"].as_str().unwrap().starts_with("hidden-")));
        assert!(v[side].get("deckOrder").is_none());
        assert_eq!(v[side]["identity"]["id"], id);
    }
    assert_eq!(v["actions"], json!([]));
    assert_eq!(
        v["logCount"].as_u64().unwrap() + 1,
        p.views[Runner as usize]["logCount"].as_u64().unwrap()
    );
    let events = v["events"].as_array().unwrap();
    assert_eq!(
        events.iter().find(|e| e["kind"] == "install").unwrap()["uid"],
        public_handle
    );
    assert_eq!(
        events.iter().find(|e| e["kind"] == "damage").unwrap()["lost"],
        json!([{"id":v["runner"]["discard"][0]["id"]}])
    );
    assert_eq!(v["resources"][0]["amount"], 2);
    let mut g = game.trusted_game().clone();
    let ice = g.piece_mut(installed.uid).unwrap();
    ice.rezzed = true;
    ice.faceup = true;
    let next = ManualMatch::opened(g);
    let revealed = visible(&m, &next, &point(&game, &next, &Activity::default()));
    let rd = revealed["view"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "rd")
        .unwrap();
    assert_eq!(rd["ice"][0]["id"], "palisade");
    assert_eq!(visible(&m, &game, &p), snap);
}

// spectatorProjection:82
// spectatorProjection:136
#[test]
fn closing_the_table_revokes_warm_and_reopened_views_without_mutating_the_authenticated_parent() {
    let mut m = watching();
    let mut t = private_table();
    let at = binding(&t.game);
    let (bytes, opening) = at.save_step(&t.game, &Activity::default(), None).unwrap();
    let (before, history) = at
        .resume_step::<Activity>(&at.open_step(&bytes, None).unwrap())
        .unwrap();
    let warm = point(&before, &before, &history);
    let board = visible(&m, &before, &warm);
    assert_eq!(
        board,
        visible(&m, &t.game, &point(&t.game, &t.game, &history))
    );
    let fresh = point(&t.game, &t.game, &Activity::default());
    assert_eq!(warm.views[Corp as usize], fresh.views[Corp as usize]);
    assert_eq!(
        board["view"]["logMessages"],
        warm.perspective("public").unwrap()["logMessages"]
    );
    let state = t.game.trusted_game();
    assert!(
        !board
            .to_string()
            .contains(&state.handle(&state.corp.hand[0]))
    );
    let authorized = warm.views.clone();
    m.settings.insert("spectators".into(), false.into());
    let request = json!({"match":"quoted","watchKey":"board_grant"});
    assert!(watch_for_test(&m, &before, &warm, &request).is_err());
    let (reopened, events) = at.resume_step::<Activity>(&opening).unwrap();
    let cold = point(&before, &reopened, &events);
    assert!(watch_for_test(&m, &reopened, &cold, &request).is_err());
    assert_eq!(cold.views, authorized);
    let index = t
        .game
        .menu(Corp)
        .iter()
        .position(|a| *a == Action::Credit)
        .unwrap();
    t.game.begin_recording();
    t.game.apply(Corp, t.game.revision(), index).unwrap();
    let live = point(&before, &t.game, t.game.trusted_game().activity());
    let next = binding(&t.game);
    let (delta, _) = next
        .save_step(&t.game, t.game.trusted_game().activity(), Some(&opening))
        .unwrap();
    let frame = next.open_step(&delta, Some(&opening)).unwrap();
    assert!(next.open_step(&bytes, Some(&opening)).is_err());
    let mut corrupt = delta.clone();
    *corrupt.last_mut().unwrap() ^= 1;
    assert!(next.open_step(&corrupt, Some(&opening)).is_err());
    let (game, facts) = next.resume_step::<Activity>(&frame).unwrap();
    let child = point(&before, &game, &facts);
    for seat in SIDES {
        assert_eq!(child.views[seat as usize], live.views[seat as usize])
    }
    assert!(watch_for_test(&m, &game, &child, &request).is_err());
    assert_eq!(warm.views, authorized);
    m.settings.insert("spectators".into(), true.into());
    assert_eq!(visible(&m, &before, &warm), board);
}

// recording:27
#[test]
fn a_resumed_identity_shortcut_belongs_to_the_live_corp_offer_and_spends_one_click() {
    let mut t = at_action(json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"hyoubu_institute_absolute_clarity","credits":5,"hand":["palisade"],"deck":["hedge_fund"]},
        "runner":{"identity":CATALYST,"credits":5,"deck":["sure_gamble"]}
    }));
    let mut prior = board::view(&t.game, Corp);
    prior["corp"]
        .as_object_mut()
        .unwrap()
        .remove("identityAbility");
    let m = watching();
    t.game = crate::native::matches::selective::restore(&t.game);
    let reopened = point(&t.game, &t.game, &Activity::default());
    let snapshot = m.snapshot(&t.game, &reopened, Corp);
    let view = &snapshot["view"];
    assert_eq!(view["corp"]["identityAbility"]["clickCost"], 1);
    assert!(prior["corp"]["identityAbility"].is_null());
    let offer = view["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "ability" && a["card"] == view["corp"]["identity"]["uid"])
        .unwrap();
    let i = board::SignedMenu::new(&m, &t.game, Corp)
        .authorize(offer["key"].as_str().unwrap())
        .unwrap();
    t.apply(t.game.menu(Corp)[i].clone());
    assert_eq!(
        t.last()[Corp as usize]["corp"]["clicks"],
        view["corp"]["clicks"].as_i64().unwrap() - 1
    );
}

// recording:50
#[test]
fn translated_reordered_play_offers_authorize_exactly_the_same_move_after_a_cold_restore() {
    let mut t = private_table();
    let m = watching();
    let mut offers = board::menu(&m, &t.game, Corp);
    let index = offers
        .iter()
        .position(|a| a["kind"] == "play" && a["id"] == "hedge_fund")
        .unwrap();
    let selected = t.game.menu(Corp)[index].clone();
    let key = offers[index]["key"].clone();
    offers.reverse();
    for a in &mut offers {
        a["labelMessage"] = json!({"key":"Choisir"});
        a["terms"] = json!({"effect":{"key":"Choose"}});
        a["pickByTitle"] = true.into();
        a["poolAfter"] = 12.into();
    }
    let restored = crate::native::matches::selective::restore(&t.game);
    let reordered = offers.iter().find(|a| a["key"] == key).unwrap();
    let slot = board::SignedMenu::new(&m, &restored, Corp)
        .authorize(reordered["key"].as_str().unwrap())
        .unwrap();
    assert_eq!(restored.menu(Corp)[slot], selected);
    assert_eq!(board::menu(&m, &restored, Corp)[slot]["key"], key);
    t.game = restored;
    t.apply(selected);
    assert_eq!(t.last()[Corp as usize]["corp"]["credits"], 9);
}

// recording:115
#[test]
fn a_rewind_shows_only_the_owners_detail_and_replay_requires_distinct_grants() {
    let mut m = watching();
    let t = private_table();
    m.rewind = Some(
        serde_json::from_value(json!({
            "by":"corp","proposal":"request","to":0,"count":1,"first":1
        }))
        .unwrap(),
    );
    let mut p = point(&t.game, &t.game, &Activity::default());
    let offers = board::menu(&m, &t.game, Corp);
    let index = offers
        .iter()
        .position(|a| a["server"] == "hq" && a["kind"] == "play")
        .unwrap();
    p.views[Corp as usize]["logMessages"] =
        json!([{"message":{"key":"Private log entry"},"raw":"Private log entry"}]);
    crate::native::matches::timeline::Review::from_menu(&t.game, &mut p, index);
    let owner = m.snapshot(&t.game, &p, Corp);
    let other = m.snapshot(&t.game, &p, Runner);
    assert_eq!(
        owner["rewind"]["point"]["labelMessage"],
        offers[index]["labelMessage"]
    );
    assert_eq!(
        other["rewind"]["point"]["labelMessage"],
        json!({"key":"Corp decision"})
    );
    for frame in [&owner, &other] {
        let point = &frame["rewind"]["point"];
        assert!(point.get("label").is_none() && point.get("event").is_none());
        assert!(point["eventMessage"].get("raw").is_none());
    }
    assert_eq!(
        owner["rewind"]["point"]["eventMessage"]["message"]["key"],
        "Private log entry"
    );
    assert!(other["rewind"]["point"].get("event").is_none());
    assert!(other["rewind"]["point"].get("eventMessage").is_none());
    assert!(other["view"]["corp"].get("deckOrder").is_none());
    assert_eq!(other["view"]["actions"], json!([]));
    let mut mixed = p.views.clone();
    mixed[Corp as usize]["runner"]["deckOrder"] = json!(["sure_gamble"]);
    assert!(perspective::project(&mixed, "corp").is_err());
    mixed[Runner as usize] = p.views[Corp as usize].clone();
    mixed[Corp as usize] = p.views[Corp as usize].clone();
    assert!(perspective::project(&mixed, "runner").is_err());
    m.winner = Some(Corp.into());
    m.replay_expires_at = Some(u64::MAX);
    let grants = |v| serde_json::from_value::<crate::native::matches::lifecycle::Votes>(v);
    assert!(grants(json!(["corp", "corp"])).is_err());
    m.shares = grants(json!(["corp"])).unwrap();
    assert_eq!(m.brief(Corp)["shared"], false);
    m.shares = grants(json!(["corp", "runner"])).unwrap();
    assert_eq!(m.brief(Runner)["shared"], true);
}
