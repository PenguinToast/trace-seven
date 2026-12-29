//! Counterfactual branches share the same actor's observation. Several
//! choices must be compared without mutating their common starting point.
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::json;
use trace7_rules::id;

fn attack<'a>(seat: &'a Seat<'a>, site: &str, via: Option<&str>) -> Route<'a> {
    Route::launch(seat, seat.server(site), via.map(|s| id(s).unwrap())).unwrap()
}
fn pick<'a>(route: &Route<'a>, kind: End) -> Arrival<'a> {
    route
        .arrivals()
        .into_iter()
        .find(|b| b.kind == kind)
        .unwrap()
}
fn card(name: &str) -> Seen {
    Seen {
        id: Some(id(name).unwrap()),
        uid: name.to_string(),
        ..Default::default()
    }
}

#[test]
fn reprice_each_server_without_refilling_the_same_held_credits() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "deck":["hedge_fund"],"hand":["project_atlas"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":0,
                  "hand":["diesel","sure_gamble"]},
        "rig":["corroder",{"id":"cezve","counters":{"credit":2}}],
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":2}}]},
                   {"id":"remote1","root":["pad_campaign"]}]
    }));
    p.until_action();
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let remote = attack(&s, "remote1", None);
    assert_eq!(remote.left.temporary, 0);
    let next = pick(&remote, End::Jack)
        .close()
        .unwrap()
        .follow_up(s.server("hq"))
        .unwrap();
    assert_eq!(next.left.temporary, 2);
    let paid = next.step(None).into_iter().find(|r| !r.stopped).unwrap();
    assert_eq!((paid.left.cash, paid.left.temporary), (0, 0));
    let again = pick(&paid, End::Access).close().unwrap().retry().unwrap();
    assert_eq!(again.left.temporary, 0);
    assert!(again.step(None).iter().all(|r| r.stopped));
    p.apply(trace7_rules::Action::Run("remote1".into()));
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let after = s.after_jack(s.server("hq")).unwrap();
    assert_eq!((after.funds.cash, after.funds.temporary), (0, 0));
}

// runBoundary:18
#[test]
fn only_a_voluntary_jack_earns_credits_or_takes_imager_damage() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"],"scored":["ancestral_imager"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["diesel"]},
        "rig":["au_revoir"]
    }));
    p.until_action();
    let mut v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let mut r = attack(&s, "hq", None);
    assert!(pick(&r, End::Jack).close().is_none());
    r.stopped = true;
    let [stopped]: [_; 1] = r.arrivals().try_into().ok().unwrap();
    assert_eq!(stopped.kind, End::Stop);
    let stopped = stopped.close().unwrap();
    assert_eq!(stopped.left.cash, v.runner.credits);
    assert_eq!(stopped.carry.visits, [("hq", End::Stop)]);
    assert_eq!(stopped.carry.successes().count(), 0);
    assert_eq!(stopped.left.clicks, v.runner.clicks - 1);
    v.hand.push(card("sure_gamble"));
    let s = Seat::new(&v, &p.memory, p.context());
    let paid = pick(&attack(&s, "hq", None), End::Jack).close().unwrap();
    assert_eq!(paid.left.cash, v.runner.credits + 1);
    assert_eq!(paid.left.hand, 0);
}

// runBoundary:36
#[test]
fn first_hq_success_retires_the_remote_lock_and_retains_only_permanent_income() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"]},
        "runner":{"identity":"gabriel_santiago_consummate_professional","credits":30,"deck":["diesel"]},
        "rig":["desperado","datasucker"],
        "servers":[{"id":"remote1","root":["project_atlas",{"id":"off_the_grid","rezzed":true}]}]
    }));
    p.until_action();
    p.game.bad_pub = 3;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let route = attack(&s, "hq", None);
    let first = pick(&route, End::Access);
    assert_eq!(first.route.left.temporary, 3);
    let first = first.close().unwrap();
    assert_eq!(first.left.cash, v.runner.credits + 3);
    assert_eq!(first.left.temporary, 0);
    assert!(first.carry.successes().eq(["hq"]));
    let virus = |r: &Route<'_>| {
        r.tools
            .iter()
            .find(|t| t.face.id == Some(id("datasucker").unwrap()))
            .unwrap()
            .virus
    };
    assert_eq!(virus(&first), 1);
    let remote = s.server("remote1");
    let visible = |r: &Route<'_>| {
        remote
            .root
            .iter()
            .filter(|p| !r.disappeared.contains(&p.uid.as_str()))
            .count()
    };
    assert_eq!(visible(&first), 1);
    let again = first.retry().unwrap();
    assert_eq!(again.left.temporary, 3);
    let second = pick(&again, End::Access).close().unwrap();
    assert_eq!(second.left.cash, v.runner.credits + 4);
    assert_eq!(virus(&second), 2);
    assert_eq!(visible(&route), 2);
    assert_eq!(virus(&route), 0);
}

#[test]
fn a_neutral_hq_breach_preserves_first_success_and_earns_no_counters_or_cash() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"]},
        "runner":{"identity":"gabriel_santiago_consummate_professional","credits":5,"deck":["diesel"]},
        "rig":["desperado","datasucker","sneakdoor_beta"],
        "servers":[{"id":"hq","root":[{"id":"crisium_grid","rezzed":true}]}]
    }));
    p.until_action();
    let mut v = p.observe();
    for (rezzed, suppressed) in [(true, false), (true, true), (false, false)] {
        let grid = &mut v.servers.iter_mut().find(|s| s.id == "hq").unwrap().root[0];
        grid.rezzed = rezzed;
        grid.suppressed = suppressed;
        let s = Seat::new(&v, &p.memory, p.context());
        let success = !rezzed || suppressed;
        for (entry, via) in [("hq", None), ("archives", Some("sneakdoor_beta"))] {
            let outcome = pick(&attack(&s, entry, via), End::Access).close().unwrap();
            assert_eq!(outcome.carry.successes().next(), success.then_some("hq"));
            assert_eq!(
                outcome.left.cash,
                v.runner.credits + if success { 3 } else { 0 }
            );
            let virus = outcome
                .tools
                .iter()
                .find(|t| t.face.id == id("datasucker").ok())
                .unwrap();
            assert_eq!(virus.virus, i64::from(success));
        }
    }
}

#[test]
fn blocked_success_cannot_fund_a_steal_or_draw_cover_even_after_the_grid_leaves() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    let mut v = p.observe();
    v.rig.extend([card("desperado"), card("john_masanori")]);
    let mut grid = card("crisium_grid");
    grid.rezzed = true;
    v.servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .root
        .push(grid);
    v.run = Some(trace7_rules::observation::Run {
        server: "hq".into(),
        credits: 1,
        instruction: Some(trace7_rules::cards::Run {
            gain_after: 6,
            gain_after_success: 3,
            ..trace7_rules::cards::Run::ANY
        }),
        ..Default::default()
    });
    for (removed, prevented) in [(false, false), (true, true), (true, false)] {
        if removed {
            v.servers
                .iter_mut()
                .find(|s| s.id == "hq")
                .unwrap()
                .root
                .clear();
        }
        v.run.as_mut().unwrap().prevent_success = prevented;
        let s = Seat::new(&v, &p.memory, p.context());
        let success = i64::from(removed && !prevented);
        let budget = s.success_budget(2).unwrap();
        assert_eq!(budget.funds.cards, 2 + success);
        assert_eq!(budget.funds.cash, s.credits + success);
        assert_eq!(budget.funds.temporary, 1);
        assert_eq!(budget.bank, s.credits + 6 + 4 * success);
    }
}

// runBoundary:59
#[test]
fn an_affordable_optional_stop_never_guarantees_a_specific_result() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    let mut v = p.observe();
    let mut defense = card("anoetic_void");
    defense.rezzed = true;
    v.servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .root
        .push(defense);
    for (cards, cash, eligible) in [(1, 2, false), (2, 2, true), (2, 1, false)] {
        v.corp.hand_size = cards;
        v.corp.credits = cash;
        let s = Seat::new(&v, &p.memory, p.context());
        let options = attack(&s, "hq", None).arrivals();
        if eligible {
            assert_eq!(
                options.iter().map(|b| b.kind).collect::<Vec<_>>(),
                [End::Jack]
            );
        } else {
            assert!(options.iter().any(|b| b.kind == End::Access));
        }
    }
}

// runBoundary:103
#[test]
fn jacking_preserves_the_mark_which_is_consumed_by_the_first_success() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    let mut v = p.observe();
    let mut mark = card("security_testing");
    mark.marked_server = Some("hq".into());
    v.rig.push(mark);
    let s = Seat::new(&v, &p.memory, p.context());
    let retry = pick(&attack(&s, "hq", None), End::Jack)
        .close()
        .unwrap()
        .retry()
        .unwrap();
    assert!(!retry.arrivals().iter().any(|b| b.kind == End::Access));
    let next = pick(&retry, End::Reward).close().unwrap().retry().unwrap();
    assert_eq!(next.left.cash, v.runner.credits + 2);
    assert!(next.arrivals().iter().any(|b| b.kind == End::Access));
}

#[test]
fn a_current_cannot_pay_early_or_again_on_the_next_central() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    for (balance, previous) in [(1, false), (2, true)] {
        let mut v = p.observe();
        let mut current = card("reboot_on_the_trail");
        current.counters.credit = balance;
        v.runner.other.push(current);
        if previous {
            v.central_runs.push("rd".into());
        }
        let seat = Seat::new(&v, &p.memory, p.context());
        let r = attack(&seat, "hq", None);
        let access = pick(&r, End::Access);
        assert_eq!(access.route.left.cash, r.left.cash);
        assert_eq!(access.route.carry.flipped, None);
    }
}

// runBoundary:120
#[test]
fn a_charged_current_pays_before_access_and_only_later_breakers_can_spend_the_new_bank() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    let mut v = p.observe();
    let mut current = card("reboot_on_the_trail");
    current.counters.credit = 2;
    v.runner.other.push(current);
    v.rig.push(card("corroder"));
    v.hand.push(card("reboot_futureproofing"));
    let s = Seat::new(&v, &p.memory, p.context());
    let r = attack(&s, "hq", Some("reboot_futureproofing"));
    let access = pick(&r, End::Access);
    let cash = access.route.left.cash;
    assert_eq!(cash, r.left.cash + 3);
    assert_eq!(access.route.carry.breaker_bank.total(), 0);
    let settled = access.close().unwrap();
    assert_eq!(
        settled.carry.flipped,
        Some(("reboot_on_the_trail", id("reboot_moment_of_truth").unwrap()))
    );
    let mut next = settled.follow_up(s.server("archives")).unwrap();
    assert_eq!(next.carry.breaker_bank.total(), 7);
    assert_eq!(next.left.cash, cash);
    assert_eq!(next.left.temporary, 0);
    // Even with no pool credits this pays a break, never an arbitrary fee.
    next.left.cash = 0;
    assert!(!next.pay(1));
    let wall = horizon::possible_layer(&card("ice_wall"), id("ice_wall").unwrap(), "archives");
    assert!(next.break_layer(&wall));
    assert_eq!(next.carry.breaker_bank.total(), 6);
    assert_eq!(next.left.cash, 0);
}

// runBoundary:136
#[test]
fn a_known_access_cost_can_remove_the_advantage_of_finishing() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    let mut v = p.observe();
    v.rig.push(card("au_revoir"));
    v.hand.extend([card("dirty_laundry"), card("sure_gamble")]);
    let s = Seat::new(&v, &p.memory, p.context());
    let r = attack(&s, "rd", Some("dirty_laundry"));
    let jack = pick(&r, End::Jack);
    let access = pick(&r, End::Access);
    let b = access.route.left;
    assert!(access.beats_jack(
        &jack,
        Resources {
            cash: b.cash - 3,
            ..b
        }
    ));
    assert!(!access.beats_jack(
        &jack,
        Resources {
            cash: b.cash - 4,
            ..b
        }
    ));
    assert!(!access.beats_jack(
        &jack,
        Resources {
            hand: b.hand - 1,
            ..b
        }
    ));
    assert!(!access.beats_jack(
        &jack,
        Resources {
            clicks: b.clicks - 1,
            ..b
        }
    ));
}

// runBoundary:70
#[test]
fn choose_clicks_then_keep_the_breach_after_restoring_each_real_prompt() {
    use trace7_rules::{Action, Phase, Side::Runner};
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":5,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":["hedge_fund"],"hand":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":["diesel"],"hand":["account_siphon"]},
        "servers":[{"id":"hq","root":[{"id":"manegarm_skunkworks","rezzed":true}]}]
    }));
    p.until_action();
    p.game.runner.clicks = 5;
    p.opponent = List::from([(id("hedge_fund").unwrap(), 8)]);
    let toll = p.game.handle(&p.game.server("hq").unwrap().root[0]);
    let event = p.game.handle(&p.game.runner.hand[0]);
    p.choose(|o| o.kind == "play" && o.id == Some(id("account_siphon").unwrap()));
    let mut planned = false;
    let mut answers = 0;
    for _ in 0..48 {
        if p.game.phase == Phase::Action {
            break;
        }
        let mut v = p.observe();
        let menu = p.game.actions();
        if p.game.side == Runner && v.phase == "movement" && !planned {
            let s = Seat::new(&v, &p.memory, p.context());
            let plans = attack(&s, "hq", None).arrivals();
            let money = plans
                .iter()
                .find(|end| {
                    end.kind == End::Reward
                        && matches!(end.choices.first(), Some((_, Payment::Credits(5))))
                })
                .unwrap();
            assert_eq!(money.clone().close().unwrap().left.cash, s.credits - 5 + 10);
            let click = plans
                .iter()
                .find(|end| {
                    end.kind == End::Access
                        && matches!(end.choices.first(), Some((_, Payment::Clicks(2))))
                })
                .unwrap();
            assert_eq!(
                click.choices,
                [
                    (toll.clone(), Payment::Clicks(2)),
                    (event.clone(), Payment::Breach)
                ]
            );
            p.memory.intent.plan_exit(&v, click.choices.clone());
            planned = true;
            p.pass();
        } else if p.game.side == Runner
            && let Some(i) = p.memory.intent.follow(&v, p.level)
        {
            let handle = v
                .run
                .as_mut()
                .unwrap()
                .source_handle
                .replace("other-copy".into());
            assert_eq!(p.memory.intent.follow(&v, p.level), None);
            v.run.as_mut().unwrap().source_handle = handle;
            p.memory = serde_json::from_slice(&serde_json::to_vec(&p.memory).unwrap()).unwrap();
            assert_eq!(p.memory.intent.follow(&v, p.level), Some(i));
            assert_eq!(p.step().kind, v.offers[i].kind);
            answers += 1;
        } else if menu.contains(&Action::Continue) {
            p.pass();
        } else if p.game.side == Runner {
            p.step();
        } else {
            p.apply(menu[0].clone());
        }
    }
    assert!(planned);
    assert_eq!(answers, 2);
    assert!(serde_json::to_value(&p.memory.intent).unwrap()["boundary"].is_null());
    assert_eq!(p.game.phase, Phase::Action);
    assert_eq!(p.game.runner.tags, 0);
    assert_eq!(p.game.runner.clicks, 2);
}

#[test]
fn a_run_end_hit_spends_a_card_before_the_retry_on_every_exit() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"credits":5,"identity":"the_syndicate_profit_over_principle","deck":["hedge_fund"]},
        "runner":{"credits":5,"identity":"the_catalyst_convention_breaker","hand":["stimhack","sure_gamble"],"deck":["diesel"]}
    }));
    p.until_action();
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let mut run = attack(&s, "hq", Some("stimhack"));
    assert_eq!(run.left.hand, 1);
    assert_eq!(run.left.temporary, 9);
    for kind in [End::Access, End::Jack, End::Stop] {
        run.stopped = kind == End::Stop;
        let end = pick(&run, kind);
        let again = end.close().unwrap().retry().unwrap();
        assert_eq!(again.left.hand, 0);
        assert_eq!(again.left.temporary, 0);
    }
    run.left.hand = 0;
    assert!(pick(&run, End::Stop).close().is_none());

    p.game.corp.identity.id = id("reboot_echo_memvaults_reality_reimagined").unwrap();
    p.game.corp.identity.face = 1;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let mut run = attack(&s, "hq", Some("stimhack"));
    run.left.hand = 0;
    assert_eq!(pick(&run, End::Jack).close().unwrap().left.hand, 0);
}

#[test]
fn an_ice_host_funds_only_runs_on_its_server() {
    let p = Pilot::rig(trace7_rules::Side::Runner);
    let mut v = p.observe();
    let mut wall = card("ice_wall");
    wall.hosted.push(card("stowaway"));
    v.servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .ice
        .push(wall);
    let s = Seat::new(&v, &p.memory, p.context());
    assert_eq!(
        s.successful_run_income("hq"),
        s.successful_run_income("rd") + 2
    );
}
