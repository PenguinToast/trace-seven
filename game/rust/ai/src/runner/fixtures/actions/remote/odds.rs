//! Actual answers and public forecasts use the same costs. Keep the
//! hidden physical cards in a Pilot, outside the planner's observation.
use super::*;
use crate::runner::contest::Attack;

pub(super) fn attack(s: &Seat<'_>) -> Attack<'static> {
    Attack {
        value: 0,
        budget: s.credits,
        grip: s.hand.len() as i64,
        tax: 0,
        entry: routes::Entry {
            event: None,
            cash: s.credits,
            clicks: s.clicks - 1,
            setup: Default::default(),
            pending_install: false,
        },
    }
}

fn scenario(ice: Value, rig: Value, list: &[(&str, u16)]) -> Pilot {
    remote(
        json!({
    "corp":{"identity":"weyland_consortium_building_a_better_world"},
    "rig":rig,
    "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false}],"ice":ice}]}),
        list,
    )
}

fn odds(p: &Pilot, with: Option<Seen>, agenda: &str) -> Option<(f64, f64)> {
    let mut v = p.observe();
    if let Some(tool) = with {
        v.rig.push(tool);
    }
    let memory = p.memory.observed(&v);
    let actor = Seat::new(&v, &memory, p.context());
    let site = actor.server("remote1");
    let (fee, clicks, cards) = actor.future_steal(site, id(agenda).unwrap())?;
    actor.breach_forecast(site, attack(&actor), 8, |a| {
        f64::from(a.credits >= fee && a.clicks >= clicks && a.grip >= cards)
    })
}

fn reach(p: &Pilot) -> (f64, f64) {
    odds(p, None, "project_atlas").unwrap()
}

fn score(p: &mut Pilot) {
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
}

// remoteOdds:10
#[test]
fn install_the_likely_decoder_before_a_threatened_score_without_knowing_the_guard() {
    let setup = |print: &str| {
        let mut p = remote(
            json!({
                "corp":{"identity":"weyland_consortium_building_a_better_world","credits":8},
                "runner":{"credits":7,"hand":["gordian_blade","corroder","surfer","disrupter"]},
                "clicks":2,
                "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false,"counters":{"advancement":1}}],"ice":[{"id":print,"rezzed":false}]}]
            }),
            &[
                ("enigma", 3),
                ("quandary", 3),
                ("ice_wall", 1),
                ("project_atlas", 2),
            ],
        );
        p.game.corp.points = p.game.goal - 2;
        p
    };
    let mut p = setup("enigma");
    let first = p.pick();
    assert_eq!(first.id, id("gordian_blade").ok());
    assert_eq!(first, setup("ice_wall").pick());
    let prize = p.game.servers[3].root[0].uid;
    p.step();
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    for _ in 0..72 {
        if p.game.run.is_none() {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else if let Some(i) = p.observe().offers.iter().position(|a| a.kind == "rez") {
            p.apply(p.game.actions()[i].clone());
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass();
        } else {
            p.apply(p.game.actions()[0].clone());
        }
    }
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
}

// remoteOdds:47
#[test]
fn a_run_start_hit_reserves_two_grip_cards_before_any_are_discarded_for_breaks() {
    let mut p = remote(
        json!({
        "rig":["corroder"], "runner":{"hand":["sure_gamble","mimic","faerie"]},
        "servers":[{"id":"remote1","root":[{"id":"nisei_mk_ii","rezzed":false},{"id":"reboot_phlegethon","rezzed":true}],"ice":[{"id":"reboot_thicket","rezzed":true}]}]}),
        &[("nisei_mk_ii", 1)],
    );
    for (cash, chance) in [(4, 1.), (3, 0.)] {
        p.game.runner.credits = cash;
        assert_eq!(odds(&p, None, "nisei_mk_ii").unwrap().0, chance);
    }
    p.game.runner.credits = 4;
    score(&mut p);
    assert_eq!(p.game.runner.credits, 0);
}

// remoteOdds:68
#[test]
fn each_possible_winning_agenda_still_needs_its_own_steal_budget_after_the_wall() {
    let mut p = remote(
        json!({
      "corp":{"identity":"jinteki_personal_evolution","credits":9},
      "runner":{"hand":["faerie","mimic","yog_0","sure_gamble"]},"rig":["corroder"],
      "servers":[{"id":"remote1","root":[{"id":"nisei_mk_ii","rezzed":false,"counters":{"advancement":2}}],"ice":[{"id":"ice_wall","rezzed":false}]}]}),
        &[
            ("ice_wall", 1),
            ("enigma", 1),
            ("nisei_mk_ii", 1),
            ("napd_contract", 1),
            ("fetal_ai", 1),
        ],
    );
    p.game.corp.points = p.game.goal - 2;
    for (cash, grip, expected) in [
        (4, 4, [0.5, 0., 0.5]),
        (5, 4, [0.5, 0.5, 0.5]),
        (9, 1, [0.5, 0.5, 0.]),
    ] {
        p.game.runner.credits = cash;
        p.game.runner.hand.truncate(grip);
        let agendas = ["nisei_mk_ii", "napd_contract", "fetal_ai"];
        let reach = agendas.map(|name| {
            let (breach, steal) = odds(&p, None, name).unwrap();
            assert_eq!(breach, 0.5);
            steal
        });
        assert_eq!(reach, expected);
        if grip == 4 {
            let v = p.observe();
            let memory = p.memory.observed(&v);
            let actor = Seat::new(&v, &memory, p.context());
            let site = actor.server("remote1");
            let forecast = actor.remote_forecast(site).unwrap();
            let denied: f64 = forecast
                .candidates()
                .map(|(print, weight)| {
                    weight
                        * reach[agendas
                            .iter()
                            .position(|name| id(name).ok() == Some(print))
                            .unwrap()]
                })
                .sum();
            assert!(denied > 0.);
            assert_eq!(
                actor.denied_wins(site, attack(&actor), &forecast),
                Some(denied)
            );
        }
    }
}

// remoteOdds:99
#[test]
fn a_directive_click_break_depends_on_spare_clicks_for_either_hidden_slot() {
    let mut p = scenario(
        json!([{"id":"ice_wall","rezzed":false},{"id":"tollbooth","rezzed":false}]),
        json!(["always_be_running"]),
        &[("ice_wall", 1), ("tollbooth", 3), ("project_atlas", 3)],
    );
    p.game.corp.credits = 5;
    for (spare, risk) in [(1, 0.5), (2, 0.), (1, 0.5)] {
        p.game.runner.clicks = spare + 1;
        assert_eq!(1. - reach(&p).0, risk);
    }
}

// remoteOdds:115
#[test]
fn each_layer_competes_for_the_rez_bank_and_only_breaks_can_use_the_hosted_credit() {
    let mut p = remote(
        json!({
        "corp":{"hand":["reboot_predictive_algorithm"]},
        "rig":["corroder",{"id":"reboot_epiph4ny","counters":{"credit":1}}],
        "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false}],"ice": vec![json!({"id":"wall_of_static","rezzed":false});3]}]}),
        &[("wall_of_static", 3), ("project_atlas", 3)],
    );
    p.game.active = Corp;
    p.game.side = Corp;
    p.choose(|a| a.kind == "play" && a.id == id("reboot_predictive_algorithm").ok());
    settle(&mut p);
    p.game.active = Runner;
    p.game.side = Runner;
    for (corp, runner, breach, steal, price) in [
        (5, 4, 1., 1., 4),
        (6, 4, 1., 0., 0),
        (6, 6, 1., 1., 6),
        (9, 4, 0., 0., 0),
    ] {
        p.game.corp.credits = corp;
        p.game.runner.credits = runner;
        assert_eq!(reach(&p), (breach, steal));
        if price > 0 {
            let v = p.observe();
            let m = p.memory.observed(&v);
            let actor = Seat::new(&v, &m, p.context());
            let site = actor.server("remote1");
            let fee = actor
                .future_steal(site, id("project_atlas").unwrap())
                .unwrap();
            let (chance, remaining) = actor
                .breach_forecast(site, attack(&actor), 8, |a| {
                    assert_eq!(actor.clicks - a.clicks + fee.1, 1);
                    (a.credits - fee.0) as f64
                })
                .unwrap();
            assert_eq!((actor.credits - remaining as i64, chance), (price, 1.));
        }
    }
}

// remoteOdds:140
#[test]
fn the_corp_can_reserve_its_rez_for_an_inner_stop() {
    let mut p = scenario(
        json!([{"id":"guard","rezzed":false},{"id":"bastion","rezzed":false}]),
        json!(["corroder"]),
        &[("bastion", 1), ("guard", 1), ("project_atlas", 3)],
    );
    p.game.corp.credits = 4;
    p.game.servers[3].ice[1].runner_seen = true;
    assert_eq!(reach(&p).0, 0.);
}

// remoteOdds:152
#[test]
fn one_directive_cannot_break_both_an_exposed_and_an_unseen_wall() {
    let mut p = scenario(
        json!([{"id":"ice_wall","rezzed":true},{"id":"ice_wall","rezzed":false}]),
        json!(["always_be_running"]),
        &[("ice_wall", 2), ("project_atlas", 3)],
    );
    p.game.runner.clicks = 5;
    p.game.corp.credits = 1;
    assert_eq!(reach(&p).0, 0.);
}

// remoteOdds:165
#[test]
fn an_installed_breakers_declaration_is_committed_before_any_hidden_ice_is_revealed() {
    for (layers, extra, chance) in [(1, false, 0.5), (2, false, 0.), (2, true, 1.)] {
        let guards = [
            json!({"id":"quandary","rezzed":false}),
            json!({"id":"ice_wall","rezzed":false}),
        ];
        let mut p = scenario(
            json!(&guards[..layers]),
            if extra {
                json!(["corroder"])
            } else {
                json!([])
            },
            &[("ice_wall", 1), ("quandary", 1), ("project_atlas", 2)],
        );
        p.game.corp.credits = 10;
        p.game.runner.credits = 10;
        let projected = Seen {
            id: id("chameleon").ok(),
            uid: "next-install".into(),
            ..Default::default()
        };
        assert_eq!(
            odds(&p, Some(projected), "project_atlas").unwrap().0,
            chance
        );
    }
}

fn boost(guards: Value, list: &[(&str, u16)]) -> Pilot {
    remote(
        json!({"runner":{"credits":1,"hand":["sure_gamble","mimic"]},"corp":{"credits":10},
        "rig":["corroder","yog_0","net_ready_eyes"],"servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false}],"ice":guards}]}),
        list,
    )
}

// remoteOdds:183
#[test]
fn one_boost_applies_to_the_same_tool_on_both_lotus_fields_in_the_plan_and_the_run() {
    let mut p = boost(
        json!([{"id":"lotus_field","rezzed":true},{"id":"lotus_field","rezzed":true},{"id":"wall_of_static","rezzed":true}]),
        &[("project_atlas", 1)],
    );
    assert_eq!(reach(&p).1, 0.);
    p.game.runner.credits = 2;
    assert_eq!(reach(&p).1, 1.);
    score(&mut p);
}

// remoteOdds:205
#[test]
fn a_run_start_boost_cannot_follow_the_hidden_world_and_blind_play_has_no_list() {
    let mut p = boost(
        json!([{"id":"lotus_field","rezzed":false}]),
        &[
            ("lotus_field", 1),
            ("wall_of_static", 1),
            ("project_atlas", 1),
        ],
    );
    assert_eq!(reach(&p).0, 0.5);
    p.level = 1;
    p.opponent.clear();
    assert_eq!(odds(&p, None, "project_atlas"), None);
}

// remoteOdds:222
#[test]
fn one_partial_counter_break_saves_a_click_for_the_next_bioroid() {
    let mut p = scenario(
        json!([{"id":"eli_1_0","rezzed":true},{"id":"eli_1_0","rezzed":true},{"id":"reboot_hudson_1_0","rezzed":true}]),
        json!(["corroder", "reboot_d4v1d"]),
        &[("project_atlas", 1)],
    );
    p.game.runner.credits = 5;
    p.game.runner.clicks = 4;
    let tool = p
        .game
        .rig
        .iter()
        .position(|t| Some(t.id) == id("reboot_d4v1d").ok())
        .unwrap();
    for n in [0, 1] {
        p.game.rig[tool].power = n;
        assert_eq!(reach(&p).1, f64::from(n));
    }
    score(&mut p);
}

// remoteOdds:245
#[test]
fn two_bioroids_cannot_both_take_the_same_power_counter() {
    let mut p = scenario(
        json!([{"id":"reboot_hudson_1_0","rezzed":true},{"id":"reboot_hudson_1_0","rezzed":true}]),
        json!(["reboot_d4v1d"]),
        &[("project_atlas", 1)],
    );
    p.game.rig[0].power = 1;
    p.game.runner.clicks = 3;
    assert_eq!(reach(&p).1, 0.);
}

#[test]
fn the_release_prompt_keeps_the_breaker_needed_for_this_attack() {
    for barrier in [false, true] {
        let mut ice = vec![json!({"id":"enigma","rezzed":true})];
        if barrier {
            ice.push(json!({"id":"ice_wall","rezzed":true}));
        }
        let mut p = remote(
            json!({
               "corp":{"identity":"weyland_consortium_building_a_better_world","credits":8},
               "runner":{"credits":9,"hand":["gordian_blade","surfer","disrupter"]},
               "rig":["corroder","mimic","magnum_opus"],
               "clicks":2,
               "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false,"counters":{"advancement":2}}],"ice":ice}]
            }),
            &[("project_atlas", 3), ("ice_wall", 3), ("enigma", 3)],
        );
        p.game.runner.points = p.game.goal - 2;
        p.game.corp.points = p.game.goal - 2;
        p.game.manual_funding = [barrier; 2];
        let decoder = id("gordian_blade").unwrap();
        p.game.runner.credits = 4;
        assert_ne!(p.pick().id, Some(decoder));
        p.game.runner.credits = 9;
        assert_eq!(p.step().id, Some(decoder));
        settle(&mut p);
        let kept = |name| p.game.rig.iter().any(|c| c.id == id(name).unwrap());
        assert!(kept("magnum_opus"));
        assert_eq!(kept("corroder"), barrier);
        assert_eq!(kept("mimic"), !barrier);
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
    }
}

#[test]
fn a_waived_memory_cost_does_not_require_a_sacrifice() {
    let mut p = remote(
        json!({
            "corp":{"identity":"weyland_consortium_building_a_better_world","credits":8},
            "runner":{"credits":9,"hand":["zu_13_key_master","surfer","disrupter"]},
            "rig":["corroder","mimic","magnum_opus","rabbit_hole","rabbit_hole"],
            "clicks":2,
            "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false,"counters":{"advancement":2}}],"ice":[{"id":"enigma","rezzed":true}]}]
        }),
        &[("project_atlas", 3), ("enigma", 3)],
    );
    p.game.runner.points = p.game.goal - 2;
    p.game.corp.points = p.game.goal - 2;
    let r = p.observe().runner;
    assert_eq!(r.memory, r.max_memory);
    assert_eq!(p.step().id, id("zu_13_key_master").ok());
    settle(&mut p);
    assert_eq!(p.game.rig.len(), 6);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}
