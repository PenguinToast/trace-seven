mod invitations;

use super::*;
use crate::native::{matches::perspective::printings, testdb::Socket};

// spectating:14
#[test]
fn only_physical_disclosures_can_select_an_edition_including_a_transient_reveal() {
    let pins = json!({"hedge_fund":"01110","sure_gamble":"01050","matryoshka":"33094/2"});
    let mut snapshot = json!({"view":{"prompt":"Sure Gamble","choices":[{"id":"sure_gamble","source":"s","effect":"Protection"}],
        "servers":[{"id":"hq","label":"HQ","ice":[{"uid":"slot"}],"root":[]}]}});
    assert_eq!(printings([Some(&pins), None], &snapshot), json!({}));
    assert!(printings([None, None], &snapshot).is_null());
    snapshot["view"]["focus"] = json!({"uid":"access","seenId":"hedge_fund"});
    snapshot["view"]["rig"] = json!([{"uid":"host","hosted":[{"uid":"copy","id":"matryoshka"}]}]);
    snapshot["view"]["events"] =
        json!([{"at":0,"kind":"reveal","side":"runner","ids":["sure_gamble"]}]);
    assert_eq!(printings([Some(&pins), None], &snapshot), pins);
}

fn patch(mut fields: Value, extra: Value) -> Value {
    fields
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    fields
}

async fn create(c: &Peer, r: &Peer, policy: &Value) -> String {
    let room = c
        .send(
            "room",
            patch(json!({"format":"starter","side":"corp"}), policy.clone()),
        )
        .await;
    r.send("join", json!({"room":room,"side":"runner"})).await;
    room.as_str().unwrap().to_owned()
}

async fn ready(c: &Peer, r: &Peer, room: &str, policy: &Value) -> Session {
    for player in [c, r] {
        player
            .send(
                "ready",
                patch(json!({"room":room,"ready":true}), policy.clone()),
            )
            .await;
    }
    Session(
        c.send("inspect", json!({"room":room})).await["match"]
            .as_str()
            .unwrap()
            .to_owned(),
    )
}

pub(super) async fn table(c: &Peer, r: &Peer, policy: Value) -> Session {
    ready(c, r, &create(c, r, &policy).await, &policy).await
}

async fn play(s: &Session, socket: &mut Socket, kind: &str) {
    let frame = socket.send("watch", json!({"match":s.0})).await;
    socket
        .send(
            "move",
            s.stamp(&frame, json!({"key":Session::key(&frame,kind)})),
        )
        .await;
}

fn hand(frame: &Value, seat: &str, known: bool) {
    let cards = frame["view"][seat]["hand"].as_array().unwrap();
    assert!(!cards.is_empty());
    assert!(
        cards.iter().all(|p| p["id"].is_string() == known),
        "{seat} {cards:?}"
    );
}

fn expanded_messages(board: &Value) -> Vec<Value> {
    board["logMessages"]
        .as_array()
        .unwrap()
        .iter()
        .cloned()
        .map(|line| crate::native::matches::playback::messages::line(line).unwrap())
        .collect()
}

fn readonly(board: &Value) {
    assert_eq!(board["view"]["actions"], json!([]));
    for key in ["fullKey", "watchKey"] {
        assert!(board.get(key).is_none());
    }
}

// spectating:43
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn two_seat_tabs_get_the_same_actions_but_coaching_is_specific_to_each_socket() {
    testdb::replicas(|_, node, _| async move {
        let c = node.peer("tabcorp").await;
        let r = node.peer("tabrunner").await;
        let v = node.peer("tabguest").await;
        let s = table(
            &c,
            &r,
            json!({"private":true,"spectators":true,"fullInfo":true}),
        )
        .await;
        let grants = s.watch(&c).await;
        let mut cs = c.socket().await;
        let mut runner = r.socket().await;
        let mut tab = r.socket().await;
        let mut guest = v.socket().await;
        let mut coach = v.socket().await;
        guest
            .send(
                "spectate",
                json!({"match":s.0,"watchKey":grants["watchKey"]}),
            )
            .await;
        let permission = json!({"match":s.0,"fullKey":grants["fullKey"],"perspective":"runner"});
        coach.send("spectate", permission.clone()).await;
        play(&s, &mut cs, "keep").await;
        let seat = runner.revision(&s.0, 1).await;
        assert_eq!(tab.revision(&s.0, 1).await, seat);
        assert!(
            seat["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["kind"] == "keep")
        );
        for (p, perspective) in [(&mut guest, "public"), (&mut coach, "runner")] {
            let board = p.revision(&s.0, 1).await;
            assert_eq!(board["perspective"], perspective);
            hand(&board, "runner", perspective == "runner");
            hand(&board, "corp", false);
            readonly(&board);
        }
        play(&s, &mut runner, "keep").await;
        assert!(s.watch(&r).await["view"]["unavailable"].is_object());
        let renewed = coach.send("spectate", permission).await;
        for k in ["unavailable", "nextUnavailable"] {
            assert!(renewed["view"].get(k).is_none());
        }
    })
    .await;
}

// spectating:76
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn session_loss_and_same_transaction_invitation_revocation_block_future_private_pushes() {
    testdb::replicas(|db,node,_|async move{
        let c=node.peer("authcorp").await;
        let r=node.peer("authrunner").await;
        let mut coach=node.peer("authcoach").await.socket().await;
        let mut viewer=node.peer("authviewer").await.socket().await;
        let s=table(&c,&r,json!({"private":true,"spectators":true,"fullInfo":true})).await;
        let full=s.watch(&c).await["fullKey"].clone();
        for p in [&mut coach,&mut viewer]{
            p.send("spectate",json!({"match":s.0,"fullKey":full,"perspective":"omni"})).await;
        }
        db.execute("DELETE FROM sessions WHERE owner='authcoach'",&[]).await.unwrap();
        play(&s,&mut c.socket().await,"keep").await;
        assert_eq!(coach.next(|v|v.get("close").is_some()).await["close"],4001);
        assert_eq!(viewer.revision(&s.0,1).await["perspective"],"omni");
        db.batch_execute("CREATE FUNCTION revoke_invitation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
            UPDATE native_matches SET data=data - 'fullKey';
            RETURN NEW; END $$;
            CREATE TRIGGER revoke_invitation AFTER INSERT ON receipts FOR EACH ROW EXECUTE FUNCTION revoke_invitation()").await.unwrap();
        play(&s,&mut r.socket().await,"keep").await;
        viewer.next(|v|v["viewingClosed"]==s.0).await;
        assert!(coach.snapshots().chain(viewer.snapshots()).all(|v|v["brief"]["revision"]==0));
    }).await;
}

async fn inspect(p: &Peer, room: &str) -> Value {
    p.send("inspect", json!({"room":room})).await
}

async fn rematch(s: &Session, c: &Peer, r: &Peer, op: &str) {
    for p in [c, r] {
        p.send(op, s.stamp(&s.watch(p).await, json!({}))).await;
    }
}

// spectating:112
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn ready_art_is_authorized_once_and_a_seat_swap_changes_only_the_new_deal() {
    testdb::replicas(|db,node,_|async move{
        let c=node.peer("artcorp").await;
        let r=node.peer("artrunner").await;
        let viewer=node.peer("artguest").await;
        let policy=json!({"private":true,"spectators":true,"fullInfo":true});
        let room=create(&c,&r,&policy).await;
        let setup=patch(json!({"room":room,"ready":true}),policy);
        let original=json!({"corp":"Orbit","runner":"Koi"});
        c.reject("ready",patch(setup.clone(),json!({"cardBack":"https://example.org/custom.webp"})),"card back").await;
        let corp=json!({"hedge_fund":"Bull market","sure_gamble":"Chip toss","superdeep_borehole":"Molten core","vulture_fund":"Carrion wings","end_of_the_line":"Polar night"});
        let runner=json!({"hedge_fund":"Vault lock","sure_gamble":"High cards","creative_commission":"Spray paint","wildcat_strike":"Picket line","jeitinho":"Switchblade","chastushka":"Shattered glass"});
        let animations=json!({"corp":corp,"runner":runner});
        let corp_pins=json!({"hedge_fund":"01110"});
        let runner_pins=json!({"sure_gamble":"01050"});
        db.batch_execute("INSERT INTO player_rewards VALUES
        ('artcorp','bull_run'),('artcorp','all_in'),('artcorp','rock_bottom'),('artcorp','junk_bonds'),('artcorp','cold_calculation'),
        ('artrunner','triple_lock'),('artrunner','full_house'),('artrunner','full_palette'),('artrunner','nothing_to_lose'),('artrunner','hat_trick'),('artrunner','burn_after_reading')").await.unwrap();
        let field=patch(setup.clone(),json!({"cardBack":"Orbit","printings":{"hedge_fund":"01110","sure_gamble":"30030"}}));
        c.reject("ready",patch(field.clone(),json!({"printings":{"hedge_fund":"01050"}})),"artwork").await;
        c.reject("ready",patch(field.clone(),json!({"cardAnimations":patch(corp.clone(),json!({"hidden":"Chip toss"}))})),"card animation").await;
        c.send("ready",patch(field.clone(),json!({"cardAnimations":runner}))).await;
        assert!(inspect(&r,&room).await["seats"]["corp"].get("cardAnimations").is_none());
        let quoted=patch(field,json!({"cardAnimations":corp}));
        c.send("ready",quoted.clone()).await;
        c.reject("ready",quoted,"already ready").await;
        let opponent=inspect(&r,&room).await;
        assert_eq!(opponent["seats"]["corp"]["cardAnimations"],corp);
        assert_eq!(opponent["seats"]["corp"]["cardBack"],"Orbit");
        assert_eq!(inspect(&c,&room).await["readyPrintings"],corp_pins);
        assert!(opponent.get("readyPrintings").is_none());
        r.send("ready",patch(setup.clone(),json!({"side":"corp","cardBack":"Koi","cardAnimations":runner,
            "printings":{"sure_gamble":"01050","hedge_fund":"30075","matryoshka":"33094/2"}}))).await;
        let s=Session(inspect(&c,&room).await["match"].as_str().unwrap().into());
        let first=s.watch(&c).await;
        let second=s.watch(&r).await;
        assert_eq!(first["cardBacks"],original);
        assert_eq!(first["cardAnimations"],animations);
        let both=patch(corp_pins.clone(),runner_pins.clone());
        let row:Value=db.query_one("SELECT data FROM native_matches WHERE id=$1",&[&s.0]).await.unwrap().get(0);
        assert_eq!(row["seats"]["corp"]["printings"],corp_pins);
        assert_eq!(row["seats"]["runner"]["printings"],runner_pins);
        assert!(row.get("printings").is_none());
        assert_eq!(first["printings"],corp_pins);
        assert_eq!(second["printings"],runner_pins);
        assert!(first["brief"].get("identityPrintings").is_none());
        assert_eq!(second["cardBacks"],original);
        for (seat,pins) in [("public",json!({})),("corp",corp_pins),("runner",runner_pins.clone()),("omni",both)]{
            let snap=viewer.send("spectate",json!({"match":s.0,"perspective":seat,"fullKey":first["fullKey"]})).await;
            assert_eq!(snap["cardBacks"],original);
            assert_eq!(snap["cardAnimations"],animations);
            assert_eq!(snap["printings"],pins);
        }
        for (p,op) in [(&c,"keep"),(&r,"keep"),(&c,"credit"),(&c,"undo")]{s.act(p,op).await;}
        let undo=s.watch(&r).await;
        assert_eq!(undo["cardBacks"],original);
        assert_eq!(undo["cardAnimations"],animations);
        assert_eq!(undo["printings"],runner_pins);
        s.act(&c,"concede").await;
        rematch(&s,&c,&r,"swapRematch").await;
        assert!(inspect(&c,&room).await["seats"]["runner"].get("cardAnimations").is_none());
        c.send("ready",patch(setup.clone(),json!({"cardBack":"Trace","cardAnimations":corp}))).await;
        r.send("ready",patch(setup,json!({"cardBack":"Koi"}))).await;
        let next=Session(inspect(&c,&room).await["match"].as_str().unwrap().into());
        let swapped=next.watch(&c).await;
        assert_eq!(swapped["cardBacks"],json!({"corp":"Koi","runner":"Trace"}));
        assert_eq!(swapped["cardAnimations"],json!({"runner":corp}));
        assert_eq!(swapped["printings"],json!({}));
        let tape=r.send("replay",json!({"match":s.0,"perspective":"runner"})).await;
        assert_eq!(tape["cardBacks"],original);
        assert_eq!(tape["cardAnimations"],animations);
    }).await;
}

async fn reject(p: &mut Socket, op: &str, request: Value, reason: &str) {
    let reply = p.request(op, request).await;
    assert!(
        reply["error"]
            .as_str()
            .is_some_and(|e| e.to_lowercase().contains(reason)),
        "{op}: {reply}"
    );
}

async fn listed(db: &tokio_postgres::Client, room: &str, owner: &str) -> Option<Value> {
    let who = crate::native::Identity {
        owner: owner.to_owned(),
        user: Some(owner.to_owned()),
        session: None,
    };
    let (directory, _) = crate::native::rooms::lobby(db, &who, &[], None)
        .await
        .unwrap();
    directory["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == room)
        .cloned()
}

fn identities() -> Value {
    let lists: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/decks.json"
    )))
    .unwrap();
    json!({"corp":lists["starter-corp"]["identity"],"runner":lists["starter-runner"]["identity"]})
}

async fn closed(p: &mut Socket, s: &Session) {
    p.next(|v| v["viewingClosed"] == s.0).await;
}

// spectating:187
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_public_seat_requires_consent_and_public_logs_follow_only_the_current_branch() {
    testdb::replicas(|db, node, _| async move {
        let c = node.peer("listcorp").await;
        let r = node.peer("listrunner").await;
        let v = node.peer("listguest").await;
        let room = create(&c, &r, &json!({"private":false,"spectators":false})).await;
        assert_eq!(inspect(&v, &room).await["spectators"], true);
        let waiting = listed(&db, &room, "listguest").await.unwrap();
        assert_eq!(waiting["status"], "preparing");
        assert_eq!(waiting["identities"], identities());
        assert!(waiting.get("match").is_none());
        r.reject("ready", json!({"room":room,"ready":true}), "spectator")
            .await;
        let s = ready(&c, &r, &room, &json!({"private":false,"spectators":true})).await;
        let mut viewer = v.socket().await;
        let mut cs = c.socket().await;
        let mut rs = r.socket().await;
        let watch = json!({"match":s.0});
        let first = viewer.send("spectate", watch.clone()).await;
        let playing = listed(&db, &room, "listguest").await.unwrap();
        assert_eq!(playing["status"], "playing");
        assert_eq!(
            playing["identities"],
            s.watch(&c).await["brief"]["identities"]
        );
        assert_eq!(inspect(&v, &room).await["identities"], identities());
        assert_eq!(playing["match"], s.0);
        assert_eq!(first["perspective"], "public");
        assert_eq!(s.watch(&c).await["canCloseViewing"], false);
        for seat in ["corp", "runner"] {
            hand(&first, seat, false);
        }
        let request = s.stamp(&first, json!({"key":"concede","perspective":"omni"}));
        for op in [
            "watch",
            "move",
            "history",
            "replay",
            "log",
            "chat",
            "closeViewing",
            "spectate",
            "spectatorLog",
        ] {
            reject(
                &mut viewer,
                op,
                request.clone(),
                if matches!(op, "spectate" | "spectatorLog") {
                    ""
                } else {
                    "unavailable"
                },
            )
            .await;
        }
        assert_eq!(s.watch(&c).await["brief"]["revision"], 0);
        play(&s, &mut cs, "keep").await;
        play(&s, &mut rs, "keep").await;
        play(&s, &mut cs, "credit").await;
        let before = viewer.revision(&s.0, 3).await;
        let log = |v: &Value| s.stamp(v, json!({"perspective":"public"}));
        let lines = viewer.send("spectatorLog", log(&before)).await;
        assert!(
            lines
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l == "corp gains 1 credit"),
            "{lines}"
        );
        let messages = viewer
            .send(
                "spectatorLog",
                patch(log(&before), json!({"structured":true})),
            )
            .await;
        assert!(
            messages
                .as_array()
                .unwrap()
                .ends_with(&expanded_messages(&before["view"]))
        );
        assert_eq!(
            messages.as_array().unwrap().len() as u64,
            before["view"]["logCount"].as_u64().unwrap()
        );
        let details = patch(log(&before), json!({"details":true}));
        let page = viewer.send("spectatorLog", details.clone()).await;
        assert_eq!(
            page["steps"]
                .as_array()
                .unwrap()
                .iter()
                .map(|step| step["step"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        let boards = super::playback::roundtrip::expand(&page["steps"]);
        let expected = boards
            .iter()
            .flat_map(expanded_messages)
            .collect::<Vec<_>>();
        assert_eq!(messages, Value::Array(expected));
        for board in boards {
            for forbidden in [
                "actions",
                "choices",
                "deckOrder",
                "decklist",
                "prompt",
                "prepare",
                "prepared",
                "focus",
            ] {
                assert!(!board.to_string().contains(&format!("\"{forbidden}\":")));
            }
            for seat in ["corp", "runner"] {
                hand(&json!({"view":board}), seat, false);
            }
        }
        reject(
            &mut viewer,
            "spectatorLog",
            patch(details.clone(), json!({"perspective":"omni"})),
            "live board",
        )
        .await;
        reject(
            &mut viewer,
            "spectatorLog",
            patch(details.clone(), json!({"after":-2})),
            "",
        )
        .await;
        play(&s, &mut cs, "undo").await;
        let after = viewer.revision(&s.0, 4).await;
        assert_eq!(after["brief"]["branch"], 1);
        assert_eq!(after["step"], 2);
        for request in [log(&before), details.clone()] {
            reject(&mut viewer, "spectatorLog", request, "rewound").await;
        }
        let updated = viewer.send("spectatorLog", s.stamp(&after, details)).await;
        assert_eq!(
            updated["steps"]
                .as_array()
                .unwrap()
                .iter()
                .map(|step| step["step"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert!(
            !viewer
                .send("spectatorLog", log(&after))
                .await
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l == "corp gains 1 credit")
        );
        viewer.send("unfollow", watch.clone()).await;
        reject(&mut viewer, "spectatorLog", log(&after), "").await;
        assert_eq!(viewer.send("spectate", watch).await["brief"]["branch"], 1);
    })
    .await;
}

// spectating:250
#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn closing_public_viewing_keeps_the_seats_open_across_rematch() {
    testdb::replicas(|_, node, _| async move {
        let c = node.peer("publiccorp").await;
        let r = node.peer("publicrunner").await;
        let mut v = node.peer("publicguest").await.socket().await;
        let room = create(&c, &r, &json!({"private":false,"spectators":"public"})).await;
        let s = ready(&c, &r, &room, &json!({"private":false,"spectators":true})).await;
        assert_eq!(s.watch(&c).await["canCloseViewing"], true);
        let watch = json!({"match":s.0});
        v.send("spectate", watch.clone()).await;
        c.socket()
            .await
            .send("closeViewing", json!({"match":s.0,"scope":"all"}))
            .await;
        closed(&mut v, &s).await;
        reject(&mut v, "spectate", watch, "").await;
        s.act(&c, "concede").await;
        rematch(&s, &c, &r, "rematch").await;
        let waiting = v.send("inspect", json!({"room":room})).await;
        assert_eq!(waiting["private"], false);
        assert_eq!(waiting["viewing"], "off");
    })
    .await;
}
