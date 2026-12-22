use super::*;
use crate::{runner, view::action};

fn full(g: &Game, source: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { uid, .. }) if *uid == source))
}

fn encounter(g: &mut Game, server: &str) {
    g.apply(Action::Run(server.into())).unwrap();
    pass(g, Window::EncounterIce);
}

#[test]
fn interface_restrictions_gate_the_plan_but_allow_a_manual_boost() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    let outer = install(&mut g, "hadrians_wall");
    let alpha = install(&mut g, "alpha");
    let omega = install(&mut g, "omega");
    encounter(&mut g, "hq");
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    let pump = Encounter(Choice::Pump {
        uid: omega,
        cost: 1,
        amount: 1,
    });
    assert!(g.actions().contains(&pump));
    assert!(action(&g, &pump)["breakQuote"].is_null());
    assert!(full(&g, omega).is_none());
    assert!(g.apply_break(pump, &g.uid(outer), vec![0]).is_err());
    g.apply(full(&g, alpha).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    let g = restore(&g);
    assert_eq!(active(&g).unwrap().ice, Some(inner));
    assert!(full(&g, alpha).is_none());
    assert!(full(&g, omega).is_some());
}

#[test]
fn central_and_marked_interfaces_follow_the_protected_site() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let central = install(&mut g, "breach");
    let marked = install(&mut g, "tunnel_vision");
    g.runner_state.mark = Some("hq".into());
    let mut remote = g.clone();
    encounter(&mut g, "hq");
    assert!(full(&g, central).is_some());
    assert!(full(&g, marked).is_some());
    let card = remote.take(ice).unwrap();
    remote.servers.push(crate::Server {
        id: "remote1".into(),
        root: vec![],
        ice: vec![card],
    });
    encounter(&mut remote, "remote1");
    assert!(full(&remote, central).is_none());
    assert!(full(&remote, marked).is_none());
}

#[test]
fn full_break_awards_are_per_encounter_or_per_turn_across_restore() {
    for (program, prices) in [("nfr", [1, 1]), ("makler", [1, 2])] {
        let mut g = table();
        install(&mut g, "ice_wall");
        install(&mut g, "ice_wall");
        let uid = install(&mut g, program);
        encounter(&mut g, "hq");
        for (i, net) in prices.into_iter().enumerate() {
            if i > 0 {
                pass(&mut g, Window::Movement);
                pass(&mut g, Window::EncounterIce);
            }
            let before = g.runner.credits;
            g.apply(full(&g, uid).unwrap()).unwrap();
            g = restore(&g);
            g.settle().unwrap();
            assert_eq!(before - g.runner.credits, net);
            if program == "nfr" {
                assert_eq!(strength(&g, uid), Some(2 + i as i16));
            }
        }
    }
}

#[test]
fn link_waives_memory_in_the_grip_and_in_the_rig_until_link_is_lost() {
    let mut g = table();
    let first = install(&mut g, "dyson_mem_chip");
    install(&mut g, "dyson_mem_chip");
    install(&mut g, "creeper");
    g.runner.hand[0].id = id("gs_shrike_m2").unwrap();
    assert_eq!(runner::link(&g), 2);
    assert_eq!(runner::memory(&g), 0);
    assert_eq!(runner::memory_cost(&g, &g.runner.hand[0]), 0);
    g.trash(first).unwrap();
    assert_eq!(runner::memory(&g), 1);
    assert_eq!(runner::memory_cost(&g, &g.runner.hand[0]), 1);
}

#[test]
fn live_costs_and_printed_strength_follow_public_facts() {
    let mut g = table();
    let shibboleth = install(&mut g, "shibboleth");
    let maven = install(&mut g, "maven");
    let nanotk = install(&mut g, "nanotk");
    install(&mut g, "hadrians_wall");
    assert_eq!(strength(&g, maven), Some(3));
    assert_eq!(strength(&g, shibboleth), Some(3));
    assert_eq!(strength(&g, nanotk), Some(1));
    g.corp.points = 4;
    encounter(&mut g, "hq");
    assert_eq!(strength(&g, shibboleth), Some(1));
    assert_eq!(strength(&g, nanotk), Some(2));

    let mut g = table();
    install(&mut g, "ice_wall");
    let uid = install(&mut g, "tremolo");
    install(&mut g, "marrow");
    install(&mut g, "ghosttongue");
    encounter(&mut g, "hq");
    let row = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break {uid:p,..}) if *p==uid))
        .unwrap();
    assert_eq!(action(&g, &row)["breakQuote"]["price"], 1);
    let before = g.runner.credits;
    g.apply(row).unwrap();
    assert_eq!(g.runner.credits, before - 1);
}

#[test]
fn encounter_bonus_is_snapshotted_and_end_rewards_resolve_once() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let berserker = install(&mut g, "berserker");
    let tycoon = install(&mut g, "tycoon");
    let before = g.corp.credits;
    encounter(&mut g, "hq");
    assert_eq!(strength(&g, berserker), Some(4));
    let late = install(&mut g, "berserker");
    assert_eq!(strength(&g, late), Some(2));
    g.apply(full(&g, tycoon).unwrap()).unwrap();
    assert_eq!(g.corp.credits, before);
    g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.corp.credits, before + 2);
    assert_eq!(strength(&g, berserker), Some(2));
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(g.corp.credits, before + 2);
}

#[test]
fn partial_break_triggers_on_end_the_run_for_only_the_used_copy() {
    let mut g = table();
    let ice = install(&mut g, "rototurret");
    let used = install(&mut g, "faerie");
    let idle = install(&mut g, "faerie");
    encounter(&mut g, "hq");
    let first = Encounter(Choice::Break {
        uid: used,
        cost: 0,
        count: 1,
    });
    g.apply_break(first, &g.uid(ice), vec![0]).unwrap();
    g = restore(&g);
    assert!(g.rig.iter().any(|p| p.uid == used));
    while g.run.is_some() {
        g.apply(Continue).unwrap();
    }
    assert!(g.runner.discard.iter().any(|p| p.uid == used));
    assert!(g.rig.iter().any(|p| p.uid == idle));
}

#[test]
fn paid_power_persists_and_changes_break_eligibility() {
    let mut g = table();
    install(&mut g, "enigma");
    let uid = install(&mut g, "study_guide");
    encounter(&mut g, "hq");
    let charge = Action::Ability { uid, index: 0 };
    let row = action(&g, &charge);
    assert_eq!(row["terms"]["boardPrice"]["credits"], 2);
    assert_eq!(row["creditCost"], 2);
    assert!(full(&g, uid).is_none());
    let before = g.runner.credits;
    g.apply(charge.clone()).unwrap();
    g = restore(&g);
    assert!(full(&g, uid).is_none());
    g.apply(charge).unwrap();
    assert_eq!(g.runner.credits, before - 4);
    g.apply(full(&g, uid).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(strength(&g, uid), Some(2));
}

#[test]
fn double_click_interfaces_allow_two_rows_but_charge_the_full_pair() {
    let mut g = table();
    let ice = install(&mut g, "eli_2_0");
    encounter(&mut g, "hq");
    let use_ice = Encounter(Choice::ClickBreak(2));
    g.runner.clicks = 3;
    assert_eq!(action(&g, &use_ice)["breakCount"], 2);
    assert!(
        g.apply_break(use_ice.clone(), &g.uid(ice), vec![0, 1, 2])
            .is_err()
    );
    let mut one = restore(&g);
    one.apply_break(use_ice.clone(), &g.uid(ice), vec![0])
        .unwrap();
    assert_eq!(one.runner.clicks, 1);
    assert!(!one.actions().contains(&use_ice));
    g.apply_break(use_ice, &g.uid(ice), vec![0, 2]).unwrap();
    assert_eq!(g.runner.clicks, 1);
    assert_eq!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .map(|s| s.broken)
            .collect::<Vec<_>>(),
        [true, false, true]
    );
}

#[test]
fn return_costs_survive_a_program_removing_itself_on_uninstall() {
    let mut g = table();
    let leave = install(&mut g, "nanuq");
    let price = g.piece(leave).unwrap().id.card().cost.unwrap();
    let mut returned = g.clone();
    assert_eq!(returned.return_to_hand(leave).unwrap(), price);
    assert!(returned.runner.removed.iter().any(|p| p.uid == leave));
    assert!(!returned.runner.hand.iter().any(|p| p.uid == leave));
    for event in [Event::Stolen, Event::Scored] {
        let mut copy = restore(&g);
        runner::notify(&mut copy, event).unwrap();
        copy.settle().unwrap();
        assert!(copy.runner.removed.iter().any(|p| p.uid == leave));
    }
    g.trash(leave).unwrap();
    assert_eq!(g.runner.removed.len(), 1);
    g.runner.hand[0].id = id("nanuq").unwrap();
    g.trash(g.runner.hand[0].uid).unwrap();
    assert_eq!(g.runner.removed.len(), 1);
    assert_eq!(g.runner.discard.last().unwrap().id.name(), "nanuq");
}

#[test]
fn rez_tax_stacks_only_for_the_printed_ice_subtype() {
    let mut g = table();
    let gate = install(&mut g, "enigma");
    let barrier = install(&mut g, "ice_wall");
    let price = |g: &Game, uid| g.ice_rez_cost(g.piece(uid).unwrap()).unwrap();
    let gate_price = price(&g, gate);
    let barrier_price = price(&g, barrier);
    install(&mut g, "xanadu");
    install(&mut g, "cats_cradle");
    assert_eq!(price(&g, gate), gate_price + 2);
    assert_eq!(price(&g, barrier), barrier_price + 1);
}

#[test]
fn per_activation_strength_outlasts_paid_pumps_but_expires_with_the_run() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    let breaker = install(&mut g, "snowball");
    encounter(&mut g, "hq");
    g.apply(full(&g, breaker).unwrap()).unwrap();
    g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(strength(&g, breaker), Some(3));
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(strength(&g, breaker), Some(1));
}

#[test]
fn previously_broken_ice_restricts_only_the_same_program_copy() {
    let mut g = table();
    install(&mut g, "rototurret");
    install(&mut g, "rototurret");
    let first = install(&mut g, "mongoose");
    let second = install(&mut g, "mongoose");
    encounter(&mut g, "hq");
    g.apply(full(&g, first).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    pass(&mut g, Window::EncounterIce);
    g = restore(&g);
    assert!(full(&g, first).is_none());
    assert!(full(&g, second).is_some());
}

#[test]
fn skip_next_ice_does_not_break_or_fire_its_rows() {
    let mut g = table();
    install(&mut g, "hadrians_wall");
    install(&mut g, "quandary");
    let driver = install(&mut g, "mass_driver");
    encounter(&mut g, "hq");
    g.apply(full(&g, driver).unwrap()).unwrap();
    pass(&mut g, Window::Movement);
    g = restore(&g);
    pass(&mut g, Window::EncounterIce);
    pass(&mut g, Window::Movement);
    assert!(
        active(&g)
            .unwrap()
            .subs
            .iter()
            .all(|s| !s.broken && !s.fired)
    );
}

#[test]
fn breaking_can_prevent_access_without_preventing_a_successful_run() {
    let mut g = table();
    install(&mut g, "ice_wall");
    let eater = install(&mut g, "eater");
    encounter(&mut g, "hq");
    g.apply(full(&g, eater).unwrap()).unwrap();
    g = restore(&g);
    while g.run.is_some() {
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.successful, ["hq"]);
    assert_eq!(g.breached, ["hq"]);
}

#[test]
fn program_prices_depend_on_both_trash_actor_and_origin() {
    let mut g = table();
    let print = id("boi_tata").unwrap();
    let prices = |game: &Game| {
        let b = breaker(game, print).unwrap();
        (b.break_cost, b.pump_cost)
    };
    let installed = install(&mut g, "corroder");
    let mut opponent = g.clone();
    opponent.trash_by(Corp, installed).unwrap();
    assert_eq!(prices(&opponent), (2, 3));
    g.trash_by(Runner, g.runner.hand[0].uid).unwrap();
    assert_eq!(prices(&g), (2, 3));
    g.trash_by(Runner, installed).unwrap();
    g = restore(&g);
    assert_eq!(prices(&g), (1, 2));
    g.serial += 1;
    assert_eq!(prices(&g), (2, 3));
}

#[test]
fn full_break_uninstalls_ice_without_revealing_its_new_hand_handle() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let previous = g.uid(ice);
    let program = install(&mut g, "ankusa");
    encounter(&mut g, "hq");
    g.apply(full(&g, program).unwrap()).unwrap();
    g = restore(&g);
    assert!(g.server("hq").unwrap().ice.is_empty());
    assert!(g.corp.hand.iter().any(|p| p.uid == ice && !p.rezzed));
    assert_ne!(g.uid(ice), previous);
    pass(&mut g, Window::Movement);
    assert_eq!(active(&g).unwrap().passed, 0);
}

#[test]
fn power_limits_a_selective_pump_and_is_debited_once_per_batch() {
    let mut g = table();
    let ice = install(&mut g, "eli_2_0");
    let lady = install(&mut g, "cerberus_lady_h1");
    g.trigger(lady, Event::Installed).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(lady).unwrap().power, 4);
    encounter(&mut g, "hq");
    let mut all = restore(&g);
    let entire = full(&all, lady).unwrap();
    assert_eq!(action(&all, &entire)["breakCounter"]["count"], 2);
    all.apply(entire).unwrap();
    assert_eq!(all.piece(lady).unwrap().power, 2);
    assert!(active(&all).unwrap().subs.iter().all(|s| s.broken));

    g.piece_mut(lady).unwrap().power = 1;
    assert!(full(&g, lady).is_none());
    let pump = Encounter(Choice::Pump {
        uid: lady,
        cost: 1,
        amount: 1,
    });
    let quote = action(&g, &pump);
    assert_eq!(quote["breakQuote"]["max"], 2);
    assert_eq!(quote["breakQuote"]["breakCounter"]["count"], 1);
    assert!(
        g.apply_break(pump.clone(), &g.uid(ice), vec![0, 1, 2])
            .is_err()
    );
    g.apply_break(pump, &g.uid(ice), vec![1, 2]).unwrap();
    assert_eq!(g.piece(lady).unwrap().power, 0);
    assert!(!active(&g).unwrap().subs[0].broken);
    assert!(
        g.actions()
            .iter()
            .all(|a| !matches!(a,Encounter(Choice::Break{uid,..}) if *uid==lady))
    );
}

#[test]
fn sacrificing_a_breaker_commits_cost_before_the_row_prompt() {
    let mut g = table();
    install(&mut g, "enigma");
    let spike = install(&mut g, "crowbar");
    let pay = Encounter(Choice::Break {
        uid: spike,
        cost: 0,
        count: 3,
    });
    encounter(&mut g, "hq");
    assert!(!g.actions().contains(&pay));
    install(&mut g, "mimic");
    assert!(g.actions().contains(&pay));
    assert!(full(&g, spike).is_none());
    assert_eq!(
        action(&g, &pay)["breakQuote"]["otherCost"],
        "Trash this card"
    );
    g.apply(pay).unwrap();
    g = restore(&g);
    assert!(g.runner.discard.iter().any(|p| p.uid == spike));
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    g.apply(Encounter(Choice::Done)).unwrap();
    assert!(active(&g).unwrap().subs[1].broken);
    assert!(!active(&g).unwrap().subs[0].broken);
}
