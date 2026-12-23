//! tests/ai/runnerEngines.test.ts. Use the seat's actual installation state
//! and spent once-per-turn flags in place of reconstructing them in AI memory.
use super::super::allocation::{attack, inspect as as_seat};
use super::*;
use trace7_rules::Side::Corp;

fn piece(p: &Pilot, name: &str) -> bool {
    p.game.rig.iter().any(|r| r.id == print(name))
}

#[test]
fn draw_and_income_belong_to_the_beneficiary_not_the_charging_trigger() {
    let value = |name| crate::runner::draw_priority::engine_value(definition(print(name)).unwrap());
    assert!(value("chop_bot_3000") > value("unregistered_s_w_35"));
    assert!(value("zer0") > value("chop_bot_3000"));
    assert_eq!(value("gorman_drip_v1"), value("ixodidae"));
    assert!(value("gorman_drip_v1") > value("unregistered_s_w_35"));
}

#[test]
fn defend_a_tagged_mill_or_exhaust_the_corp_first() {
    let mut p = access_position(
        json!({"runner":{"hand":["wireless_net_pavilion"]},"rig":["data_leak_reversal","paparazzi"]}),
    );
    p.game.successful.push("hq".into());
    p.own = list(json!({"data_leak_reversal":3,"paparazzi":3,"wireless_net_pavilion":3}));
    p.opponent = list(json!({"hedge_fund":8}));
    assert_eq!(p.pick().id, Some(print("wireless_net_pavilion")));
    p.game.corp.deck.truncate(usize::from(p.game.runner.clicks));
    assert_eq!(p.pick().id, Some(print("data_leak_reversal")));
}

#[test]
fn retrieve_both_viruses_even_with_a_duplicate_and_an_income_event_available() {
    let mut p = access_position(
        json!({"runner":{"identity":"noise_hacker_extraordinaire","hand":["deja_vu"],"discard":["cache","imp","sure_gamble"]},"rig":["aesops_pawnshop",{"id":"cache","counters":{"virus":3}}]}),
    );
    p.own = list(json!({"aesops_pawnshop":3,"cache":3,"imp":3,"deja_vu":3}));
    let cards: Vec<_> = p
        .game
        .runner
        .discard
        .iter()
        .filter(|q| q.id.card().has_subtype("virus"))
        .map(|q| q.uid)
        .collect();
    assert_eq!(cards.len(), 2);
    p.choose(|a| a.id == Some(print("deja_vu")));
    settle(&mut p);
    for uid in cards {
        assert!(p.game.runner.hand.iter().any(|q| q.uid == uid))
    }
}

#[test]
fn both_seats_price_the_first_code_gate_and_its_expiry() {
    let mut p = access_position(
        json!({"runner":{"identity":"rielle_kit_peddler_transhuman","hand":["lockpick"]},"rig":[{"id":"lockpick","counters":{"credit":1}},"refractor"],"servers":[{"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]}]}),
    );
    p.opponent = list(json!({"refractor":2}));
    assert!(!as_seat(&mut p, Corp, |s| s.defense_at("rd", 0).1));
    p.opponent = list(json!({"wall_of_static":1}));
    assert_ne!(inspect(&p, |s| s.run("rd", 0)), 0);
    attack(&mut p, "rd");
    assert!(p.observe().runner.encountered);
    p.choose(|a| a.id == Some(print("lockpick")));
    settle(&mut p);
    assert_eq!(inspect(&p, |s| s.run("rd", 0)), 0);
}

#[test]
fn a_full_grip_cannot_cover_an_ambush_and_a_discard_breaker() {
    for rezzed in [false, true] {
        let mut p = access_position(
            json!({"corp":{"identity":"jinteki_personal_evolution","scored":[{"id":"house_of_knives","counters":{"agenda":1}}]},"runner":{"hand":vec!["sure_gamble";5]},"rig":["faust"],"servers":[{"id":"rd","ice":[{"id":"komainu","rezzed":rezzed}]}]}),
        );
        p.opponent = list(json!({"komainu":2,"house_of_knives":1,"hedge_fund":8}));
        let score = inspect(&p, |s| s.run("rd", 0));
        assert!(score < 0, "rezzed={rezzed} score={score}");
    }
}

#[test]
fn a_stealth_pump_needs_compatible_funding() {
    for silencer in [false, true] {
        let mut p = access_position(
            json!({"rig":if silencer{json!(["dagger",{"id":"lockpick","counters":{"credit":1}},{"id":"silencer","counters":{"credit":1}}])}else{json!(["dagger",{"id":"lockpick","counters":{"credit":1}}])},"servers":[{"id":"rd","ice":[{"id":"guard","rezzed":true}]}]}),
        );
        p.opponent = list(json!({"dagger":1}));
        assert_eq!(
            as_seat(&mut p, Corp, |s| s.defense_at("rd", 0).1),
            !silencer
        );
    }
}

fn keep_temporary(heap: bool) {
    let mut p = access_position(
        json!({"runner":{"identity":if heap{"exile_streethawk"}else{"chaos_theory_wunderkind"},"credits":3,"hand":["test_run","scavenge"],"deck":["magnum_opus","datasucker"],"discard":if heap{vec!["magnum_opus"]}else{vec![]}},"rig":["corroder"]}),
    );
    p.own = list(
        json!({"sure_gamble":8,"test_run":1,"scavenge":1,"magnum_opus":if heap{2}else{1},"corroder":1,"datasucker":1}),
    );
    // The last card added starts on top, before either heap installation.
    p.game.runner.deck.swap(0, 1);
    let uid = if heap {
        &p.game.runner.discard
    } else {
        &p.game.runner.deck
    }
    .iter()
    .find(|q| q.id == print("magnum_opus"))
    .unwrap()
    .uid;
    let original = |p: &Pilot| p.game.rig.iter().any(|q| q.uid == uid);
    assert_eq!(step(&mut p).id, Some(print("test_run")));
    assert!(original(&p));
    assert!(
        p.game
            .runner_state
            .return_programs
            .iter()
            .any(|&(_, u)| u == uid)
    );
    assert_eq!(step(&mut p).id, Some(print("scavenge")));
    assert!(
        !p.game
            .runner_state
            .return_programs
            .iter()
            .any(|&(_, u)| u == uid)
    );
    let serial = p.game.serial;
    for _ in 0..30 {
        if p.game.serial != serial {
            break;
        }
        if p.game.runner.clicks > 0 && p.game.phase == Phase::Action {
            p.choose(|a| a.kind == "credit");
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass()
        } else {
            p.step();
        }
    }
    assert!(p.game.serial > serial);
    assert!(original(&p) && piece(&p, "corroder"));
}
#[test]
fn keep_the_same_stack_program_through_turn_end() {
    keep_temporary(false)
}
#[test]
fn keep_the_same_heap_program_through_turn_end() {
    keep_temporary(true)
}

#[test]
fn temporary_income_waits_for_a_long_enough_turn() {
    for clicks in [1, 4] {
        let mut p = access_position(
            json!({"clicks":clicks,"runner":{"identity":"chaos_theory_wunderkind","credits":3,"hand":["test_run"],"deck":["magnum_opus","scavenge"]}}),
        );
        p.own = list(json!({"sure_gamble":8,"magnum_opus":1,"test_run":1,"scavenge":1}));
        assert_eq!(p.pick().id == Some(print("test_run")), clicks == 4);
    }
}

#[test]
fn spend_on_workshop_before_the_rez_reset_only_once() {
    let mut p = access_position(
        json!({"runner":{"identity":"nasir_meidan_cyber_explorer"},"rig":[{"id":"personal_workshop","hosted":["the_toolbox"]}],"servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]}]}),
    );
    p.game.hosted[0].power = 9;
    p.opponent = list(json!({"ice_wall":1}));
    for expected in [1, 4] {
        p.game.runner.credits = 4;
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("hq"));
        for _ in 0..50 {
            if p.game.phase == Phase::Action {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.phase, Phase::Action);
        assert_eq!(p.game.hosted[0].power, 5);
        assert_eq!(p.game.runner.credits, expected);
    }
}

#[test]
fn stretch_one_power_over_two_subroutines_then_reinstall_the_depleted_program() {
    let mut p = access_position(
        json!({"runner":{"identity":"chaos_theory_wunderkind","credits":6,"hand":["scavenge"]},"rig":[{"id":"overmind","counters":{"power":1}},"e3_feedback_implants"],"servers":[{"id":"hq","ice":[{"id":"wall_of_thorns","rezzed":true}]}]}),
    );
    p.own = list(json!({"overmind":1,"sure_gamble":8,"e3_feedback_implants":1,"scavenge":1}));
    let quote = inspect(&p, |s| {
        let layers = &s.server("hq").ice;
        let q = s
            .allocation(layers.iter(), 0, None)
            .unwrap()
            .layer(&layers[0])
            .unwrap()
            .unwrap();
        (q.credits, q.power)
    });
    assert_eq!(quote, (6, 1));
    let uid = p
        .game
        .rig
        .iter()
        .find(|r| r.id == print("overmind"))
        .unwrap()
        .uid;
    let power = |p: &Pilot| p.game.rig.iter().find(|r| r.uid == uid).unwrap().power;
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("hq"));
    let mut fully_broken = false;
    for _ in 0..40 {
        if p.game.phase == Phase::Action || p.game.winner.is_some() {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass()
        } else {
            p.apply(p.game.actions().remove(0))
        }
        fully_broken |= p.game.run.as_ref().is_some_and(|run| {
            run.subs.len() == 2 && run.subs.iter().all(|row| row.broken && !row.fired)
        });
    }
    assert!(fully_broken);
    assert!(p.game.run.is_none());
    assert!(p.game.winner.is_none());
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(power(&p), 0);
    assert_eq!(step(&mut p).id, Some(print("scavenge")));
    assert_eq!(power(&p), 4);
}

#[test]
fn tutor_for_repeatable_income_then_use_the_last_click() {
    let mut p = access_position(
        json!({"clicks":1,"runner":{"credits":7,"deck":["magnum_opus","corroder"]},"rig":["self_modifying_code"]}),
    );
    p.own = list(json!({"self_modifying_code":1,"magnum_opus":1,"corroder":1,"sure_gamble":8}));
    let uid = p
        .game
        .runner
        .deck
        .iter()
        .find(|q| q.id == print("magnum_opus"))
        .unwrap()
        .uid;
    p.game.phase = Phase::Response;
    for _ in 0..5 {
        if p.game.runner.clicks == 0 {
            break;
        }
        step(&mut p);
    }
    assert!(p.game.rig.iter().any(|q| q.uid == uid));
    assert_eq!(p.game.runner.credits, 2);
}

#[test]
fn only_take_a_second_install_if_both_working_programs_fit() {
    for room in [false, true] {
        let mut p = access_position(
            json!({"runner":{"identity":"hayley_kaplan_universal_scholar","hand":["reboot_hyperdriver","cache"]},"rig":if room{vec!["corroder","akamatsu_mem_chip"]}else{vec!["corroder"]}}),
        );
        p.game.serial += 2;
        p.opponent = list(json!({"ice_wall":3}));
        p.choose(|a| a.id == Some(print("cache")));
        settle(&mut p);
        assert!(piece(&p, "cache") && piece(&p, "corroder"));
        assert_eq!(piece(&p, "reboot_hyperdriver"), room);
    }
}
