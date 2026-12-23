//! An installation gets a public slot. A private selection, a known copy,
//! and the previous handle each have different audiences.
use super::*;
use trace7_rules::{
    Effect,
    cards::{CorpEffect, Orders, orders::Origin},
};

const READERS: [&str; 4] = ["corp", "runner", "public", "omni"];

fn order(mut g: Game, source: Uid, effect: Orders) -> Table {
    g.generation = 0;
    g.ask(Corp, Corp, source, Effect::Corp(CorpEffect::Orders(effect)))
        .unwrap();
    Table::new(ManualMatch::opened(g))
}

fn slot(v: &Value, uid: &str) -> Value {
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["root"].as_array().unwrap())
        .find(|p| p["uid"] == uid)
        .unwrap()
        .clone()
}

fn movement(t: &Table, seat: &str, kind: &str) -> Value {
    let mut events = history(t, seat, "events")
        .into_iter()
        .filter(|e| e["kind"] == kind);
    let e = events
        .next()
        .unwrap_or_else(|| panic!("{seat} missing {kind}"));
    assert!(events.next().is_none());
    e
}

#[test]
fn an_ice_rez_never_exposes_the_previous_hand_slot_or_backfills_its_install() {
    for zone in ["hand", "discard", "deck"] {
        let mut data = json!({});
        data[zone] = if zone == "discard" {
            json!([{"id":"palisade","faceup":true}])
        } else {
            json!(["palisade"])
        };
        let initial = setup(
            data,
            json!([{"id":"hq","ice":[{"id":"architect","rezzed":true}]}]),
        );
        let g = initial.game.trusted_game();
        let source = g.server("hq").unwrap().ice[0].uid;
        let card = match zone {
            "hand" => &g.corp.hand[0],
            "discard" => &g.corp.discard[0],
            _ => &g.corp.deck[0],
        };
        let (uid, old) = (card.uid, g.handle(card));
        let mut t = order(
            g.clone(),
            source,
            Orders::InstallFrom(match zone {
                "hand" => Origin::Hand,
                "discard" => Origin::Archives,
                _ => Origin::Top(1),
            }),
        );
        t.step(Action::Select(uid));
        t.choose(|a| matches!(a,Action::Install{uid:u,server:Some(s),..} if *u==uid && s=="rd"));
        let slot = t.game.trusted_game().uid(uid);
        assert_ne!(slot, old);
        let mut game = t.game.trusted_game().clone();
        game.rez(uid, 0).unwrap();
        assert!(game.piece(uid).unwrap().rezzed);
        assert_eq!(game.uid(uid), slot);
        for viewer in READERS {
            let full = matches!(viewer, "corp" | "omni");
            let e = movement(&t, viewer, "install");
            let logs = history(&t, viewer, "logMessages");
            assert_eq!(
                logs[e["at"].as_u64().unwrap() as usize - 1]["message"]["key"],
                "Corp installs ice protecting {server}"
            );
            assert_eq!(e["uid"], slot);
            assert_eq!(e["zone"], zone, "{viewer} {e}");
            assert_eq!(e["id"].as_str(), full.then_some("palisade"));
            assert_eq!(
                e["handUid"].as_str(),
                (full && zone == "hand").then_some(old.as_str())
            );
        }
    }
}

#[test]
fn reprise_returns_exactly_the_old_slot_and_only_the_corp_can_follow_it_to_hq() {
    for rezzed in [false, true] {
        let original = prepared(
            json!({}),
            json!({"hand":["reprise"]}),
            json!([{"id":"hq","ice":[{"id":"palisade","rezzed":rezzed}]}]),
            "runner",
        );
        let mut g = original.game.trusted_game().clone();
        let uid = g.server("hq").unwrap().ice[0].uid;
        let old = g.uid(uid);
        g.stolen_this_turn = true;
        g.generation = 0;
        let mut t = Table::new(ManualMatch::opened(g));
        t.choose(|a| matches!(a, Action::Play { .. }));
        let pick = Action::Runner(Choice::Pick(uid));
        if t.game.menu(Runner).contains(&pick) {
            t.apply(pick);
        }
        t.choose(|a| {
            matches!(
                a,
                Action::Runner(Choice::Pass | Choice::Decline | Choice::Confirm(false))
                    | Action::Answer(false)
            )
        });
        let g = t.game.trusted_game();
        let returned = g.uid(uid);
        assert_ne!(old, returned);
        assert_eq!(g.corp.hand[0].uid, uid);
        for viewer in READERS {
            let owner = matches!(viewer, "corp" | "omni");
            let e = movement(&t, viewer, "return");
            assert_eq!(e["source"], "reprise");
            assert_eq!(e["uid"], old);
            assert_eq!(e["destination"], "hand");
            assert_eq!(e["id"].as_str(), (owner || rezzed).then_some("palisade"));
            assert_eq!(e["handUid"].as_str(), owner.then_some(returned.as_str()));
            let lines: Vec<_> = t
                .lines(viewer)
                .into_iter()
                .filter(|l| l.contains("returned"))
                .collect();
            assert_eq!(
                lines,
                [if rezzed || owner {
                    "Reprise returned Palisade to HQ"
                } else {
                    "Reprise returned unrezzed ice to HQ"
                }]
            );
        }
    }
}

#[test]
fn knowledge_follows_only_the_accessed_copy_until_a_private_move() {
    let mut t = prepared(
        json!({}),
        json!({"hand":["reprise"]}),
        json!([
            {"id":"remote1","root":["la_costa_grid"]},{"id":"remote2","root":["la_costa_grid"]}
        ]),
        "runner",
    );
    let g = t.game.trusted_game();
    let first = g.server("remote1").unwrap().root[0].uid;
    let old = g.uid(first);
    let other = g.handle(&g.server("remote2").unwrap().root[0]);
    let before = restore(&t.game);
    t.step(Action::Run("remote1".into()));
    t.step(Action::Encounter(RunChoice::Leave));
    let known = json!({"uid":old,"seenId":"la_costa_grid"});
    let observed = t.game.view(Runner).unwrap();
    assert_eq!(slot(&observed, &old), known);
    assert_eq!(slot(&observed, &other), json!({"uid":other}));
    assert_eq!(
        slot(&t.frames.last().unwrap().view("public"), &old),
        json!({"uid":old})
    );
    assert_eq!(
        slot(&before.view(Runner).unwrap(), &old),
        json!({"uid":old})
    );
    for _ in 0..12 {
        if t.game.trusted_game().phase == Phase::Action {
            break;
        }
        t.apply(Action::Continue);
    }
    // Exercise the move itself, not an upgrade's target restrictions.
    // The public slot and the copy travel together to the new root.
    let mut g = t.game.trusted_game().clone();
    let moved = g.server_mut("remote1").unwrap().root.pop().unwrap();
    g.server_mut("hq").unwrap().root.push(moved);
    g.generation = 0;
    let resumed = restore(&ManualMatch::opened(g));
    assert_eq!(slot(&resumed.view(Runner).unwrap(), &old), known);
    let mut g = resumed.trusted_game().clone();
    g.generation = 0;
    g.stolen_this_turn = true;
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a, Action::Play { .. }));
    t.step(Action::Runner(Choice::Pick(first)));
    t.choose(|a| {
        matches!(
            a,
            Action::Runner(Choice::Pass | Choice::Decline | Choice::Confirm(false))
                | Action::Answer(false)
        )
    });
    let v = t.game.view(Runner).unwrap();
    assert!(
        v["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x.get("id").is_none() && x.get("seenId").is_none())
    );
    let mut g = t.game.trusted_game().clone();
    g.generation = 0;
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let mut t = Table::new(ManualMatch::opened(g));
    t.choose(|a| matches!(a,Action::Install{uid,server:Some(s),..} if *uid==first&&s=="new"));
    let uid = t.game.trusted_game().uid(first);
    assert_ne!(uid, old);
    assert_eq!(
        slot(&t.game.view(Runner).unwrap(), &uid),
        json!({"uid":uid})
    );
}

#[test]
fn ice_swaps_hide_the_source_pile_and_reset_both_previously_revealed_cards() {
    let original = prepared(
        json!({"hand":["palisade"]}),
        json!({}),
        json!([
            {"id":"hq","ice":["karuna"],"root":[{"id":"mitra_aman","rezzed":true}]}
        ]),
        "runner",
    );
    let mut g = original.game.trusted_game().clone();
    let outgoing = g.server("hq").unwrap().ice[0].uid;
    let incoming = g.corp.hand[0].uid;
    g.piece_mut(outgoing).unwrap().runner_seen = true;
    g.piece_mut(incoming).unwrap().runner_seen = true;
    let (slot, old) = (g.uid(outgoing), g.uid(incoming));
    g.generation = 0;
    let mut t = Table::new(ManualMatch::opened(g));
    t.step(Action::Run("hq".into()));
    t.step(Action::Answer(true));
    t.step(Action::Select(incoming));
    let g = t.game.trusted_game();
    let (next, returned) = (g.uid(incoming), g.uid(outgoing));
    assert_ne!(old, next);
    let [corp, runner] = t.last();
    let hq = runner["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap();
    assert_eq!(hq["ice"], json!([{"uid":next}]));
    let away = movement(&t, "corp", "return");
    assert_eq!(away["uid"], slot);
    assert_eq!(away["handUid"], returned);
    assert!(away["offset"].as_u64().is_some_and(|x| x > 0));
    assert!(
        history(&t, "runner", "events")
            .iter()
            .all(|e| e["kind"] != "return")
    );
    assert!(
        corp["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "move" && e["uid"] == slot)
    );
    assert!(
        !runner["boardReceipts"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|e| [&old, &slot, &returned].into_iter().any(|u| e["uid"] == *u))
    );
    let owner = movement(&t, "corp", "install");
    assert_eq!(owner["zone"], "hand");
    assert_eq!(owner["handUid"], old);
    assert_eq!(owner["id"], "palisade");
    let other = movement(&t, "runner", "install");
    assert_eq!(other["uid"], next);
    for field in ["handUid", "id", "zone"] {
        assert!(other.get(field).is_none(), "{other}");
    }
}

#[test]
fn program_host_choice_retains_only_the_runners_private_grip_link() {
    let mut t = prepared(
        json!({}),
        json!({"hand":["botulus"]}),
        json!([{"id":"rd","ice":["palisade"]}]),
        "runner",
    );
    let g = t.game.trusted_game();
    let program = g.runner.hand[0].uid;
    let grip = g.uid(program);
    let ice = g.server("rd").unwrap().ice[0].uid;
    t.choose(|a| matches!(a,Action::Install{uid,..}if *uid==program));
    if t.game.trusted_game().piece(program).unwrap().host.is_none() {
        t.choose(|a|matches!(a,Action::Runner(Choice::Pick(u)|Choice::Host(u))|Action::Select(u)if *u==ice));
    }
    assert_eq!(
        t.game.trusted_game().piece(program).unwrap().host,
        Some(ice)
    );
    for seat in ["corp", "runner"] {
        let e = movement(&t, seat, "install");
        assert_eq!(e["uid"], t.game.trusted_game().uid(program));
        assert_eq!(e["id"], "botulus");
        assert_eq!(e["zone"], "hand");
        assert_eq!(
            e["handUid"].as_str(),
            (seat == "runner").then_some(grip.as_str())
        );
    }
}
