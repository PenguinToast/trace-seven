use super::*;

fn pump(uid: Uid) -> Action {
    Action::Encounter(AccessChoice::Pump {
        uid,
        cost: 0,
        amount: 2,
    })
}

fn faust(b: &mut Board) -> Uid {
    let source = put(b, "reboot_faust");
    live(b, "ice_wall", "rd");
    b.hold(Runner, "encounter-ice");
    encounter(b, "rd");
    source
}

// rebootRunnerPatches:24
#[test]
fn a_three_card_pump_preserves_the_chosen_grip_card_for_the_one_card_break() {
    let mut b = desk();
    let keep = hand(&mut b, "corroder");
    let pay = hand(&mut b, "sure_gamble");
    let f = faust(&mut b);
    let before = strength(&b, f);
    assert!(!b.game.actions().contains(&pump(f)));
    let pay2 = hand(&mut b, "sure_gamble");
    let pay3 = hand(&mut b, "sure_gamble");
    exact(&mut b, pump(f));
    for uid in [pay, pay2, pay3] {
        exact(&mut b, Action::Runner(Pick::Pick(uid)));
    }
    assert_eq!(b.game.runner.hand.len(), 1);
    assert!(has(&b.game.runner.hand, keep));
    assert_eq!(strength(&b, f), before + 2);
    exact(&mut b, Action::Encounter(AccessChoice::Interface(f)));
    if !b.game.runner.hand.is_empty() {
        exact(&mut b, Action::Runner(Pick::Pick(keep)));
    }
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
}

// rebootRunnerPatches:47
#[test]
fn the_new_blackmail_rez_allowance_permits_only_the_outer_ice() {
    for (event, one) in [("reboot_blackmail", true), ("blackmail", false)] {
        let mut b = desk();
        let inner = install(&mut b, "ice_wall", "rd");
        let outer = install(&mut b, "ice_wall", "rd");
        let p = hand(&mut b, event);
        action(&mut b, Runner);
        assert!(!playable(&b, p));
        b.game.bad_pub = 1;
        b.hold(Corp, "approach-ice");
        play(&mut b, p);
        until(&mut b, &[Site("rd"), Mode("rd")], |b| b.game.run.is_some());
        assert_eq!(b.game.run.as_ref().unwrap().server, "rd");
        assert_eq!(b.game.free_rez_targets().any(|p| p == outer), one);
        if one {
            b.game.rez(outer, 0).unwrap();
            settle(&mut b);
        }
        assert!(!b.game.free_rez_targets().any(|p| p == inner));
        complete(&mut b, &[]);
        assert!(b.game.free_rez_targets().any(|p| p == inner));
    }
}

// rebootRunnerPatches:70
#[test]
fn three_per_breach_refresh_on_the_next_archives_run() {
    let mut b = desk();
    put(&mut b, "reboot_archives_interface");
    for _ in 0..5 {
        archived(&mut b, "hedge_fund");
    }
    for n in [3, 5] {
        attack(&mut b, "archives", &[Branch(true), Answer(true)]);
        assert_eq!(b.game.corp.removed.len(), n);
    }
}

// rebootRunnerPatches:80
#[test]
fn only_the_reboot_identity_gives_the_corp_the_return_choice_after_score_or_steal() {
    for event in [Event::Scored, Event::Stolen] {
        for (id, actor) in [
            ("reboot_leela_patel_trained_pragmatist", Corp),
            ("leela_patel_trained_pragmatist", Runner),
        ] {
            let mut b = desk();
            let p = identity(&mut b, id);
            let first = install(&mut b, "ice_wall", "rd");
            let other = install(&mut b, "pad_campaign", "new");
            action(&mut b, Runner);
            b.game.trigger(p, event).unwrap();
            settle(&mut b);
            assert_eq!(b.game.side, actor);
            take(&mut b, other);
            assert!(has(&b.game.corp.hand, other));
            assert!(installed(&b, first));
        }
    }
}

// rebootRunnerPatches:94
#[test]
fn progenitor_checks_printed_memory_and_uninstall_can_return_both_host_and_virus() {
    let mut b = desk();
    let h = put(&mut b, "reboot_progenitor");
    let p = hand(&mut b, "reboot_clot");
    let larger = hand(&mut b, "hivemind");
    let can_host = |uid| {
        runner::program_hosts::destinations(&b.game, piece(&b, uid)).any(|(slot, _)| slot.uid == h)
    };
    assert!(can_host(p));
    assert!(!can_host(larger));
    begin_install(&mut b, p);
    complete(&mut b, &[Card(h)]);
    assert_eq!(piece(&b, p).host, Some(h));
    cast(&mut b, "reboot_uninstall", &[Answer(false), Branch(false)]);
    assert_eq!(piece(&b, p).host, Some(h));
    cast(&mut b, "reboot_uninstall", &[Card(h), Card(p)]);
    assert!(has(&b.game.runner.hand, p) && has(&b.game.runner.hand, h));
    begin_install(&mut b, p);
    complete(&mut b, &[]);
    action(&mut b, Corp);
    b.game.purge().unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.removed, p));
    assert!(!b.game.scoring_blocked());
}

// rebootRunnerPatches:113
#[test]
fn express_delivery_sees_exactly_six_cards_and_takes_both_or_the_short_stack() {
    let mut b = desk();
    let c = top(&mut b, "diesel");
    let b2 = top(&mut b, "diesel");
    let a = top(&mut b, "diesel");
    deck(&mut b, "sure_gamble", 4);
    cast(
        &mut b,
        "reboot_express_delivery",
        &[Card(c), Card(a), Card(b2)],
    );
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(has(&b.game.runner.hand, a) && has(&b.game.runner.hand, b2));
    b.game.runner.deck.retain(|p| p.uid == c);
    cast(&mut b, "reboot_express_delivery", &[]);
    assert!(has(&b.game.runner.hand, c));
}

// rebootRunnerPatches:123
#[test]
fn memory_and_grip_modifiers_use_the_patched_values_and_damage_is_prevented_before_draws() {
    let mut b = desk();
    identity(&mut b, "reboot_chaos_theory_wunderkind");
    put(&mut b, "reboot_desperado");
    assert_eq!(runner::max_memory(&b.game), 6);
    put(&mut b, "reboot_borrowed_satellite");
    hand(&mut b, "sure_gamble");
    put(&mut b, "reboot_brain_cage");
    assert_eq!(
        b.game.hand_limit(Runner) + usize::from(b.game.runner.core),
        12
    );
    put(&mut b, "reboot_muresh_bodysuit");
    put(&mut b, "reboot_synthetic_blood");
    b.game.begin_turn(Runner).unwrap();
    hand(&mut b, "sure_gamble");
    deck(&mut b, "diesel", 4);
    for (n, left) in [(2, 1), (1, 2)] {
        b.game.damage(n, Damage::Meat).unwrap();
        settle(&mut b);
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.hand.len(), left);
    }
}

// rebootRunnerPatches:143
#[test]
fn expose_three_then_one_for_free_and_charge_three_after_the_chip_is_gone() {
    let mut b = desk();
    let walls = ["rd", "hq", "archives"].map(|s| install(&mut b, "ice_wall", s));
    action(&mut b, Runner);
    cast(&mut b, "reboot_satellite_uplink", &walls.map(Card));
    assert!(walls.iter().all(|u| piece(&b, *u).runner_seen));
    let p = put(&mut b, "reboot_lemuria_codecracker");
    let chip = put(&mut b, "reboot_cortez_chip");
    b.game.runner.credits = 0;
    attack(&mut b, "hq", &[]);
    let fresh = install(&mut b, "ice_wall", "new");
    action(&mut b, Runner);
    use_card(&mut b, p, &[Card(fresh)]);
    assert!(piece(&b, fresh).runner_seen);
    assert_eq!(b.game.runner.credits, 0);
    let cost = |b: &Board| b.game.ice_rez_cost(piece(b, walls[0])).unwrap();
    let before = cost(&b);
    use_card(&mut b, chip, &[Card(walls[0])]);
    assert!(has(&b.game.runner.discard, chip));
    assert_eq!(cost(&b), before + 3);
    b.game.serial += 1;
    assert_eq!(cost(&b), before);
}

// rebootRunnerPatches:160
#[test]
fn fixed_payouts_survive_empty_matching_sets() {
    for (name, credits, cards) in [
        ("reboot_build_script", 2, 2),
        ("reboot_process_automation", 3, 1),
        ("reboot_exclusive_party", 1, 1),
        ("reboot_freelance_coding_contract", 2, 0),
        ("reboot_day_job", 11, 0),
    ] {
        let mut b = desk();
        deck(&mut b, "sure_gamble", 4);
        let event = hand(&mut b, name);
        let cost = runner::cost(&b.game, piece(&b, event));
        play_card(&mut b, event, &[]);
        assert_eq!(b.game.runner.credits, 30 - cost + credits, "{name}");
        assert_eq!(b.game.runner.hand.len(), cards, "{name}");
    }
}

// rebootRunnerPatches:173
#[test]
fn discounted_savoir_faire_and_larger_capstone_and_exile_draws_stack() {
    let mut b = desk();
    identity(&mut b, "reboot_exile_streethawk");
    let s = put(&mut b, "reboot_savoir_faire");
    let cap = put(&mut b, "reboot_capstone");
    let prog = hand(&mut b, "corroder");
    deck(&mut b, "sure_gamble", 8);
    b.game.runner.credits = 3;
    use_card(&mut b, s, &[Card(prog)]);
    assert_eq!(b.game.runner.credits, 0);
    assert!(installed(&b, prog));
    let other = hand(&mut b, "corroder");
    use_card(&mut b, cap, &[Card(other)]);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(has(&b.game.runner.discard, other));
    b.game.runner_state.offer_free_install();
    runner::install_heap_program(&mut b.game, other).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 5);
}

// rebootRunnerPatches:189
#[test]
fn arena_doubles_the_purchase_and_the_bank_starts_with_sixteen() {
    let mut b = desk();
    let arena = hand(&mut b, "reboot_angel_arena");
    exact(
        &mut b,
        Action::Install {
            uid: arena,
            cost: 0,
            server: None,
        },
    );
    exact(&mut b, Action::Runner(Pick::Amount(3)));
    complete(&mut b, &[]);
    assert_eq!(piece(&b, arena).power, 6);
    assert_eq!(b.game.runner.credits, 27);
    let job = put(&mut b, "reboot_armitage_codebusting");
    assert_eq!(piece(&b, job).credits, 16);
    use_card(&mut b, job, &[]);
    assert_eq!(piece(&b, job).credits, 14);
}

// rebootRunnerPatches:199
#[test]
fn printed_pump_prices_and_strength_gains_match_the_applied_actions() {
    for (id, wall, cost, gain) in [
        ("reboot_aurora", "eli_1_0", 2, 3),
        ("reboot_ninja", "hunter", 2, 5),
        ("reboot_pipeline", "hunter", 2, 2),
        ("reboot_leviathan", "enigma", 1, 5),
        ("reboot_gingerbread", "hunter", 1, 3),
    ] {
        let mut b = desk();
        let uid = put(&mut b, id);
        live(&mut b, wall, "rd");
        b.hold(Runner, "encounter-ice");
        encounter(&mut b, "rd");
        let before = strength(&b, uid);
        b.choose(|a| a["dynamic"] == "pump" && a["id"] == id);
        assert_eq!(strength(&b, uid), before + gain, "{id}");
        assert_eq!(b.game.runner.credits, 30 - cost, "{id}");
        if id == "reboot_aurora" {
            let index = b
                .offers()
                .iter()
                .position(|a| a["breakCount"] == 2 && a["id"] == id)
                .unwrap();
            b.choose_index(index, Some(&[0, 1]));
            assert!(
                b.game
                    .run
                    .as_ref()
                    .unwrap()
                    .subs
                    .iter()
                    .all(|row| row.broken)
            );
        }
    }
}

// rebootRunnerPatches:219
#[test]
fn bishop_moves_from_a_central_only_to_the_remote_and_restores_the_former_host() {
    let mut b = desk();
    let hq = live(&mut b, "eli_1_0", "hq");
    let rd = live(&mut b, "eli_1_0", "rd");
    let remote = live(&mut b, "eli_1_0", "new");
    let bishop = put(&mut b, "reboot_bishop");
    action(&mut b, Runner);
    use_card(&mut b, bishop, &[Card(hq)]);
    assert_eq!(strength(&b, hq), 1);
    use_card(&mut b, bishop, &[Card(rd), Card(remote)]);
    assert_eq!(piece(&b, bishop).host, Some(remote));
    assert_eq!(strength(&b, hq), 4);
}

// rebootRunnerPatches:230
#[test]
fn a_shared_counter_contributes_to_both_darwin_strength_and_the_deep_thought_threshold() {
    let mut b = desk();
    let darwin = put(&mut b, "reboot_darwin");
    let deep = put(&mut b, "reboot_deep_thought");
    put(&mut b, "hivemind");
    top(&mut b, "hedge_fund");
    assert_eq!(strength(&b, darwin), 2);
    let eligible = |b: &Board| {
        runner::Trigger::new(&b.game, piece(b, deep), Event::TurnStarted, None).is_some()
    };
    assert!(!eligible(&b));
    edit(&mut b, deep).virus = 1;
    assert!(eligible(&b));
}

// rebootRunnerPatches:239
#[test]
fn the_corp_draw_costs_one_to_inspect_and_its_ice_rez_draws_two() {
    let mut b = desk();
    attack(&mut b, "hq", &[]);
    put(&mut b, "reboot_bug");
    b.game.runner.credits = 1;
    top(&mut b, "hedge_fund");
    draw(&mut b, 1, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.credits, 0);
    put(&mut b, "reboot_collective_consciousness");
    deck(&mut b, "diesel", 4);
    let wall = install(&mut b, "ice_wall", "rd");
    rez(&mut b, wall, 0);
    assert_eq!(b.game.runner.hand.len(), 2);
}

// rebootRunnerPatches:251
#[test]
fn the_chip_doubles_sunnys_link_for_each_selected_cloud_breaker() {
    let mut b = desk();
    identity(&mut b, "sunny_lebeau_security_specialist");
    let chip = put(&mut b, "reboot_security_chip");
    let pair = [put(&mut b, "gs_shrike_m2"), put(&mut b, "gs_sherman_m3")];
    live(&mut b, "ice_wall", "hq");
    b.hold(Runner, "encounter-ice");
    encounter(&mut b, "hq");
    let before = pair.map(|u| strength(&b, u));
    activate(&mut b, chip);
    for p in pair {
        take(&mut b, p);
    }
    if chooser(&b).is_some() {
        decline(&mut b);
    }
    assert_eq!(pair.map(|u| strength(&b, u)), before.map(|s| s + 4));
}

// rebootRunnerPatches:261
#[test]
fn the_installed_cell_and_both_self_trashed_resources_draw_their_full_payouts() {
    let mut b = desk();
    hand(&mut b, "sure_gamble");
    deck(&mut b, "diesel", 10);
    let cell = put(&mut b, "reboot_respirocytes");
    assert_eq!(piece(&b, cell).power, 1);
    assert_eq!(b.game.runner.hand.len(), 2);
    let gang = put(&mut b, "reboot_muertos_gang_member");
    use_card(&mut b, gang, &[]);
    assert_eq!(b.game.runner.hand.len(), 4);
    let tallie = put(&mut b, "reboot_tallie_perrault");
    b.game.bad_pub = 2;
    use_card(&mut b, tallie, &[]);
    assert_eq!(b.game.runner.hand.len(), 8);
}

// rebootRunnerPatches:276
#[test]
fn two_agenda_accesses_pay_the_printed_nine_credits_only_once() {
    let mut b = desk();
    cast(&mut b, "reboot_power_to_the_people", &[]);
    let before = b.game.runner.credits;
    for card in ["project_atlas", "hostile_takeover"] {
        hand(&mut b, card);
        attack(&mut b, "hq", &[Access("steal")]);
        assert_eq!(b.game.runner.credits, before + 9);
    }
    assert_eq!(b.game.runner.scored.len(), 2);
}

// rebootRunnerPatches:287
#[test]
fn the_siphon_replaces_the_breach_and_installs_an_opus_with_no_remaining_credits() {
    let mut b = desk();
    install(&mut b, "ice_wall", "rd");
    let target = top(&mut b, "magnum_opus");
    let event = hand(&mut b, "reboot_code_siphon");
    action(&mut b, Runner);
    b.game.runner.credits = runner::cost(&b.game, piece(&b, event));
    play_card(&mut b, event, &[Card(target), Branch(true), Answer(true)]);
    assert!(installed(&b, target));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner.tags, 1);
    assert!(b.game.this_turn.breached.iter().all(|s| s != "rd"));
}

// rebootRunnerPatches:299
#[test]
fn restoring_every_payment_keeps_the_same_physical_breaker_on_the_broken_row() {
    let mut b = desk();
    grip(&mut b, "sure_gamble", 5);
    exact(&mut b, Action::Credit);
    let f = faust(&mut b);
    exact(&mut b, pump(f));
    for _ in 0..3 {
        b.choose_index(0, None);
    }
    assert_eq!(b.game.runner.hand.len(), 2);
    exact(&mut b, Action::Encounter(AccessChoice::Interface(f)));
    b.choose_index(0, None);
    let b = b.reopen();
    assert_eq!(b.game.run.as_ref().unwrap().subs[0].by, Some(f));
    assert_eq!(piece(&b, f).id.name(), "reboot_faust");
}

// rebootRunnerPatches:322
#[test]
fn the_second_uninstall_return_waits_for_the_memory_interruption() {
    let mut b = desk();
    let chip = put(&mut b, "akamatsu_mem_chip");
    let hardware = put(&mut b, "hq_interface");
    let opus = put(&mut b, "magnum_opus");
    for p in ["corroder", "gordian_blade", "mimic"] {
        put(&mut b, p);
    }
    exact(&mut b, Action::Credit);
    launch(&mut b, "reboot_uninstall");
    for p in [chip, hardware] {
        take(&mut b, p);
    }
    assert!(has(&b.game.runner.hand, chip));
    assert!(installed(&b, hardware));
    let mut b = b.reopen();
    take(&mut b, opus);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, opus));
    assert!(has(&b.game.runner.hand, hardware));
}
