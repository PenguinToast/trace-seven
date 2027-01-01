//! Last-click pairs from tests/ai/accessPairs.test.ts. Run the full sequence
//! against a public Corp list. Alternative deals must start indistinguishably.
use super::*;
use trace7_rules::Side::Corp;

const RP: &str = "jinteki_replicating_perfection";
const KATE: &str = "kate_mac_mccaffrey_digital_tinker";
const BW: &str = "weyland_consortium_building_a_better_world";

struct ResultLine {
    first: &'static str,
    start: Observation,
    runs: Vec<String>,
}

fn position(mut setup: Value, cards: Value) -> Pilot {
    let corp = setup["corp"]["deck"].as_array().map(Vec::len);
    let runner = setup["runner"]["deck"].as_array().map(Vec::len);
    if setup["clicks"].is_null() {
        setup["clicks"] = json!(2);
    }
    let mut p = pilot("spar-shaper", setup);
    p.own.clear();
    p.opponent = serde_json::from_value(cards).unwrap();
    for (pile, n) in [
        (&mut p.game.corp.deck, corp),
        (&mut p.game.runner.deck, runner),
    ] {
        if let Some(len) = n {
            pile.truncate(len);
        }
    }
    p
}

fn seen(p: &mut Pilot, server: &str) {
    p.game.server_mut(server).unwrap().root[0].runner_seen = true;
}

fn last_clicks(p: &mut Pilot, open: Option<&str>, defend: bool) -> ResultLine {
    if let Some(server) = open {
        p.apply(Action::Run(server.into()));
    }
    let mut runs = vec![];
    let mut first = None;
    let mut resolving = 0;
    let mut available = p.game.runner.clicks;
    loop {
        if p.game.winner.is_some()
            || p.game.active != Runner
            || (p.game.phase == Phase::Action && p.game.runner.clicks == 0)
        {
            break;
        }
        if p.game.phase == Phase::Action {
            assert!(available > 0, "no click left for {:?}", p.game.phase);
            available -= 1;
            resolving = 0;
        } else {
            assert!(resolving < 100, "stalled at {:?}", p.game.phase);
            resolving += 1;
        }
        if p.game.side == Corp {
            if defend && p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
            } else if p.game.actions().contains(&Action::Continue) {
                p.pass();
            } else {
                p.apply(p.game.actions().remove(0));
            }
            continue;
        }
        let v = p.observe();
        let a = p.step();
        if a.kind == "run" {
            runs.push(a.server.as_deref().unwrap().to_owned());
        }
        // An explicit Runner pass without a decision is silent in the TS harness.
        if first.is_none()
            && (a.kind != "continue" || v.offers.iter().any(|x| x.kind == "jack-out"))
        {
            first = Some((a.id.map_or(a.kind.key(), PrintId::name), v));
        }
    }
    let (first, start) = first.expect("a Runner decision");
    ResultLine { first, start, runs }
}

#[test]
fn run_income_after_the_first_paid_steal_funds_the_second() {
    for credits in [3, 4] {
        let mut p = position(
            json!({
                "corp":{"identity":"nbn_making_news","deck":["napd_contract","hedge_fund","hedge_fund",
                    "hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund","hedge_fund"]},
                "runner":{"identity":"gabriel_santiago_consummate_professional","credits":credits,
                    "hand":["dirty_laundry"],"deck":[]},
                "servers":[{"id":"remote1","root":[{"id":"napd_contract","counters":{"advancement":2}}]}]
            }),
            json!({"napd_contract":2,"hedge_fund":8}),
        );
        seen(&mut p, "remote1");
        p.game.corp.points = 4;
        p.game.runner.points = 2;
        // The Runner saw the top card before the Corp drew it.
        let mut prior = p.observe();
        prior.phase = "choice";
        prior.offers.truncate(1);
        prior.offers[0].id = Some(id("napd_contract").unwrap());
        prior.offers[0].deck_position = Some(1);
        p.memory.knowledge.observe(&prior, ARCHITECT, true);
        p.game.draw(Corp, 1).unwrap();
        assert_eq!(p.game.corp.hand[0].id, id("napd_contract").unwrap());
        let result = last_clicks(&mut p, None, false);
        assert_eq!(
            p.game.winner == Some(Runner),
            credits == 4,
            "{credits} {} {:?}",
            result.first,
            result.runs
        );
        if credits == 4 {
            assert_eq!(result.first, "dirty_laundry");
            assert_eq!(p.game.runner.credits, 1);
        }
    }
}

fn blind(protect: bool) {
    let deck = [
        if protect {
            "shock"
        } else {
            "priority_requisition"
        },
        "napd_contract",
        "hedge_fund",
    ];
    let prize = if protect { "fetal_ai" } else { "project_atlas" };
    let mut seat = None;
    for top in deck {
        let mut order = vec![top];
        order.extend(deck.into_iter().filter(|c| *c != top));
        let mut p = position(
            json!({
                "corp":{"identity":RP,"deck":order},
                "runner":{"identity":KATE,"credits":4,"hand":["sure_gamble","sure_gamble"],"deck":[]},
                "servers":[{"id":"remote1","root":[{"id":prize,"counters":{"advancement":2}}]}]
            }),
            json!({(deck[0]):1,"napd_contract":1,"hedge_fund":1,(prize):1}),
        );
        seen(&mut p, "remote1");
        p.game.corp.points = 4;
        p.game.runner.points = if protect { 4 } else { 3 };
        let result = last_clicks(&mut p, Some("rd"), false);
        if let Some(initial) = seat {
            assert!(result.start == initial);
        }
        seat = Some(result.start);
        assert_eq!(
            result.first,
            if protect { "jack-out" } else { "continue" },
            "{top}"
        );
        assert_eq!(
            p.game.winner == Some(Runner),
            protect || top != "hedge_fund",
            "{top} {:?}",
            result.runs
        );
    }
}

#[test]
fn access_a_safe_blind_single_before_a_known_remote() {
    blind(false)
}
#[test]
fn leave_before_a_blind_single_can_spoil_a_certain_winning_steal() {
    blind(true)
}

#[test]
fn compulsory_trash_can_make_more_cash_worse() {
    for credits in [2, 4] {
        let mut p = position(
            json!({
                "corp":{"identity":RP},
                "runner":{"identity":KATE,"credits":credits},
                "rig":["desperado"],
                "servers":[{"id":"rd","root":["mumbad_virtual_tour"]},{"id":"remote1","root":["napd_contract"]}]
            }),
            json!({"mumbad_virtual_tour":1,"napd_contract":1,"hedge_fund":8}),
        );
        seen(&mut p, "rd");
        seen(&mut p, "remote1");
        p.game.runner.points = 4;
        let result = last_clicks(&mut p, Some("rd"), false);
        assert_eq!(
            result.first,
            if credits == 2 { "continue" } else { "jack-out" },
            "{credits}"
        );
        assert_eq!(p.game.winner, Some(Runner), "{credits} {:?}", result.runs);
    }
}

#[test]
fn leave_a_costly_archives_but_take_a_blind_access_before_hq() {
    for opening in ["rd", "archives"] {
        let mut p = position(
            json!({
                "corp":{"identity":BW,"deck":["napd_contract","hedge_fund","news_team"],
                    "hand":["hedge_fund","hedge_fund","napd_contract"]},
                "runner":{"identity":KATE,"credits":8,"deck":[]},
                "rig":["hq_interface","hq_interface"],
                "servers":[{"id":"archives","root":["mumbad_virtual_tour"]}]
            }),
            json!({"mumbad_virtual_tour":1,"news_team":1,"hedge_fund":3,"napd_contract":2}),
        );
        seen(&mut p, "archives");
        let result = last_clicks(&mut p, Some(opening), false);
        assert_eq!(
            result.first,
            if opening == "rd" {
                "continue"
            } else {
                "jack-out"
            },
            "{opening}"
        );
        assert_eq!(result.runs, ["hq"], "{opening}");
        assert_eq!(
            p.game.runner.scored.len(),
            if opening == "rd" { 2 } else { 1 }
        );
    }
}

#[test]
fn replan_the_second_steal_from_the_cost_and_points_of_the_first() {
    for credits in [3, 4, 5] {
        let mut seat = None;
        for paid in [true, false] {
            let mut deck = ["napd_contract", "breaking_news"];
            if !paid {
                deck.reverse();
            }
            let mut p = position(
                json!({
                    "corp":{"identity":RP,"deck":deck},
                    "runner":{"identity":KATE,"credits":credits,"deck":[]},
                    "clicks":if credits==3 {3} else {2},
                    "servers":[{"id":"remote1","root":[{"id":"bellona","counters":{"advancement":3}}]},
                               {"id":"remote2","root":["project_atlas"]}]
                }),
                json!({"bellona":1,"project_atlas":1,"breaking_news":1,"napd_contract":1}),
            );
            seen(&mut p, "remote1");
            seen(&mut p, "remote2");
            p.game.corp.points = 3;
            p.game.runner.points = 2;
            let result = last_clicks(&mut p, None, false);
            if let Some(initial) = seat {
                assert!(result.start == initial);
            }
            seat = Some(result.start);
            assert_eq!(
                result.first,
                if credits == 3 { "credit" } else { "run" },
                "{credits}"
            );
            assert_eq!(result.runs[0], "rd");
            let can_win = paid || credits == 5;
            assert_eq!(
                p.game.winner == Some(Runner),
                can_win,
                "{credits} {paid} {:?}",
                result.runs
            );
            if can_win {
                assert_eq!(result.runs[1], if paid { "remote2" } else { "remote1" });
            }
        }
    }
}

#[test]
fn stay_on_a_match_point_remote_through_one_unknown_ice() {
    let mut p = position(
        json!({
            "corp":{"identity":BW,"deck":["ice_wall","enigma","project_atlas","hedge_fund","hedge_fund","hedge_fund"]},
            "runner":{"identity":KATE,"credits":2},
            "rig":["corroder"],
            "servers":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":1}}],
                "ice":[{"id":"ice_wall","rezzed":false},"ice_wall"]}]
        }),
        json!({"project_atlas":2,"hedge_fund":3,"ice_wall":3,"enigma":1}),
    );
    p.game.corp.points = 4;
    p.game.runner.points = 4;
    let result = last_clicks(&mut p, Some("remote1"), true);
    assert_eq!(p.game.winner, Some(Runner));
    assert!(result.runs.is_empty());
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn empty_breach_reveals_which_of_two_paid_centrals_wins() {
    let mut seat = None;
    for site in ["rd", "hq"] {
        let mut p = position(
            json!({
                "corp":{"deck":[if site=="rd" {"project_atlas"}else{"hedge_fund"}],
                       "hand":[if site=="hq" {"project_atlas"}else{"hedge_fund"}]},
                "runner":{"identity":"adam_compulsive_hacker","credits":1},
                "rig":["find_the_truth","corroder"],
                "servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["ice_wall"]}]
            }),
            json!({"project_atlas":1,"hedge_fund":1,"ice_wall":2}),
        );
        p.game.runner.points = 4;
        let result = last_clicks(&mut p, None, false);
        if let Some(initial) = seat {
            assert!(result.start == initial);
        }
        seat = Some(result.start);
        assert_eq!(result.runs, ["archives", site]);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn an_open_central_secures_the_held_mill_before_risking_it_on_unknown_ice() {
    let mut p = position(
        json!({
            "clicks":3,
            "runner":{"credits":2,"hand":["data_leak_reversal","surfer"]},
            "rig":["paparazzi","wireless_net_pavilion"],
            "corp":{"identity":"jinteki_personal_evolution","credits":3,"hand":["hedge_fund"],
                    "deck":["hedge_fund","fetal_ai","fetal_ai","house_of_knives","fetal_ai","hedge_fund"]},
            "servers":[{"id":"hq","ice":["yagura"]},{"id":"rd","ice":[{"id":"yagura","rezzed":false}]}]
        }),
        json!({"yagura":2,"house_of_knives":1,"fetal_ai":3,"hedge_fund":3}),
    );
    assert_eq!(p.step().server.as_deref(), Some("archives"));
    settle(&mut p);
    assert_eq!(p.step().id, id("data_leak_reversal").ok());
    settle(&mut p);
    let deck = p.game.corp.deck.len();
    assert_eq!(p.step().id, id("data_leak_reversal").ok());
    settle(&mut p);
    assert_eq!(p.game.corp.deck.len(), deck - 1);
}

#[test]
fn an_unseen_mill_is_a_fresh_access_until_archives_is_breached() {
    let mut p = position(
        json!({"clicks":3,
            "runner":{"identity":"reboot_noise_hacker_extraordinaire","credits":7,
              "hand":["datasucker","surfer","surfer","surfer","surfer"]},
            "corp":{"deck":["project_atlas","hedge_fund"],"hand":["hedge_fund"]},
            "servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["ice_wall"]}]
        }),
        json!({"project_atlas":1,"ice_wall":2,"hedge_fund":2}),
    );
    let before = p.observe();
    p.memory.knowledge.observe(&before, ARCHITECT, true);
    let mut uncertain = p.memory.clone();
    p.choose(|o| o.kind == "play" && o.id == id("datasucker").ok());
    settle(&mut p);
    let mut v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    assert_eq!(p.memory.knowledge.unseen_mills(), 1);
    // A simultaneous HQ move makes the source ambiguous.
    v.hq_changes.count += 1;
    uncertain.knowledge.observe(&v, ARCHITECT, true);
    assert_eq!(uncertain.knowledge.unseen_mills(), 0);
    let v = p.observe();
    let bid = |m: &crate::Memory| Seat::new(&v, m, p.context()).run("archives", 0);
    assert!(bid(&p.memory) > bid(&uncertain));
    p.choose(|o| o.server.as_deref() == Some("archives") && o.kind == "run");
    settle(&mut p);
    let after = p.observe();
    p.memory.knowledge.observe(&after, ARCHITECT, true);
    assert_eq!(p.memory.knowledge.unseen_mills(), 0);
}

#[test]
fn breach_random_mills_instead_of_milling_again_only_if_a_steal_is_payable() {
    for bank in [1, 4] {
        let mut p = position(
            json!({
                "clicks":6,
                "runner":{"credits":bank,"hand":vec!["surfer";3]},
                "rig":["data_leak_reversal","paparazzi"],
                "corp":{"identity":BW,"hand":["hedge_fund"],
                    "deck":["hedge_fund","hedge_fund","napd_contract","hedge_fund","hedge_fund",
                        "napd_contract","napd_contract","fetal_ai","fetal_ai","fetal_ai"]},
                "servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["ice_wall"]}]
            }),
            json!({"napd_contract":3,"fetal_ai":3,"hedge_fund":5,"ice_wall":2}),
        );
        for _ in 0..5 {
            p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
            p.choose(|a| a.kind == "ability" && a.id == id("data_leak_reversal").ok());
            settle(&mut p);
        }
        p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
        assert_eq!(p.memory.knowledge.unseen_mills(), 5);
        let a = p.step();
        if bank == 1 {
            assert_ne!(a.server.as_deref(), Some("archives"));
        } else {
            assert_eq!(a.server.as_deref(), Some("archives"), "{a:?}");
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn a_direct_breach_can_cover_the_archives_traps_without_a_scored_run_hit() {
    let mut p = position(
        json!({
            "clicks":8,
            "runner":{"credits":2,"hand":vec!["surfer";3]},
            "rig":["data_leak_reversal","paparazzi","hades_shard"],
            "corp":{"identity":"jinteki_potential_unleashed","hand":["hedge_fund"],
                "scored":[{"id":"house_of_knives","counters":{"agenda":1}}],
                "deck":["shock","hedge_fund","fetal_ai","shock","hedge_fund","shock","hedge_fund",
                    "house_of_knives","house_of_knives","fetal_ai","fetal_ai"]},
            "servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["ice_wall"]}]
        }),
        json!({"shock":3,"house_of_knives":3,"fetal_ai":3,"hedge_fund":4,"ice_wall":2}),
    );
    for _ in 0..7 {
        p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
        p.choose(|a| a.kind == "ability" && a.id == id("data_leak_reversal").ok());
        settle(&mut p);
    }
    p.game.phase = Phase::Response;
    p.game.combine().unwrap();
    let a = p.step();
    assert_eq!(a.id, id("hades_shard").ok(), "{a:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
    assert!(p.game.runner.hand.is_empty());
    assert!(p.game.winner.is_none());
    assert_eq!(p.game.runner.clicks, 1);
}

#[test]
fn a_blind_archives_miss_can_strengthen_a_breaker_or_scout_a_later_run() {
    for tool in ["aumakua", "find_the_truth"] {
        let mut p = position(
            json!({
                "runner":{"credits":7,"hand":vec!["surfer";5]},
                "corp":{"deck":["project_atlas","hedge_fund"], "hand":["hedge_fund"],
                    "discard":vec![json!({"id":"hedge_fund","faceup":false});3]},
                "rig":[tool],
                "servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["ice_wall"]}]
            }),
            json!({"project_atlas":1,"hedge_fund":5,"ice_wall":2}),
        );
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            seat.archive_follow_up(seat.server("archives"), 0),
            tool == "aumakua"
        );
        let first = p.step();
        assert_eq!(
            first.server.as_deref(),
            Some("archives"),
            "{tool} {first:?}"
        );
        settle(&mut p);
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(&v, &p.memory, p.context());
        assert!(!seat.archive_follow_up(seat.server("archives"), 1));
        if tool == "aumakua" {
            assert_eq!(v.rig[0].strength, Some(1));
        } else {
            assert_eq!(p.memory.knowledge.top(), id("project_atlas").ok());
        }
    }
}

#[test]
fn a_new_rez_can_put_the_remote_decoder_out_of_reach_mid_run() {
    for (cash, save) in [(6, true), (7, false)] {
        let mut p = position(
            json!({
                "clicks":3,
                "corp":{"identity":BW, "credits":6,"deck":["hedge_fund","project_atlas","hedge_fund","hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker", "credits":cash, "hand":["gordian_blade"]},
                "rig":["corroder"],
                "servers":[
                    {"id":"rd","ice":[{"id":"ice_wall","rezzed":true},{"id":"ice_wall","rezzed":false}]},
                    {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":1}}],
                     "ice":[{"id":"quandary","rezzed":true}]}
                ]
            }),
            json!({"offworld_office":1,"ice_wall":2,"quandary":1,"hedge_fund":3,"project_atlas":1}),
        );
        seen(&mut p, "remote1");
        p.game.corp.points = p.game.goal - 2;
        let prize = p.game.server("remote1").unwrap().root[0].uid;
        // Start before learning the outer price. Control the Corp
        // response, then let the Runner handle the remaining clicks.
        p.apply(Action::Run("rd".into()));
        for _ in 0..20 {
            if p.game.server("rd").unwrap().ice[1].rezzed {
                break;
            }
            if p.game.side == Corp && p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
            } else {
                p.pass();
            }
        }
        assert!(p.game.server("rd").unwrap().ice[1].rezzed);
        settle(&mut p);
        // The second wall costs the fifth credit needed for the
        // decoder and remote break. At seven both trips still fit.
        assert_eq!(p.game.runner.credits, 5);
        assert_eq!(p.game.this_turn.breached.iter().any(|n| n == "rd"), !save);
        // The Runner must choose to leave before the second stop fires.
        assert!(p.observe().run_events.iter().any(|e| matches!(
            e, trace7_rules::observation::RunEvent::Outcome { server, success, stopped_by_ice:false }
                if server=="rd" && *success!=save)));
        let tail = last_clicks(&mut p, None, false);
        assert_eq!(tail.runs, ["remote1"]);
        assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
    }
}
