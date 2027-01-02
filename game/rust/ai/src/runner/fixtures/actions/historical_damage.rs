//! tests/ai/historicalDamage.test.ts. Card choices are always made from
//! the Runner's visible actions and the authorized opposing list.
use super::*;

pub(super) fn listed_position(setup: Value, list: &[(&str, u16)]) -> Pilot {
    let mut p = access_position(setup);
    p.opponent = list.iter().map(|(key, n)| (id(key).unwrap(), *n)).collect();
    p
}
pub(super) fn attack(p: &mut Pilot, server: &str) {
    // These reference scenarios start with makeRun, after the launch
    // click would be paid. Preserve that exact number of spare clicks.
    p.game.runner.clicks += 1;
    p.apply(Action::Run(server.to_owned()));
    settle(p);
}
fn claimed(p: &Pilot, print: &str) -> bool {
    p.game.runner.scored.iter().any(|c| c.id.name() == print)
}
fn run_remote(p: &mut Pilot) {
    let offer = p.step();
    assert_eq!(offer.server.as_deref(), Some("remote1"), "{offer:?}");
    settle(p);
}

#[test]
fn covering_the_outer_stop_alone_still_risks_the_inner_breaker_and_hand_limit() {
    let mut p = access_position(json!({
        "clicks":4,
        "runner":{"credits":11,"hand":vec!["sure_gamble";3]},
        "rig":["gauss"],
        "servers":[{"id":"rd","ice":["sandstone","tyr"]}]
    }));
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let s = Seat::new(&v, &p.memory, p.context());
    let quote = |clicks| {
        s.approach_cost(
            "rd",
            s.server("rd").ice.iter(),
            11,
            3,
            0,
            Some(routes::Entry {
                event: None,
                clicks,
                cash: 11,
                setup: Default::default(),
                pending_install: false,
            }),
        )
        .unwrap()
    };
    let stops = quote(1);
    let full = quote(3);
    assert_eq!((stops.clicks, stops.grip), (0, 1));
    assert_eq!((full.clicks, full.grip), (0, 3));
    assert!(stops.risk > full.risk);
}

#[test]
fn one_click_can_switch_off_a_double_tag_attack_without_removing_every_tag() {
    let mut p = listed_position(
        json!({"clicks":1,"runner":{"tags":2,"credits":2,"hand":vec!["sure_gamble";3]}}),
        &[("boom", 1)],
    );
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.tag_damage(1), 0);
    assert_eq!(seat.tag_damage(2), 7);
    assert_eq!(p.pick().kind, "remove-tag");
}

#[test]
fn a_clear_leaves_a_hosted_tag_but_nothing_to_spend_on_damage() {
    let mut p = listed_position(
        json!({"corp":{"hand":["mca_informant"],"credits":10},"runner":{"tags":1},"rig":["kati_jones"]}),
        &[
            ("boom", 1),
            ("end_of_the_line", 1),
            ("high_profile_target", 1),
        ],
    );
    let condition = p.game.corp.hand.pop().unwrap();
    let host = p.game.rig[0].uid;
    p.game.attach_condition(condition, host).unwrap();
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.tag_damage(1), 7);
    assert!(seat.lethal_tag_follow_up(3, 10, 1));
    assert_eq!(seat.tag_damage(0), 2);
    assert!(!seat.lethal_tag_follow_up(3, 10, 0));
}

#[test]
fn obokata_is_payable_at_match_point_but_retaliation_would_kill_an_earlier_steal() {
    let mut p = listed_position(
        json!({"corp":{"identity":"jinteki_personal_evolution","hand":["obokata_protocol"]},"runner":{"hand":vec!["sure_gamble";4]}}),
        &[("obokata_protocol", 1)],
    );
    let uid = p.game.corp.hand[0].uid;
    attack(&mut p, "hq");
    assert!(p.game.corp.hand.iter().any(|c| c.uid == uid));
    p.game.runner.points = 4;
    attack(&mut p, "hq");
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.hand.is_empty());
}

#[test]
fn estimate_all_junebug_counters_and_charge_only_local_steal_taxes() {
    let mut p = listed_position(
        json!({"servers":[
            {"id":"remote1","root":[{"id":"project_junebug","counters":{"advancement":3}}]},
            {"id":"remote2","root":["napd_contract",{"id":"red_herrings","rezzed":true}]}
        ]}),
        &[
            ("project_junebug", 1),
            ("napd_contract", 2),
            ("red_herrings", 1),
        ],
    );
    let v = p.observe();
    let prize = id("napd_contract").unwrap();
    let site = v.servers.iter().find(|s| s.id == "remote2").unwrap();
    let root = site.root.iter().find(|p| !p.rezzed).unwrap();
    p.memory
        .knowledge
        .observed_roots()
        .insert(root.uid.clone(), prize);
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let x = Seat::new(&v, &p.memory, p.context());
    assert_eq!(x.ambush_buffer(x.server("remote1")), 6);
    let exposed = |s: &Server| {
        let (credits, clicks, cards) = x.future_steal(s, prize)?;
        (credits <= 4 && clicks <= 2 && cards <= 5)
            .then(|| crate::prizes::prize(prize, false))
            .flatten()
    };
    assert_eq!(exposed(site), None);
    assert_eq!(exposed(x.server("hq")), Some(2));
}

#[test]
fn spend_armor_before_trashing_the_entire_grip_and_sanctuary() {
    let mut p = access_position(json!({
        "corp":{"hand":["scorched_earth"]},"runner":{"hand":["sure_gamble"],"tags":1},
        "rig":["citadel_sanctuary",{"id":"plascrete_carapace","counters":{"power":4}}]
    }));
    p.game.side = trace7_rules::Side::Corp;
    p.game.active = p.game.side;
    let action = p
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    p.apply(action);
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 1);
    assert!(
        p.game
            .rig
            .iter()
            .any(|p| p.id.name() == "citadel_sanctuary")
    );
}

#[test]
fn an_informant_leaves_the_agenda_slot_available_until_the_critic_uses_it() {
    let mut p = listed_position(
        json!({"corp":{"hand":["napd_contract","mca_informant"]},"runner":{"credits":3},"rig":["film_critic"]}),
        &[("napd_contract", 1), ("mca_informant", 1)],
    );
    let host = p.game.rig[0].uid;
    let slot = p
        .game
        .corp
        .hand
        .iter()
        .position(|p| p.id.name() == "mca_informant")
        .unwrap();
    let condition = p.game.corp.hand.remove(slot);
    p.game.attach_condition(condition, host).unwrap();
    let available = |p: &Pilot| {
        let v = p.observe();
        Seat::new(&v, &p.memory, p.context()).empty_agenda_host()
    };
    assert!(available(&p));
    attack(&mut p, "hq");
    assert!(
        p.game
            .stored_cards(host)
            .any(|p| p.id.name() == "napd_contract")
    );
    assert!(!available(&p));
}

#[test]
fn host_the_unaffordable_agenda_then_take_an_immediate_winning_steal() {
    let mut p = listed_position(
        json!({"corp":{"hand":["napd_contract","napd_contract"]},"runner":{"credits":3},"rig":["film_critic"]}),
        &[("napd_contract", 2)],
    );
    let critic = p.game.rig[0].uid;
    attack(&mut p, "hq");
    assert!(p.game.hosted.iter().any(|c| c.host == Some(critic)));
    assert_eq!(p.step().id, id("film_critic").ok());
    settle(&mut p);
    p.game.runner.points += 2;
    p.game.runner.credits = 4;
    attack(&mut p, "hq");
    assert_eq!(p.game.winner, Some(Runner));
}

fn grid(name: &str, rezzed: bool, credits: i16, clicks: u8, card: &str) -> Pilot {
    listed_position(
        json!({"clicks":clicks,"runner":{"credits":credits,"hand":vec![card;4]},"corp":{"identity":"nbn_controlling_the_message"},"servers":[{"id":"remote1","root":[{"id":name,"rezzed":rezzed}]}]}),
        &[(name, 3), ("project_beale", 3)],
    )
}

#[test]
fn remove_a_revealed_fast_advance_grid_on_the_last_click() {
    let mut p = grid("sansan_city_grid", true, 6, 1, "sure_gamble");
    run_remote(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|p| p.id.name() == "sansan_city_grid")
    );
}
#[test]
fn fund_a_grid_trash_before_committing_the_run_on_a_scoring_remote() {
    for (name, revealed) in [
        ("reboot_sansan_city_grid", false),
        ("sansan_city_grid", true),
    ] {
        let cost = id(name).unwrap().card().trash.unwrap();
        let mut p = grid(name, revealed, cost - 1, 2, "diesel");
        assert_eq!(p.step().kind, "credit");
        settle(&mut p);
        run_remote(&mut p);
        assert!(p.game.corp.discard.iter().any(|p| p.id.name() == name));
    }
}

const CTM: &str = "nbn_controlling_the_message";

#[test]
fn reserve_the_likely_advanced_steal_fee_and_click_after_paying_for_ice() {
    for (name, fee, clicks) in [
        ("napd_contract", 4, 0),
        ("reboot_napd_contract", 3, 0),
        ("ikawah_project", 2, 1),
    ] {
        let counters = id(name).unwrap().card().advancement.unwrap() - 3;
        let mut p = listed_position(
            json!({"clicks":2+clicks,"corp":{"identity":CTM},
                "runner":{"credits":fee,"hand":vec!["diesel";4]},"rig":["corroder"],
                "servers":[{"id":"remote1","root":[{"id":name,"counters":{"advancement":counters}}],"ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[(name, 3), ("project_beale", 3), ("ice_wall", 3)],
        );
        assert_eq!(p.step().kind, "credit", "{name}");
        settle(&mut p);
        run_remote(&mut p);
        assert!(claimed(&p, name));
    }
}

fn bioroid(prize: &str, inner: Option<&str>, grip: Vec<&str>, list: &[(&str, u16)]) -> Pilot {
    let mut ice = vec![];
    if let Some(layer) = inner {
        ice.push(json!({"id":layer,"rezzed":true}));
    }
    ice.push(json!({"id":"eli_1_0","rezzed":true}));
    let mut setup = json!({"clicks":3,"runner":{"credits":4,"hand":grip},"rig":["corroder"],
        "servers":[{"id":"remote1","root":[{"id":prize,"counters":{"advancement":1}}],"ice":ice}]});
    if inner.is_none() {
        setup["corp"] = json!({"identity":CTM});
    }
    listed_position(setup, list)
}

#[test]
fn after_breaking_no_steal_keep_the_clicks_to_pass_the_inner_bioroid() {
    for inner in [true, false] {
        let mut ice = vec![];
        if inner {
            ice.push(json!({"id":"hakarl_1_0","rezzed":true}));
        }
        ice.push(json!({"id":"ansel_1_0","rezzed":true}));
        let mut p = listed_position(
            json!({"clicks":3,"runner":{"hand":["diesel","diesel"]},"rig":["the_twinning"],
                "servers":[{"id":"remote1","root":["project_beale"],"ice":ice}]}),
            &[("project_beale", 3), ("ansel_1_0", 3), ("hakarl_1_0", 3)],
        );
        attack(&mut p, "remote1");
        assert!(claimed(&p, "project_beale"));
        assert_eq!(p.game.runner.hand.len(), 2);
        if inner {
            assert_eq!(p.game.runner.clicks, 0);
        } else {
            assert_eq!(p.game.rig.len(), 1);
        }
    }
}

#[test]
fn click_through_the_last_bioroid_to_preserve_steal_credits() {
    let mut p = bioroid(
        "reboot_napd_contract",
        None,
        vec!["diesel"; 4],
        &[
            ("reboot_napd_contract", 3),
            ("project_beale", 3),
            ("eli_1_0", 3),
        ],
    );
    run_remote(&mut p);
    assert!(claimed(&p, "reboot_napd_contract"));
    assert_eq!(p.game.runner.clicks, 0);
}

#[test]
fn price_the_inner_ice_and_access_damage_before_spending_clicks_on_a_bioroid() {
    let mut p = bioroid(
        "reboot_fetal_ai",
        Some("pup"),
        vec!["sure_gamble"; 2],
        &[("reboot_fetal_ai", 3), ("eli_1_0", 3), ("pup", 2)],
    );
    run_remote(&mut p);
    assert!(claimed(&p, "reboot_fetal_ai"));
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.runner.clicks, 0);
}

#[test]
fn targetless_program_trashes_leave_clicks_for_both_inner_stops() {
    let mut p = listed_position(
        json!({
            "clicks":2,"runner":{"credits":17,"hand":["datasucker","surfer","surfer","surfer"]},
            "corp":{"credits":7, "hand":["hedge_fund"]},
            "rig":["reboot_armitage_codebusting"],
            "servers":[{"id":"remote1","ice":["reboot_heimdall_1_0","ichi_1_0"],
                "root":[{"id":"project_atlas","counters":{"advancement":1}}]}]
        }),
        &[
            ("project_atlas", 1),
            ("reboot_heimdall_1_0", 1),
            ("ichi_1_0", 1),
            ("hedge_fund", 9),
        ],
    );
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let outer = &s.server("remote1").ice[1];
    let program = s
        .hand
        .iter()
        .find(|p| p.id == id("datasucker").ok())
        .unwrap();
    assert!(s.targetless_trashes(outer, Some(program)).is_none());
    let projected = s.targetless_trashes(outer, None).unwrap();
    assert!(projected.subs[..2].iter().all(|row| s.threat(row) == 0));
    assert!(s.threat(&projected.subs[2]) > 0);
    attack(&mut p, "remote1");
    assert!(claimed(&p, "project_atlas"));
}

#[test]
fn keep_all_clicks_for_the_deeper_stop() {
    let mut p = bioroid(
        "project_atlas",
        Some("turing"),
        vec![],
        &[
            ("project_atlas", 1),
            ("reboot_napd_contract", 3),
            ("eli_1_0", 2),
            ("turing", 1),
        ],
    );
    attack(&mut p, "remote1");
    assert!(claimed(&p, "project_atlas"));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn reserve_the_blind_hq_breach_fee_without_losing_a_required_click() {
    for (name, cash, remaining) in [("napd_contract", 4, 0), ("ikawah_project", 6, 1)] {
        let mut p = listed_position(
            json!({"clicks":2,"corp":{"hand":[name]},"runner":{"credits":cash},"rig":["corroder"],
            "servers":[{"id":"hq","ice":[{"id":"eli_1_0","rezzed":true}]}]}),
            &[(name, 2), ("eli_1_0", 3), ("hedge_fund", 3)],
        );
        attack(&mut p, "hq");
        assert!(claimed(&p, name), "{name}");
        assert_eq!(p.game.runner.credits, 0);
        assert_eq!(p.game.runner.clicks, remaining);
    }
}

#[test]
fn preserve_temporary_credits_for_the_known_top_agenda() {
    let mut p = listed_position(
        json!({"corp":{"hand":["eli_1_0"],"deck":["napd_contract"]},"runner":{"credits":0},"rig":["corroder"]}),
        &[("napd_contract", 1), ("eli_1_0", 3), ("hedge_fund", 3)],
    );
    attack(&mut p, "rd");
    assert_eq!(p.game.corp.deck[0].id.name(), "napd_contract");
    let mut ice = p.game.corp.hand.remove(0);
    ice.rezzed = true;
    ice.faceup = true;
    ice.installed = p.game.serial;
    p.game.server_mut("rd").unwrap().ice.push(ice);
    p.game.bad_pub = 4;
    p.game.runner.clicks = 2;
    attack(&mut p, "rd");
    assert!(claimed(&p, "napd_contract"));
    assert_eq!(p.game.runner.clicks, 0);
}

#[test]
fn leave_an_optional_damage_cost_if_the_run_end_would_flatline_us() {
    for winning in [false, true] {
        let mut p = access_position(json!({
          "corp":{"identity":"the_syndicate_profit_over_principle","hand":["obokata_protocol"]},
          "runner":{"hand":["stimhack","sure_gamble","sure_gamble","sure_gamble","sure_gamble"]}
        }));
        if winning {
            p.game.runner.points = p.game.goal - 3;
        }
        p.choose(|a| a.kind == "play" && a.id == id("stimhack").ok());
        p.choose(|a| a.pick_purpose == Some(PickPurpose::Run) && a.mode.as_deref() == Some("hq"));
        settle(&mut p);
        assert_eq!(claimed(&p, "obokata_protocol"), winning);
        assert_eq!(p.game.runner.core, if winning { 0 } else { 1 });
        assert_eq!(p.game.winner, winning.then_some(Runner));
    }
}

#[test]
fn keep_a_core_damage_event_for_a_breach_that_needs_the_credits() {
    let p = listed_position(
        json!({"clicks": 1,
            "runner": {"credits": 8, "hand": vec!["stimhack";3]},
            "corp": {"deck": ["hedge_fund", "offworld_office"]}
        }),
        &[("offworld_office", 3), ("hedge_fund", 9)],
    );
    let choice = p.pick();
    assert_eq!(choice.kind, "run", "{choice:?}");
    assert_eq!(choice.server.as_deref(), Some("rd"), "{choice:?}");
    let mut p = listed_position(
        json!({"clicks": 1,
            "runner": {"credits": 0, "hand": ["stimhack"],
                "scored": ["offworld_office", "offworld_office"]},
            "corp": {"discard": ["napd_contract"]}
        }),
        &[
            ("napd_contract", 1),
            ("offworld_office", 2),
            ("hedge_fund", 9),
        ],
    );
    let points = p.game.runner.points;
    p.game.runner.points = 0;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let offer = v
        .offers
        .iter()
        .find(|a| a.id == id("stimhack").ok())
        .unwrap();
    assert!(s.offered_route(offer, "archives") < 0);
    p.game.runner.points = points;
    let choice = p.step();
    assert_eq!(choice.id, Some(id("stimhack").unwrap()), "{choice:?}");
    settle(&mut p);
    assert!(claimed(&p, "napd_contract"));
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn the_run_event_cannot_also_pay_a_grip_breaker() {
    let mut p = listed_position(
        json!({
            "clicks":1,
            "runner":{"hand":["stimhack"]}, "rig":["faust"],
            "servers":[{"id":"remote1","root":["oaktown_renovation"],"ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        &[
            ("ice_wall", 1),
            ("oaktown_renovation", 1),
            ("hedge_fund", 8),
        ],
    );
    p.game.runner.points = p.game.goal - 2;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let event = v
        .offers
        .iter()
        .find(|a| a.id == id("stimhack").ok())
        .unwrap();
    assert!(s.offered_route(event, "remote1") <= 0);
    run_remote(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn do_not_upgrade_an_asset_run_to_a_lethal_payment_event() {
    let mut p = listed_position(
        json!({
          "clicks":2,
          "corp":{"identity":"jinteki_personal_evolution"},
          "runner":{"credits":12,"hand":["stimhack"],"deck":[]},
          "servers":[{"id":"remote1","root":[{"id":"jackson_howard","rezzed":true}]}]
        }),
        &[("jackson_howard", 1), ("hedge_fund", 8)],
    );
    p.game.runner.points = p.game.goal - 2;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let basic = v
        .offers
        .iter()
        .find(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
        .unwrap();
    assert!(s.fund_trash_run(basic).is_none());
    assert_ne!(p.pick().id, id("stimhack").ok());
}

#[test]
fn after_spending_the_last_grip_card_keep_the_counter_reserved_for_the_inner_toll() {
    let mut p = listed_position(
        json!({
            "clicks":1, "runner":{"credits":3,"hand":["stimhack"]}, "rig":["faust","d4v1d"],
            "servers":[{"id":"remote1","root":["oaktown_renovation"],"ice":[
                {"id":"tollbooth","rezzed":true}, {"id":"ice_wall","rezzed":true}
            ]}]
        }),
        &[
            ("ice_wall", 1),
            ("tollbooth", 1),
            ("oaktown_renovation", 1),
            ("hedge_fund", 7),
        ],
    );
    p.game.runner.points = p.game.goal - 2;
    p.game
        .rig
        .iter_mut()
        .find(|tool| tool.id.name() == "d4v1d")
        .unwrap()
        .power = 1;
    run_remote(&mut p);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn give_up_clicks_to_avoid_core_damage_on_access() {
    use trace7_rules::observation::Toll;

    for (upgrade, spare, cash, grip, lost) in [
        ("mr_hendrik", 3, 1, 4, 3),
        ("mr_hendrik", 2, 12, 4, 2),
        ("mr_hendrik", 1, 0, 0, 1),
        ("tempus", 3, 1, 4, 2),
    ] {
        let mut p = access_position(json!({
            "clicks":spare + 1,
            "corp":{"identity":"thule_subsea_safety_below","credits":2},
            "runner":{"identity":"zahya_sadeghi_versatile_smuggler",
                      "credits":cash,"hand":vec!["sure_gamble";grip]},
            "servers":[{"id":"remote1","root":[{"id":upgrade,"rezzed":false}]}]
        }));
        p.apply(Action::Run("remote1".into()));
        // Let the Corp pay for the ambush or win the trace. Only the
        // resulting Runner choice is under test.
        for _ in 0..30 {
            let menu = p.game.actions();
            if menu.contains(&Action::Answer(true)) {
                if p.game.side == Runner {
                    break;
                }
                p.apply(Action::Answer(true));
            } else if menu.contains(&Action::Bid(0)) {
                p.apply(Action::Bid(0));
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.runner.clicks, spare);
        assert!(
            p.observe()
                .offers
                .iter()
                .any(|o| { o.answer == Some(false) && o.toll == Some(Toll::CoreDamage(1)) })
        );
        let picked = p.step();
        assert_eq!(picked.click_impact(), i64::from(lost));
        assert_eq!(picked.toll, Some(Toll::LoseClicks(lost as u8)), "{upgrade}");
        assert_eq!(picked.click_cost, 0);
        assert_eq!(p.game.runner.clicks, spare - lost);
        assert_eq!(p.game.runner.credits, cash);
        assert_eq!(p.game.runner.hand.len(), grip);
        assert_eq!(p.game.runner.core, 0);
        assert!(p.game.winner.is_none());
    }
}

#[test]
fn pay_the_post_steal_damage_cost_budgeted_on_approach_when_offered() {
    for (cash, winner, core, remaining) in [(2, false, 0, 0), (1, false, 1, 1), (2, true, 0, 2)] {
        let mut p = access_position(json!({
            "corp":{"identity":"thule_subsea_safety_below","deck":["offworld_office"]},
            "runner":{"credits":cash,"hand":["sure_gamble","sure_gamble","sure_gamble"]}
        }));
        if winner {
            p.game.runner.points = p.game.goal - 2;
        }
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
        settle(&mut p);
        assert_eq!(p.game.winner.is_some(), winner);
        assert_eq!(p.game.runner.core, core);
        assert_eq!(p.game.runner.credits, remaining);
    }
}

#[test]
fn a_winning_exchange_threat_needs_a_tag_clear_even_at_full_grip() {
    for (lost, wins) in [("degree_mill", true), ("breaking_news", false)] {
        let mut p = listed_position(
            json!({"clicks":1,"corp":{"scored":["offworld_office","offworld_office","breaking_news"]},
                "runner":{"tags":1,"credits":2,"scored":[lost],"hand":vec!["sure_gamble";5]}}),
            &[("exchange_of_information", 1)],
        );
        p.game.corp.points = 5;
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(seat.tag_damage_at(1, true), 0);
        assert!(!seat.fatal_tag_swap(0));
        assert_eq!(seat.fatal_tag_swap(1), wins);
        if wins {
            assert_eq!(p.pick().kind, "remove-tag");
        }
    }
}

#[test]
fn reserve_ambush_cover_after_both_grip_breaks_before_launching() {
    // At three credits the Corp needs the encounter gain to arm Snare!.
    for bank in [0, 3, 9] {
        let mut p = access_position(json!({
            "clicks":3,
            "corp":{"credits":bank,"identity":"reboot_near_earth_hub_broadcast_center",
                    "deck":["project_beale","project_beale","snare"]},
            "runner":{"identity":"reboot_whizzard_master_gamer","credits":0,
                      "hand":["liberated_account","career_fair","reboot_adjusted_chronotype"]},
            "rig":[{"id":"medium","counters":{"virus":1}},"datasucker","reboot_faust"],
            "servers":[{"id":"rd","ice":["pop_up_window","reboot_guard"]}]
        }));
        p.game.goal = 7;
        p.opponent = registered("reboot-precon-22");
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let s = Seat::new(&v, &p.memory, p.context());
        let site = s.server("rd");
        let after = s
            .approach_cost(
                "rd",
                site.ice.iter(),
                0,
                3,
                0,
                Some(routes::Entry {
                    event: None,
                    clicks: 2,
                    cash: 0,
                    setup: Default::default(),
                    pending_install: false,
                }),
            )
            .unwrap();
        assert_eq!(after.grip, 1);
        assert_eq!(after.corp_credits, bank + 1);
        assert_eq!(s.run("rd", 0) > 0, bank == 0);
        if bank > 0 {
            for _ in 0..2 {
                assert_eq!(p.step().kind, "draw");
                settle(&mut p);
            }
        }
        assert_eq!(p.step().server.as_deref(), Some("rd"));
        settle(&mut p);
        assert!(claimed(&p, "project_beale"));
        assert_eq!(p.game.runner.hand.len(), if bank > 0 { 3 } else { 1 });
    }
}

#[test]
fn preserve_draw_clicks_when_an_advanced_remote_can_fund_a_lethal_activation() {
    let mut p = listed_position(
        json!({
            "clicks":2, "runner":{"credits":3,"hand":["fisk_investment_seminar"]},
            "rig":["paparazzi","data_leak_reversal"],
            "corp":{"identity":"jinteki_personal_evolution","credits":3},
            "servers":[
                {"id":"remote1", "root":[{"id":"house_of_knives","rezzed":false,
                    "counters":{"advancement":3}}]},
                {"id":"remote2","root":[{"id":"bio_ethics_association","rezzed":false}]},
                {"id":"remote3","root":[{"id":"genetics_pavilion","rezzed":true}]}
            ]
        }),
        &[
            ("house_of_knives", 3),
            ("bio_ethics_association", 3),
            ("genetics_pavilion", 3),
            ("hedge_fund", 8),
            ("project_junebug", 2),
        ],
    );
    let defend = |p: &Pilot| {
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        s.defend_net_reply().map(|i| v.offers[i].kind.key())
    };
    // The unknown installed asset must not count as a known hit.
    assert_eq!(defend(&p), None);
    p.opponent.insert(id("ronin").unwrap(), 3);
    for _ in 0..2 {
        assert_eq!(defend(&p), Some("draw"));
        assert_eq!(p.step().kind, "draw");
        settle(&mut p);
    }
    assert_eq!(p.game.runner.hand.len(), 3);
}

#[test]
fn a_score_and_visible_start_hit_cannot_spend_the_same_grip_card() {
    let mut p = listed_position(
        json!({
            "clicks":1, "runner":{"credits":0,"hand":["sure_gamble"]},
            "rig":["paparazzi","data_leak_reversal"],
            "corp":{"identity":"jinteki_personal_evolution","credits":3},
            "servers":[
                {"id":"remote1", "root":[{"id":"house_of_knives","rezzed":false,
                    "counters":{"advancement":3}}]},
                {"id":"remote2","root":[{"id":"bio_ethics_association","rezzed":true}]}
            ]
        }),
        &[
            ("house_of_knives", 3),
            ("bio_ethics_association", 3),
            ("hedge_fund", 8),
            ("project_junebug", 2),
        ],
    );
    assert_eq!(p.step().kind, "draw");
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 2);
}
