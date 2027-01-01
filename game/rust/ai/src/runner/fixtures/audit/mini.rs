//! tests/ai/miniFactions.test.ts
use super::*;
const APEX: &str = "apex_invasive_predator";
#[test]
fn keep_the_only_payoff_and_breaker_when_offering_a_facedown_install() {
    let mut t = rig(Some(APEX));
    t.add("apocalypse");
    t.add("endless_hunger");
    let spare = t.add("reboot");
    t.game.phase = Phase::Start;
    finish(&mut t, Runner, 50);
    assert!(t.game.rig.iter().any(|p| p.uid == spare));
    t.game.phase = Phase::Start;
    t.game.side = Runner;
    t.game.serial += 2;
    t.game.turn += 1;
    finish(&mut t, Runner, 50);
    assert_eq!(t.game.runner.hand.len(), 2);
}
#[test]
fn finish_the_sweep_in_empty_archives_with_a_funded_payoff() {
    let mut t = rig(Some(APEX));
    t.put("pad_campaign", "new");
    t.live("ice_wall", "hq");
    t.live("ice_wall", "rd");
    t.add("apocalypse");
    t.add("harbinger");
    t.own = pool(&[("apocalypse", 3)]);
    t.opponent = pool(&[("hedge_fund", 8)]);
    t.game
        .this_turn
        .successful
        .extend(["hq".into(), "rd".into()]);
    t.game.runner.clicks = 2;
    t.game.runner.credits = 3;
    assert_eq!(t.pick().server.as_deref(), Some("archives"));
    t.game.this_turn.successful.push("archives".into());
    t.game.runner.clicks = 1;
    assert_eq!(t.pick().id, id("apocalypse").ok());
}

const ADAM: &str = "adam_compulsive_hacker";
const REBOOT: &str = "reboot_adam_compulsive_hacker";
fn adam() -> Office {
    let mut t = rig(Some(REBOOT));
    t.rig("always_be_running");
    t
}
fn start_run(t: &mut Office) {
    // These scenarios enter a run without paying a click to initiate it.
    t.game.runner.clicks += 1;
    run(t, "hq");
}

#[test]
fn compulsory_runs_choose_the_fresh_double_access_even_after_playing_an_event() {
    for event in [false, true] {
        let mut t = adam();
        t.rig("neutralize_all_threats");
        t.live("ice_wall", "hq");
        t.live("enigma", "rd");
        t.rig("gordian_blade");
        t.add("hedge_fund");
        let agenda = t.add("project_atlas");
        for _ in 0..3 {
            t.add("sure_gamble");
        }
        t.add(if event {
            "dirty_laundry"
        } else {
            "sure_gamble"
        });
        t.opponent = pool(&[
            ("ice_wall", 3),
            ("enigma", 1),
            ("project_atlas", 3),
            ("hedge_fund", 3),
        ]);
        let next = t.step();
        if event {
            assert_eq!(next.id, id("dirty_laundry").ok());
        } else {
            assert_eq!(next.server.as_deref(), Some("hq"));
        }
        finish(&mut t, Runner, 60);
        assert_eq!(t.game.runner.clicks, 1);
        assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
    }
}

#[test]
fn a_compulsory_attack_preserves_the_grip_when_both_piles_would_be_abandoned() {
    let mut t = adam();
    t.rig("neutralize_all_threats");
    t.rig("safety_first");
    for name in ["hq", "rd"] {
        t.live("reboot_wall_of_thorns", name);
    }
    t.put("ice_wall", "archives");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.add("hedge_fund");
    t.opponent = pool(&[
        ("ice_wall", 2),
        ("reboot_wall_of_thorns", 2),
        ("snare", 3),
        ("project_atlas", 3),
    ]);
    assert_eq!(t.pick().server.as_deref(), Some("archives"));
}

#[test]
fn protect_the_grip_before_a_stop_when_the_hit_would_force_withdrawal() {
    let mut t = adam();
    t.live("reboot_wall_of_thorns", "hq");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.add("hedge_fund");
    t.opponent = pool(&[
        ("reboot_wall_of_thorns", 1),
        ("snare", 3),
        ("project_atlas", 3),
    ]);
    run(&mut t, "hq");
    assert_eq!(t.game.runner.hand.len(), 3);
}

#[test]
fn count_damage_granted_on_arrival_and_only_the_traps_that_hit_in_archives() {
    let mut t = adam();
    t.live("reboot_komainu", "hq");
    t.add("hedge_fund");
    t.add("sure_gamble");
    t.add("sure_gamble");
    discard(&mut t, "snare", true);
    for _ in 0..3 {
        discard(&mut t, "shock", true);
    }
    t.opponent = pool(&[
        ("reboot_komainu", 1),
        ("shock", 3),
        ("snare", 1),
        ("hedge_fund", 3),
        ("project_atlas", 3),
    ]);
    let v = t.observe();
    let s = Seat::new(&v, &t.memory, t.context());
    let layer = &s.server("hq").ice[0];
    for grip in [1, 4] {
        let ice = s.encounter_rows(layer, "hq", grip, 0).unwrap();
        assert_eq!(s.unbroken_damage(&ice), grip as i64);
    }
    assert_eq!(s.known_access_damage(s.server("archives")), 3);
    assert!(s.run("archives", 0) <= 0);
    // Entering Archives via an earlier commitment still leaves a
    // movement window to decline the lethal breach.
    run(&mut t, "archives");
    assert!(t.game.winner.is_none());
    assert_eq!(t.game.runner.hand.len(), 2);
}

#[test]
fn keep_clicks_when_a_second_stop_cannot_be_broken() {
    let mut t = adam();
    t.rig("neutralize_all_threats");
    for _ in 0..2 {
        t.live("ice_wall", "hq");
    }
    t.add("hedge_fund");
    t.add("project_atlas");
    t.opponent = pool(&[("ice_wall", 3), ("project_atlas", 3)]);
    start_run(&mut t);
    assert_eq!(t.game.runner.clicks, 4);
}

#[test]
fn cheaper_printed_breaks_keep_the_once_per_turn_tool_available() {
    let mut t = adam();
    t.live("eli_1_0", "hq");
    let agenda = t.add("project_atlas");
    t.opponent = pool(&[("eli_1_0", 3), ("project_atlas", 3)]);
    start_run(&mut t);
    assert_eq!(t.game.runner.clicks, 2);
    assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
}

fn last_click(t: &mut Office, kinds: &[&str], blank: bool) -> Offer {
    t.game.runner.clicks = 1;
    t.game.runner.credits = 12;
    t.opponent = pool(&[("hedge_fund", 8)]);
    let mut v = t.observe();
    v.offers.retain(|a| kinds.contains(&a.kind.key()));
    if blank {
        v.rig[0].suppressed = true;
        v.runner.limit += 2;
    }
    let choice = crate::decide(&v, &t.memory, t.context()).unwrap();
    v.offers.swap_remove(choice.index)
}

#[test]
fn keep_an_empty_slot_for_an_active_end_of_turn_draw() {
    let mut t = rig(Some(ADAM));
    t.apply(Action::Credit);
    t.until_action();
    t.rig("safety_first");
    t.add("corroder");
    t.add("mimic");
    let basics = ["credit", "draw"];
    assert_eq!(last_click(&mut t, &basics, false).kind, "credit");
    assert_eq!(last_click(&mut t, &basics, true).kind, "draw");
}

#[test]
fn install_a_success_dependent_resource_after_a_success_only() {
    let mut t = rig(Some(ADAM));
    t.apply(Action::Credit);
    t.until_action();
    t.rig("always_be_running");
    t.add("reboot_grifter");
    let basics = ["credit", "play"];
    assert_eq!(last_click(&mut t, &basics, false).kind, "credit");
    t.game.this_turn.successful.push("hq".into());
    assert_eq!(
        last_click(&mut t, &basics, false).id,
        id("reboot_grifter").ok()
    );
}

#[test]
fn a_rebate_rewards_spending_clicks_only_with_a_click_breaker() {
    let mut t = rig(Some(REBOOT));
    t.apply(Action::Credit);
    t.until_action();
    let source = t.rig("always_be_running");
    for name in [
        "datasucker",
        "reboot_synaptic_remodulator",
        "corroder",
        "mimic",
    ] {
        t.add(name);
    }
    assert_eq!(
        last_click(&mut t, &["play"], false).id,
        id("reboot_synaptic_remodulator").ok()
    );
    let index = t.game.rig.iter().position(|p| p.uid == source).unwrap();
    let card = t.game.rig.remove(index);
    t.game.runner.discard.push(card);
    assert_eq!(
        last_click(&mut t, &["play"], false).id,
        id("datasucker").ok()
    );
}

#[test]
fn follow_a_successful_hq_run_only_when_the_rd_inspection_finds_a_winner() {
    for agenda in [true, false] {
        let mut t = rig(Some(ADAM));
        t.rig("always_be_running");
        t.rig("find_the_truth");
        t.rig("neutralize_all_threats");
        t.add("hedge_fund");
        t.game.corp.deck.clear();
        t.top(if agenda {
            "hedge_fund"
        } else {
            "project_atlas"
        });
        for _ in 0..4 {
            t.top("hedge_fund");
            t.add("disrupter");
        }
        t.top(if agenda {
            "project_atlas"
        } else {
            "hedge_fund"
        });
        t.game.goal = 2;
        t.game.runner.clicks = 2;
        t.opponent = pool(&[("project_atlas", 1), ("hedge_fund", 6)]);
        assert_eq!(t.step().server.as_deref(), Some("hq"));
        finish(&mut t, Runner, 60);
        if agenda {
            assert_eq!(t.step().server.as_deref(), Some("rd"));
            finish(&mut t, Runner, 60);
            assert_eq!(t.game.winner, Some(Runner));
        } else {
            assert_ne!(t.pick().server.as_deref(), Some("rd"));
        }
    }
}

#[test]
fn a_post_run_payout_motivates_the_break_but_cannot_pay_a_steal() {
    for rebate in [false, true] {
        let mut t = adam();
        if rebate {
            t.add("surfer");
            t.rig("reboot_synaptic_remodulator");
        }
        t.live("ice_wall", "hq");
        let agenda = t.add("napd_contract");
        t.game.runner.credits = 2;
        for _ in 0..2 {
            t.add("surfer");
        }
        t.opponent = pool(&[("ice_wall", 2), ("project_atlas", 3), ("napd_contract", 3)]);
        start_run(&mut t);
        assert_eq!(
            (t.game.runner.credits, t.game.runner.clicks),
            if rebate { (4, 2) } else { (2, 4) }
        );
        assert!(!t.game.runner.scored.iter().any(|p| p.uid == agenda));
    }
}

fn face_down(t: &mut Office) -> Uid {
    let uid = t.rig("faust");
    t.game.piece_mut(uid).unwrap().faceup = false;
    uid
}

#[test]
fn keep_the_shield_and_pay_separate_off_run_hits_with_expendable_installs() {
    let mut t = rig(Some(APEX));
    t.game.runner.hand.clear();
    let shield = t.rig("heartbeat");
    let tool = t.rig("endless_hunger");
    let a = face_down(&mut t);
    let b = face_down(&mut t);
    t.live("bio_ethics_association", "new");
    t.live("bio_ethics_association", "new");
    t.game.active = Corp;
    t.game.side = Corp;
    t.game.serial += 1;
    t.game.phase = Phase::Start;
    // The Corp sees the expendable installs without their titles.
    // One shield can protect one card from each distinct hit.
    let view = t.observe();
    assert_eq!(Seat::new(&view, &t.memory, t.context()).net_guard(2), 1);
    finish(&mut t, Runner, 80);
    assert!(t.game.winner.is_none());
    for uid in [shield, tool] {
        assert!(t.game.rig.iter().any(|p| p.uid == uid));
    }
    for uid in [a, b] {
        assert!(t.game.runner.discard.iter().any(|p| p.uid == uid));
    }
    let view = t.observe();
    assert_eq!(Seat::new(&view, &t.memory, t.context()).net_guard(1), 0);
}

#[test]
fn use_the_stack_for_break_payments_without_spending_another_click() {
    let mut t = rig(Some(APEX));
    t.rig("endless_hunger");
    t.rig("hunting_grounds");
    t.game.runner.clicks = 1;
    assert_eq!(t.step().id, id("hunting_grounds").ok());
    finish(&mut t, Runner, 80);
    assert_eq!(t.game.runner.clicks, 1);
    assert_eq!(t.game.rig.iter().filter(|p| !p.faceup).count(), 3);

    t.rig("hunting_grounds");
    let view = t.observe();
    assert!(
        Seat::new(&view, &t.memory, t.context())
            .refill_sacrifices()
            .is_none()
    );
}

#[test]
fn buy_a_sacrifice_interface_and_use_its_fuel_to_win() {
    let mut t = rig(Some(APEX));
    t.put("offworld_office", "new");
    t.live("ice_wall", "remote1");
    t.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    t.add("endless_hunger");
    face_down(&mut t);
    t.own = pool(&[("endless_hunger", 1)]);
    t.opponent = pool(&[("ice_wall", 1), ("offworld_office", 1), ("hedge_fund", 8)]);
    t.game.runner.clicks = 2;
    t.game.runner.points = t.game.goal - 2;
    assert_eq!(t.step().id, id("endless_hunger").ok());
    finish(&mut t, Runner, 80);
    assert_eq!(t.step().server.as_deref(), Some("remote1"));
    finish(&mut t, Runner, 80);
    assert_eq!(t.game.winner, Some(Runner));
}

#[test]
fn a_sweep_needs_distinct_sacrifices_and_preserves_the_payoff() {
    let mut t = rig(Some(APEX));
    t.live("ice_wall", "hq");
    t.live("ice_wall", "rd");
    t.live("ice_wall", "archives");
    t.rig("endless_hunger");
    t.rig("harbinger");
    t.add("apocalypse");
    t.own = pool(&[("apocalypse", 3)]);
    t.opponent = pool(&[("ice_wall", 3), ("hedge_fund", 8)]);
    t.game.runner.clicks = 4;
    t.game.runner.credits = 3;
    let view = t.observe();
    assert!(Seat::new(&view, &t.memory, t.context()).sweep().is_none());
    face_down(&mut t);
    for _ in 0..3 {
        assert_eq!(t.step().kind, "run");
        finish(&mut t, Runner, 80);
    }
    assert_eq!(t.pick().id, id("apocalypse").ok());
}

#[test]
fn projected_strength_counts_faceup_installs_including_hosted_copies() {
    let mut t = rig(Some(APEX));
    let facedown = face_down(&mut t);
    let host = t.rig("leprechaun");
    let copy = t.rig("mimic");
    for (up, hosted, expected) in [(false, false, 1), (true, false, 2), (true, true, 2)] {
        let p = t.game.piece_mut(copy).unwrap();
        p.faceup = up;
        p.host = hosted.then_some(host);
        for side in [Runner, Corp] {
            t.game.side = side;
            let view = t.observe();
            let seat = Seat::new(&view, &t.memory, t.context());
            let removed = view
                .rig
                .iter()
                .find(|p| p.id == id("leprechaun").ok())
                .unwrap();
            for (name, bonus) in [("echelon", 0), ("maven", 1)] {
                let installed = seat
                    .new_install(id(name).unwrap())
                    .program(seat.server("hq"));
                assert_eq!(
                    installed.strength,
                    Some(expected + bonus),
                    "{side:?} {name}"
                );
                let swapped = seat
                    .new_install(id(name).unwrap())
                    .retiring(Some(removed))
                    .program(seat.server("hq"));
                assert_eq!(swapped.strength, Some(if hosted { 1 } else { expected }));
            }
        }
    }
    assert!(t.game.public_piece(facedown).is_none());
}

#[test]
fn a_facedown_install_can_pay_one_break_without_becoming_a_breaker_or_revealing_its_print() {
    let mut t = rig(Some(APEX));
    let hunger = t.rig("endless_hunger");
    let fodder = face_down(&mut t);
    t.live("ice_wall", "hq");
    t.live("ice_wall", "hq");
    let view = t.observe();
    assert_eq!(
        view.rig
            .iter()
            .find(|p| p.id == id("faust").ok())
            .unwrap()
            .orientation,
        Some(trace7_rules::observation::Orientation::Facedown)
    );
    t.game.side = Corp;
    assert!(!t.observe().rig.iter().any(|p| p.id == id("faust").ok()));
    assert!(t.game.public_piece(fodder).is_none());
    t.game.side = Runner;
    let pilot = Seat::new(&view, &t.memory, t.context());
    assert_eq!(
        pilot.rig().filter_map(|p| p.id).collect::<Vec<_>>(),
        [id("endless_hunger").unwrap()]
    );
    let ice = &pilot.server("hq").ice;
    let plan = pilot.allocation(ice.iter().rev(), 0, Some(12)).unwrap();
    assert_eq!(plan.layer(&ice[1]).flatten().unwrap().price.credits, 0);
    assert!(plan.layer(&ice[0]).flatten().is_none());

    t.apply(Action::Run("hq".into()));
    let mut started = false;
    for _ in 0..30 {
        if t.game
            .run
            .as_ref()
            .is_some_and(|r| r.subs.first().is_some_and(|sub| sub.broken))
        {
            break;
        }
        let v = t.observe();
        if t.game.side == Runner
            && v.offers.iter().any(|a| a.id == id("endless_hunger").ok())
            && !started
        {
            t.choose(|a| a.id == id("endless_hunger").ok());
            started = true;
        } else if started && t.game.side == Runner {
            t.step();
        } else {
            t.pass();
        }
    }
    assert!(t.game.runner.discard.iter().any(|p| p.uid == fodder));
    assert!(t.game.rig.iter().any(|p| p.uid == hunger));
    assert!(t.game.run.as_ref().unwrap().subs[0].broken);
}

#[test]
fn a_click_break_can_cover_one_stop_but_never_two() {
    let mut t = rig(Some(ADAM));
    t.rig("always_be_running");
    t.live("ice_wall", "hq");
    let view = t.observe();
    let pilot = Seat::new(&view, &t.memory, t.context());
    let wall = &pilot.server("hq").ice[0];
    let price = |clicks| {
        pilot
            .allocate_route(std::iter::once(wall), 0, Some(10), clicks)
            .and_then(|plan| plan.layer(wall))
            .flatten()
            .map(|payment| payment.clicks)
    };
    assert_eq!(price(1), None);
    assert_eq!(price(4), Some(2));
    t.game.side = Corp;
    t.game.active = Corp;
    // The Corp has only one click left. The attacker will have a
    // refreshed directive and a new turn, even against an unrezzed ice.
    t.game.corp.clicks = 1;
    t.put("ice_wall", "rd");
    let view = t.observe();
    let pilot = Seat::new(&view, &t.memory, t.context());
    let (tax, stop) = pilot.defense_at("rd", 10);
    assert!(!stop && tax > 0.);
    for stop in [false, true] {
        if stop {
            t.live("ice_wall", "hq");
        }
        let view = t.observe();
        let pilot = Seat::new(&view, &t.memory, t.context());
        assert_eq!(pilot.defense_at("hq", 10).1, stop);
        if stop {
            let ice = &pilot.server("hq").ice;
            let plan = pilot
                .allocate_route(ice.iter().rev(), 0, Some(10), 4)
                .unwrap();
            assert_eq!(plan.layer(&ice[1]).flatten().unwrap().clicks, 2);
            assert!(plan.layer(&ice[0]).flatten().is_none());
        }
    }
}

#[test]
fn trace_bypass_accounts_for_link_trace_income_and_guard_only_once() {
    let mut t = rig(Some("sunny_lebeau_security_specialist"));
    t.rig("security_nexus");
    t.rig("power_tap");
    t.live("ice_wall", "hq");
    t.live("guard", "hq");
    t.game.corp.credits = 4;
    let v = t.observe();
    let pilot = Seat::new(&v, &t.memory, t.context());
    let rows = &pilot.server("hq").ice;
    let price = |p: &Seen, cash| {
        pilot
            .allocate_route(std::iter::once(p), 0, Some(cash), 3)
            .and_then(|plan| plan.layer(p))
            .flatten()
            .map(|payment| payment.price.credits)
    };
    assert_eq!(price(&rows[1], 5), None);
    assert_eq!(price(&rows[0], 4), None);
    assert_eq!(price(&rows[0], 5), Some(1));
    t.live("ice_wall", "hq");
    let v = t.observe();
    let pilot = Seat::new(&v, &t.memory, t.context());
    let rows = &pilot.server("hq").ice;
    let plan = pilot
        .allocate_route([&rows[0], &rows[2]].into_iter(), 0, Some(5), 3)
        .unwrap();
    assert_eq!(plan.layer(&rows[0]).flatten().unwrap().price.credits, 1);
    assert!(plan.layer(&rows[2]).flatten().is_none());
}

#[test]
fn a_facedown_program_never_qualifies_as_a_program_sacrifice() {
    let mut t = rig(Some(APEX));
    face_down(&mut t);
    t.rig("simulchip");
    discard(&mut t, "corroder", true);
    t.live("eli_1_0", "rd");
    t.live("ice_wall", "hq");
    t.game.runner.credits = 12;
    for seat in [Corp, Runner] {
        t.game.side = seat;
        let v = t.observe();
        let pilot = Seat::new(&v, &t.memory, t.context());
        let wall = &pilot.server("hq").ice[0];
        assert!(pilot.encounter_install(wall, &Default::default()).is_none());
        assert!(
            pilot
                .reactive_route(None, None)
                .and_then(|plan| plan.quote(
                    &pilot,
                    wall,
                    "hq",
                    &Default::default(),
                    &Default::default()
                ))
                .is_none()
        );
        if seat == Corp {
            assert!(pilot.defense_at("hq", 12).1);
        }
        assert_eq!(
            crate::runner::printed_break(&pilot.server("rd").ice[0], &v.runner),
            Some((2, 0))
        );
    }
}
