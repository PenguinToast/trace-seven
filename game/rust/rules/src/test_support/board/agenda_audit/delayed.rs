//! Temporary rez instructions belong to the activation that earned them.
//! They remain separate even when the same agenda paid for both.
use super::*;
use crate::{Occurrence, TriggerPlan};

const SENSOR: &str = "sensor_net_activation";
const LAB: &str = "lightning_laboratory";

fn charged(print: &str) -> (Board, Uid) {
    let mut b = board();
    let source = score(&mut b, print, 0);
    score(&mut b, "genetic_resequencing", 0);
    choose(&mut b, source);
    assert_eq!(piece(&b, source).agenda, 2);
    (b, source)
}

fn lease(b: &mut Board, site: &str, targets: &[Uid]) {
    act(b, Runner);
    b.hold(Runner, "approach-ice");
    b.run(site);
    passes(b);
    boolean(b, true);
    for &uid in targets {
        choose(b, uid);
    }
    assert!(targets.iter().all(|&uid| piece(b, uid).rezzed));
    // As in the source fixture, isolate the run-start effects from all
    // encounter instructions. End this run before starting another.
    if b.game.run.is_some() {
        crate::run::finish(&mut b.game).unwrap();
        b.game.settle().unwrap();
        passes(b);
    }
    assert!(b.game.run.is_none());
}

fn resolve_end(b: &mut Board, order: &[Action]) -> Vec<Uid> {
    let source = b.game.delayed_derezzes().next().unwrap().source;
    b.game.begin_recording();
    b.game.apply_order(order, TriggerPlan::Order).unwrap();
    let mut seen = Vec::new();
    let mut origins = std::collections::BTreeSet::new();
    for _ in 0..8 {
        seen.extend(
            b.game
                .activity()
                .events
                .iter()
                .filter_map(|e| match e.fact {
                    Occurrence::Derezzed { card, .. } => {
                        assert_eq!(e.origin.cause.source().unwrap().uid, source.uid);
                        origins.insert(e.origin.invocation);
                        Some(card.uid)
                    }
                    _ => None,
                }),
        );
        if b.game.delayed_derezzes().next().is_none() {
            assert_eq!(
                origins.len(),
                order.len(),
                "each activation has its own expiry"
            );
            return seen;
        }
        // Mandatory server choices are still submitted if the server has
        // exactly two ice. They cannot change the queued instruction.
        let Action::Select(ice) = b.game.actions()[0] else {
            panic!("unexpected delay prompt")
        };
        exact(b, Action::Select(ice));
    }
    panic!("delays did not finish")
}

#[test]
fn both_end_effects_keep_the_chosen_order_even_after_forfeiture_and_restore() {
    for print in [LAB, SENSOR] {
        for forfeit in [false, true] {
            let (mut b, source) = charged(print);
            let one = install(&mut b, "heimdall_1_0", "rd");
            let two = install(
                &mut b,
                if print == SENSOR {
                    "ash_2x3zb9cy"
                } else {
                    "viktor_1_0"
                },
                "hq",
            );
            let cost = install(&mut b, "oberth_protocol", "new");
            let targets = if forfeit { [two, one] } else { [one, two] };
            for uid in targets {
                if print == SENSOR {
                    choose(&mut b, source);
                    choose(&mut b, uid);
                } else {
                    lease(&mut b, if uid == one { "rd" } else { "hq" }, &[uid]);
                }
                assert!(piece(&b, uid).rezzed);
            }
            assert_eq!(piece(&b, source).agenda, 0);
            if forfeit {
                act(&mut b, Corp);
                b.choose(|a| a["kind"] == "rez" && a["id"] == "oberth_protocol");
                choose(&mut b, source);
                assert!(piece(&b, cost).rezzed);
                assert!(!has(&b.game.corp.scored, source));
            }
            act(&mut b, Runner);
            end(&mut b);
            let offers = b.offers();
            assert_eq!(offers.len(), 2);
            assert!(offers.iter().all(|a| a["trigger"] == "turnEnd"));
            assert_ne!(offers[0]["triggerMessage"], offers[1]["triggerMessage"]);
            let mut order = b.game.actions();
            order.reverse();
            let mut restored = b.reopen();
            for state in [&mut b, &mut restored] {
                assert_eq!(resolve_end(state, &order), [targets[1], targets[0]]);
                assert!(targets.iter().all(|&uid| !piece(state, uid).rezzed));
            }
        }
    }
}

#[test]
fn a_fired_lease_owns_each_pick_and_returns_to_its_order_once() {
    // Installing a second piece of ice offers to trash the first.
    use super::super::roots::install;
    let (mut b, source) = charged(LAB);
    let rd = ["ice_wall", "enigma"].map(|print| install(&mut b, print, "rd"));
    let hq = ["palisade", "tollbooth"].map(|print| install(&mut b, print, "hq"));
    let cost = install(&mut b, "oberth_protocol", "new");
    lease(&mut b, "rd", &rd);
    lease(&mut b, "hq", &hq);
    let untouched = live(&mut b, "viktor_1_0", "hq");
    act(&mut b, Corp);
    b.choose(|a| a["kind"] == "rez" && a["id"] == "oberth_protocol");
    choose(&mut b, source);
    assert!(piece(&b, cost).rezzed && !has(&b.game.corp.scored, source));
    act(&mut b, Runner);
    b.game.manual_windows[Corp as usize] = true;
    end(&mut b);
    let serial = b.game.serial;
    let mut order = b.game.actions();
    assert_eq!(order.len(), 2);
    order.sort_by_key(|action| match b.game.ordered_derez(action) {
        Some(crate::corp::temporary::DerezTarget::Ice { site, .. }) => site != "hq",
        _ => panic!("expected two server leases"),
    });
    b.game.apply_order(&order, TriggerPlan::Order).unwrap();
    assert_eq!(b.game.derez_site().as_deref(), Some("hq"));
    assert!(b.game.deferred_derezzes.is_empty());
    assert_eq!(b.game.waiting_derezzes().count(), 1);
    assert_eq!(b.game.picks_remaining(), Some(2));
    assert!(b.game.check_picks(&[hq[0]]).is_err());
    assert!(b.game.check_picks(&[hq[0], rd[0]]).is_err());
    let mut grouped = b.reopen();
    grouped.game.apply_picks(hq.to_vec()).unwrap();

    exact(&mut b, Action::Select(hq[0]));
    let mut b = b.reopen();
    assert!(hq.iter().all(|&uid| piece(&b, uid).rezzed));
    assert_eq!(b.game.selected, [hq[0]]);
    assert_eq!(b.game.picks_remaining(), Some(1));
    assert_eq!(b.game.actions().len(), 2);
    assert!(offered(&b, hq[1]) && offered(&b, untouched));
    let menu = b.game.actions();
    let actor = crate::view::view(&b.game, Corp, &menu);
    let peer = crate::view::view(&b.game, Runner, &menu);
    assert_eq!(actor["promptMessage"]["args"]["0"]["key"], "HQ");
    assert!(peer["actions"].as_array().unwrap().is_empty());
    for seat in [&actor, &peer] {
        assert!(
            seat["choices"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|reminder| reminder["id"] != LAB),
            "the forfeited agenda no longer supplies a scored-card reminder"
        );
    }
    let saved = serde_json::to_value(&b.game).unwrap();
    assert!(saved["prompt"].get("derez").is_none());
    assert_eq!(saved["deferred_derezzes"].as_array().unwrap().len(), 1);
    let active = &saved["deferred_derezzes"][0];
    assert_eq!(active["source"]["uid"], source);
    assert_eq!(active["target"]["Ice"]["site"], "hq");
    for stale in [
        Action::Answer(false),
        Action::Select(hq[0]),
        Action::Select(rd[0]),
    ] {
        assert!(b.game.apply(stale).is_err());
        assert_eq!(serde_json::to_value(&b.game).unwrap(), saved);
    }
    let mut wrong = saved.clone();
    wrong["deferred_derezzes"][0]["target"]["Ice"]["count"] = 1.into();
    assert!(serde_json::from_value::<crate::Game>(wrong).is_err());
    let mut wrong = b.game.clone();
    wrong.selected = vec![rd[0]];
    assert!(wrong.validate_answers().is_err());

    exact(&mut b, Action::Select(hq[1]));
    for state in [&b, &grouped] {
        assert_eq!(state.game.derez_site().as_deref(), Some("rd"));
        assert_eq!(state.game.serial, serial);
        assert!(state.game.selected.is_empty());
        assert!(state.game.waiting_derezzes().next().is_none());
        assert!(hq.iter().all(|&uid| !piece(state, uid).rezzed));
        assert!(piece(state, untouched).rezzed);
        assert!(rd.iter().all(|&uid| piece(state, uid).rezzed));
        assert_eq!(state.game.actions().len(), 2);
        assert!(rd.iter().all(|&uid| offered(state, uid)));
    }
    exact(&mut b, Action::Select(rd[1]));
    let mut restored = b.reopen();
    assert_eq!(restored.game.actions(), [Action::Select(rd[0])]);
    exact(&mut restored, Action::Select(rd[0]));
    grouped.game.apply_picks(vec![rd[1], rd[0]]).unwrap();
    for state in [&restored, &grouped] {
        assert_eq!((state.game.serial, state.game.active), (serial + 1, Corp));
        assert!(state.game.delayed_derezzes().next().is_none());
        assert!(state.game.selected.is_empty());
        assert!(rd.iter().chain(&hq).all(|&uid| !piece(state, uid).rezzed));
        assert!(piece(state, untouched).rezzed);
    }
}

#[test]
fn repeated_leases_on_one_server_use_distinct_semantic_instructions() {
    let (mut b, source) = charged(LAB);
    let ice = [(); 4].map(|_| super::super::roots::install(&mut b, "ice_wall", "rd"));
    lease(&mut b, "rd", &ice[..2]);
    lease(&mut b, "rd", &ice[2..]);
    assert!(ice.iter().all(|&uid| piece(&b, uid).rezzed));
    b.game.manual_windows[Corp as usize] = true;
    end(&mut b);
    let mut order = b.game.actions();
    assert_eq!(order.len(), 2);
    let active = |b: &Board| {
        crate::view::view(&b.game, Corp, &b.game.actions())["corp"]["scored"][0]["scoreEffect"]
            == true
    };
    assert!(active(&b));
    assert_ne!(
        b.game.order_binding(&order[0]).unwrap().0,
        b.game.order_binding(&order[1]).unwrap().0
    );
    order.reverse();
    let mut twice = order.clone();
    twice[1] = twice[0].clone();
    assert!(b.game.apply_order(&twice, TriggerPlan::Order).is_err());
    assert_eq!(resolve_end(&mut b, &order).len(), 4);
    assert!(ice.iter().all(|&uid| !piece(&b, uid).rezzed));
    assert!(!piece(&b, source).score_active(Corp));
    assert!(!active(&b));
    assert!(b.game.delayed_derezzes().next().is_none());
}

#[test]
fn a_reinstalled_copy_is_no_longer_the_original_temporary_rez_target() {
    let mut b = board();
    let source = score(&mut b, SENSOR, 0);
    let uid = install(&mut b, "heimdall_1_0", "hq");
    choose(&mut b, source);
    choose(&mut b, uid);
    assert!(piece(&b, uid).rezzed);
    let old = piece(&b, uid).handle;
    b.game.return_to_hand(uid).unwrap();
    b.game.install_corp(uid, "hq".into(), 0).unwrap();
    b.game.settle().unwrap();
    b.game.rez(uid, 0).unwrap();
    b.game.settle().unwrap();
    assert_ne!(old, piece(&b, uid).handle);
    end(&mut b);
    assert!(piece(&b, uid).rezzed);
    assert!(b.game.delayed_derezzes().next().is_none());
}

#[test]
fn swapped_ice_preserves_the_distinction_between_server_and_copy_expiry() {
    for print in [SENSOR, LAB] {
        let mut b = board();
        let source = score(&mut b, print, 0);
        let target = install(&mut b, "heimdall_1_0", "rd");
        let other = live(&mut b, "ice_wall", "hq");
        if print == SENSOR {
            choose(&mut b, source);
            choose(&mut b, target);
        } else {
            lease(&mut b, "rd", &[target]);
        }
        assert!(piece(&b, target).rezzed);
        crate::runner::exchange(&mut b.game, crate::Side::Corp, target, other).unwrap();
        assert_eq!(b.game.server("hq").unwrap().ice[0].uid, target);
        end(&mut b);
        if print == LAB && offered(&b, other) {
            choose(&mut b, other);
        }
        assert_eq!(piece(&b, target).rezzed, print == LAB);
        assert_eq!(piece(&b, other).rezzed, print == SENSOR);
    }
}

#[test]
fn a_single_restored_delayed_rez_needs_no_order_picker_in_a_pinned_match() {
    for print in [SENSOR, LAB] {
        let mut b = board();
        b.game.pool_version = 6;
        let source = score(&mut b, print, 0);
        let target = install(&mut b, "heimdall_1_0", "rd");
        if print == SENSOR {
            choose(&mut b, source);
            choose(&mut b, target);
        } else {
            lease(&mut b, "rd", &[target]);
        }
        assert!(piece(&b, target).rezzed);
        act(&mut b, Runner);
        b.game.runner.clicks = 1;
        b.kind("credit");
        passes(&mut b);
        let mut restored = b.reopen();
        restored.kind("end-turn");
        passes(&mut restored);
        assert!(restored.game.trigger_order().is_empty());
        if print == LAB && offered(&restored, target) {
            choose(&mut restored, target);
        }
        assert!(!piece(&restored, target).rezzed);
    }
}
