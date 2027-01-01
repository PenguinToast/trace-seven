use super::*;
use trace7_rules::Side::{Corp, Runner};

#[test]
fn a_known_route_cannot_reuse_the_outer_rez_money() {
    let mut p = table(
        json!([{"id":"ice_wall", "rezzed":false}, {"id":"ice_wall", "rezzed":false}]),
        json!(["corroder"]),
        &[],
    );
    for ice in &mut p.game.server_mut("hq").unwrap().ice {
        ice.runner_seen = true;
    }
    for (pool, runner, corp) in [(1, 9, 0), (2, 8, 0), (3, 8, 1)] {
        p.game.corp.credits = pool;
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        let site = seat.server("hq");
        let path = seat
            .approach_cost("hq", site.ice.iter(), 10, 0, 0, None)
            .unwrap();
        assert_eq!((path.credits, path.corp_credits), (runner, corp));
    }
}

#[test]
fn remembered_ice_gets_public_modifiers_once_at_their_own_timing() {
    for (face, before, during) in [("ice_wall", 0, -1), ("lotus_field", 4, 4)] {
        let mut p = table(
            json!([{"id":face, "rezzed":false}]),
            json!(["the_tungsten_tailor", "ice_carver"]),
            &[],
        );
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        let site = seat.server("hq");
        assert!(seat.guard_quote(&site.ice[0], site).is_none());
        p.game.server_mut("hq").unwrap().ice[0].runner_seen = true;
        for rezzed in [false, true] {
            p.game.server_mut("hq").unwrap().ice[0].rezzed = rezzed;
            for side in [Corp, Runner] {
                p.game.side = side;
                let view = p.game.observe(side, &[]).unwrap();
                let seat = Seat::new(&view, &p.memory, p.context());
                let site = seat.server("hq");
                let ice = &site.ice[0];
                let quote = seat.guard_quote(ice, site).unwrap();
                assert_eq!(
                    (quote.current, quote.encountered()),
                    (before, during),
                    "{side:?} {face} {rezzed}"
                );
                let layer = seat.defending_layer(ice, ice.print().unwrap(), site, 20);
                assert_eq!(seat.encounter_strength(&layer), during);
            }
        }
    }
}

#[test]
fn reductions_need_a_legal_target_and_apply_once_before_the_break() {
    for (wall, breaker, due, consumed) in [
        ("lotus_field", "gordian_blade", 3, 0),
        ("bastion", "corroder", 1, 1),
    ] {
        let mut p = table(
            json!([wall]),
            json!([breaker, "ice_carver", "datasucker"]),
            &[],
        );
        p.game.rig[2].virus = 2;
        for cash in 0..=due {
            p.game.runner.credits = cash;
            let v = p.observe();
            let seat = Seat::new(&v, &p.memory, p.context());
            let route = attack(&seat, "");
            let through = route.cross();
            assert_eq!(through.stopped, cash < due, "{wall} at {cash}");
            if through.stopped {
                continue;
            }
            assert_eq!(through.left.cash, 0);
            assert_eq!(through.account("datasucker").virus, 2 - consumed);
            assert_eq!(route.account("datasucker").virus, 2);
        }
    }
    let p = table(json!(["bastion"]), json!(["ice_carver", "corroder"]), &[]);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let route = attack(&seat, "");
    assert_eq!(route.left.cash - route.cross().left.cash, 2);
    // The same public rig applies to a possible rez. No hidden print
    // participates until the defender chooses a candidate in this branch.
    let p = table(
        json!([{"id":"ice_wall","rezzed":false}]),
        json!(["ice_carver", "corroder", "gordian_blade"]),
        &[],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let route = attack(&seat, "");
    assert_eq!(route.left.cash - route.rezzed("bastion", 4).left.cash, 2);
    assert_eq!(
        route.left.cash - route.rezzed("lotus_field", 5).left.cash,
        3
    );
}

#[test]
fn only_an_earned_increase_survives_to_the_next_layer_or_visit() {
    for (wall, tool, host, outer, inner, retry) in [
        ("lotus_field", "gordian_blade", None, 3, 1, 3),
        ("bastion", "corroder", None, 3, 3, 3),
        ("bastion", "corroder", Some("gamedragon_pro"), 2, 1, 2),
        ("bastion", "corroder", Some("gebrselassie"), 3, 1, 1),
    ] {
        let rig: Vec<_> = std::iter::once(tool).chain(host).collect();
        let mut p = table(json!([wall, wall]), json!(rig), &[]);
        if host.is_some() {
            p.game.rig[1].host = Some(p.game.rig[0].uid);
        }
        for cash in [outer + inner - 1, outer + inner, outer + inner + retry] {
            p.game.runner.credits = cash;
            let v = p.observe();
            let seat = Seat::new(&v, &p.memory, p.context());
            let launch = attack(&seat, "");
            let once = launch.cross();
            assert_eq!(once.left.cash, i64::from(cash - outer), "{tool} {host:?}");
            let twice = once.cross();
            assert_eq!(twice.stopped, cash < outer + inner, "{tool} {host:?}");
            if twice.stopped {
                continue;
            }
            assert_eq!(twice.left.cash, i64::from(cash - outer - inner));
            if twice.left.cash == i64::from(retry) {
                let again = twice.retry().unwrap().cross();
                assert!(!again.stopped);
                assert_eq!(again.left.cash, 0);
            }
        }
    }
}

#[test]
fn both_seats_charge_the_same_installed_breaker_once_for_the_run() {
    let mut p = table(
        json!(["lotus_field", "lotus_field"]),
        json!(["gordian_blade", "gordian_blade"]),
        &[],
    );
    p.game.runner.credits = 4;
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.game.observe(side, &[]).unwrap();
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("hq");
        let balances = RouteFunds::new(4, 0, AbilityFunds::default());
        let bank = if side == Corp {
            Bank::Defense {
                site,
                event: false,
                retired: None,
                funds: &balances,
            }
        } else {
            Bank::Launch(site, &balances)
        };
        let plan = seat
            .allocate_prepared(site.ice.iter().rev(), 0, bank, 0, None, BreakGoal::Pass)
            .unwrap();
        let pay = |slot: usize| plan.layer(&site.ice[slot]).flatten().unwrap();
        assert_eq!((pay(1).price.credits, pay(0).price.credits), (3, 1));
        // The next server in a multi-visit plan owns a fresh run.
        use allocation::Crossing::*;
        let steps = [
            Visit("hq", 0),
            Layer(&site.ice[1]),
            Visit("rd", 0),
            Layer(&site.ice[0]),
        ];
        let split = seat
            .allocate_prepared(
                site.ice.iter().rev(),
                0,
                Bank::Sweep(&balances, &steps),
                0,
                None,
                BreakGoal::Pass,
            )
            .unwrap();
        assert_eq!(split.layer(&site.ice[0]), Some(None));
    }
}

#[test]
fn first_increase_belongs_to_one_installation_for_one_visit() {
    let mut p = table(
        json!(["bastion", "bastion"]),
        json!(["corroder", "corroder"]),
        &["system_seizure"],
    );
    p.choose(|a| a.kind == "play" && a.id == id("system_seizure").ok());
    p.until_action();
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let route = attack(&seat, "");
    let first = route.cross();
    let second = first.cross();
    let retry = second.retry().unwrap().cross();
    assert_eq!(route.left.cash - first.left.cash, 3);
    assert_eq!(first.left.cash - second.left.cash, 1);
    assert_eq!(second.left.cash - retry.left.cash, 3);
    assert_eq!(retry.left.cash - retry.cross().left.cash, 3);
    let gain = |t: &Seen| first.increases.on(t);
    assert_eq!((gain(&v.rig[0]), gain(&v.rig[1])), (2, 0));
}

#[test]
fn a_bypassed_layer_does_not_pay_for_a_later_boost() {
    let mut p = table(
        json!(["lotus_field", "lotus_field"]),
        json!(["gordian_blade"]),
        &["inside_job"],
    );
    p.game.runner.credits = 3;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let launch = attack(&seat, "inside_job");
    let bypass = launch.cross();
    assert!(!bypass.stopped && !bypass.increases.any());
    assert_eq!(bypass.left.cash, 1);
    assert!(bypass.cross().stopped);
}
