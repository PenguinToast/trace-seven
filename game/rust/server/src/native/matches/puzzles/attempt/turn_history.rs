//! Prior actions, payments, and stamps in a draft are facts about the
//! opening. They must not execute again, including after restoring a frame.
use super::{positions::*, *};
use serde_json::json;
use trace7_live::manual::{Binding, board};

fn both(p: &Value, mut check: impl FnMut(&mut Attempt)) {
    let mut open = Attempt::position(p);
    let mut restored = Attempt::position(p);
    restored.resume();
    check(&mut open);
    check(&mut restored);
}

#[test]
fn earlier_actions_disallow_first_click_plays_without_spending_clicks_again() {
    let mut p = sample(Corp);
    p["corp"]["hand"] = json!(["petty_cash"]);
    p["corp"]["discard"] = json!(["petty_cash"]);
    p["clicks"] = 2.into();
    assert!(Attempt::position(&p).offered(Play("petty_cash")));
    p["flags"] = json!({"action:credit":1,"action:advance":1,"lastSuccess:hq":1});
    both(&p, |g| {
        assert!(!g.offered(Play("petty_cash")));
        assert_eq!(g.last_runner.successful.servers(), ["hq"]);
        assert!(g.last_runner.succeeded());
        assert_eq!((g.corp.clicks, g.corp.credits), (2, 5));
        g.play([Credit]);
        assert_eq!((g.corp.clicks, g.corp.credits), (1, 6));
    });
}

#[test]
fn wage_workers_and_mirrormorph_count_each_source_across_reseeding_and_resume() {
    let mut p = sample(Corp);
    p["corp"]["identity"] = "mirrormorph_endless_iteration".into();
    p["servers"] = json!([
       {"id":"remote1","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":9}}]},
       {"id":"remote2","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":9}}]},
       {"id":"remote3","root":[{"id":"wage_workers","rezzed":true}]}
    ]);
    for split in [false, true] {
        p["abilitiesUsed"] = if split {
            json!([{"copy":"remote1.root.1","count":1},{"copy":"remote2.root.1","count":1}])
        } else {
            json!([{"copy":"remote1.root.1","count":2}])
        };
        if split {
            let mut different = Attempt::position(&p);
            different.resume();
            different.play([Credit]);
            assert!(different.offered(Mode("action")));
        }
        for seed in ["draft-first", "another-seed"] {
            p["id"] = seed.into();
            let mut g = Attempt::position(&p);
            if seed == "another-seed" {
                g.resume();
            }
            let piece = &g.servers.iter().find(|s| s.id == "remote1").unwrap().root[0];
            let uid = piece.uid;
            let key = g.handle(piece);
            assert_eq!(piece.credits, 9);
            assert_eq!((g.corp.credits, g.corp.clicks), (5, 1));
            g.choose("first license", |a| {
                a["kind"] == "ability" && a["card"] == key
            });
            assert_eq!((g.corp.clicks, g.corp.credits), (u8::from(!split), 8));
            assert_eq!(g.piece(uid).unwrap().credits, 6);
            assert!(!g.offered(Mode("action")));
        }
    }
}

#[test]
fn distinct_printed_modes_are_counted_and_only_used_modes_are_excluded_from_the_bonus() {
    let mut p = sample(Corp);
    p["corp"]["identity"] = "mirrormorph_endless_iteration".into();
    p["servers"] = json!([{"id":"remote1","root":[{"id":"working_prototype","rezzed":true,"counters":{"power":6}}]}]);
    let gain = json!({"copy":"remote1.root.1","count":1,"mode":"gain"});
    p["abilitiesUsed"] = json!([gain,{"copy":"remote1.root.1","count":1,"mode":"return-resource"}]);
    let mut g = Attempt::position(&p);
    g.play([Credit]);
    assert!(g.offered(Mode("action")));
    p["flags"] = json!({"action:credit":1,"acted":1,"actions":2,"distinct":2});
    p["abilitiesUsed"] = json!([gain]);
    let mut repeat = Attempt::position(&p);
    repeat.resume();
    repeat.play([Effect("working_prototype", "gain")]);
    assert!(!repeat.offered(Mode("action")));
    let mut g = Attempt::position(&p);
    g.play([Kind("draw"), Mode("action")]);
    let modes: Vec<_> = g.view()["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "working_prototype")
        .map(|a| a["abilityMode"].clone())
        .collect();
    assert_eq!(modes, [json!("return-resource")]);
    for bad in [
        json!([gain, gain]),
        json!([{"copy":"remote1.root.1","mode":"unused","count":1}]),
        json!([{"copy":"remote1.root.2","mode":"gain","count":1}]),
    ] {
        p["abilitiesUsed"] = bad;
        assert!(validate_draft(&p).is_err());
    }
}

fn removed(id: &str) -> Value {
    json!({"id":id,"marks":{"removed":1}})
}

#[test]
fn removed_sources_retain_their_distinct_action_history_and_are_never_playable() {
    let mut p = sample(Corp);
    p["corp"]["identity"] = "mirrormorph_endless_iteration".into();
    p["corp"]["discard"] = json!(["petty_cash"]);
    p["clicks"] = 3.into();
    p["rig"] = json!(["rotary", "buffer_drive", "gachapon"]);
    p["runner"]["tags"] = 1.into();
    p["runner"]["deck"] = json!([
        "sure_gamble",
        "sure_gamble",
        "overclock",
        "overclock",
        "overclock"
    ]);
    p["timing"] = json!({"runner":{"stops":{"response":"always"}}});
    let mut live = Attempt::position(&p);
    // The test controls both seats during the response window.
    let apply = |g: &mut Attempt, movement: Move| {
        let v = g.view();
        let i = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .position(|a| movement.matches(a))
            .unwrap_or_else(|| panic!("{movement:?} {}", v["actions"]));
        g.apply(BoardChoice::single(&g.game, g.side, i).unwrap());
    };
    let pass = |g: &mut Attempt| {
        for _ in 0..8 {
            if g.view()["phase"] != "response" {
                return;
            }
            apply(g, Pass);
        }
        panic!("response window did not close");
    };
    pass(&mut live);
    apply(&mut live, Play("petty_cash"));
    pass(&mut live);
    apply(&mut live, Ability("rotary"));
    if live.side == Corp {
        apply(&mut live, Pass);
    }
    apply(&mut live, Ability("buffer_drive"));
    apply(&mut live, Ability("gachapon"));
    for _ in 0..3 {
        apply(&mut live, Pick("overclock"));
    }
    pass(&mut live);
    p.as_object_mut().unwrap().remove("timing");
    p["clicks"] = 2.into();
    p["rig"] = json!([]);
    p["corp"]["discard"] = json!([]);
    p["corp"]["other"] = json!([removed("petty_cash")]);
    p["runner"]["deck"] = json!(["overclock", "overclock", "overclock"]);
    p["runner"]["discard"] = json!(["gachapon"]);
    p["runner"]["other"] = json!([
        removed("buffer_drive"),
        removed("rotary"),
        removed("sure_gamble"),
        removed("sure_gamble")
    ]);
    p["abilitiesUsed"] =
        json!([{"copy":"corp.other.1","count":1},{"copy":"runner.other.2","count":1}]);
    for mut g in [live, Attempt::position(&p)] {
        let seed = format!("puzzle/{}", g.id);
        let binding = Binding {
            key: &[7; 32],
            id: "attempt",
            seed: &seed,
            formats: ["puzzle"; 2],
            step: 1,
        };
        let (_, frame) = binding.save_step(&g.game, &(), None).unwrap();
        for restore in [false, true] {
            if restore {
                let (game, ()) = binding.resume_step(&frame).unwrap();
                g.game = game;
            }
            for side in [Corp, Runner] {
                let view = board(&g.game, side);
                for (card, id) in [
                    (&view["corp"]["other"][0], "petty_cash"),
                    (&view["runner"]["other"][1], "rotary"),
                ] {
                    assert_eq!(card["id"], id);
                    assert_eq!(card["otherZone"], "removed");
                    assert!(
                        !view["actions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|a| a["card"] == card["uid"])
                    );
                }
            }
            assert!(test(
                &g,
                json!({"zone":"runnerRemoved","card":"sure_gamble","equals":2})
            ));
            g.play([Credit]);
            assert!(g.offered(Mode("action")));
        }
    }
}

#[test]
fn removed_cards_stay_separate_from_playable_held_and_resolving_copies() {
    let mut p = sample(Corp);
    p["corp"]["other"] = json!([removed("petty_cash"), removed("predictive_planogram")]);
    p["corp"]["hand"] = json!(["predictive_planogram"]);
    p["corp"]["discard"] = json!(["petty_cash"]);
    p["rig"] = json!([{"id":"detente","hosted":["petty_cash"]}]);
    p["intel"] = json!([{"zone":"corpRemoved","start":2,"count":1}]);
    let fact = &intel(&validate_draft(&p).unwrap()).unwrap()[0];
    assert_eq!(fact["kind"], "cards");
    assert_eq!(fact["ids"], json!(["predictive_planogram"]));
    let mut g = Attempt::position(&p);
    let allowed = g.view()["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "petty_cash")
        .map(|a| a["card"].clone())
        .collect::<Vec<_>>();
    assert_eq!(allowed, [json!(g.handle(&g.corp.discard[0]))]);
    g.play([Play("predictive_planogram")]);
    for restore in [false, true] {
        if restore {
            g.resume();
        }
        for side in [Corp, Runner] {
            let v = board(&g.game, side);
            assert!(
                v["corp"]["other"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|c| c["id"] == "predictive_planogram" && c["otherZone"] == "resolving")
            );
            for card in ["predictive_planogram", "petty_cash"] {
                assert!(test(
                    &g,
                    json!({"zone":"corpRemoved","card":card,"equals":1})
                ));
            }
            assert!(test(
                &g,
                json!({"zone":"rig","hosts":[{"id":"detente"}],"card":"petty_cash","equals":1})
            ));
        }
    }
}

#[test]
fn prior_resource_action_spends_the_first_action_bonus_without_repeating_it() {
    let mut p = sample(Runner);
    p["rig"] = json!(["smartware_distributor",{"id":"juli_moreira_lee","counters":{"power":3}}]);
    p["abilitiesUsed"] = json!([{"copy":"rig.1","count":1}]);
    for flags in [false, true] {
        if flags {
            p["flags"] = json!({"resourceActions":1,"acted":1,"actions":1,"distinct":1});
        }
        let mut g = Attempt::position(&p);
        assert_eq!(g.runner_state.this_turn.resource_action, Some(g.serial));
        g.play([Ability("smartware_distributor")]);
        assert_eq!(g.runner.clicks, 1);
        assert_eq!(g.rig[1].power, 3);
    }
}

#[test]
fn the_final_power_counter_still_refunds_the_click_and_trashes_the_source() {
    for power in [0, 1] {
        let mut p = sample(Runner);
        p["rig"] =
            json!(["smartware_distributor",{"id":"juli_moreira_lee","counters":{"power":power}}]);
        let mut g = Attempt::position(&p);
        let juli = g.rig[1].uid;
        g.play([Ability("smartware_distributor")]);
        assert_eq!(g.runner.clicks, 1 + power);
        if power == 1 {
            assert!(g.runner.discard.iter().any(|p| p.uid == juli));
        } else {
            assert_eq!(g.piece(juli).unwrap().power, 0);
        }
    }
}

#[test]
fn server_picker_restores_live_restrictions_and_affordability_without_disclosing_controls() {
    let mut p = sample(Runner);
    p["runner"]["hand"] = json!(["bahia_bands"]);
    p["clicks"] = 1.into();
    p["servers"].as_array_mut().unwrap().extend([
        json!({"id":"remote2","root":[{"id":"front_company","rezzed":true}]}),
        json!({"id":"rd","root":[{"id":"cold_site_server","rezzed":true,"counters":{"power":1}}]}),
    ]);
    both(&p, |g| {
        let v = g.view();
        assert_eq!(
            v["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == "bahia_bands")
                .unwrap()["runTargets"],
            json!(["hq", "archives"])
        );
        g.play([Play("bahia_bands")]);
        g.resume();
        let v = g.view();
        assert_eq!(
            v["prohibitedRuns"]["remote1"]["args"]["1"]["key"],
            "The first run each turn cannot be made against a remote server."
        );
        assert!(board(&g.game, Corp)["prohibitedRuns"].is_null());
        let packed = super::super::super::playback::compact(v.clone()).unwrap();
        assert!(packed.get("prohibitedRuns").is_none());
        let sites = v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["pickPurpose"] == "run")
            .collect::<Vec<_>>();
        assert_eq!(
            sites.iter().map(|a| &a["mode"]).collect::<Vec<_>>(),
            [&json!("hq"), &json!("rd"), &json!("archives")]
        );
        assert!(sites[0]["playWarningMessage"].is_null());
        let warning = &sites[1]["playWarningMessage"]["args"]["1"];
        assert_eq!(warning["key"], "You’ll be {0} short to run {1}.");
        assert_eq!(warning["args"]["0"]["args"]["0"], 1);
        assert_eq!(warning["args"]["1"]["key"], "R&D");
        g.play([Server("hq")]);
        assert_eq!(g.this_turn.ran.servers(), ["hq"]);
    });
}

#[test]
fn installed_credit_and_companion_observers_are_spent_even_after_resume() {
    let mut p = sample(Runner);
    p["runner"]["hand"] = json!(["buzzsaw"]);
    p["runner"]["credits"] = 1.into();
    p["rig"] = json!([{"id":"the_twinning","counters":{"power":2}},"keiko",{"id":"paladin_poemu","counters":{"credit":3}}]);
    for spent in [false, true] {
        if spent {
            p["flags"] = json!({"spendInstalled":1,"companion":1});
        }
        both(&p, |g| {
            g.play([Play("buzzsaw")]);
            assert_eq!(g.installed("the_twinning").power, if spent { 2 } else { 3 });
            assert_eq!(g.runner.credits, i16::from(!spent));
        });
    }
}

#[test]
fn opening_stamps_follow_one_hosted_copy_and_expire_after_the_turn() {
    let mut p = sample(Runner);
    p["rig"] = json!([{"id":"muse","hosted":[{"id":"stargate","installed":10,"marks":{"used":10}}]},"stargate"]);
    p["flags"] = json!({"success:hq":1,"mark:hq":1});
    both(&p, |g| {
        let v = g.view();
        let copies = g
            .rig
            .iter()
            .filter(|p| p.id.name() == "stargate")
            .collect::<Vec<_>>();
        assert_eq!(copies.len(), 2);
        for card in copies {
            assert_eq!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["card"] == g.handle(card)),
                card.host.is_none()
            );
            assert_eq!(card.installed == g.serial, card.host.is_some());
        }
        assert_eq!(g.runner_state.this_turn.installed_program, Some(g.serial));
        assert!(g.runner_state.this_turn.mark_success);
        assert_eq!(g.this_turn.ran.len(), 1);
    });
    p["active"] = "corp".into();
    p["clicks"] = 0.into();
    p["rig"][0]["hosted"][0]["installed"] = 9.into();
    p["rig"][0]["hosted"][0]["marks"]["used"] = 9.into();
    let opening = ManualMatch::from_puzzle(&p).unwrap();
    let game = opening.trusted_game();
    assert_eq!(
        game.rig.iter().find(|p| p.host.is_some()).unwrap().used,
        Some(game.serial)
    );
    // Muse and both Stargates use five MU. Keep the rig legal while the
    // turn changes so the memory prompt cannot interrupt the expiry check.
    p["rig"]
        .as_array_mut()
        .unwrap()
        .push(json!("akamatsu_mem_chip"));
    let mut g = Attempt::position(&p);
    if g.active == Corp && g.side == Runner {
        g.play([Pass]);
    }
    assert_eq!(g.active, Runner);
    assert_ne!(g.runner_state.this_turn.installed_program, Some(g.serial));
    assert_eq!(
        g.view()["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["id"] == "stargate")
            .count(),
        2
    );
}
