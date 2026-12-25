//! Consecutive choices across public windows and interrupted resolutions.
use super::*;
use trace7_rules::Side::Corp;

#[test]
fn move_the_affordable_gate_to_rd_and_decline_reversing_on_the_next_score() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "runner":{"identity":"tao_salonga_telepresence_magician"},
            "rig":["unity","conduit"],
            "servers":[{"id":"rd","ice":["palisade"]},{"id":"hq","ice":["whitespace"]},
                {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
                {"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}]}]
        }),
    );
    let [wall, gate] = ["rd", "hq"].map(|s| {
        let ice = &p.game.server(s).unwrap().ice[0];
        assert!(ice.rezzed);
        ice.uid
    });
    assert_eq!(p.game.rig.len(), 2);
    p.game.side = Corp;
    p.game.active = Corp;
    for lane in ["remote1", "remote2"] {
        let agenda = p.game.server(lane).unwrap().root[0].uid;
        p.game.after_action().unwrap();
        p.apply(Action::Score(agenda));
        settle(&mut p);
        assert_eq!(p.game.server("rd").unwrap().ice[0].uid, gate);
        assert_eq!(p.game.server("hq").unwrap().ice[0].uid, wall);
    }
}

#[test]
fn reserve_a_second_breach_only_for_an_unchecked_root_with_a_payable_route() {
    let mut p = pilot(
        "sidechannel",
        json!({
            "corp":{"identity":"au_co_the_gold_standard_in_clones"},
            "runner":{"identity":"mercury_chrome_libertador","hand":vec!["capybara";3],"credits":10},
            "clicks":2,"rig":["sang_kancil"],
            "servers":[{"id":"remote1","ice":["diviner"],"root":[{"id":"regenesis","counters":{"advancement":1}},{"id":"adrian_seis","rezzed":true}]}]
        }),
    );
    let server = "remote1";
    let site = p.game.server(server).unwrap();
    assert!(site.ice[0].rezzed);
    assert!(site.root[1].rezzed);
    let agenda = site.root[0].uid;
    let handle = p.game.handle(&site.root[0]);
    let guard = site.root[1].uid;
    assert_eq!(p.step().server.as_deref(), Some(server));
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else if p.game.actions().contains(&Action::Bid(1)) {
            p.apply(Action::Bid(1));
        } else {
            p.pass();
        }
    }
    assert!(p.game.corp.discard.iter().any(|p| p.uid == guard));
    assert_eq!(p.game.server(server).unwrap().root[0].uid, agenda);
    assert_eq!(p.game.runner.credits, 4);
    let memory = p.memory.clone();
    p.memory
        .runs
        .recalled_visits()
        .insert(server.to_string(), 2);
    assert_ne!(p.pick().server.as_deref(), Some(server));
    p.memory = memory.clone();
    p.memory
        .knowledge
        .observed_roots()
        .insert(handle, id("urtica_cipher").unwrap());
    assert_ne!(p.pick().server.as_deref(), Some(server));
    p.memory = memory;
    p.game.runner.credits = 3;
    assert_ne!(p.pick().server.as_deref(), Some(server));
    p.game.runner.credits = 4;
    p.level = 1;
    assert_eq!(p.pick().server.as_deref(), Some(server));
    p.level = ARCHITECT;
    assert_eq!(p.step().server.as_deref(), Some(server));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn spend_two_clicks_to_secure_the_empty_remote_cache() {
    use trace7_heist::Job;
    // Edition 5 offered an extra remote after completing Warehouse.
    // Current routes close on completion. Sluice supplies the same legal
    // toll and a remote objective. Evaluate the old disclosed opportunity
    // at that boundary too, without adding an old rules path to live play.
    let mut p = super::heist::prep::prep(
        Job::Sluice,
        1,
        json!({
            "clicks":3,
            "runner":{"credits":0},
            "servers":[{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":true}]}]
        }),
        None,
    );
    assert!(p.game.server("remote1").unwrap().root[0].rezzed);
    p.apply(Action::Run("remote1".into()));
    let mut paid = false;
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Corp {
            p.pass();
            continue;
        }
        let mut offered = p.observe();
        // Wait for the actual toll. An early, reversible answer is
        // optional until both players give up their priority.
        let spend =
            |a: &Offer| !a.early_answer && a.toll == Some(trace7_rules::observation::Toll::Spend);
        if offered.offers.iter().any(spend) {
            assert_eq!(offered.runner.clicks, 2);
            let job = offered.heist.as_mut().unwrap();
            assert_eq!(job.targets, vec!["remote1"]);
            job.job = Job::Warehouse;
            job.pushing = true;
            job.progress = 2;
            let prior = crate::decide(&offered, &p.memory, p.context()).unwrap();
            assert!(
                spend(&offered.offers[prior.index]),
                "{} chose {:?} from {:?}",
                offered.phase,
                prior.index,
                offered
                    .offers
                    .iter()
                    .map(|a| (a.kind, a.toll, a.early_answer))
                    .collect::<Vec<_>>()
            );
            assert!(spend(&p.step()));
            paid = true;
        } else {
            p.step();
        }
    }
    assert!(paid);
    assert_eq!(p.game.runner.clicks, 0);
    assert_eq!(p.game.heist_view(true).unwrap().progress, 1);
}

#[test]
fn the_opening_challenge_is_not_a_run_and_only_the_paid_event_is_remembered() {
    let mut p = pilot(
        "spar-criminal",
        json!({
            "rig":["climactic_showdown"],
            "runner":{"hand":["sure_gamble","sure_gamble","sure_gamble","sure_gamble","sure_gamble","overclock"]},
            "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":false}]},
                {"id":"rd","ice":[{"id":"whitespace","rezzed":false}]},
                {"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":2}}]}]
        }),
    );
    for lane in ["hq", "rd"] {
        assert!(!p.game.server(lane).unwrap().ice[0].rezzed);
    }
    let agenda = p.game.server("remote1").unwrap().root[0].uid;
    let event = p.game.handle(&p.game.runner.hand[5]);
    p.game.active = Corp;
    p.game.side = Corp;
    p.game.corp.clicks = 0;
    p.apply(Action::EndTurn);
    settle(&mut p);
    assert_eq!(p.game.active, Runner);
    assert!(
        !p.game
            .rig
            .iter()
            .any(|c| c.id.name() == "climactic_showdown")
    );
    assert!(p.memory.runs.recalled_visits().is_empty());
    p.choose(|a| a.card.as_ref() == Some(&event));
    settle(&mut p);
    assert_eq!(
        *p.memory.runs.recalled_visits(),
        std::collections::BTreeMap::from([("remote1".to_string(), 1)])
    );
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
}

#[test]
fn two_known_rooms_share_every_credit_and_the_intervening_score_deadline() {
    // Each Ice Wall takes one credit and each NAPD takes four. One
    // spare click buys the missing tenth credit. Starting two short
    // needs another turn, possible only before an unadvanced score.
    for (bank, advance, expected) in [(9, 1, Some(0)), (8, 0, Some(1)), (8, 1, None)] {
        let room = |site| {
            json!({"id":site,"ice":[{"id":"ice_wall","rezzed":true}],
            "root":[{"id":"napd_contract","counters":{"advancement":advance}}]})
        };
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3, "runner":{"credits":bank, "hand":["sure_gamble"]},
                "corp":{"credits":5}, "rig":["corroder"],
                "servers":[room("remote1"),room("remote2")]}),
            &[("ice_wall", 2), ("napd_contract", 2), ("hedge_fund", 8)],
        );
        p.game.runner.points = p.game.goal - 4;
        for name in ["remote1", "remote2"] {
            p.game.server_mut(name).unwrap().root[0].runner_seen = true;
        }
        {
            let view = p.observe();
            let s = Seat::new(&view, &p.memory, p.context());
            let points = s.view.runner.points;
            let wallet = s.balances();
            let index = s
                .view
                .offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
                .unwrap();
            let via = &s.view.offers[index];
            let bid = s.runner_forecast(index, 0., None, false);
            assert_eq!(bid > bid.follow(None), expected.is_some());
            let after = crate::runner::race::Wallet {
                cash: wallet.cash - 5,
                clicks: wallet.clicks - 1,
                ..wallet
            };
            assert_eq!(
                s.known_finish(wallet, points, None, true).map(|f| f.turn()),
                expected
            );
            assert_eq!(
                s.known_finish(after, points + 2, Some((via, "remote1", 1)), true)
                    .map(|f| f.turn()),
                expected
            );
            // Removing the only breaker from the surviving rig or
            // counting the first prize twice cannot enable a finish.
            assert!(
                s.known_finish(after, points, Some((via, "remote1", 1)), true)
                    .is_none()
            );
            let uid = s.rig().next().unwrap().uid.as_str();
            assert!(
                s.with_rig(after, &[uid], None, |next| next.known_finish(
                    after,
                    points + 2,
                    Some((via, "remote1", 1)),
                    true
                ))
                .is_none()
            );
        }
        if bank == 9 {
            super::allocation::attack(&mut p, "remote1");
            p.choose(|a| a.kind == "credit");
            settle(&mut p);
            assert_eq!(p.step().server.as_deref(), Some("remote2"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn a_remembered_top_closes_a_remote_line_only_before_the_draw() {
    let mut p = super::historical_damage::listed_position(
        json!({"clicks":3, "runner":{"credits":7,"hand":["corroder"]},
            "corp":{"credits":5, "deck":["napd_contract"], "discard":["hedge_fund"]},
            "servers":[{"id":"remote1","root":["napd_contract"]},
                       {"id":"remote2","root":["spin_doctor"]}]}),
        &[("napd_contract", 2), ("hedge_fund", 8), ("spin_doctor", 1)],
    );
    p.game.runner.points = p.game.goal - 4;
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    let view = p.observe();
    let s = Seat::new(&view, &p.memory, p.context());
    let wallet = s.balances();
    let points = s.view.runner.points;
    assert!(s.known_finish(wallet, points, None, true).is_none());
    p.memory.knowledge.remember_public(&["napd_contract"], &[]);
    let s = Seat::new(&view, &p.memory, p.context());
    assert_eq!(
        s.known_finish(wallet, points, None, true).map(|x| x.turn()),
        Some(0)
    );
    let late = crate::runner::race::Wallet {
        clicks: 2,
        ..wallet
    };
    assert!(s.known_finish(late, points, None, true).is_none());
    p.game.server_mut("remote2").unwrap().root[0].rezzed = true;
    let view = p.observe();
    let s = Seat::new(&view, &p.memory, p.context());
    assert!(s.known_finish(wallet, points, None, true).is_none());
}

#[test]
fn a_funded_steal_today_competes_with_drawing_coverage_for_tomorrow() {
    for (agenda, bank) in [("project_atlas", false), ("napd_contract", true)] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2,"runner":{"credits":3,"deck":["corroder","corroder"]}, "rig":["mr_li",{"id":"dr_nuka_vrolyck","counters":{"power":1}}],
                "corp":{"credits":3,"deck":[agenda,agenda,agenda,"ice_wall"]}}),
            &[(agenda, 3), ("hedge_fund", 8), ("ice_wall", 1)],
        );
        p.own = serde_json::from_value(
            json!({"corroder":2,"sure_gamble":8,"mr_li":1,"dr_nuka_vrolyck":1}),
        )
        .unwrap();
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let s = Seat::new(&v, &p.memory, p.context());
        let value = |kind| {
            let i = v.offers.iter().position(|a| a.kind == kind).unwrap();
            s.runner_forecast(i, 5., None, false)
        };
        // With a free prize both clicks leave today's attack possible;
        // a draw may also answer tomorrow's guard. When stealing costs
        // four, banking three to four secures today's extra fresh card.
        let earn = value("credit");
        let draw = value("draw");
        let filter = v
            .offers
            .iter()
            .position(|a| a.id == id("mr_li").ok() && a.kind == "ability")
            .unwrap();
        let filtered = s.runner_forecast(filter, 5., None, false);
        assert!(filtered >= draw);
        if !bank {
            assert!(filtered > draw);
            let charge = v
                .offers
                .iter()
                .position(|a| a.kind == "ability" && a.id == id("dr_nuka_vrolyck").ok())
                .unwrap();
            assert!(s.runner_forecast(charge, 5., None, false) > filtered);
            p.apply(p.game.actions()[charge].clone());
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 3);
            assert!(
                !p.observe()
                    .offers
                    .iter()
                    .any(|a| a.kind == "ability" && a.id == id("dr_nuka_vrolyck").ok())
            );
        }
        assert_ne!(earn, draw, "{agenda}");
        assert_eq!(earn > draw, bank, "{agenda}: {earn:?} {draw:?}");
    }
}

#[test]
fn an_installed_unknown_stop_uses_only_the_ice_pool_and_todays_rig() {
    let mut p = super::historical_damage::listed_position(
        json!({"clicks":2,"runner":{"credits":4,"hand":["corroder"]},
               "corp":{"credits":5,"deck":["project_atlas","project_atlas","project_atlas"]},
               "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]}]}),
        &[("project_atlas", 3), ("hedge_fund", 8), ("ice_wall", 1)],
    );
    p.own = serde_json::from_value(json!({"corroder":1,"sure_gamble":8})).unwrap();
    let view = p.observe();
    p.memory.knowledge.observe(&view, ARCHITECT, true);
    let s = Seat::new(&view, &p.memory, p.context());
    assert!(s.server("rd").ice[0].print().is_none());
    let attack = view
        .offers
        .iter()
        .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
        .unwrap();
    let tool = view
        .offers
        .iter()
        .position(|a| a.kind == "play" && a.id == id("corroder").ok())
        .unwrap();
    assert!(s.runner_forecast(tool, 5., None, false) > s.runner_forecast(attack, 5., None, false));
}
