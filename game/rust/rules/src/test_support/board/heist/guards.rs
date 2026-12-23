//! tests/heist/corp.test.ts. Compare the physical deal to what each player
//! actually sees. A public prize never reveals the identity of its guard.
use super::*;
use std::collections::BTreeSet;

#[test]
fn security_four_pays_for_a_guard_instead_of_starting_with_a_score() {
    for rival in rivals() {
        let seed = format!("rematch/{}", json!(rival.corp).as_str().unwrap());
        let mut a = first(4, STARTER, 4);
        a.opponent = rival;
        let mut h = hq(a);
        let current = play(h.clone(), &seed);
        h.security = 3;
        let ordinary = play(h, &seed);
        let hand = |b: &Board| b.game.corp.hand.iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(hand(&current), hand(&ordinary));
        assert_eq!(hand(&current).len(), 5);
        assert!(ordinary.game.corp.scored.is_empty());
        assert!(current.game.corp.scored.is_empty());
        assert_eq!(current.game.hand_limit(Corp), 5);
        let runner = frame(&current, Runner);
        assert_eq!(runner["corp"]["scored"], json!([]));
        assert_eq!(runner["corp"]["points"], 0);
        let active: Vec<_> = runner["servers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| {
                s["ice"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|ice| ice["rezzed"] == true && !ice["id"].is_null())
            })
            .map(|s| s["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            active,
            [if rival.corp == Faction::Weyland {
                "rd"
            } else {
                "remote1"
            }]
        );
        assert!(server(&runner, "remote1")["root"][0].get("id").is_none());
    }
}

#[test]
fn every_rival_and_boss_has_a_playable_identity_and_supported_deck() {
    let mut prints = BTreeSet::new();
    for rival in rivals() {
        let mut h = first(1, STARTER, 4);
        h.opponent = rival;
        let finale = hq(h.clone());
        for n in 0..70 {
            let seed = format!("briefing/{n}");
            let corp = deal(&h, &seed).corp;
            prints.insert(corp.identity);
            prints.insert(deal(&finale, &seed).corp.identity);
            prints.extend(corp.cards.keys().copied());
        }
    }
    for p in prints {
        assert!(trace7_cards::definition(p).is_some(), "missing {p}");
    }
}

#[test]
fn each_public_prize_shows_its_title_and_neither_guard_to_the_runner() {
    for rival in rivals() {
        for job in [
            Job::Warehouse,
            Job::Lab,
            Job::Relay,
            Job::Exchange,
            Job::Vault,
        ] {
            let mut h = at(2, "swift", 1, job, None);
            h.opponent = rival;
            let mut layouts = BTreeSet::new();
            for n in 0..24 {
                let seed = format!("public-guard/{n}");
                let d = deal(&h, &seed);
                let remote = d.setup.servers.iter().find(|s| s.id == "remote1").unwrap();
                if !layouts.insert(json!([remote, d.setup.corp, d.setup.system_cards]).to_string())
                {
                    continue;
                }
                let ice = remote.ice.clone();
                let b = board(&seed, h.clone(), d);
                let runner = frame(&b, Runner);
                let prize = server(&runner, "remote1");
                let hidden = prize["ice"].as_array().unwrap();
                assert_eq!(hidden.len(), if job == Job::Vault { 2 } else { 1 });
                assert!(
                    hidden
                        .iter()
                        .all(|p| p.get("id").is_none() && p["rezzed"] != true)
                );
                let corp = frame(&b, Corp);
                let visible = server(&corp, "remote1")["ice"].as_array().unwrap();
                assert_eq!(
                    visible
                        .iter()
                        .map(|p| p["id"].as_str().unwrap())
                        .collect::<Vec<_>>(),
                    ice.iter().map(|p| p.name()).collect::<Vec<_>>()
                );
                let target = &prize["root"][0]["id"];
                assert_eq!(*target, runner["heist"]["systemTarget"]["id"]);
                assert_eq!(
                    id(target.as_str().unwrap()).unwrap().card().kind,
                    Kind::Agenda
                );
                assert_eq!(runner["corp"]["credits"], 9);
                for name in ["plan", "ice"] {
                    assert!(runner["heist"].get(name).is_none());
                }
            }
        }
    }
}

#[test]
fn paid_killer_install_and_guard_rez_disclose_only_the_actual_rezzed_print() {
    for pilot in [Pilot::Criminal, Pilot::Anarch, Pilot::Shaper] {
        let mut h = first(1, STARTER, 1);
        h.loadout.runner = pilot;
        let killer = h.loadout.equipment(&h.route)[2];
        let mut six = h.loadout.preset(Job::Warehouse).unwrap();
        six[0] = killer;
        h.loadout.sideboard = Some(six);
        let mut d = deal(&h, "rainy-platform");
        d.setup.runner.credits = 12;
        let mut b = board("rainy-platform/warehouse", h, d);
        let v = frame(&b, Runner);
        assert_eq!(v["rig"], json!([]));
        assert!(
            v["runner"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["id"] == killer.name())
        );
        let remote = server(&v, "remote1");
        assert!(remote["ice"][0].get("id").is_none());
        assert_eq!(remote["root"][0]["id"], v["heist"]["systemTarget"]["id"]);
        b.kind("keep");
        let credits = b.game.runner.credits;
        let clicks = b.game.runner.clicks;
        b.choose(|a| a["kind"] == "play" && a["id"] == killer.name());
        assert_eq!(b.game.runner.credits, credits - killer.card().cost.unwrap());
        assert_eq!(b.game.runner.clicks, clicks - 1);
        assert!(
            frame(&b, Runner)["rig"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["id"] == killer.name())
        );
        b.run("remote1");
        assert_eq!(b.game.side, Corp);
        assert!(
            server(&frame(&b, Runner), "remote1")["ice"][0]
                .get("id")
                .is_none()
        );
        let before = b.game.corp.credits;
        b.kind("rez");
        let runner = frame(&b, Runner);
        let revealed = &server(&runner, "remote1")["ice"][0];
        assert_eq!(revealed["rezzed"], true);
        let print = id(revealed["id"].as_str().unwrap()).unwrap();
        assert_eq!(b.game.corp.credits, before - print.card().cost.unwrap());
        assert!(
            runner["heist"]["intel"]
                .as_array()
                .unwrap()
                .contains(&revealed["id"])
        );
    }
}

#[test]
fn warehouse_lane_classes_and_starting_budgets_are_public_but_the_defenders_are_hidden() {
    for rival in rivals() {
        for mut h in [
            first(1, STARTER, 1),
            at(4, "swift", 3, Job::Warehouse, Some(Contact::Courier)),
        ] {
            h.opponent = rival;
            let b = play(h, "masked-guard");
            let runner = frame(&b, Runner);
            assert_eq!(runner["phase"], "mulligan");
            assert_eq!(runner["runner"]["credits"], 5);
            let gate = matches!(rival.corp, Faction::Nbn | Faction::Hb);
            for (lane, class) in [
                ("hq", if gate { "code gate" } else { "barrier" }),
                ("rd", if gate { "barrier" } else { "code gate" }),
                ("archives", "sentry"),
            ] {
                let s = b.game.servers.iter().find(|s| s.id == lane).unwrap();
                assert!(s.ice[0].id.card().has_subtype(class));
                assert!(server(&runner, lane)["ice"][0].get("id").is_none());
            }
        }
        let mut relay = at(6, "swift", 1, Job::Relay, Some(Contact::Dockworker));
        relay.opponent = rival;
        assert_eq!(deal(&relay, "relay-budget").setup.runner.credits, 9);
    }
}
