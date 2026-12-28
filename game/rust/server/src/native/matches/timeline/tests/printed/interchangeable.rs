use super::*;
use crate::native::matches::{perspective, playback};

fn handle(t: &Table, at: usize) -> String {
    let g = t.game.trusted_game();
    g.handle(&g.rig[at])
}

#[test]
fn switching_timing_rebuilds_the_signed_protection_shortcut_without_answering() {
    let mut t = Table::normal(
        Corp,
        json!({"runner":{"tags":1},"rig":["fall_guy","fall_guy","daily_casts"]}),
    );
    let target = handle(&t, 2);
    // Both copies can also trash themselves for credits before the Corp acts.
    t.act("continue");
    t.take(|a| a["kind"] == "trash-resource" && a["card"] == target);
    let smart = player(&t, Runner);
    assert_eq!(smart["reaction"]["pending"], json!(["fall_guy"]));
    assert_eq!(rows(&smart["actions"]).len(), 2);
    assert!(player(&t, Corp)["reaction"]["pending"].is_null());
    let skip = t.offer(|a| a["mode"] == "skip-window");
    let protect = t.offer(|a| a["card"] == target);
    t.game.set_priority([false, true], false, false);
    t.stale(&skip);
    assert_eq!(t.offer(|a| a["card"] == target), protect);
    t.resume();
    t.timing.configure(&mut t.game);
    assert_eq!(t.offer(|a| a["mode"] == "skip-window"), skip);
    t.private_shortcut(&skip, "Fall Guy");
    let g = t.game.trusted_game();
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "daily_casts");
    assert_eq!((g.corp.credits, g.corp.clicks), (3, 2));
}

#[test]
fn grouping_two_turns_of_bypasses_never_merges_the_signed_actions() {
    let mut t = Table::open(
        Runner,
        json!({
            "rig":[{"id":"malandragem","installed":1,"counters":{"power":2}},
                {"id":"curupira","counters":{"power":3}},
                {"id":"malandragem","installed":2,"counters":{"power":2}}],
            "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]
        }),
    );
    let g = t.game.trusted_game();
    assert_ne!(g.rig[0].installed, g.rig[2].installed);
    let [old, recent] = [0, 2].map(|i| handle(&t, i));
    t.run("rd");
    let seats = [Corp, Runner].map(|side| t.view(side));
    assert_eq!(seats[1]["interchangeable"], json!([[old, recent]]));
    assert!(seats[0].get("interchangeable").is_none());
    for mode in ["omni", "public"] {
        assert!(
            perspective::project(&seats, mode)
                .unwrap()
                .get("interchangeable")
                .is_none()
        );
    }
    assert!(
        playback::compact(seats[1].clone())
            .unwrap()
            .get("interchangeable")
            .is_none()
    );
    let menu = t.menu();
    let pick = t.offer(|a| a["card"] == recent && a["mode"] != "skip-encounter");
    let legal = t.game.trusted_game().legal_actions();
    t.game.set_priority([false, true], false, false);
    assert_eq!(t.game.trusted_game().legal_actions(), legal);
    assert!(t.view(Runner).get("interchangeable").is_none());
    assert_eq!(t.menu(), menu);
    t.timing.configure(&mut t.game);
    t.apply(&pick);
    // A combined decline is only a convenience. Once a specific copy
    // owns priority the underlying choices remain the same for both modes.
    let legal = t.game.trusted_game().legal_actions();
    t.game.set_priority([false, true], false, false);
    assert_eq!(t.game.trusted_game().legal_actions(), legal);
    t.timing.configure(&mut t.game);
    t.act("spend");
    let g = t.game.trusted_game();
    assert_eq!([g.rig[0].power, g.rig[2].power], [2, 1]);
}

#[test]
fn a_temporary_or_differently_charged_bypass_prevents_grouping_the_title() {
    for temporary in [true, false] {
        let copy = json!({"id":"malandragem","counters":{"power":2}});
        let mut copies = vec![copy.clone(), copy];
        if !temporary {
            copies.push(json!({"id":"malandragem","counters":{"power":1}}));
        }
        let mut t = Table::open(
            Runner,
            json!({
                "rig":copies,
                "runner":{"deck":["malandragem"],"hand":["beta_build"],"credits":10},
                "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]}]
            }),
        );
        if temporary {
            t.play("beta_build");
            t.take(|a| a["id"] == "malandragem");
            t.act("rd");
        } else {
            t.run("rd");
        }
        let menu = t.menu();
        assert_eq!(
            menu.iter().filter(|a| a["trigger"] == "encounter").count(),
            3,
            "{menu:?}"
        );
        assert!(t.view(Runner).get("interchangeable").is_none());
        assert!(menu.iter().any(|a| a["mode"] == "skip-encounter"));
    }
}

#[test]
fn archives_groups_only_empty_hosts_and_delivers_to_the_chosen_copy() {
    for (print, loaded) in [
        ("cupellation", false),
        ("heliamphora", false),
        ("heliamphora", true),
    ] {
        let mut first = json!({"id":print});
        if loaded {
            first["hosted"] = json!(["hedge_fund"]);
        }
        let mut t = Table::open(
            Runner,
            json!({
                "rig":[first,print],"corp":{"discard":["hedge_fund"]}
            }),
        );
        let [a, b] = [0, 1].map(|i| handle(&t, i));
        let g = t.game.trusted_game();
        let target = g.corp.discard[0].uid;
        let direct = print == "heliamphora" && !loaded;
        let recipient = g.rig[usize::from(!direct)].uid;
        t.run("archives");
        let v = t.view(Runner);
        if direct {
            assert_eq!(v["focus"]["uid"], a);
            let menu = t.menu();
            assert_eq!(menu.len(), 2, "{menu:?}");
            assert_eq!(menu[0]["answer"], true);
            assert_eq!(menu[1]["mode"], "skip-card");
        } else {
            if loaded {
                assert!(v.get("interchangeable").is_none());
            } else {
                assert_eq!(v["interchangeable"], json!([[a, b]]));
            }
            t.take(|row| row["card"] == b || row["accessUid"] == b);
        }
        if print == "heliamphora" {
            t.take(|row| row["answer"] == true);
        }
        let recipients = t
            .game
            .trusted_game()
            .hosted
            .iter()
            .filter(|p| p.host == Some(recipient))
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        assert_eq!(recipients, [target]);
    }
}
