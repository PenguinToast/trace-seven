//! tests/ai/psiAccess.test.ts. A pilot sees only the bidder's own menu.
use super::*;
use trace7_rules::Phase;

fn pilot(v: &Observation, opponent: Option<&List>, roll: f64) -> usize {
    decide(
        v,
        &Memory::default(),
        Context {
            level: ARCHITECT,
            opponent,
            practice: true,
            roll: Some(roll),
            ..Default::default()
        },
    )
    .unwrap()
    .index
}
fn list(names: &[&str]) -> List {
    names.iter().map(|n| (id(n).unwrap(), 1)).collect()
}

fn resolve(p: &mut Pilot, mut decide: impl FnMut(&Observation) -> Option<usize>) {
    for _ in 0..120 {
        if p.game.winner.is_some() || (p.game.run.is_none() && p.game.phase == Phase::Action) {
            return;
        }
        let v = p.observe();
        let menu = p.game.actions();
        let i = decide(&v)
            .or_else(|| menu.iter().position(|a| a == &Action::Continue))
            .unwrap_or_default();
        p.apply(menu[i].clone());
    }
    panic!("run failed to resolve {:?}", p.game.actions());
}

#[test]
fn a_vanished_remote_still_resolves_archive_recovery() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8],"discard":["send_a_message"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "rig":[{"id":"cezve","counters":{"credit":2}}],
        "servers":[{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]}]
    }));
    p.until_action();
    let doctor = p.game.server("remote1").unwrap().root[0].uid;
    let agenda = p.game.corp.discard[0].uid;
    p.apply(Action::Run("remote1".into()));
    resolve(&mut p, |v| (v.side == Corp).then(|| pilot(v, None, 0.5)));
    assert!(p.game.corp.removed.iter().any(|c| c.uid == doctor));
    assert!(p.game.corp.deck.iter().any(|c| c.uid == agenda));
}

fn site(name: &str, corp: i16, runner: i16, grip: usize, guard: bool) -> (Vec<i64>, Option<Side>) {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":corp,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"noise_hacker_extraordinaire","credits":runner,"hand":vec!["sure_gamble";grip],"deck":vec!["sure_gamble";8]},
        "rig":if guard {vec!["guru_davinder"]} else {vec![]},
        "servers":[{"id":"remote1","root":[name,{"id":"adrian_seis","rezzed":true}]}]
    }));
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.game.runner.points = p.game.goal - 2;
    p.until_action();
    p.apply(Action::Run("remote1".into()));
    let mut bids = vec![];
    let corp = list(&[name, "adrian_seis"]);
    let runner = List::from([(id("sure_gamble").unwrap(), 3)]);
    resolve(&mut p, |v| {
        if v.psi.is_none() && v.phase != "access" {
            return None;
        }
        let i = pilot(v, Some(if v.side == Runner { &corp } else { &runner }), 0.5);
        if v.psi.is_some() {
            bids.push(v.offers[i].amount.unwrap());
        }
        Some(i)
    });
    (bids, p.game.winner)
}

#[test]
fn preventable_access_damage_can_precede_the_winning_steal() {
    for guard in [false, true] {
        let (bids, winner) = site("fetal_ai", 0, 2, 1, guard);
        assert_eq!(bids, [0, i64::from(!guard)], "guard {guard}");
        assert_eq!(winner, guard.then_some(Runner));
    }
}

#[test]
fn choose_between_forcing_lethal_access_and_denying_a_winning_steal() {
    for grip in [1, 2] {
        let (bids, winner) = site("city_works_project", 2, 0, grip, false);
        assert_eq!(bids, [i64::from(grip == 2), 0], "grip {grip}");
        assert_eq!(winner, (grip == 1).then_some(Corp));
    }
}

#[test]
fn spend_only_above_the_required_trash_price() {
    for cash in [0, 2] {
        let (bids, winner) = site("director_haas", cash, 5, 1, false);
        assert_eq!(bids, [i64::from(cash > 0), 0], "cash {cash}");
        assert_eq!(winner, (cash == 0).then_some(Runner));
    }
}

fn konjin(cash: i16, credits: i16, recurring: i16, alternative: bool) -> Pilot {
    let mut rig = vec![
        json!("carmen"),
        json!({"id":"cezve","counters":{"credit":recurring}}),
    ];
    let mut servers = vec![
        json!({"id":"hq","ice":[{"id":"konjin","rezzed":true}]}),
        json!({"id":"remote1","ice":[{"id":"seraph","rezzed":true}]}),
    ];
    if alternative {
        servers.push(json!({"id":"rd","ice":[{"id":"mestnichestvo","rezzed":true}]}));
        rig.push(json!({"id":"fencer_fueno","counters":{"credit":2}}));
    }
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":1,
        "corp":{"identity":"gamenet_where_dreams_are_real","credits":cash,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"virtual_intelligence_p_i_you_can_call_me_vic","credits":credits,"hand":["sure_gamble"],"deck":vec!["sure_gamble";8]},
        "rig":rig,"servers":servers
    }));
    p.until_action();
    p.apply(Action::Run("hq".into()));
    p
}

#[test]
fn force_a_later_lethal_row_and_cover_the_survivable_bids() {
    for cash in [0, 10] {
        let mut p = konjin(cash, 0, 1, true);
        let mut bids = vec![];
        let mut target = None;
        let sentry = p.game.handle(&p.game.server("remote1").unwrap().ice[0]);
        resolve(&mut p, |v| {
            if let Some(q) = &v.psi {
                let pick = |roll| v.offers[pilot(v, None, roll)].amount.unwrap();
                if v.side == Corp {
                    assert_eq!(pick(0.5), if cash == 0 { 0 } else { 2 });
                    return v
                        .offers
                        .iter()
                        .position(|o| o.amount == Some(i64::from(cash > 0)));
                }
                assert_eq!(q.available[1], 1);
                bids = [0.45, 0.55].map(pick).to_vec();
                return v.offers.iter().position(|o| o.amount == Some(0));
            }
            if v.side == Corp && v.offers.iter().any(|o| o.card.as_deref() == Some(&sentry)) {
                let i = pilot(v, None, 0.5);
                target = v.offers[i].card.clone();
                return Some(i);
            }
            None
        });
        if cash > 0 {
            assert_eq!(p.game.winner, Some(Corp));
            assert_eq!(target, Some(sentry));
        }
        assert_eq!(bids, [0, i64::from(cash > 0)]);
    }
}

#[test]
fn preserve_exact_break_and_pump_budget_against_an_unmatched_bid() {
    let mut p = konjin(4, 1, 2, false);
    let mut rows = vec![];
    let opponent = list(&["konjin", "seraph"]);
    let sentry = p.game.handle(&p.game.server("remote1").unwrap().ice[0]);
    let mut seen = false;
    resolve(&mut p, |v| {
        if v.side == Corp {
            if v.psi.is_some() {
                return v.offers.iter().position(|o| o.amount == Some(1));
            }
            return None;
        }
        let i = pilot(v, Some(&opponent), 0.99);
        let a = &v.offers[i];
        if v.psi.is_some() {
            seen = true;
            assert_eq!(a.amount, Some(0));
        }
        if let Some(idx) = a.sub_index
            && v.run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .is_some_and(|p| p.uid == sentry)
        {
            rows.push(idx);
        }
        Some(i)
    });
    assert!(seen);
    assert_eq!(rows, [1]);
    assert_eq!(p.game.runner.hand.len(), 1);
}

#[test]
fn a_forced_encounter_can_pass_after_the_original_remote_disappears() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":5,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "servers":[{"id":"remote1","root":[{"id":"self_destruct","rezzed":true}],"ice":[{"id":"konjin","rezzed":true}]},
            {"id":"hq","ice":[{"id":"bran_1_0","rezzed":true}]}]
    }));
    p.until_action();
    let mut opponent = list(&["self_destruct", "konjin", "bran_1_0"]);
    opponent.insert(id("hedge_fund").unwrap(), 8);
    let blast = p.game.handle(&p.game.server("remote1").unwrap().root[0]);
    let ice = p.game.handle(&p.game.server("hq").unwrap().ice[0]);
    let mut passed = false;
    p.apply(Action::Run("remote1".into()));
    resolve(&mut p, |v| {
        if v.psi.is_some() || v.trace.is_some() {
            let one = if v.psi.is_some() {
                v.side == Corp
            } else {
                v.side == Runner
            };
            return v
                .offers
                .iter()
                .position(|o| o.amount == Some(i64::from(one)));
        }
        let forced = v
            .run
            .as_ref()
            .and_then(|r| r.ice.as_ref())
            .is_some_and(|p| p.uid == ice);
        if v.side == Corp {
            let target = if forced { &blast } else { &ice };
            return v
                .offers
                .iter()
                .position(|o| o.card.as_ref() == Some(target));
        }
        if !forced || v.servers.iter().any(|s| s.id == "remote1") {
            return None;
        }
        assert!(v.offers.iter().any(|o| o.kind == "runner-ability"));
        let i = pilot(v, Some(&opponent), 0.5);
        assert_eq!(v.offers[i].kind, "continue");
        passed = true;
        Some(i)
    });
    assert!(passed);
    assert!(p.game.run.is_none());
    assert_eq!(p.game.runner.clicks, 4);
}

#[test]
fn fund_a_bid_before_launching_into_an_unbeatable_defense() {
    for guard in ["konjin", "caprice_nisei"] {
        let mut rd = json!({"id":"rd"});
        rd[if guard == "konjin" { "ice" } else { "root" }] = json!([{"id":guard,"rezzed":true}]);
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":4,
            "corp":{"identity":"gamenet_where_dreams_are_real","credits":5,"deck":["priority_requisition","hedge_fund"]},
            "runner":{"identity":"virtual_intelligence_p_i_you_can_call_me_vic","credits":0,"deck":vec!["sure_gamble";8],"hand":["sure_gamble"]},
            "servers":[rd,{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.until_action();
        p.opponent = list(&[guard, "ice_wall", "hedge_fund", "priority_requisition"]);
        for cash in [0, 1, 2] {
            p.game.runner.credits = cash;
            let v = p.observe();
            let seat = Seat::new(&v, &p.memory, p.context());
            let offer = v
                .offers
                .iter()
                .find(|a| a.server.as_deref() == Some("rd"))
                .unwrap();
            assert_eq!(seat.offered_route(offer, "rd") > 0, cash >= 2, "{guard}");
        }
    }
}

#[test]
fn a_known_forced_loss_is_rejected_before_the_run_and_again_before_the_inner_ice() {
    for defense in ["funded", "broke", "limited"] {
        let limited = defense == "limited";
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":if limited{2}else{1},
            "corp":{"identity":"gamenet_where_dreams_are_real","credits":if defense=="broke"{0}else{10},
                    "hand":["priority_requisition"],"deck":vec!["hedge_fund";8]},
            "runner":{"identity":"virtual_intelligence_p_i_you_can_call_me_vic","credits":if limited{30}else{0},
                "deck":vec!["sure_gamble";8],"hand":if limited {vec!["sure_gamble","government_investigations"]} else {vec!["sure_gamble"]}},
            "rig":["shibboleth","carmen",{"id":"cezve","counters":{"credit":2}},{"id":"fencer_fueno","counters":{"credit":2}}],
            "servers":[{"id":"hq","ice":[{"id":"konjin","rezzed":true},{"id":"afshar","rezzed":true}]},
                {"id":"remote1","ice":[{"id":"seraph","rezzed":true}]}]
        }));
        p.game.runner.points = 4;
        p.until_action();
        if limited {
            p.choose(|a| a.kind == "play" && a.id == id("government_investigations").ok());
            p.until_action();
            p.game.runner.credits = 0;
        }
        p.opponent = list(&["konjin", "seraph", "afshar", "priority_requisition"]);
        p.opponent.insert(id("hedge_fund").unwrap(), 8);
        let doomed = defense == "funded";
        let v = p.observe();
        let menu = Seat::new(&v, &p.memory, p.context());
        let attack = v
            .offers
            .iter()
            .find(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
            .unwrap();
        let score = menu.offered_route(attack, "hq");
        assert_eq!(score < 0, doomed, "{defense}: {score}");
        p.apply(Action::Run("hq".into()));
        let mut movement = None;
        let opponent = std::mem::take(&mut p.opponent);
        resolve(&mut p, |v| {
            if v.side == Corp {
                return v
                    .psi
                    .as_ref()
                    .and_then(|_| v.offers.iter().position(|o| o.amount == Some(0)));
            }
            let i = pilot(v, Some(&opponent), 0.);
            if v.phase == "movement" && movement.is_none() {
                assert_eq!(
                    v.rig
                        .iter()
                        .find(|p| p.id == id("cezve").ok())
                        .unwrap()
                        .counters
                        .credit,
                    1
                );
                movement = Some(v.offers[i].kind.key());
            }
            Some(i)
        });
        assert_eq!(p.game.winner, (!doomed).then_some(Runner));
        assert_eq!(movement, Some(if doomed { "jack-out" } else { "continue" }));
    }
}

#[test]
fn an_outer_encounter_can_consume_the_last_safe_psi_bid() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":1,
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
            "hand":["sure_gamble"],"deck":vec!["sure_gamble";8]},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
            "deck":vec!["hedge_fund";8]},
        "rig":["gordian_blade"],
        "servers":[{"id":"hq","ice":[{"id":"konjin","rezzed":true},{"id":"tollbooth","rezzed":true}]},
            {"id":"remote1","ice":[{"id":"wall_of_thorns","rezzed":true}]}]
    }));
    p.until_action();
    let v = p.observe();
    let seat = crate::Seat::new(&v, &p.memory, p.context());
    let site = seat.server("hq");
    // Three credits to enter, four to pump and break. The Corp can
    // bid two to force an encounter with an unbreakable lethal barrier.
    assert_eq!(seat.obstacle(&site.ice, 8, false).paid, 7);
    assert!(seat.forced_loss(site, 2, 8, 0, 1));
    assert!(!seat.forced_loss(site, 2, 9, 0, 1));
    // At movement the outer encounter has already been paid.
    assert!(!seat.forced_loss(site, 1, 2, 0, 1));
}
