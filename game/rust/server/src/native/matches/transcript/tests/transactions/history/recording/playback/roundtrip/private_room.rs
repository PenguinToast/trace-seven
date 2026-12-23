//! A private table crosses two message transports, a restart, a branch
//! and three recording formats. Exercise the same seat throughout.
use super::{compact_views, expand, lines, playback};
use crate::native::testdb::{
    self, Peer, Socket,
    network::{deck, inspect, last_rooms, ready, register},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use trace7_command::Side::{Corp, Runner};

fn gzip(envelope: &Value) -> Value {
    assert_eq!(envelope["encoding"], "gzip");
    let bytes = STANDARD.decode(envelope["data"].as_str().unwrap()).unwrap();
    serde_json::from_reader(GzDecoder::new(&bytes[..])).unwrap()
}

fn listing(id: &Value, at: &Value, status: &str) -> Value {
    let mut row = json!({
        "id":id, "title":"Late night draft", "format":"starter", "private":true, "status":status,
        "lastActiveAt":at, "seats":{}, "identities":{"corp":deck("starter-corp",Corp)["identity"]},
        "viewing":"off","fullInfo":false,"publicFullInfo":false,"allowSpectatorChat":false,
    });
    if status != "open" {
        row["identities"]["runner"] = deck("starter-runner", Runner)["identity"].clone();
    }
    json!([row])
}

async fn race(
    host: &mut Socket,
    other: [&Peer; 2],
) -> (Value, Value, Value, usize, Socket, Socket) {
    let room = host
        .send(
            "room",
            json!({"format":"starter","side":"corp","private":true,"title":"Late night draft"}),
        )
        .await;
    let (mut one, mut two) = (other[0].socket().await, other[1].socket().await);
    let invite = inspect(&mut one, &room).await;
    assert_eq!(invite["seats"]["corp"]["name"], "Player_a");
    let id = last_rooms(&one)[0]["id"].clone();
    assert!(!id.as_str().unwrap().contains(room.as_str().unwrap()));
    assert_eq!(
        *last_rooms(&one),
        listing(&id, &invite["lastActiveAt"], "open")
    );
    one.reject("inspect", json!({"room":id}), "").await;
    one.reject("join", json!({"room":id,"side":"runner"}), "")
        .await;
    let enter = json!({"room":room,"side":"runner"});
    let (a, b) = tokio::join!(
        one.request("join", enter.clone()),
        two.request("join", enter)
    );
    assert_ne!(a["error"].is_null(), b["error"].is_null());
    let (idx, mut player, mut stranger) = if a["error"].is_null() {
        (0, one, two)
    } else {
        (1, two, one)
    };
    let joined = inspect(&mut player, &room).await;
    let push = stranger
        .next(|v| {
            v["lobby"]["rooms"][0]["status"] == "preparing"
                || v["rooms"][0]["status"] == "preparing"
        })
        .await;
    let rows = push.get("rooms").unwrap_or(&push["lobby"]["rooms"]);
    assert_eq!(*rows, listing(&id, &joined["lastActiveAt"], "preparing"));
    let list = deck("starter-corp", Corp);
    register(host, &room, &list).await;
    host.send("ready", json!({"room":room,"ready":true})).await;
    let mut invalid = list.clone();
    invalid["cards"] = json!({});
    host.reject("deck", json!({"room":room,"deck":invalid}), "")
        .await;
    assert_eq!(inspect(host, &room).await["seats"]["corp"]["ready"], true);
    register(host, &room, &list).await;
    assert_eq!(inspect(host, &room).await["seats"]["corp"]["ready"], false);
    assert_eq!(
        inspect(&mut player, &room).await["deck"]["cards"],
        deck("starter-runner", Runner)["cards"]
    );
    let game = ready(host, &mut player, &room).await;
    assert_eq!(inspect(&mut player, &room).await["match"], game);
    player
        .next(|row| {
            let listing = row.get("rooms").unwrap_or(&row["lobby"]["rooms"]);
            listing[0]["id"] == room && listing[0]["match"] == game
        })
        .await;
    stranger
        .reject("inspect", json!({"room":room}), "table unavailable")
        .await;
    stranger.reject("watch", json!({"match":game}), "").await;
    (room, id, game, idx, player, stranger)
}

fn move_request(board: &Value, kind: &str, site: Option<&str>) -> Value {
    let mut frame = Socket::stamp(board);
    let actions = &board["view"]["actions"];
    let chosen = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["kind"] == kind && site.is_none_or(|s| v["server"] == s))
        .unwrap_or_else(|| panic!("missing {kind} {site:?} in {actions}"));
    frame["key"] = chosen["key"].clone();
    frame
}

async fn log(p: &mut Socket, from: &Value) -> Value {
    let mut args = Socket::stamp(from);
    args["structured"] = true.into();
    args["perspective"] = "omni".into();
    p.send("log", args).await
}

fn count(lines: &Value, key: &str) -> usize {
    lines
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["message"]["key"] == key)
        .count()
}

fn hidden_hand(board: &Value) {
    assert!(
        board["runner"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v.get("id").is_none())
    );
}

struct Access {
    opening: Value,
    request: Value,
    revision: Value,
    before: Value,
    log: Value,
}

async fn access(a: &mut Socket, b: &mut Socket, stranger: &mut Socket, game: &Value) -> Access {
    let opening = a.watch(game).await;
    assert!(opening.get("opponentDecklist").is_none());
    hidden_hand(&opening["view"]);
    a.answer(&opening, "keep").await;
    b.play(game, "keep").await;
    let request = move_request(&a.watch(game).await, "credit", None);
    let revision = a.request_id("move", request.clone(), "first-credit").await["value"].clone();
    assert!(revision.is_number());
    let gained = a.watch(game).await;
    assert_eq!(gained["brief"]["revision"], revision);
    assert_eq!(count(&log(a, &gained).await, "Corp gains {credits}"), 1);
    stranger.reject("log", Socket::stamp(&gained), "").await;
    assert_eq!(
        a.request_id("move", request.clone(), "first-credit").await["value"],
        revision
    );
    assert_eq!(a.watch(game).await["undo"], true);
    a.play(game, "undo").await;
    let fork = a.watch(game).await;
    assert_eq!(fork["brief"]["branch"], 1);
    assert_eq!(count(&log(a, &fork).await, "Corp gains {credits}"), 0);
    a.reject("log", Socket::stamp(&gained), "").await;
    a.reject("move", request.clone(), "").await;
    for _ in 0..3 {
        a.play(game, "credit").await;
    }
    a.play(game, "end-turn").await;
    let discard = a.watch(game).await;
    if let Some(first) = discard["view"]["actions"].as_array().unwrap().first() {
        a.answer(&discard, first["kind"].as_str().unwrap()).await;
    }
    let run = move_request(&b.watch(game).await, "run", Some("rd"));
    b.send("move", run).await;
    b.play(game, "continue").await;
    let before = b.watch(game).await;
    assert_eq!(before["view"]["phase"], "access");
    assert!(before["view"]["focus"]["id"].is_string());
    let corp = a.watch(game).await;
    assert!(corp["view"].get("focus").is_none());
    assert_eq!(before["undo"], false);
    let runner_log = log(b, &before).await;
    assert_eq!(count(&runner_log, "Access {card}"), 1);
    assert_eq!(count(&log(a, &corp).await, "Access {card}"), 0);
    Access {
        opening,
        request,
        revision,
        before,
        log: runner_log,
    }
}

fn lobby(p: &Socket) -> &Value {
    p.pending()
        .iter()
        .rev()
        .find_map(|e| e.get("lobby").filter(|v| v["games"].is_array()))
        .unwrap()
}

async fn resume(
    a: &mut Socket,
    b: &mut Socket,
    stranger: &mut Socket,
    room: &Value,
    id: &Value,
    game: &Value,
    state: &Access,
) {
    assert_eq!(b.watch(game).await, state.before);
    stranger
        .reject("inspect", json!({"room":room}), "table unavailable")
        .await;
    let restored = &last_rooms(b)[0];
    assert_eq!(restored["match"], *game);
    assert_eq!(restored["side"], "runner");
    assert!(restored["seats"]["corp"].get("deck").is_none());
    assert_eq!(
        *last_rooms(stranger),
        listing(id, &restored["lastActiveAt"], "playing")
    );
    let brief = &lobby(b)["games"][0];
    assert_eq!(brief["id"], *game);
    let first = &state.opening["view"];
    assert_eq!(
        brief["identities"],
        json!({"corp":first["corp"]["identity"]["id"],"runner":first["runner"]["identity"]["id"]})
    );
    let prior = &state.before["view"];
    assert_eq!(
        brief["score"],
        json!({"turn":prior["turn"],"corp":prior["corp"]["points"],"runner":prior["runner"]["points"]})
    );
    assert!(
        !lobby(stranger)["games"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == *game)
    );
    assert_eq!(log(b, &state.before).await, state.log);
    assert_eq!(
        a.request_id("move", state.request.clone(), "first-credit")
            .await["value"],
        state.revision
    );
    let mut wrong = state.request.clone();
    wrong["key"] = "concede".into();
    assert!(a.request_id("move", wrong, "first-credit").await["error"].is_string());
    b.play(game, "choice").await;
    a.play(game, "concede").await;
}

async fn recording(
    a: &mut Socket,
    b: &mut Socket,
    stranger: &mut Socket,
    game: &Value,
    state: &Access,
) -> Value {
    let read = |side: &str| json!({"match":game,"perspective":side});
    let recorded = a.send("replay", read("corp")).await;
    let compress = |mut args: Value| {
        args["compression"] = "gzip".into();
        args
    };
    for seat in ["corp", "runner", "omni"] {
        let full = match seat {
            "corp" => recorded.clone(),
            "runner" => b.send("replay", read(seat)).await,
            // Omni retains the requesting player's orientation.
            _ => a.send("replay", read(seat)).await,
        };
        let mut args = read(seat);
        args["formatVersion"] = 2.into();
        let bytes = a.send("replay", compress(args.clone())).await;
        assert!(bytes.to_string().len() < full.to_string().len());
        let compact = gzip(&bytes);
        assert_eq!(compact["formatVersion"], 2);
        assert!(compact.get("decisions").is_none());
        assert_eq!(compact["decisionMessages"], full["decisionMessages"]);
        assert_eq!(a.send("replay", args).await, compact);
        let mut views = compact["views"].as_array().unwrap().clone();
        for v in &mut views {
            assert!(v.get("log").is_none() && v.get("prompt").is_none());
            assert!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|a| a.get("label").is_none())
            );
            assert!(
                v["logMessages"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|l| l.get("raw").is_none())
            );
            playback::messages::expand(v).unwrap();
        }
        assert_eq!(Value::Array(views), full["views"]);
        if seat == "omni" {
            assert!(
                !full["views"][0]["runner"]["deckOrder"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
    }
    let mut request = read("corp");
    request["formatVersion"] = 3.into();
    let current = a.send("replay", request.clone()).await;
    assert_eq!(
        gzip(&a.send("replay", compress(request.clone())).await),
        current
    );
    assert_eq!(current["formatVersion"], 3);
    assert_eq!(
        current["deckFormats"],
        json!({"corp":"starter","runner":"starter"})
    );
    for field in ["views", "decisions", "decisionMessages"] {
        assert!(current.get(field).is_none());
    }
    let wire = current.to_string();
    for key in [
        "actions",
        "promptMessage",
        "wireKey",
        "pause",
        "stops",
        "menu",
        "route",
        "deckOrder",
        "input",
        "manualWindows",
    ] {
        assert!(!wire.contains(&format!("\"{key}\":")), "{key}");
    }
    let boards = expand(&current["steps"]);
    assert_eq!(boards, compact_views(&recorded));
    assert!(
        current["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["move"]["actor"] == "runner" && step["move"]["kind"] == "private")
    );
    stranger.reject("replay", request, "").await;
    assert_eq!(
        gzip(&a.send("replay", compress(read("corp"))).await),
        recorded
    );
    let after = a.watch(game).await;
    assert_eq!(
        a.send("log", Socket::stamp(&after)).await,
        Value::Array(lines(&boards))
    );
    assert_eq!(log(b, &state.before).await, state.log);
    let opening = playback::compact(state.opening["view"].clone()).unwrap();
    assert_eq!(boards[0], opening);
    assert!(!recorded.to_string().contains("deckOrder"));
    for view in recorded["views"].as_array().unwrap() {
        assert_eq!(view["actions"], json!([]));
        hidden_hand(view);
    }
    assert_eq!(after["brief"]["shared"], true);
    assert_eq!(b.watch(game).await["brief"]["shared"], true);
    assert_eq!(b.send("replay", read("corp")).await, recorded);
    let mut request = Socket::stamp(&after);
    request["to"] = 0.into();
    a.reject("rewind", request, "shared").await;
    stranger.reject("replay", read("corp"), "").await;
    recorded
}

// tests/server/network.test.ts:182
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn private_table_seat_race_stale_branch_cold_private_access_scoped_replays_and_rematch() {
    testdb::replicas(|_, left, right| {
        Box::pin(async move {
            let owner = left.member("Player_a").await;
            let others = [left.member("Player_b").await, left.member("Player_c").await];
            let mut a = owner.socket().await;
            let (room, id, game, index, mut b, mut stranger) =
                race(&mut a, [&others[0], &others[1]]).await;
            let state = access(&mut a, &mut b, &mut stranger, &game).await;
            drop((a, b, stranger, left));
            let mut a = right.resume(&owner).socket().await;
            let mut b = right.resume(&others[index]).socket().await;
            let mut stranger = right.resume(&others[1 - index]).socket().await;
            resume(&mut a, &mut b, &mut stranger, &room, &id, &game, &state).await;
            let tape = recording(&mut a, &mut b, &mut stranger, &game, &state).await;
            for player in [&mut a, &mut b] {
                let vote = Socket::stamp(&player.watch(&game).await);
                player.send("rematch", vote).await;
            }
            assert_ne!(ready(&mut a, &mut b, &room).await, game);
            assert_ne!(inspect(&mut b, &room).await["match"], game);
            assert_eq!(
                a.send("replay", json!({"match":game,"perspective":"corp"}))
                    .await,
                tape
            );
        })
    })
    .await
}
