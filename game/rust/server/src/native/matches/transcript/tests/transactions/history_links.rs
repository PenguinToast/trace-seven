//! The catalog comparison reports three intentional differences from TS.
//! Exercise the causal links after restoring each individual decision.
use super::*;

const VIEWERS: [&str; 4] = ["corp", "runner", "public", "omni"];

fn event<'a>(v: &'a Value, kind: &str) -> &'a Value {
    let mut rows = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == kind);
    let row = rows
        .next()
        .unwrap_or_else(|| panic!("missing {kind} in {}", v["events"]));
    assert!(rows.next().is_none(), "multiple {kind} events");
    assert!(row["eventId"].is_string());
    row
}

fn check_play(play: &Value, resolved: &Value, effect: &Value, view: &Value, print: &str) {
    assert_eq!(play["id"], print);
    assert!(play["uid"].is_string());
    assert_eq!(play["action"]["kind"], "play");
    assert!(play["action"]["key"].is_string());
    assert_eq!(resolved["destination"], "removed");
    assert_eq!(resolved["ownerEvent"], play["eventId"]);
    assert_ne!(resolved["eventId"], effect["eventId"]);
    let cause = json!({"kind":"card","id":print,"uid":play["uid"],"playEvent":play["eventId"]});
    for child in [resolved, effect] {
        assert_ne!(child["eventId"], play["eventId"]);
        assert_eq!(child["action"], play["action"]);
        assert_eq!(child["cause"], cause);
    }
    assert!(
        view["logMessages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line["action"] == play["action"] && line["cause"] == cause)
    );
}

#[test]
fn rebirth_identity_change_is_a_distinct_board_event_linked_to_the_original_play() {
    let mut t = Table::position(json!({
        "id":"quoted","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"andromeda_dispossessed_ristie","credits":5,"hand":["rebirth"]}
    }));
    let original = t.game.trusted_game().runner.hand[0].uid;
    t.choose(|a| matches!(a, Action::Play { .. }));
    let opening = t.frames.last().unwrap();
    let played = VIEWERS.map(|viewer| opening.view(viewer));
    let identity = trace7_live::manual::id("gabriel_santiago_consummate_professional").unwrap();
    t.step(Action::Name(identity));
    let runner = &t.game.trusted_game().runner;
    assert_eq!(runner.identity.id, identity);
    assert!(runner.removed.iter().any(|p| p.uid == original));
    for (viewer, before) in VIEWERS.into_iter().zip(played) {
        let after = t.frames.last().unwrap().view(viewer);
        assert_eq!(after["runner"]["identity"]["id"], identity.name());
        let changed = event(&after, "effect");
        assert_eq!(changed["type"], "board");
        check_play(
            event(&before, "play"),
            event(&after, "resolve"),
            changed,
            &after,
            "rebirth",
        );
    }
}

#[test]
fn preemptive_action_preserves_the_play_on_immediate_and_resumed_shuffles() {
    for discard in [
        json!([]),
        json!(["hedge_fund", "ice_wall", "palisade", "tithe"]),
    ] {
        let mut t = Table::position(json!({
            "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "hand":["preemptive_action"],"deck":["hedge_fund"],"discard":discard},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}
        }));
        let picks: Vec<_> = t
            .game
            .trusted_game()
            .corp
            .discard
            .iter()
            .take(3)
            .map(|p| p.uid)
            .collect();
        t.choose(|a| matches!(a, Action::Play { .. }));
        let opening = t.frames.last().unwrap();
        let played = VIEWERS.map(|viewer| opening.view(viewer));
        for &uid in &picks {
            t.step(Action::Select(uid));
        }
        for (viewer, before) in VIEWERS.into_iter().zip(played) {
            let after = t.frames.last().unwrap().view(viewer);
            let shuffled = event(&after, "shuffle");
            assert_eq!(shuffled["source"], "preemptive_action");
            if !picks.is_empty() {
                assert_eq!(shuffled["from"], "discard");
                assert_eq!(shuffled["count"], 3);
            }
            check_play(
                event(&before, "play"),
                event(&before, "resolve"),
                shuffled,
                &after,
                "preemptive_action",
            );
        }
    }
}

#[test]
fn janaina_grants_the_same_public_install_across_private_hq_choices() {
    ruling!(
        [1034],
        "JK can reinstall herself with a fresh object and empty counters"
    );
    const SOURCE: &str = "janaina_jk_dumont_kindelan";
    fn hidden_receipts(selected: &str) -> Vec<Value> {
        let mut t = Table::position(json!({
            "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "hand":["nico_campaign"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
            "servers":[{"id":"remote1","root":[{"id":SOURCE,"rezzed":true,"counters":{"credit":3}}]}]
        }));
        let g = t.game.trusted_game();
        let root = &g.server("remote1").unwrap().root[0];
        let uid = root.uid;
        let original = g.handle(root);
        t.step(Action::Ability { uid, index: 0 });
        let grant = VIEWERS.map(|viewer| t.frames.last().unwrap().view(viewer));
        let target = t
            .game
            .trusted_game()
            .corp
            .hand
            .iter()
            .find(|p| p.id.name() == selected)
            .unwrap()
            .uid;
        t.step(Action::Select(target));
        if let Some(a) = t.game.menu(Corp).iter().find(|a|
            matches!(a, Action::Install { uid, server: Some(site), .. } if *uid == target && site == "new")
        ).cloned() {
            t.apply(a);
        }
        let g = t.game.trusted_game();
        let root = g
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| p.uid == target)
            .unwrap();
        assert_eq!((g.corp.credits, g.corp.clicks), (8, 2));
        assert!(!root.rezzed);
        assert_eq!(root.credits, 0);
        let mut hidden = Vec::new();
        for (viewer, before) in VIEWERS.into_iter().zip(grant) {
            let after = t.frames.last().unwrap().view(viewer);
            let returned = event(&before, "return");
            let installed = event(&after, "install");
            assert_eq!(returned["uid"], original);
            assert_eq!(installed["uid"], g.handle(root));
            assert!(returned["action"]["key"].is_string());
            assert_eq!(returned["action"]["kind"], "ability");
            assert_eq!(installed["source"], SOURCE);
            assert_eq!(installed["action"], returned["action"]);
            assert_eq!(
                installed["cause"],
                json!({"kind":"card","id":SOURCE,"uid":returned["uid"]})
            );
            assert_ne!(installed["uid"], returned["uid"]);
            if matches!(viewer, "runner" | "public") {
                assert!(installed.get("id").is_none() && installed.get("handUid").is_none());
                hidden.push(json!([
                    installed["action"],
                    installed["cause"],
                    after["logMessages"]
                ]));
            } else {
                assert_eq!(installed["id"], selected);
                assert!(returned["handUid"].is_string() && installed["handUid"].is_string());
                assert_ne!(installed["handUid"], installed["uid"]);
                assert_eq!(
                    returned["handUid"] == installed["handUid"],
                    selected == SOURCE
                );
            }
        }
        hidden
    }
    assert_eq!(hidden_receipts(SOURCE), hidden_receipts("nico_campaign"));
}
