//! tests/matches/rigPrograms.test.ts — publicly offered encounter choices.
use super::*;
use crate::{Action, run::Window};

fn broken(b: &Board) -> Vec<bool> {
    b.game
        .run
        .as_ref()
        .unwrap()
        .subs
        .iter()
        .map(|s| s.broken)
        .collect()
}

// These cards each have a single special paid ability in the encounter.
// Distinguish it from the same card's standard pump, break and batch.
fn ability(b: &mut Board, print: &str) {
    let source = installed(b, print).unwrap().uid;
    let index = b
        .game
        .actions()
        .iter()
        .position(|a| matches!(a, Action::Ability { uid, .. } if *uid == source))
        .unwrap_or_else(|| panic!("{print}: {:?}", b.offers()));
    assert_eq!(b.offers()[index]["id"], print);
    b.choose_index(index, None);
}

// rigPrograms:200
#[test]
fn a_power_break_can_leave_the_first_subroutine_unbroken() {
    let mut b = table(
        json!([{"id":"d4v1d","counters":{"power":3}}]),
        &[],
        json!(["wall_of_thorns"]),
        &[],
    );
    b.run("hq");
    b.card("d4v1d");
    b.choose(|a| a["subIndex"] == 1);
    assert_eq!(installed(&b, "d4v1d").unwrap().power, 2);
    assert_eq!(broken(&b), [false, true]);
}

// rigPrograms:208
#[test]
fn the_sacrificed_breaker_bypasses_its_ice_without_buying_strength() {
    for (print, ice) in [
        ("abagnale", "yagura"),
        ("lustig", "rototurret"),
        ("demara", "ice_wall"),
    ] {
        let mut b = table(json!([print]), &[], json!([ice]), &[]);
        b.run("hq");
        ability(&mut b, print);
        assert_eq!(b.game.runner.credits, 24);
        assert_eq!(b.game.run.as_ref().unwrap().phase.name(), "movement");
        assert_eq!(pile(&b.game.runner.discard), [print]);
    }
}

// rigPrograms:217
#[test]
fn derezzing_fully_broken_ice_pays_the_correct_return_or_trash_cost() {
    for (print, ice) in [
        ("golden", "rototurret"),
        ("saker", "ice_wall"),
        ("peregrine", "yagura"),
        ("crescentus", "ice_wall"),
    ] {
        let trash = print == "crescentus";
        let rig = if trash {
            json!([print, "corroder"])
        } else {
            json!([print])
        };
        let mut b = table(rig, &[], json!([ice]), &[]);
        b.run("hq");
        b.burst(if trash { "corroder" } else { print });
        let before = b.game.runner.credits;
        ability(&mut b, print);
        assert!(!b.game.servers[0].ice[0].rezzed);
        let player = &b.game.runner;
        assert_eq!(
            pile(if trash { &player.discard } else { &player.hand }),
            [print]
        );
        assert_eq!(player.credits, before - if trash { 0 } else { 2 });
    }
}

// rigPrograms:229
#[test]
fn the_first_broken_host_row_can_charge_another_program_or_be_declined() {
    let mut b = table(
        json!(["corroder",{"id":"revolver","counters":{"power":1}},"flux_capacitor"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    b.game.rig[2].host = Some(b.game.servers[0].ice[0].uid);
    b.run("hq");
    b.burst("corroder");
    let mut skip = b.reopen();
    skip.decline();
    assert_eq!(installed(&skip, "revolver").unwrap().power, 1);
    b.card("revolver");
    assert_eq!(installed(&b, "revolver").unwrap().power, 2);
}

// rigPrograms:290
#[test]
fn swapping_ice_can_spend_a_shared_virus_instead_of_the_sources_own_counter() {
    let mut p = position(
        json!([{"id":"cordyceps","counters":{"virus":1}},{"id":"hivemind","counters":{"virus":1}},"corroder"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"rd","ice":["rototurret","vanilla"]}));
    let mut b = Board::open(p);
    b.run("hq");
    b.burst("corroder");
    b.pass();
    b.card("ice_wall");
    b.card("rototurret");
    b.card("hivemind");
    assert_eq!(installed(&b, "hivemind").unwrap().virus, 0);
    assert_eq!(installed(&b, "cordyceps").unwrap().virus, 1);
    assert_eq!(pile(&b.game.servers[0].ice), ["rototurret"]);
}

// rigPrograms:299
#[test]
fn an_expose_and_an_untouched_access_give_separate_virus_counters() {
    let mut b = table(
        json!(["aumakua", "snitch"]),
        &[],
        json!([{"id":"ice_wall","rezzed":false}]),
        &[],
    );
    b.run("hq");
    b.answer(true);
    b.answer(false);
    assert_eq!(installed(&b, "aumakua").unwrap().virus, 1);
    for _ in 0..12 {
        if b.game.run.as_ref().unwrap().phase == Window::Access {
            break;
        }
        b.pass();
    }
    assert_eq!(b.game.run.as_ref().unwrap().phase, Window::Access);
    b.choose(|a| a["access"] == "leave");
    assert_eq!(installed(&b, "aumakua").unwrap().virus, 2);
}

// rigPrograms:307
#[test]
fn the_hosted_reward_repeats_on_derez_but_the_rez_draw_does_not() {
    let mut b = table(
        json!(["collective_consciousness", "saker", "saci"]),
        &[],
        json!([{"id":"ice_wall","rezzed":false}]),
        &[],
    );
    b.game.rig[2].host = Some(b.game.servers[0].ice[0].uid);
    b.run("hq");
    b.card("ice_wall");
    b.card("saci");
    assert_eq!(b.game.runner.credits, 27);
    assert_eq!(pile(&b.game.runner.hand), ["sure_gamble"]);
    b.burst("saker");
    let before = b.game.runner.credits;
    ability(&mut b, "saker");
    assert_eq!(b.game.runner.credits, before + 1);
    assert_eq!(pile(&b.game.runner.hand), ["sure_gamble", "saker"]);
}

// rigPrograms:319
#[test]
fn hosted_credits_are_paid_separately_on_passing_ice_and_run_success() {
    let mut b = table(
        json!(["corroder", "kyuban", "stowaway"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    for host in &mut b.game.rig[1..] {
        host.host = Some(b.game.servers[0].ice[0].uid);
    }
    b.run("hq");
    b.burst("corroder");
    assert_eq!(b.game.runner.credits, 25);
    b.pass();
    assert_eq!(b.game.runner.credits, 27);
}

// rigPrograms:327
#[test]
fn jacking_out_pays_the_reward_and_trashes_the_breaker_used() {
    let mut b = table(
        json!(["mayfly", "au_revoir"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    b.run("hq");
    b.burst("mayfly");
    assert_eq!(b.game.runner.credits, 23);
    b.kind("jack-out");
    assert_eq!(b.game.runner.credits, 24);
    assert_eq!(pile(&b.game.runner.discard), ["mayfly"]);
}

// rigPrograms:440
#[test]
fn spending_power_bypasses_a_barrier_while_declining_stays_in_the_encounter() {
    let mut start = table(
        json!([{"id":"malandragem","counters":{"power":2}}]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    start.run("hq");
    for (mode, power, phase) in [("spend", 1, "movement"), ("decline", 2, "encounter-ice")] {
        let mut b = start.reopen();
        b.mode(mode);
        assert_eq!(installed(&b, "malandragem").unwrap().power, power);
        assert_eq!(b.game.run.as_ref().unwrap().phase.name(), phase);
    }
}

// rigPrograms:450
#[test]
fn non_credit_pumps_spend_exactly_the_chosen_grip_cards_or_one_virus() {
    let hand = ["diesel", "dirty_laundry", "sure_gamble", "mimic"];
    for (print, count, gain) in [("reboot_faust", 3, 2), ("audrey_v2", 1, 3), ("hantu", 0, 2)] {
        let rig = if count == 0 {
            json!([{"id":print,"counters":{"virus":1}}])
        } else {
            json!([print])
        };
        let mut b = table(rig, &hand, json!(["ice_wall"]), &[]);
        b.run("hq");
        let before = strength(&b, print);
        b.choose(|a| a["dynamic"] == "pump" && a["id"] == print);
        for card in &hand[..count] {
            b.card(card);
        }
        assert_eq!(strength(&b, print), before + gain);
        assert_eq!(b.game.runner.discard.len(), count);
        assert_eq!(b.game.runner.credits, 24);
        if count == 0 {
            assert_eq!(installed(&b, print).unwrap().virus, 0);
        }
    }
}

// rigPrograms:464
#[test]
fn sacrificing_a_hook_keeps_only_the_selected_fourth_row_live() {
    let mut b = table(json!(["grappling_hook"]), &[], json!(["endless_eula"]), &[]);
    b.run("hq");
    b.choose(|a| a["exceptSub"] == 3);
    assert_eq!(broken(&b), [true, true, true, false, true, true]);
    assert_eq!(pile(&b.game.runner.discard), ["grappling_hook"]);
}

// rigPrograms:470
#[test]
fn a_two_row_barrier_plan_pays_one_power_and_a_credit_per_selected_row() {
    let mut b = table(
        json!([{"id":"lobisomem","counters":{"power":1}}]),
        &[],
        json!(["endless_eula"]),
        &[],
    );
    b.run("hq");
    let index = b
        .offers()
        .iter()
        .position(|a| a["breakCount"] == 2)
        .unwrap();
    b.choose_index(index, Some(&[0, 2]));
    assert_eq!(b.game.runner.credits, 22);
    assert_eq!(installed(&b, "lobisomem").unwrap().power, 0);
    assert_eq!(broken(&b), [true, false, true, false, false, false]);
}
