//! tests/ai/runnerTags.test.ts
use super::*;

#[test]
fn use_the_tagged_breach_then_clear_unless_the_payout_is_needed_to_steal() {
    for (clear, cash, clicks, run_first) in [
        (None, 6, 2, true),
        (Some("friend_of_a_friend"), 4, 2, true),
        (Some("hannah_wheels_pilintra"), 4, 2, true),
        (Some("friend_of_a_friend"), 3, 2, false),
        (Some("hannah_wheels_pilintra"), 4, 1, false),
    ] {
        let mut rig = vec!["manuel_lattes_de_moura"];
        rig.extend(clear);
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":clicks,
                "runner":{"tags":1,"credits":cash,"hand":["unity","unity"]},
                "corp":{"credits":8,"hand":["end_of_the_line"],
                    "deck":["hedge_fund","napd_contract","napd_contract","napd_contract"]},
                "rig":rig,
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[
                ("end_of_the_line", 1),
                ("hedge_fund", 9),
                ("napd_contract", 3),
                ("ice_wall", 1),
            ],
        );
        if run_first {
            let run = p.step();
            assert_eq!(run.server.as_deref(), Some("rd"), "{clear:?} {run:?}");
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
            assert_eq!(p.game.runner.credits, cash - 4);
        }
        let a = p.step();
        assert_eq!(a.id, clear.and_then(|key| id(key).ok()), "{a:?}");
        settle(&mut p);
        assert_eq!(p.game.runner.tags, 0);
    }
}

#[test]
fn a_discounted_clear_draws_once_then_reserves_the_basic_clear_price() {
    let vic = "virtual_intelligence_p_i_you_can_call_me_vic";
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":2,
            "runner":{"identity":vic,"tags":2,"credits":3,
                "hand":["sure_gamble"],"deck":["sure_gamble","sure_gamble"]},
            "corp":{"credits":8,"hand":["end_of_the_line"]}
        }),
        &[("end_of_the_line", 1)],
    );
    let a = p.step();
    assert_eq!(a.id, id(vic).ok());
    assert_eq!((a.click_cost, a.credit_cost), (1, 1));
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 2);
    assert_eq!(p.game.runner.credits, 2);
    assert_eq!(p.step().kind, "remove-tag");
    settle(&mut p);
    assert_eq!(p.game.runner.tags, 0);
}

#[test]
fn a_charge_can_clear_without_using_the_last_click_or_credits() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1,
            "runner":{"tags":2,"credits":2,"hand":["sure_gamble"],"deck":["sure_gamble"]},
            "rig":[{"id":"aaron_marron","counters":{"power":1}}],
            "corp":{"credits":8,"hand":["end_of_the_line"]}
        }),
        &[("end_of_the_line", 1)],
    );
    p.game.phase = Phase::Response;
    p.game.combine().unwrap();
    let offered = p.observe();
    assert_eq!(p.step().id, id("aaron_marron").ok(), "{:?}", offered.offers);
    settle(&mut p);
    assert_eq!(p.game.runner.tags, 1);
    assert_eq!(p.game.runner.hand.len(), 2);
    assert_eq!(p.step().kind, "remove-tag");
}

#[test]
fn fund_a_profitable_breach_over_a_partial_clear_only_with_time_to_restore_grip() {
    for clicks in [2, 3] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":clicks,
                "runner":{"credits":2,"tags":3,"hand":["bravado","unity","unity","unity"]},
                "corp":{"credits":5,"hand":["end_of_the_line"],"deck":["hedge_fund","project_atlas"]},
                "servers":[{"id":"hq","ice":[{"id":"virtual_service_agent","rezzed":true}]},
                           {"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[
                ("end_of_the_line", 1),
                ("virtual_service_agent", 1),
                ("ice_wall", 1),
                ("hedge_fund", 9),
                ("project_atlas", 1),
            ],
        );
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.fund_attack() > 0, clicks == 3);
        if clicks == 3 {
            assert_eq!(p.step().kind, "credit");
            settle(&mut p);
            let mut drew = false;
            let mut ran = false;
            for _ in 0..2 {
                let next = p.step();
                drew |= next.kind == "draw";
                ran |= next.id == id("bravado").ok();
                assert!(
                    next.kind == "draw" || next.id == id("bravado").ok(),
                    "{next:?}"
                );
                settle(&mut p);
            }
            assert!(drew && ran && p.game.runner.credits >= 7);
            assert_eq!(p.game.runner.hand.len(), 4);
        }
    }
}

#[test]
fn fund_the_whole_clear_before_spending_an_events_entry_cost_on_one_tag() {
    let mut p = access_position(json!({
        "clicks":3,"runner":{"tags":3,"credits":2,"hand":["strike_fund","carmen","mutual_favor"]},
        "rig":["telework_contract"]
    }));
    p.opponent = List::from([(id("predictive_planogram").unwrap(), 2)]);
    assert_eq!(p.pick().id, id("strike_fund").ok());
}

#[test]
fn protect_resources_and_untagged_actions_but_skip_a_clear_with_no_exposure() {
    let choice = |hand: Vec<&str>, discard: Vec<&str>, rig: Vec<&str>, title: &str, count| {
        let mut p = access_position(json!({
            "clicks":1,"runner":{"tags":1,"credits":2,"hand":hand,"discard":discard},
            "rig":rig
        }));
        p.opponent = List::from([(id(title).unwrap(), count)]);
        p.pick().kind == "remove-tag"
    };
    assert!(!choice(vec![], vec![], vec![], "hedge_fund", 3));
    assert!(choice(vec![], vec![], vec![], "end_of_the_line", 1));
    assert!(choice(
        vec!["eye_for_an_eye"],
        vec![],
        vec![],
        "hedge_fund",
        3
    ));
    assert!(!choice(
        vec![],
        vec!["eye_for_an_eye"],
        vec![],
        "hedge_fund",
        3
    ));
    assert!(choice(vec![], vec![], vec!["red_team"], "hedge_fund", 3));
    assert!(!choice(vec!["red_team"], vec![], vec![], "hedge_fund", 3));
}

#[test]
fn price_a_scorable_tag_punishment_even_when_the_only_copy_is_a_known_install() {
    let agenda = id("orbital_superiority").unwrap();
    let risk = |adv: u8, credits: i16, known: bool, discarded: bool| {
        let mut setup = json!({"corp":{"credits":credits}});
        if discarded {
            setup["corp"]["discard"] = json!([agenda.name()]);
        } else {
            setup["servers"] = json!([{"id":"remote1","root":[{"id":agenda.name(),"counters":{"advancement":adv}}]}]);
        }
        let mut p = access_position(setup);
        p.opponent = List::from([(agenda, 1)]);
        if discarded {
            p.game.corp.discard[0].faceup = true;
        }
        let v = p.observe();
        let memory = &mut p.memory.knowledge;
        if known {
            let slot = &v.servers.iter().find(|s| s.id == "remote1").unwrap().root[0];
            memory.observed_roots().insert(slot.uid.clone(), agenda);
        }
        memory.observe(&v, ARCHITECT, true);
        Seat::new(&v, &p.memory, p.context()).tag_damage(1)
    };
    assert_eq!(risk(0, 30, false, false), 0);
    assert_eq!(risk(1, 2, false, false), 0);
    assert_eq!(risk(1, 3, false, false), 4);
    assert_eq!(risk(1, 3, true, false), 4);
    assert_eq!(risk(1, 3, false, true), 0);
}

// tests/ai/taggedAccess.test.ts
#[test]
fn avoid_lethal_retaliation_unless_the_breach_can_win_or_remove_its_source() {
    let team = "reboot_dedicated_response_team";
    let surcharge = "encryption_protocol";
    for (site, agenda, cash, trash) in [
        ("archives", false, 5, false),
        ("archives", true, 5, false),
        ("remote1", false, 5, true),
        ("remote1", false, 4, false),
    ] {
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"tags":1,"hand":["sure_gamble"],"credits":cash,"scored":["project_vitruvius","project_vitruvius"]},
            "corp":if agenda{json!({"discard":["project_atlas"]})}else{json!({"deck":["project_atlas"]})},
            "servers":[{"id":"remote1","root":[{"id":team,"rezzed":true}]},
                       {"id":"remote2","root":[{"id":surcharge,"rezzed":true}]}]
        }));
        if agenda {
            p.game.corp.discard[0].faceup = true;
        }
        p.opponent = List::from(
            [
                (team, 1),
                (surcharge, 1),
                ("project_atlas", 1),
                ("hedge_fund", 8),
            ]
            .map(|(name, n)| (id(name).unwrap(), n)),
        );
        assert_eq!(p.game.goal - p.game.runner.points, 2);
        p.apply(Action::Run(site.into()));
        settle(&mut p);
        assert_eq!(
            p.game.winner,
            agenda.then_some(Runner),
            "{site} {agenda} {cash}"
        );
        assert_eq!(
            p.game.successful.servers().iter().any(|s| s == site),
            agenda || trash,
            "{site} {agenda} {cash}"
        );
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.id.name() == team),
            trash,
            "{site} {agenda} {cash}"
        );
    }
}

#[test]
fn stored_credits_make_a_cheap_resource_worth_protecting() {
    for (stored, protect) in [(1, false), (9, true)] {
        let mut p = access_position(json!({
            "clicks":1, "runner":{"tags":1,"credits":2},
            "rig":[{"id":"telework_contract","counters":{"credit":stored}}]
        }));
        p.opponent = List::from([(id("hedge_fund").unwrap(), 3)]);
        assert_eq!(p.pick().kind == "remove-tag", protect);
    }
}

#[test]
fn a_stolen_returnable_agenda_puts_a_point_at_risk_until_the_tag_is_cleared() {
    for (agenda, exposed) in [("oracle_thinktank", true), ("post_truth_dividend", false)] {
        let mut p = access_position(json!({
            "clicks":1,"runner":{"tags":1,"credits":2,"hand":[],"scored":[agenda]}
        }));
        p.opponent = List::from([(id("hedge_fund").unwrap(), 3), (id(agenda).unwrap(), 1)]);
        assert_eq!(p.pick().kind == "remove-tag", exposed);
    }
}

#[test]
fn after_a_steal_use_the_last_two_clicks_for_defense_only_against_a_live_reply() {
    // Two of the four cards left in HQ and R&D are this operation. After
    // the mandatory draw at least one is in HQ regardless of hidden order.
    // One clear or one more draw still leaves the Runner open to four meat.
    for (reply, lethal) in [("end_of_the_line", true), ("beanstalk_royalties", false)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":3,
                "runner":{"tags":1,"credits":4,"hand":["surfer","surfer"]},
                "corp":{"credits":8,"hand":[reply,reply]},
                "servers":[
                    {"id":"remote1","root":["tomorrows_headline"]},
                    {"id":"remote2","root":["offworld_office"]}
                ]
            }),
            &[
                ("tomorrows_headline", 1),
                ("offworld_office", 1),
                ("hedge_fund", 2),
                (reply, 2),
            ],
        );
        p.game.corp.deck.truncate(2);
        p.game.runner.deck.truncate(1);
        p.game.server_mut("remote2").unwrap().root[0].runner_seen = true;
        super::allocation::attack(&mut p, "remote1");
        assert_eq!((p.game.runner.tags, p.game.runner.clicks), (2, 2));
        let points = p.game.runner.points;
        assert!(points > 0 && points + 2 < p.game.goal);
        if lethal {
            for _ in 0..2 {
                assert_eq!(p.step().kind, "remove-tag");
                settle(&mut p);
            }
            assert_eq!((p.game.runner.tags, p.game.runner.credits), (0, 0));
            assert_eq!(p.game.runner.points, points);
        } else {
            assert_eq!(p.step().server.as_deref(), Some("remote2"));
            settle(&mut p);
            assert_eq!(p.game.runner.points, points + 2);
            assert_eq!(p.game.runner.tags, 2);
        }
    }
}

#[test]
fn last_click_draw_credit_and_install_leave_no_time_to_clear_a_lethal_tag() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1,
            "runner":{"tags":1,"credits":4,"hand":["datasucker","surfer"]},
            "corp":{"credits":8,"hand":["end_of_the_line","end_of_the_line"]}
        }),
        &[("end_of_the_line", 2), ("hedge_fund", 2)],
    );
    p.game.corp.deck.truncate(2);
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let s = Seat::new(&v, &p.memory, p.context());
    let forecast = |kind| {
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == kind && (kind != "play" || a.id == id("datasucker").ok()))
            .unwrap();
        s.runner_forecast(i, 0., None, false)
    };
    let clear = forecast("remove-tag");
    for other in ["draw", "credit", "play"] {
        assert!(clear > forecast(other), "{other}");
    }
    assert_eq!(p.step().kind, "remove-tag");
    settle(&mut p);
    assert_eq!(
        (
            p.game.runner.tags,
            p.game.runner.credits,
            p.game.runner.clicks
        ),
        (0, 2, 0)
    );
}
