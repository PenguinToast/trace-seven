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
                s.known_finish(
                    after,
                    points + 2,
                    Some((via, "remote1", crate::runner::prize::Steals::one(&s, false))),
                    true
                )
                .map(|f| f.turn()),
                expected
            );
            // Removing the only breaker from the surviving rig or
            // counting the first prize twice cannot enable a finish.
            assert!(
                s.known_finish(
                    after,
                    points,
                    Some((via, "remote1", crate::runner::prize::Steals::one(&s, false))),
                    true
                )
                .is_none()
            );
            let uid = s.rig().next().unwrap().uid.as_str();
            assert!(
                s.with_rig(after, &[uid], None, |next| next.known_finish(
                    after,
                    points + 2,
                    Some((via, "remote1", crate::runner::prize::Steals::one(&s, false))),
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

#[test]
fn one_persistent_breaker_can_contest_both_hq_and_a_ready_room_only_with_two_funded_passages() {
    for (bank, tax) in [(3, false), (4, false), (4, true)] {
        let wall = json!({"id":"ice_wall","rezzed":true});
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3, "runner":{"credits":bank,"hand":["corroder"]},
                "corp":{"credits":5,"hand":["project_atlas"]},
                "servers":[{"id":"hq","ice":[wall]},
                    {"id":"remote1","ice":[wall],"root":["project_atlas"]},
                    {"id":"remote2","root":[{"id":"technoco","rezzed":tax}]}]}),
            &[
                ("project_atlas", 2),
                ("ice_wall", 2),
                ("hedge_fund", 8),
                ("technoco", 1),
            ],
        );
        p.own = serde_json::from_value(json!({"corroder":1,"sure_gamble":8})).unwrap();
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory.knowledge.remember_public(&[], &["project_atlas"]);
        let s = Seat::new(&v, &p.memory, p.context());
        let install = v
            .offers
            .iter()
            .position(|o| o.kind == "play" && o.id == id("corroder").ok())
            .unwrap();
        let credit = v.offers.iter().position(|o| o.kind == "credit").unwrap();
        // Each first step preserves the remote contest individually.
        // Only an immediate, funded purchase can take *both* prizes
        // before the Corp can score or move the known HQ card.
        let buy = s.runner_forecast(install, 5., None, false);
        let save = s.runner_forecast(credit, 5., None, false);
        let funded = bank == 4 && !tax;
        assert_eq!(cost(&v.offers[install]), 2 + i64::from(tax));
        assert_eq!(buy > save, funded, "{bank} {tax}: {buy:?} {save:?}");
        if funded {
            p.apply(p.game.actions()[install].clone());
            settle(&mut p);
            super::allocation::attack(&mut p, "remote1");
            super::allocation::attack(&mut p, "hq");
            assert_eq!(p.game.runner.points, 4);
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn a_success_deposit_restores_a_second_contest_only_with_time_to_withdraw_it() {
    let mut values = vec![];
    for (payout, clicks, locked) in [
        (false, 3, false),
        (true, 3, false),
        (true, 2, false),
        (false, 2, false),
        (true, 3, true),
        (true, 4, false),
        (false, 4, false),
    ] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":clicks,"runner":{"credits":2,"hand":["sure_gamble"]},
                "corp":{"credits":5,"hand":["project_atlas"]},
                "rig":if payout{vec!["pennyshaver"]}else{vec![]},
                "servers":[{"id":"remote1","root":[{"id":"napd_contract",
                    "counters":{"advancement":1}}]}]}),
            &[
                ("project_atlas", 1),
                ("napd_contract", 1),
                ("hedge_fund", 8),
            ],
        );
        p.own = serde_json::from_value(json!({"sure_gamble":9})).unwrap();
        if payout {
            p.own.insert(id("pennyshaver").unwrap(), 1);
        }
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        if locked {
            p.game.corp.identity.id = id("haarpsichord_studios_entertainment_unleashed").unwrap();
        }
        if clicks == 4 {
            let mut current = p.game.corp.deck.pop().unwrap();
            current.id = id("enhanced_login_protocol").unwrap();
            p.opponent.insert(id("hedge_fund").unwrap(), 7);
            p.opponent.insert(current.id, 1);
            current.faceup = true;
            p.game.current = Some(
                serde_json::from_value(
                    json!({"owner": Corp, "source": current.uid, "remove_on_expiry":false}),
                )
                .unwrap(),
            );
            p.game.corp.resolving.push(current);
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory.knowledge.remember_public(&[], &["project_atlas"]);
        let s = Seat::new(&v, &p.memory, p.context());
        let entry = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
            .unwrap();
        let visit = s.runner_forecast(entry, 5., None, false);
        values.push(visit);
        if payout && clicks >= 3 && !locked {
            super::allocation::attack(&mut p, "hq");
            assert_eq!(p.game.runner.credits, 2);
            p.choose(|a| a.kind == "ability" && a.id == id("pennyshaver").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 4);
            super::allocation::attack(&mut p, "remote1");
            assert_eq!(p.game.runner.points, 4);
            assert_eq!(p.game.runner.credits, 0);
        }
    }
    // With two clicks neither the opening nor the following position
    // can fund the remote. With three, entering HQ forfeits that
    // opportunity unless success loads the extra, withdrawable credit.
    assert!(values[1] > values[0], "{values:?}");
    assert_eq!(values[2], values[3]);
    // A funded approach cannot override a one-steal-per-turn limit.
    assert!(values[4] < values[1]);
    // The first-basic-action surcharge consumes the extra click on
    // HQ. Charging it again would incorrectly rule out the remote.
    assert!(values[5] > values[6], "{values:?}");
}

#[test]
fn optional_trash_does_not_spend_a_held_install_plus_passage_and_steal_fee() {
    for (bank, trash) in [(10, false), (11, true)] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3,"runner":{"credits":bank,"hand":["corroder"]},
                "corp":{"credits":5,"hand":["napd_contract"],"deck":["brain_taping_warehouse"]},
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]}),
            &[
                ("napd_contract", 1),
                ("brain_taping_warehouse", 1),
                ("hedge_fund", 8),
                ("ice_wall", 1),
            ],
        );
        p.own = serde_json::from_value(json!({"sure_gamble":8,"corroder":1})).unwrap();
        p.apply(Action::Run("rd".into()));
        for _ in 0..32 {
            if p.game.side == Runner && p.observe().phase == "access" {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["brain_taping_warehouse"], &["napd_contract"]);
        let s = Seat::new(&v, &p.memory, p.context());
        // Either bank funds the installation and break even after
        // trashing. Only one still pays the four-credit theft.
        assert_eq!(s.trash_opportunity(s.credits, 4) > 0., !trash);
        assert_eq!(
            p.step().access,
            Some(if trash {
                AccessKind::Trash
            } else {
                AccessKind::Leave
            })
        );
        settle(&mut p);
        p.choose(|a| a.kind == "play" && a.id == id("corroder").ok());
        settle(&mut p);
        super::allocation::attack(&mut p, "hq");
        assert_eq!(p.game.runner.points, 2);
    }
}
#[test]
fn taking_a_fresh_rd_card_preserves_the_bid_before_the_mandatory_draw() {
    for observed in [false, true] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":1, "runner":{"credits":10,"hand":["sure_gamble"]},
                "corp":{"credits":5,"hand":[],"deck":["hedge_fund","project_atlas"]}}),
            &[("project_atlas", 1), ("hedge_fund", 9)],
        );
        p.own = serde_json::from_value(json!({"sure_gamble":9})).unwrap();
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        if observed {
            p.memory.knowledge.remember_public(&["hedge_fund"], &[]);
        }
        let s = Seat::new(&v, &p.memory, p.context());
        let attack = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
            .unwrap();
        let bank = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        let visit = s.runner_forecast(attack, 5., None, false);
        let hold = s.runner_forecast(bank, 5., None, false);
        // The next mandatory draw retires the top slot. Only a new
        // sample is an opportunity. Seeing it today preserves its
        // tactical bid, never adds an independent strategic premium.
        assert_eq!(visit > hold, !observed, "{visit:?} {hold:?}");
        assert!(visit <= crate::plans::Value::new(5.));
    }
}

#[test]
fn a_cold_first_run_reaches_a_fresh_second_card_before_the_visible_guard_can_be_installed() {
    for (growth, rich) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2,"runner":{"credits":3},
                "corp":{"credits":4,"hand":["ice_wall"],"deck": if rich {
                    vec!["hedge_fund","project_atlas","project_atlas","project_atlas"]
                } else { vec!["hedge_fund","project_atlas"] }},
                "rig":if growth {vec!["conduit"]}else{vec![]}}),
            &[("project_atlas", 1), ("ice_wall", 1), ("hedge_fund", 9)],
        );
        if rich {
            // The known miss is followed only by agendas. From the same
            // ordinary bids the bot should now choose the sequence itself.
            p.game.corp.deck.truncate(4);
            p.opponent.insert(id("project_atlas").unwrap(), 3);
            p.opponent.insert(id("hedge_fund").unwrap(), 1);
        }
        p.own = serde_json::from_value(json!({"sure_gamble":8})).unwrap();
        if growth {
            p.own.insert(id("conduit").unwrap(), 1);
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["hedge_fund"], &["ice_wall"]);
        let s = Seat::new(&v, &p.memory, p.context());
        let start = v
            .offers
            .iter()
            .position(|o| o.kind == "run" && o.server.as_deref() == Some("rd"))
            .unwrap();
        let save = v.offers.iter().position(|o| o.kind == "credit").unwrap();
        let run = s.runner_forecast(start, 5., None, false);
        let cash = s.runner_forecast(save, 5., None, false);
        assert_eq!(run > cash, growth, "{run:?} vs {cash:?}");
        if !rich {
            if growth {
                super::allocation::attack(&mut p, "rd");
                assert_eq!(p.game.runner.points, 0);
                p.choose(|o| o.kind == "ability" && o.id == id("conduit").ok());
                settle(&mut p);
                assert_eq!(p.game.runner.points, 2);
            }
            continue;
        }
        let cost = s.menu_scores(&crate::Menu::default())[start];
        let actual = p.pick();
        let attacks = actual.server.as_deref() == Some("rd") || actual.id == id("conduit").ok();
        assert_eq!(attacks, growth, "{cost} {}", actual.kind);
        if growth {
            assert!(cost <= 0, "{cost}");
            p.step();
            settle(&mut p);
            assert_eq!(p.game.runner.points, 0);
            assert_eq!(p.step().id, id("conduit").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
        }
    }
}

#[test]
fn cover_a_likely_stop_before_committing_a_held_multiaccess_event() {
    for barrier in [false, true] {
        let ice = if barrier { "ice_wall" } else { "enigma" };
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2,"runner":{"credits":9,
                "hand":["the_makers_eye","corroder","corroder","corroder"]},
                "corp":{"credits":5,"deck":["hedge_fund","hedge_fund","project_atlas"]},
                "servers":[{"id":"rd","ice":[{"id":ice,"rezzed":false}]}]}),
            &[
                (ice, 3),
                ("project_atlas", 3),
                ("hedge_fund", 8),
                ("pup", 1),
            ],
        );
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let s = Seat::new(&v, &p.memory, p.context());
        assert!(s.server("rd").ice[0].print().is_none());
        let choice = p.pick();
        assert_eq!(choice.id == id("corroder").ok(), barrier, "{choice:?}");
        if barrier {
            p.step();
            settle(&mut p);
            assert_eq!(p.step().id, id("the_makers_eye").ok());
            for _ in 0..64 {
                if p.game.phase == Phase::Action {
                    break;
                }
                if p.game.side == Runner {
                    p.step();
                } else if let Some(a) = p
                    .game
                    .actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Rez { .. }))
                {
                    p.apply(a);
                } else {
                    p.pass();
                }
            }
            assert!(p.game.server("rd").unwrap().ice[0].rezzed);
            assert_eq!(p.game.runner.points, 2);
        }
    }
}

#[test]
fn a_second_paid_hq_attack_only_buys_the_unseen_share_of_the_hand() {
    for extra_card in [false, true] {
        let mut hand = vec!["project_atlas", "hedge_fund"];
        if extra_card {
            hand.push("hedge_fund");
        }
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3,"runner":{"credits":5},
                "rig":["corroder", "hq_interface"],
                "corp":{"credits":5,"hand":hand,"deck":["brain_taping_warehouse"]},
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]}),
            &[
                ("project_atlas", 1),
                ("hedge_fund", 10),
                ("ice_wall", 1),
                ("brain_taping_warehouse", 1),
            ],
        );
        p.own =
            serde_json::from_value(json!({"sure_gamble":8,"corroder":1,"hq_interface":1})).unwrap();
        p.apply(Action::Run("rd".into()));
        for _ in 0..32 {
            if p.game.side == Runner && p.observe().phase == "access" {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["brain_taping_warehouse"], &["project_atlas"]);
        let s = Seat::new(&v, &p.memory, p.context());
        // Paying four leaves enough to buy ONE two-card sample.
        // Two out of two is complete. Two out of three misses
        // once in three, then the second finds it twice in three.
        let stake = s
            .attack_stake(s.server("hq"), id("project_atlas").unwrap())
            .unwrap()
            .1;
        let expected = if extra_card { stake * 2. / 9. } else { 0. };
        let price = s.trash_opportunity(s.credits, 4);
        assert!((price - expected).abs() < 1e-9, "{price} vs {expected}");
    }
}

#[test]
fn a_held_run_account_buys_the_second_contest_only_after_installation() {
    let mut p = super::historical_damage::listed_position(
        json!({"clicks":3,"runner":{"credits":3,"hand":["cezve"]},"rig":["corroder"],
            "corp":{"credits":5,"hand":["project_atlas"]},
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":2}}]},
                {"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],"root":["project_atlas"]}]}),
        &[("project_atlas", 2), ("ice_wall", 2), ("hedge_fund", 8)],
    );
    let account = id("cezve").unwrap();
    p.own = serde_json::from_value(json!({"corroder":1,"cezve":1,"sure_gamble":8})).unwrap();
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    p.memory.knowledge.remember_public(&[], &["project_atlas"]);
    let s = Seat::new(&v, &p.memory, p.context());
    assert!(s.durable_option(account));
    let play = v
        .offers
        .iter()
        .position(|a| a.kind == "play" && a.id == Some(account))
        .unwrap();
    let mut after = s.balances();
    after.clicks -= 1;
    after.grip -= 1;
    let (tool, _) = s.install_into(&v.offers[play], account, &mut after);
    let uid = v.offers[play].card.as_deref().unwrap();
    s.with_rig(after, &[uid], Some(&tool), |next| {
        assert_eq!(next.runner_accounts(next.server("hq")).ordinary, 2);
        assert_eq!(next.runner_accounts(next.server("remote1")).ordinary, 0);
        let mut drawn = after;
        drawn.grip += 1;
        drawn.clicks -= 1;
        assert!(!s.preserves_schedule(next, uid, after, drawn, 1));
    });
    p.apply(p.game.actions()[play].clone());
    settle(&mut p);
    assert_eq!(i64::from(p.game.runner.credits), after.cash);
    super::allocation::attack(&mut p, "remote1");
    super::allocation::attack(&mut p, "hq");
    assert_eq!(p.game.runner.points, 4);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn a_recurring_central_account_pays_once_across_two_attacks_before_refresh() {
    // Each passage costs two. A four-credit trash leaves exactly
    // enough for one passage from the pool. Only a full account also
    // buys the second one before the known HQ prize can move.
    for balance in [0, 1, 2] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3,"runner":{"credits":6},
                "rig":["corroder", "hq_interface",{"id":"cezve","counters":{"credit":balance}}],
                "corp":{"credits":5,"hand":["project_atlas","hedge_fund","hedge_fund"]},
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":2}}]},
                    {"id":"remote1","root":["brain_taping_warehouse"]}]}),
            &[
                ("project_atlas", 1),
                ("hedge_fund", 10),
                ("ice_wall", 1),
                ("brain_taping_warehouse", 1),
            ],
        );
        p.own = serde_json::from_value(
            json!({"sure_gamble":8,"corroder":1,"hq_interface":1,"cezve":1}),
        )
        .unwrap();
        p.apply(Action::Run("remote1".into()));
        for _ in 0..32 {
            if p.game.side == Runner && p.observe().phase == "access" {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory.knowledge.remember_public(&[], &["project_atlas"]);
        let s = Seat::new(&v, &p.memory, p.context());
        let hq = s.server("hq");
        let stake = s.attack_stake(hq, id("project_atlas").unwrap()).unwrap().1;
        assert_eq!(s.return_crossing(hq).unwrap().credits, 2);
        assert_eq!(s.runner_accounts(hq).ordinary, balance);
        assert_eq!(s.runner_accounts(s.server("remote1")).ordinary, 0);
        assert_eq!(s.accounts_after(hq, None, None, true).ordinary, 2);
        let expected = if balance == 2 { 0. } else { stake * 2. / 9. };
        let price = s.trash_opportunity(s.credits, 4);
        assert!(
            (price - expected).abs() < 1e-9,
            "{balance}: {price} vs {expected}"
        );
    }
}

#[test]
fn protect_a_scorable_agenda_run_against_a_random_stop_only_when_the_grip_is_exposed() {
    for odd in [false, true] {
        let filler = if odd { "sure_gamble" } else { "corroder" };
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2,"runner":{"credits":7,"hand":["gordian_blade",filler,filler,filler]},
                "corp":{"credits":6},
                "servers":[{"id":"remote1","ice":[{"id":"diviner","rezzed":true}],"root":["project_atlas"]}]}),
            &[("project_atlas", 1), ("hedge_fund", 8), ("diviner", 1)],
        );
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        if odd {
            assert_eq!(p.step().id, id("gordian_blade").ok());
            settle(&mut p);
        }
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        settle(&mut p);
        assert_eq!(p.game.runner.points, 2);
    }
}

#[test]
fn fund_the_break_behind_a_legal_wide_run_over_a_known_miss() {
    for short in [false, true] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2,"runner":{"credits":if short {2} else {3},
                "hand":["the_makers_eye","corroder","corroder"]},
                "rig":["corroder"],
                "corp":{"credits":5,"deck":["hedge_fund","hedge_fund","project_atlas"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]}),
            &[("ice_wall", 1), ("project_atlas", 3), ("hedge_fund", 8)],
        );
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory.knowledge.remember_public(&["hedge_fund"], &[]);
        assert!(
            v.offers
                .iter()
                .any(|a| a.kind == "play" && a.id == id("the_makers_eye").ok())
        );
        // Playing the event is always legal. Only the break needed
        // to reach its extra two cards changes the setup nomination.
        let s = Seat::new(&v, &p.memory, p.context());
        let mut attacks = crate::runner::preparation::Proposals::default();
        s.contest_line(None, &crate::Menu::default(), Some(&mut attacks));
        assert_eq!(
            attacks.0.iter().any(|p| v.offers[p.first].kind == "credit"),
            short
        );
        if short {
            assert_eq!(p.step().kind, "credit");
            settle(&mut p);
        }
        assert_eq!(p.step().id, id("the_makers_eye").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.points, 2);
    }
}

#[test]
fn saving_a_passage_for_next_turn_only_buys_original_hq_slots_missed_today() {
    // One action left. A second funded passage is possible next
    // turn, but the mandatory draw dilutes the original hand.
    for width in [1, 2] {
        let mut rig = vec!["corroder"];
        if width == 2 {
            rig.push("hq_interface");
        }
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2, "runner":{"credits":8}, "rig":rig,
                "corp":{"credits":5, "hand":["project_atlas","hedge_fund"],
                        "deck":["brain_taping_warehouse","hedge_fund"]},
                "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true,
                    "counters":{"advancement":4}}]}]}),
            &[
                ("project_atlas", 1),
                ("hedge_fund", 2),
                ("brain_taping_warehouse", 1),
                ("ice_wall", 1),
            ],
        );
        p.own = serde_json::from_value(json!({"sure_gamble":8,"corroder":1})).unwrap();
        if width == 2 {
            p.own.insert(id("hq_interface").unwrap(), 1);
        }
        p.game.corp.deck.truncate(2);
        p.apply(Action::Run("rd".into()));
        for _ in 0..32 {
            if p.game.side == Runner && p.observe().phase == "access" {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["brain_taping_warehouse"], &[]);
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.return_crossing(s.server("hq")).unwrap().credits, 4);
        let stake = s
            .attack_stake(s.server("hq"), id("project_atlas").unwrap())
            .unwrap()
            .1;
        // One of three unknown slots is worth points. Only the
        // remaining HQ slot can be newly accessed with chance 1/3.
        let expected = if width == 1 { stake / 9. } else { 0. };
        let price = s.trash_opportunity(s.credits, 4);
        assert!((price - expected).abs() < 1e-9, "{price} vs {expected}");
    }
}

#[test]
fn only_a_held_first_tag_install_reaches_the_winning_third_card_now() {
    for held in [false, true] {
        let last = if held {
            "manuel_lattes_de_moura"
        } else {
            "corroder"
        };
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":1, "rig":["eru_ayase_pessoa"],
                "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer",
                          "credits":3,"hand":["corroder","corroder",last]},
                "corp":{"credits":8,"hand":["hedge_fund"],"deck":["hedge_fund","hedge_fund","project_atlas"]},
                "servers":[{"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]}]}),
            &[
                ("project_atlas", 1),
                ("hedge_fund", 11),
                ("wall_of_static", 1),
            ],
        );
        p.game.runner.points = p.game.goal - 2;
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["hedge_fund", "hedge_fund", "project_atlas"], &[]);
        let s = Seat::new(&v, &p.memory, p.context());
        let via = v
            .offers
            .iter()
            .position(|a| a.kind == "ability" && a.id == id("eru_ayase_pessoa").ok())
            .unwrap();
        let value = s.runner_forecast(via, 0., None, false);
        // The first two are retained misses. Only an installation
        // before the breach can widen today's last available attack.
        assert_eq!(value > crate::plans::Value::new(100.), held, "{value:?}");
        if held {
            assert_eq!(p.step().id, id("eru_ayase_pessoa").ok());
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn the_final_draw_keeps_an_extra_card_only_if_discard_can_buy_the_same_breaker() {
    for full in [false, true] {
        let mut hand = vec!["the_makers_eye"; if full { 4 } else { 3 }];
        hand.push("corroder");
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":1, "runner":{
                   "identity":"magdalene_keino_chemutai_cryptarchitect", "credits":4,
                   "hand":hand, "deck":["sure_gamble"]},
                "corp":{"credits":5,"hand":[],"deck":["project_atlas"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]}),
            &[("ice_wall", 1), ("project_atlas", 2), ("hedge_fund", 7)],
        );
        let first = p.step();
        assert_eq!(first.kind, if full { "draw" } else { "play" }, "{first:?}");
        settle(&mut p);
        if full {
            p.apply(Action::EndTurn);
            assert_eq!(p.step().id, id("corroder").ok());
            assert_eq!(p.step().id, id("corroder").ok());
        }
        assert_eq!(p.game.runner.credits, 2);
        assert_eq!(p.game.runner.hand.len(), if full { 5 } else { 3 });
        assert!(p.observe().rig.iter().any(|p| p.id == id("corroder").ok()));
    }
}

#[test]
fn one_discard_install_can_preserve_two_complementary_breakers() {
    let mut p = super::historical_damage::listed_position(
        json!({"clicks":0, "runner":{
            "identity":"magdalene_keino_chemutai_cryptarchitect", "credits":8,
            "hand":["euler","revolver","the_makers_eye","the_makers_eye",
                "the_makers_eye","sure_gamble","sure_gamble"]},
            "servers":[
                {"id":"rd","ice":[{"id":"enigma","rezzed":true}]},
                {"id":"hq","ice":[{"id":"neural_katana","rezzed":true}]}]}),
        &[("enigma", 1), ("neural_katana", 1), ("project_atlas", 3)],
    );
    p.apply(Action::EndTurn);
    let selected = p.step().id.unwrap();
    let breakers = [id("euler").unwrap(), id("revolver").unwrap()];
    assert!(breakers.contains(&selected));
    assert!(!breakers.contains(&p.step().id.unwrap()));
    assert_eq!(p.step().id, Some(selected));
    assert!(
        p.game
            .runner
            .hand
            .iter()
            .any(|p| breakers.contains(&p.id) && p.id != selected)
    );
    assert!(p.game.rig.iter().any(|p| p.id == selected));
}

#[test]
fn preparing_a_steal_spends_the_previous_deposit_before_earning_a_new_one() {
    let mut p = super::historical_damage::listed_position(
        json!({"clicks":3, "runner":{"credits":0},
               "rig":[{"id":"pennyshaver","counters":{"credit":3}}],
               "servers":[{"id":"remote1", "root":["napd_contract"]}]}),
        &[("napd_contract", 1), ("hedge_fund", 8)],
    );
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let s = Seat::new(&v, &p.memory, p.context());
    let withdrawal = v
        .offers
        .iter()
        .position(|o| o.id == id("pennyshaver").ok() && o.kind == "ability")
        .unwrap();
    let mut attacks = crate::runner::preparation::Proposals::default();
    s.contest_line(None, &crate::Menu::default(), Some(&mut attacks));
    assert!(attacks.0.iter().any(|p| p.first == withdrawal));
    let a = &v.offers[withdrawal];
    assert!(crate::runner::investment::limited_payout(a));
    let spent = s.withdrawal_remnant(a, 1).unwrap();
    let second = s.with_rig(
        s.balances(),
        &[a.card.as_deref().unwrap()],
        Some(&spent),
        |next| {
            let tl = next.runner_timeline(0, 1);
            tl.earn(tl.success(tl.start()), 1).unwrap().cash
        },
    );
    assert_eq!(second, 2);
    p.apply(p.game.actions()[withdrawal].clone());
    settle(&mut p);
    super::allocation::attack(&mut p, "remote1");
    assert_eq!(p.game.runner.credits, 0);
    p.choose(|o| o.id == id("pennyshaver").ok() && o.kind == "ability");
    settle(&mut p);
    assert_eq!(i64::from(p.game.runner.credits), second);
}

#[test]
fn an_event_and_its_destination_toll_both_debit_the_pre_access_bank() {
    for (source, rebate) in [("legwork", 0), ("dirty_laundry", 5)] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":2,"runner":{"credits":7,"hand":[source,"corroder","corroder","corroder"]},
            "corp":{"identity":"earth_station_sea_headquarters","hand":["napd_contract"]}}),
            &[("napd_contract", 1), ("hedge_fund", 8)],
        );
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory.knowledge.remember_public(&[], &["napd_contract"]);
        let seat = Seat::new(&v, &p.memory, p.context());
        let event = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id(source).ok())
            .unwrap();
        let mut quote = None;
        seat.quote_offer(event, "hq", 0, crate::runner::Launch::Now, Some(&mut quote));
        assert_eq!(quote.unwrap().wallet.cash, 4);
        p.choose(|a| a.kind == "play" && a.id == id(source).ok());
        let choose_server = p
            .observe()
            .offers
            .iter()
            .any(|a| a.pick_purpose == Some(PickPurpose::Run));
        if source == "dirty_laundry" {
            assert!(choose_server);
        }
        if choose_server {
            p.choose(|a| {
                a.pick_purpose == Some(PickPurpose::Run) && a.mode.as_deref() == Some("hq")
            });
        }
        let mut payment = p.observe();
        assert_eq!(p.game.runner.credits, 5);
        assert!(
            payment
                .offers
                .iter()
                .all(|a| a.server.as_deref() == Some("hq"))
        );
        payment.offers.reverse();
        let selected = crate::decide(&payment, &p.memory, p.context()).unwrap();
        assert_eq!(payment.offers[selected.index].answer, Some(true));
        assert_eq!(p.step().answer, Some(true));
        assert_eq!(p.game.runner.credits, 4);
        settle(&mut p);
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.credits, rebate);
    }
}

#[test]
fn reserve_cash_for_a_known_grip_tax_only_when_the_same_clicks_can_fund_both() {
    // Two clicks after leaving R&D. Two credits and two cards buy
    // the known HQ theft. Trashing for four leaves one credit.
    for (cards, forecloses) in [(0, false), (1, true), (2, false)] {
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3,"runner":{"credits":5,"hand":vec!["sure_gamble";cards]},
                   "corp":{"identity":"weyland_consortium_building_a_better_world","credits":0,
                   "hand":["fetal_ai","hedge_fund"], "deck":["brain_taping_warehouse","hedge_fund"]}}),
            &[
                ("fetal_ai", 1),
                ("hedge_fund", 10),
                ("brain_taping_warehouse", 1),
            ],
        );
        p.own =
            serde_json::from_value(json!({"sure_gamble":p.game.runner.deck.len()+cards})).unwrap();
        p.apply(Action::Run("rd".into()));
        for _ in 0..32 {
            if p.game.side == Runner && p.observe().phase == "access" {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["brain_taping_warehouse"], &["fetal_ai"]);
        let s = Seat::new(&v, &p.memory, p.context());
        let price = s.trash_opportunity(s.credits, 4);
        assert_eq!(price > 0., forecloses, "{cards} cards, {price}");
    }
}

#[test]
fn remove_the_draw_limit_that_blocks_recovery_from_another_theft() {
    let cap = "genetics_pavilion";
    for (prize, remove) in [("obokata_protocol", true), ("priority_requisition", false)] {
        let fee = id(cap).unwrap().card().trash.unwrap();
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":3,"runner":{"credits":fee, "hand":["sure_gamble"]},
                   "corp":{"credits":0,"deck":[prize,"hedge_fund"]},
                   "servers":[{"id":"remote1","root":[{"id":cap,"rezzed":true}]}]}),
            &[(prize, 3), ("hedge_fund", 10), (cap, 1)],
        );
        super::historical_damage::attack(&mut p, "remote1");
        assert_eq!(
            p.game.corp.discard.iter().any(|p| p.id.name() == cap),
            remove
        );
    }
}
