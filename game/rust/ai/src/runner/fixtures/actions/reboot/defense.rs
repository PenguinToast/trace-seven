//! Initiation, access and upgrade commitments in the Reboot card pool.
use super::super::allocation::inspect;
use super::*;
use crate::runner::access::{Breach, Funding};
use trace7_rules::Side::Corp;

fn attack(p: &Pilot, site: &str) -> i64 {
    decide(p, |s| s.run(site, 0))
}

#[test]
fn keep_the_last_click_for_grip_before_forced_identity_damage() {
    let mut p = setup(json!({
        "clicks":1,
        "corp":{"identity":"reboot_echo_memvaults_reality_reimagined"},
        "runner":{"credits":6,"hand":["reboot_order_of_sol","reboot_alpha"],"deck":["sure_gamble"]},
        "rig":["personal_workshop"]
    }));
    assert_eq!(p.pick().kind, "draw");
    p.game.corp.identity.face = 1;
    assert!(decide(&p, |s| s.refill_for_turn_end()).is_none());
}

// rebootDefense:85
#[test]
fn pay_to_launch_from_the_pool_and_use_run_money_to_pass() {
    let mut p = setup(
        json!({"runner":{"credits":3,"hand":vec!["sure_gamble";4]},"rig":["corroder"],
        "servers":[{"id":"rd","ice":["ice_wall"],"root":[{"id":"reboot_rasmin_bridger","rezzed":true},{"id":"reboot_kampala_city_grid","rezzed":true}]}]}),
    );
    p.game.bad_pub = 3;
    assert!(attack(&p, "rd") <= -100);
    p.game.runner.credits += 1;
    assert!(attack(&p, "rd") > -100);
    let fee = inspect(&mut p, Corp, |s| s.run_defense("rd", 0, None).0);
    let root = std::mem::take(&mut p.game.server_mut("rd").unwrap().root);
    assert_eq!(
        fee,
        1 + inspect(&mut p, Corp, |s| s.run_defense("rd", 0, None).0)
    );
    p.game.server_mut("rd").unwrap().root = root;
    // Play the entire run and a second branch with four pool credits
    // and no temporary money at the pass-ice decision.
    let initial = p.game.clone();
    launch(&mut p, "rd");
    assert_eq!(successful(&p, "rd"), 1);
    assert_eq!(p.game.runner.credits, 0);
    p.game = initial;
    p.memory = Memory::default();
    p.apply(Action::Run("rd".into()));
    for _ in 0..40 {
        if p.game.side == Corp {
            p.pass();
        } else if p
            .game
            .actions()
            .contains(&Action::Encounter(trace7_rules::run::Choice::Pay(1)))
        {
            p.game.run.as_mut().unwrap().credits = 0;
            p.game.runner.credits = 4;
            p.step();
            assert!(p.game.run.is_some());
            assert_eq!(p.game.runner.credits, 3);
            return;
        } else {
            p.step();
        }
    }
    panic!("no pass-ice toll was offered");
}

// rebootDefense:113
#[test]
fn refuse_a_lethal_installed_trash_and_a_lethal_initiation() {
    let mut p = setup(
        json!({"servers":[{"id":"remote1","root":[{"id":"reboot_thistle","rezzed":true}]},{"id":"rd","root":[{"id":"reboot_phlegethon","rezzed":true}]}]}),
    );
    let uid = p.game.server("remote1").unwrap().root[0].uid;
    launch(&mut p, "remote1");
    assert!(
        p.game
            .server("remote1")
            .is_some_and(|s| s.root.iter().any(|c| c.uid == uid))
    );
    assert!(!p.game.is_finished());
    assert!(attack(&p, "rd") <= -100);
}

// rebootDefense:123
#[test]
fn the_trash_prize_is_payable_only_at_the_local_grid_price() {
    for grid in [false, true] {
        let mut root = vec!["reboot_director_haas"];
        if grid {
            root.push("reboot_oaktown_grid");
        }
        let mut p = setup(
            json!({"servers":[{"id":"remote1","root":root.iter().map(|name|json!({"id":name,"rezzed":true})).collect::<Vec<_>>()}]}),
        );
        let asset = &p.game.server("remote1").unwrap().root[0];
        let uid = asset.uid;
        let cost = asset.id.card().trash.unwrap() + if grid { 4 } else { 0 };
        for balance in [cost - 1, cost] {
            p.game.runner.credits = balance;
            decide(&p, |s| {
                let site = s.server("remote1");
                let mut b = Breach::start(
                    s,
                    Funding {
                        cash: s.credits,
                        ..Default::default()
                    },
                    s.clicks - 1,
                );
                b.visit(s, site, &site.root[0], true).unwrap();
                assert_eq!(b.points, i64::from(balance == cost));
            });
        }
        launch(&mut p, "remote1");
        assert!(scored(&p, uid));
    }
}

fn can_take(p: &Pilot, site: &str, name: &str) -> bool {
    decide(p, |s| {
        s.future_steal(s.server(site), id(name).unwrap()).is_some()
    })
}

// rebootDefense:175
#[test]
fn only_the_original_limit_counts_a_steal_from_archives() {
    for reboot in [true, false] {
        let identity = if reboot {
            "reboot_haarpsichord_studios_entertainment_unleashed"
        } else {
            "haarpsichord_studios_entertainment_unleashed"
        };
        let mut p = setup(
            json!({"corp":{"identity":identity,"discard":[{"id":"project_vitruvius","faceup":true}]}}),
        );
        let uid = p.game.corp.discard[0].uid;
        launch(&mut p, "archives");
        assert!(scored(&p, uid));
        for site in ["archives", "hq"] {
            assert_eq!(
                can_take(&p, site, "project_atlas"),
                reboot,
                "{identity} {site}"
            );
        }
    }
}

// rebootDefense:188
#[test]
fn taking_an_ordinary_prize_leaves_only_the_archives_exception() {
    let mut p = setup(
        json!({"corp":{"identity":"reboot_haarpsichord_studios_entertainment_unleashed","hand":["project_vitruvius"]}}),
    );
    assert!(can_take(&p, "hq", "project_vitruvius"));
    launch(&mut p, "hq");
    assert!(!can_take(&p, "rd", "project_vitruvius"));
    assert!(can_take(&p, "archives", "project_vitruvius"));
}

fn both(p: &mut Pilot, site: &str) -> Option<i64> {
    let mut paid_ability = None;
    p.apply(Action::Run(site.to_owned()));
    let mut memory = Memory::default();
    for _ in 0..80 {
        if p.game.is_finished() || p.game.phase == Phase::Action {
            return paid_ability;
        }
        if p.game.side == Corp {
            let view = p.observe();
            let choice = crate::decide(&view, &memory, p.context()).unwrap();
            let selected = &view.offers[choice.index];
            if selected.kind == "ability" {
                paid_ability = Some(Seat::new(&view, &memory, p.context()).rank(selected));
            }
            memory = choice.memory;
            p.apply(p.game.actions()[choice.index].clone());
        } else {
            p.step();
        }
    }
    panic!("run did not settle")
}

// rebootDefense:202
#[test]
fn both_seats_see_the_four_net_trace_before_breach() {
    let mut p = setup(
        json!({"corp":{"credits":20},"runner":{"credits":12,"hand":vec!["sure_gamble";3]},
        "servers":[{"id":"remote1","root":[{"id":"reboot_self_destruct","rezzed":true},{"id":"project_vitruvius","rezzed":false}]}]}),
    );
    assert!(attack(&p, "remote1") <= -100);
    assert!(both(&mut p, "remote1").is_some_and(|rank| rank >= 80));
    assert_eq!(p.game.winner, Some(Corp));
    assert_eq!(p.game.reason.as_deref(), Some("flatline"));
    assert!(p.game.runner.scored.is_empty());
}

// rebootDefense:218
#[test]
fn accept_clearable_tags_but_lose_a_point_instead_of_a_lethal_response() {
    for lethal in [false, true] {
        let mut p =
            setup(json!({"clicks":if lethal{1}else{4},"corp":{"hand":["reboot_news_team"]}}));
        if lethal {
            p.opponent.insert(id("scorched_earth").unwrap(), 2);
        }
        let target = p.game.corp.hand[0].uid;
        launch(&mut p, "hq");
        assert_eq!(p.game.runner.tags, if lethal { 0 } else { 2 });
        assert_eq!(scored(&p, target), lethal);
    }
}

// rebootDefense:246
#[test]
fn each_grid_prices_or_blocks_only_its_own_layers() {
    let p = setup(json!({"rig":["corroder"],"servers":[
        {"id":"rd","ice":["eli_1_0"],"root":[{"id":"reboot_midway_station_grid","rezzed":true}]},
        {"id":"hq","ice":["eli_1_0"],"root":[{"id":"reboot_underway_grid","rezzed":true}]}]}));
    decide(&p, |s| {
        let rd = s.server("rd");
        let hq = s.server("hq");
        let price = |site: &Server| s.breaker_price(&s.view.rig[0], &site.ice[0]).unwrap();
        assert_eq!(price(rd), price(hq) + 2);
        assert!(!crate::runner::bypass_blocked(&rd.ice[0], rd));
        assert!(crate::runner::bypass_blocked(&hq.ice[0], hq));
    })
}

// rebootDefense:275
#[test]
fn disarm_a_winning_franchise_before_accessing_any_agenda() {
    let mut p = setup(
        json!({"servers":[{"id":"remote1","root":[{"id":"reboot_franchise_city","rezzed":true}]}]}),
    );
    let normal = attack(&p, "remote1");
    p.game.corp.points = p.game.goal - 1;
    assert!(attack(&p, "remote1") > normal + 15);
    assert!(attack(&p, "rd") <= -100);
    p.game.runner.credits = 0;
    assert!(
        attack(&p, "remote1") <= 0,
        "fund the removal before returning"
    );
}

// rebootDefense:285
#[test]
fn raiding_even_an_empty_hq_first_unlocks_a_threatened_remote() {
    let p = setup(json!({"runner":{"hand":vec!["sure_gamble";4]},
        "servers":[{"id":"remote1","root":[{"id":"reboot_off_the_grid","rezzed":true},{"id":"project_vitruvius","counters":{"advancement":2}}]}]}));
    assert!(attack(&p, "remote1") <= -100);
    assert!(attack(&p, "hq") > attack(&p, "rd"));
}

#[test]
fn pay_to_restore_hq_success_then_unlock_the_scoring_remote() {
    let mut p = setup(json!({
        "clicks":3, "runner":{"credits":5, "hand":vec!["sure_gamble";5]},
        "servers":[
            {"id":"hq","root":[{"id":"crisium_grid","rezzed":true}]},
            {"id":"remote1","root":[{"id":"reboot_off_the_grid","rezzed":true},
                {"id":"project_vitruvius","counters":{"advancement":2}}]}
        ]
    }));
    for site in ["hq", "hq", "remote1"] {
        let chosen = p.pick();
        assert_eq!(
            chosen.server.as_deref(),
            Some(site),
            "chose {} with {} credits",
            chosen.kind,
            p.game.runner.credits
        );
        both(&mut p, site);
    }
    assert_eq!(p.game.runner.points, 2);
}

// rebootDefense:312
#[test]
fn a_paid_title_denial_outlasts_history_clipping_but_not_the_turn() {
    let name = "reboot_plausible_deniability";
    let mut p = setup(json!({"corp":{"deck":[name]}}));
    let uid = p.game.corp.deck[0].uid;
    assert!(can_take(&p, "rd", name));
    let _ = both(&mut p, "rd");
    assert_eq!(p.game.corp.deck[0].uid, uid);
    assert!(!can_take(&p, "rd", name));
    assert!(can_take(&p, "rd", "project_vitruvius"));
    let mut v = p.observe();
    v.run_events.clear();
    let s = Seat::new(&v, &p.memory, p.context());
    assert!(s.future_steal(s.server("rd"), id(name).unwrap()).is_none());
    p.game.serial += 2;
    assert!(can_take(&p, "rd", name));
    p.game.corp.credits = 0;
    launch(&mut p, "rd");
    assert!(scored(&p, uid));
}

#[test]
fn declining_a_rez_avoids_an_encounter_but_still_triggers_the_pass_payment() {
    let mut p = setup(json!({
        "corp":{"credits":0, "deck":["project_vitruvius"]},
        "runner":{"credits":0,"hand":vec!["sure_gamble";4]},
        "servers":[{"id":"rd","ice":[{"id":"tollbooth","rezzed":false}],
                    "root":[{"id":"reboot_rasmin_bridger","rezzed":true}]}]
    }));
    assert!(attack(&p, "rd") <= 0);
    assert_eq!(inspect(&mut p, Corp, |s| s.run_defense("rd", 0, None).0), 1);
    p.game.runner.credits = 1;
    assert!(attack(&p, "rd") > 0);
    launch(&mut p, "rd");
    assert_eq!(successful(&p, "rd"), 1);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn a_denied_agenda_in_hq_is_a_known_miss_until_the_next_turn() {
    let name = "reboot_plausible_deniability";
    let mut p = setup(json!({"corp":{"hand":[name]}}));
    p.opponent.insert(id(name).unwrap(), 1);
    let _ = both(&mut p, "hq");
    assert!(!can_take(&p, "hq", name));
    let blocked = attack(&p, "hq");
    p.game.serial += 2;
    assert!(attack(&p, "hq") > blocked);
}
