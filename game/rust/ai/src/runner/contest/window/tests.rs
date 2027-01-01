//! Next-turn scoring threats seen by the Runner. The private deck is
//! deliberately different from the registered mix in blind estimates.
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::{Value, json};
use trace7_rules::{Phase, id};

fn board(servers: Value, credits: i16, listed: &[(&str, u16)]) -> Pilot {
    let mut t = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"haas_bioroid_engineering_the_future","credits":credits,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "servers":servers
    }));
    t.game.phase = Phase::Action;
    t.opponent = listed
        .iter()
        .map(|(name, count)| (id(name).unwrap(), *count))
        .collect();
    let v = t.observe();
    t.memory.knowledge.observe(&v, ARCHITECT, true);
    t
}

fn read<'a>(t: &'a Pilot, v: &'a Observation) -> Seat<'a> {
    Seat::new(v, &t.memory, t.context())
}

fn root(v: &Observation, number: &str) -> usize {
    v.servers.iter().position(|s| s.id == number).unwrap()
}

#[test]
fn a_public_grip_change_updates_both_hidden_agenda_deadlines() {
    let t = board(
        json!([{"id":"remote1","root":[{"id":"project_junebug","counters":{"advancement":1}}]}]),
        5,
        &[("project_junebug", 3), ("blood_in_the_water", 3)],
    );
    let mut v = t.observe();
    let room = root(&v, "remote1");
    assert!(v.servers[room].root[0].print().is_none());
    for (grip, hq, remote) in [(5, false, false), (4, false, true), (2, true, true)] {
        v.runner.hand_size = grip;
        let seat = read(&t, &v);
        assert_eq!(seat.fast_window().1.ready > 0., hq);
        assert_eq!(seat.score_window(&v.servers[room]).ready > 0., remote);
        assert_eq!(
            seat.can_score_next_turn(id("blood_in_the_water").unwrap(), &t.opponent),
            remote
        );
    }
}

#[test]
fn a_fast_score_lock_keeps_the_prize_and_removes_only_the_install_threat() {
    let t = board(json!([]), 5, &[("breaking_news", 2)]);
    let mut v = t.observe();
    let (mass, before) = read(&t, &v).fast_window();
    assert!(before.ready > 0.);
    v.rig.push(Seen {
        id: id("clot").ok(),
        ..Default::default()
    });
    let seat = read(&t, &v);
    let (after, window) = seat.fast_window();
    assert_eq!(mass, after);
    assert_eq!(window.ready, 0.);
    assert!(!seat.can_score_next_turn(id("breaking_news").unwrap(), &t.opponent));
}

#[test]
fn a_blind_estimate_counts_only_private_agendas_and_the_winning_share() {
    let mut t = board(
        json!([{"id":"remote1","root":[{"id":"project_junebug","counters":{"advancement":1}}]}]),
        3,
        &[
            ("project_junebug", 3),
            ("napd_contract", 2),
            ("breaking_news", 1),
            ("oaktown_renovation", 3),
        ],
    );
    let mut v = t.observe();
    v.corp.points = v.corp.goal - 2;
    let s = root(&v, "remote1");
    let seat = read(&t, &v);
    let rich = seat.remote_forecast(&v.servers[s]).unwrap();
    assert!(rich.agenda > 0. && rich.agenda <= 0.5);
    assert!((rich.window.ready - rich.agenda).abs() < 1e-9);
    assert!((rich.window.wins - rich.agenda * 2. / 3.).abs() < 1e-9);
    assert_eq!(rich.prices.len(), 2);
    let poor = seat.remote_budget(&v.servers[s], seat.credits, 1).unwrap();
    assert_eq!(poor.window.wins, 0.);
    assert_eq!(
        poor.prices.iter().map(|p| p.id.name()).collect::<Vec<_>>(),
        ["breaking_news"]
    );
    v.phase = "access";
    v.access_origin = Some(trace7_rules::observation::AccessOrigin::Installed);
    v.focus = Some(Seen {
        uid: v.servers[s].root[0].uid.clone(),
        id: Some(id("project_junebug").unwrap()),
        ..Default::default()
    });
    t.memory.knowledge.observe(&v, ARCHITECT, true);
    v.phase = "action";
    v.access_origin = None;
    v.focus = None;
    assert!(read(&t, &v).remote_forecast(&v.servers[s]).is_none());
}

#[test]
fn campaign_credits_can_pay_for_an_advance_but_only_one_room_has_a_grid() {
    let t = board(
        json!([
            {"id":"remote1","root":["napd_contract",{"id":"sansan_city_grid","rezzed":true}]},
            {"id":"remote2","root":["napd_contract"]},
            {"id":"remote3","root":[{"id":"adonis_campaign","rezzed":true,"counters":{"credit":12}}]}
        ]),
        0,
        &[
            ("napd_contract", 2),
            ("sansan_city_grid", 1),
            ("adonis_campaign", 1),
        ],
    );
    let v = t.observe();
    let seat = read(&t, &v);
    assert_eq!(seat.score_window(seat.server("remote1")).ready, 1.);
    assert_eq!(seat.score_window(seat.server("remote2")).ready, 0.);
}

#[test]
fn paid_advancement_only_threatens_its_room_with_the_activation_budget() {
    let t = board(
        json!([
            {"id":"remote1","root":["napd_contract",{"id":"the_holo_man","rezzed":true}]},
            {"id":"remote2","root":["napd_contract"]}
        ]),
        4,
        &[("napd_contract", 2), ("the_holo_man", 1)],
    );
    let mut v = t.observe();
    for (cash, ready) in [(4, true), (3, false)] {
        v.corp.credits = cash;
        let seat = read(&t, &v);
        assert_eq!(seat.score_window(seat.server("remote1")).ready > 0., ready);
        assert_eq!(seat.score_window(seat.server("remote2")).ready, 0.);
        assert_eq!(
            seat.can_score_next_turn(id("napd_contract").unwrap(), &t.opponent),
            ready
        );
    }
}

#[test]
fn identifying_one_facedown_asset_eliminates_only_that_room() {
    let t = board(
        json!([
            {"id":"remote1","root":["spin_doctor"]},{"id":"remote2","root":["project_atlas"]}
        ]),
        30,
        &[("spin_doctor", 1), ("project_atlas", 1)],
    );
    let mut v = t.observe();
    let s = root(&v, "remote1");
    v.servers[s].root[0].seen_id = Some(id("spin_doctor").unwrap());
    let seat = read(&t, &v);
    let known = seat.server("remote1");
    assert!(seat.remote_forecast(known).is_none());
    assert!(!known.root[0].rezzed);
    assert_eq!(known.root[0].id, None);
    assert_eq!(known.root[0].seen_id, Some(id("spin_doctor").unwrap()));
    assert!(seat.remote_forecast(seat.server("remote2")).unwrap().agenda > 0.);
}

#[test]
fn the_runner_prices_the_same_modal_advance_as_the_corp() {
    let mut t = board(
        json!([{"id":"remote1","root":["project_vitruvius"]}]),
        1,
        &[
            ("project_vitruvius", 1),
            ("key_performance_indicators", 1),
            ("hedge_fund", 8),
        ],
    );
    t.memory
        .knowledge
        .remember_public(&[], &["key_performance_indicators"]);
    let v = t.observe();
    let seat = read(&t, &v);
    let budget = Budget::new(&seat, seat.server("remote1"), seat.opponent.unwrap(), false);
    let prize = id("project_vitruvius").unwrap();
    // The credit mode funds the final two advances, but the Corp
    // must pay for the operation before collecting either benefit.
    assert_eq!(budget.ready(prize, 3, 1), 1.);
    assert_eq!(budget.ready(prize, 3, 0), 0.);
}

#[test]
fn only_a_known_mandatory_draw_and_paid_clicks_can_accelerate_the_score() {
    let mut t = board(
        json!([{"id":"remote1","root":["napd_contract"]}]),
        8,
        &[("napd_contract", 1), ("biotic_labor", 1), ("hedge_fund", 8)],
    );
    let mut sample = t.game.corp.deck[0].clone();
    sample.id = id("biotic_labor").unwrap();
    t.game.rotate(&mut sample);
    sample.uid = sample.handle.try_into().unwrap();
    t.game.corp.deck.insert(0, sample);
    let v = t.observe();
    let seat = read(&t, &v);
    let site = seat.server("remote1");
    let blind = seat.score_window(site).ready;
    assert!(blind > 0. && blind < 1.);
    assert_eq!(
        seat.remote_budget(site, seat.credits, 7)
            .unwrap()
            .window
            .ready,
        0.
    );
    for (known, expected) in [
        (vec!["hedge_fund", "biotic_labor"], 0.),
        (vec!["biotic_labor"], 1.),
    ] {
        let mut access = t.observe();
        access.phase = "access";
        access.run = Some(Default::default());
        access.access_server = Some("rd".into());
        access.access_origin = Some(trace7_rules::observation::AccessOrigin::Deck);
        access.access_total = Some(known.len());
        t.memory = Memory::default();
        for (i, name) in known.iter().enumerate() {
            access.access_index = i + 1;
            access.focus = Some(Seen {
                uid: name.to_string(),
                id: Some(id(name).unwrap()),
                ..Default::default()
            });
            t.memory.knowledge.observe(&access, ARCHITECT, true);
        }
        let seat = read(&t, &v);
        assert_eq!(seat.score_window(seat.server("remote1")).ready, expected);
    }
}

#[test]
fn successful_runs_cancel_tennin_and_the_third_advance_must_be_funded() {
    let ready = |success: bool, workers: bool, cash| {
        let mut sites = vec![json!({"id":"remote1","root":["napd_contract"]})];
        if workers {
            sites.push(json!({"id":"remote2","root":[{"id":"wage_workers","rezzed":true}]}));
        }
        let mut t = board(json!(sites), cash, &[("napd_contract", 1)]);
        t.game.corp.identity.id = id("tennin_institute_the_secrets_within").unwrap();
        let mut v = t.observe();
        if success {
            v.central_runs.push("hq".into());
        }
        t.memory.runs.observe(&v, ARCHITECT);
        let seat = read(&t, &v);
        seat.score_window(seat.server("remote1")).ready
    };
    assert_eq!(ready(false, false, 3), 1.);
    assert_eq!(ready(true, false, 4), 0.);
    assert_eq!(ready(true, true, 3), 0.);
    assert_eq!(ready(true, true, 4), 1.);
}

#[test]
fn a_blind_central_score_reserves_one_slot_for_the_agenda_and_one_click_to_install() {
    let t = board(
        json!([{"id":"remote1","root":["project_vitruvius"]}]),
        9,
        &[("project_vitruvius", 3), ("biotic_labor", 2)],
    );
    let mut v = t.observe();
    let seat = read(&t, &v);
    assert_eq!(seat.score_window(seat.server("remote1")).ready, 1.);
    assert_eq!(seat.fast_window().1.ready, 0.);
    v.corp.hand_size = 1;
    let (agenda, possible) = read(&t, &v).fast_window();
    assert!(possible.ready > 0. && possible.ready < agenda);
    v.servers.push(Server {
        id: "remote2".into(),
        root: vec![Seen {
            uid: "grid".into(),
            id: Some(id("sansan_city_grid").unwrap()),
            rezzed: true,
            ..Default::default()
        }],
        ..Default::default()
    });
    let (agenda, live) = read(&t, &v).fast_window();
    assert_eq!(live.ready, agenda);
    v.servers.pop();
    v.corp.credits = 2;
    assert_eq!(read(&t, &v).fast_window().1.ready, 0.);
    v.corp.deck = 0;
    v.corp.credits = 9;
    let empty = read(&t, &v);
    assert_eq!(empty.score_window(empty.server("remote1")).ready, 0.);
}

#[test]
fn trash_the_spent_ambush_only_when_its_counters_enable_a_winning_score() {
    use trace7_rules::{
        Action,
        Side::{Corp, Runner},
    };
    for (operation, duplicate, sale, remove) in [
        ("trick_of_light", false, false, true),
        ("trick_of_light", true, false, false),
        ("shipment_from_sansan", false, false, false),
        ("back_channels", false, true, true),
    ] {
        let mut t = Pilot::open(json!({
             "side":"runner","clicks":1,
             "corp":{"identity":"haas_bioroid_engineering_the_future","credits":if sale{0}else{4},"deck":["hedge_fund"],"hand":vec![operation;3]},
             "runner":{"identity":"the_catalyst_convention_breaker","credits":2,"deck":vec!["sure_gamble";8],"hand":vec!["sure_gamble";5]},
             "servers":[
                 {"id":"hq","ice":if duplicate {json!([{"id":"ice_wall","rezzed":true,"counters":{"advancement":2}}])}else{json!([])}},
                 {"id":"remote1","root":[{"id":"government_takeover","counters":{"advancement":if sale {7}else{5}}}]},
                 {"id":"remote2","root":[{"id":"urtica_cipher","counters":{"advancement":2}}]}
             ]
        }));
        t.game.phase = Phase::Action;
        t.game.corp.points = t.game.goal_for(Corp) - 3;
        t.game.server_mut("remote1").unwrap().root[0].faceup = true;
        t.opponent = [
            ("government_takeover", 1),
            ("hedge_fund", 1),
            ("urtica_cipher", 1),
            (operation, 3),
            ("ice_wall", u16::from(duplicate)),
        ]
        .map(|(name, n)| (id(name).unwrap(), n))
        .into_iter()
        .collect();
        let trap = t.game.server("remote2").unwrap().root[0].uid;
        t.apply(Action::Run("remote2".into()));
        let mut offered = false;
        for _ in 0..48 {
            if t.game.run.is_none() {
                break;
            }
            let actions = t.game.actions();
            let v = t.observe();
            if t.game.side == Runner && v.offers.iter().any(|a| a.access == Some(AccessKind::Trash))
            {
                assert_eq!(v.runner.clicks, 0);
                offered = true;
                t.step();
            } else {
                let pass = actions
                    .iter()
                    .position(|a| *a == Action::Continue)
                    .unwrap_or(0);
                t.apply(actions[pass].clone());
            }
        }
        assert!(offered && t.game.run.is_none(), "{operation} {duplicate}");
        assert_eq!(
            t.game.corp.discard.iter().any(|p| p.uid == trap),
            remove,
            "{operation} {duplicate}"
        );
    }
}

// tests/ai/remoteRead.test.ts:20. Changing the hidden card's identity
// must not change the forecast. Reserving credits for defense can change
// affordability without changing the public evidence for an agenda.
#[test]
fn a_fresh_guard_changes_the_prior_but_the_title_stays_hidden() {
    let quote = |name, guard| {
        let ice = if guard {
            vec![json!({"id":"ice_wall","rezzed":false})]
        } else {
            vec![]
        };
        let t = board(
            json!([{"id":"remote1","root":[{"id":name,"rezzed":false}],"ice":ice}]),
            3,
            &[
                ("project_vitruvius", 2),
                ("priority_requisition", 2),
                ("sansan_city_grid", 2),
                ("ice_wall", 1),
            ],
        );
        let server = t.game.server("remote1").unwrap();
        assert_eq!(server.root[0].id.name(), name);
        if guard {
            assert_eq!(server.ice[0].id.name(), "ice_wall")
        }
        let v = t.observe();
        let x = read(&t, &v);
        let site = x.server("remote1");
        assert!(site.root[0].print().is_none());
        let w = x.remote_forecast(site).unwrap();
        if !guard {
            assert_eq!(
                Some(w.agenda),
                t.memory.agenda_probability(&v, site, &t.opponent)
            );
        }
        let denied = x.remote_budget(site, x.credits, 1).unwrap();
        assert_eq!(denied.agenda, w.agenda);
        assert_eq!(denied.window.ready, 0.);
        (w.agenda, w.window.ready, w.window.points, w.window.wins)
    };
    let (chance, ready, points, wins) = quote("project_vitruvius", true);
    assert_eq!(
        (chance, ready, points, wins),
        quote("sansan_city_grid", true)
    );
    assert!(
        ready > chance * 0.5 && ready < chance,
        "{ready} of {chance}"
    );
    quote("project_vitruvius", false);
}

#[test]
fn taking_the_active_click_asset_closes_a_score_from_hand() {
    let mut t = board(
        json!([{"id":"remote1","root":[{"id":"bass_ch1r180g4","rezzed":true}]}]),
        3,
        &[("bass_ch1r180g4", 1), ("project_atlas", 3)],
    );
    let mut v = t.observe();
    t.memory.knowledge.remember_public(&["project_atlas"], &[]);
    let room = root(&v, "remote1");
    for active in [true, false] {
        v.servers[room].root[0].suppressed = !active;
        let seat = read(&t, &v);
        assert_eq!(seat.fast_window().1.ready > 0., active);
        assert_eq!(seat.scoring_denial(&v.servers[room].root[0]) > 0., active);
    }
}

#[test]
fn denying_a_usable_income_source_can_close_the_scoring_window() {
    for iced in [true, false] {
        let mut ice = Vec::new();
        if iced {
            ice.push("ice_wall");
        }
        let t = board(
            json!([
                {"id":"remote1","root":["project_atlas"]},
                {"id":"remote2","ice":ice,"root":[{"id":"commercial_bankers_group","rezzed":true}]}
            ]),
            0,
            &[
                ("project_atlas", 1),
                ("commercial_bankers_group", 1),
                ("ice_wall", 1),
            ],
        );
        let v = t.observe();
        let seat = read(&t, &v);
        let source = &seat.server("remote2").root[0];
        assert_eq!(seat.score_window(seat.server("remote1")).ready > 0., !iced);
        assert_eq!(seat.scoring_denial(source) > 0., !iced);
    }
}

#[test]
fn a_protected_room_and_one_discounted_double_can_close_from_hq() {
    let mut t = board(
        json!([
            {"id":"remote1","root":[{"id":"synchrocyclotron","rezzed":true}]},
            {"id":"remote2","ice":["ice_wall"],"root":["nico_campaign"]},
            {"id":"remote3","ice":["ice_wall"],"root":["nico_campaign"]},
            {"id":"remote4","ice":["ice_wall"]}
        ]),
        6,
        &[
            ("synchrocyclotron", 1),
            ("nico_campaign", 2),
            ("ice_wall", 3),
            ("offworld_office", 3),
            ("flood_the_market", 3),
        ],
    );
    let mut v = t.observe();
    t.memory
        .knowledge
        .remember_public(&["offworld_office"], &["flood_the_market"]);
    v.corp.hand_size = 1;
    let room = root(&v, "remote1");
    for active in [true, false] {
        v.servers[room].root[0].suppressed = !active;
        let seat = read(&t, &v);
        assert_eq!(seat.fast_window().1.ready > 0., active);
        assert_eq!(seat.scoring_denial(&v.servers[room].root[0]) > 0., active);
    }
}

#[test]
fn buy_the_lock_only_when_it_closes_a_live_score_from_hand() {
    for (agenda, stops) in [("breaking_news", true), ("the_future_perfect", false)] {
        let mut t = Pilot::open(json!({
            "side":"runner", "clicks":1,
            "corp":{"identity":"haas_bioroid_engineering_the_future","credits":6,"hand":[agenda,"hedge_fund"],"deck":vec!["hedge_fund";8]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":15,"hand":["clot"],"deck":vec!["sure_gamble";5]},
        }));
        t.game.phase = Phase::Action;
        t.game.corp.points = t.game.goal - 1;
        t.opponent = [(id(agenda).unwrap(), 3), (id("hedge_fund").unwrap(), 7)]
            .into_iter()
            .collect();
        let clot = id("clot").unwrap();
        let selected = t.step();
        assert_eq!(selected.id == Some(clot), stops, "{agenda} {selected:?}");
        if stops {
            let v = t.observe();
            let seat = read(&t, &v);
            assert_eq!(seat.fast_window().1.wins, 0.);
        }
    }
}

#[test]
fn the_scoring_deadline_uses_the_same_advance_income_as_the_corp() {
    let t = board(
        json!([{"id":"remote1","root":["project_atlas"]}]),
        1,
        &[("project_atlas", 3)],
    );
    let mut v = t.observe();
    v.corp.active_identity = id("weyland_consortium_built_to_last").ok();
    let room = root(&v, "remote1");
    assert!(v.servers[room].root[0].print().is_none());
    let check = |v: &Observation, name, ready| {
        let seat = read(&t, v);
        let site = &v.servers[room];
        let prize = id(name).unwrap();
        assert_eq!(seat.score_window(site).ready > 0., ready);
        assert_eq!(seat.can_score_next_turn(prize, &t.opponent), ready);
        assert_eq!(
            seat.score_time(site, &site.root[0], prize, seat.balances()) == Some(1),
            ready
        );
    };
    check(&v, "project_atlas", true);
    v.corp.credits = 0;
    check(&v, "project_atlas", false);
    // Placing one counter makes one click available for income,
    // but the identity no longer pays for the remaining two.
    v.servers[room].root[0].counters.advancement = 1;
    check(&v, "project_atlas", false);
    v.corp.active_identity = None;
    v.servers[room].root[0].id = id("oaktown_renovation").ok();
    check(&v, "oaktown_renovation", false);
    v.corp.credits = 1;
    check(&v, "oaktown_renovation", true);
}
