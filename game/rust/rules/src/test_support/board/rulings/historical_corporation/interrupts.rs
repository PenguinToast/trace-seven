use super::*;

#[test]
fn ngo_cannot_cash_out_between_success_and_access() {
    ruling!(ngo_front);
    let mut b = setup(Runner);
    let target = live(&mut b, "ngo_front", "new");
    edit(&mut b, target).advancement = 1;
    let mut seen = false;
    let server = site(&b, target);
    start_run(&mut b, &server);
    resolve(&mut b, |b, _| {
        if b.game.run.is_some() && !b.game.this_turn.successful.is_empty() {
            assert!(
                !b.game
                    .actions()
                    .iter()
                    .any(|a| matches!(a,Action::Ability{uid,..} if *uid==target))
            );
            seen |= b.game.accessed_card() == Some(target);
        }
        None
    });
    assert!(seen);
}

#[test]
fn aginfusion_redirects_past_front_company_to_an_encounter_or_a_jack_out_window() {
    ruling!(aginfusion_front_company);
    for defended in [true, false] {
        let mut b = setup(Runner);
        let source = identity(&mut b, "aginfusion_new_miracles_for_a_new_world");
        let wall = install(&mut b, "ice_wall", "rd");
        let root = live(&mut b, "front_company", "new");
        let target = site(&b, root);
        if defended {
            live(&mut b, "ice_wall", &target);
        }
        b.hold(Runner, "encounter-ice");
        b.hold(Runner, "movement");
        start_run(&mut b, "rd");
        let mut first = None;
        resolve(&mut b, |b, a| {
            if let Some(run) = &b.game.run
                && run.server == target
            {
                first.get_or_insert(run.phase);
                if !defended {
                    return b
                        .game
                        .actions()
                        .iter()
                        .position(|a| *a == Action::Encounter(run::Choice::JackOut));
                }
            }
            if b.game.side == Corp {
                return a.iter().position(|r| {
                    r["card"] == b.game.uid(source) || r["server"] == target || r["mode"] == target
                });
            }
            None
        });
        assert!(has(&b.game.corp.discard, wall));
        assert_eq!(
            first,
            Some(if defended {
                run::Window::EncounterIce
            } else {
                run::Window::Movement
            })
        );
        assert!(!b.game.this_turn.successful.servers().contains(&target));
    }
}

#[test]
fn a_derez_after_bypass_does_not_cancel_the_earned_architects_trigger() {
    ruling!(architects_capybara);
    let mut b = setup(Runner);
    identity(&mut b, "haas_bioroid_architects_of_tomorrow");
    let host = live(&mut b, "fairchild_1_0", "hq");
    let eli = install(&mut b, "eli_1_0", "rd");
    let bypass = install(&mut b, "malandragem", "");
    let cap = install(&mut b, "capybara", "");
    start_run(&mut b, "hq");
    resolve(&mut b, |b, a| {
        if b.game.side == Corp {
            return card(b, a, eli);
        }
        if b.game
            .prompt
            .is_some_and(|p| p.source == cap || p.source == bypass)
        {
            return accept(b);
        }
        b.game
            .actions()
            .iter()
            .position(|v| matches!(v, Action::Encounter(run::Choice::BypassPower)))
            .or_else(|| accept(b))
    });
    assert!(!piece(&b, host).rezzed);
    assert!(piece(&b, eli).rezzed);
}

#[test]
fn casting_call_keeps_ordinary_agendas_inactive_and_leaves_with_its_host() {
    ruling!(casting_call);
    for (name, active) in [("oaktown_renovation", true), ("oracle_thinktank", false)] {
        let mut b = setup(Corp);
        b.game.corp.hand.clear();
        let target = hand(&mut b, name);
        let call = play(&mut b, "casting_call");
        resolve(&mut b, |b, a| {
            card(b, a, target).or_else(|| install_at_new(b, a))
        });
        assert!(piece(&b, target).faceup);
        assert_eq!(piece(&b, call).host, Some(target));
        assert_eq!(piece(&b, target).installs_faceup(), active);
        b.game.return_to_hand(target).unwrap();
        settle(&mut b);
        assert!(has(&b.game.corp.discard, call));
    }
}

#[test]
fn restoring_face_reveals_the_facedown_executive_to_the_runner() {
    ruling!(restoring_face);
    let mut b = setup(Corp);
    let target = install(&mut b, "chairman_hiro", "new");
    b.game.bad_pub = 2;
    play(&mut b, "restoring_face");
    let mut seen = false;
    let reveal = |b: &Board| {
        b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id("chairman_hiro").unwrap())))
    };
    resolve(&mut b, |b, a| {
        seen |= reveal(b);
        card(b, a, target).or_else(|| bid(a, 2))
    });
    assert!(seen || reveal(&b));
    assert!(has(&b.game.corp.discard, target));
    assert_eq!(b.game.bad_pub, 0);
}

#[test]
fn power_shutdown_can_mill_an_empty_target_list() {
    ruling!(power_shutdown);
    let mut b = setup(Corp);
    b.game.last_runner.attempted = true;
    let size = b.game.corp.deck.len();
    let op = play(&mut b, "power_shutdown");
    resolve(&mut b, |_, a| bid(a, 2));
    assert_eq!(b.game.corp.deck.len(), size - 2);
    assert!(has(&b.game.corp.discard, op));
}

#[test]
fn trashing_plaza_during_access_invalidates_the_hosted_access() {
    ruling!(worlds_plaza);
    let mut b = table();
    let plaza = live(&mut b, "worlds_plaza", "new");
    let pad = hand(&mut b, "pad_campaign");
    roots::start(&mut b);
    roots::activate(&mut b, plaza);
    resolve(&mut b, |b, a| card(b, a, pad));
    assert_eq!(piece(&b, pad).host, Some(plaza));
    act(&mut b, Runner);
    b.game.runner.credits = 10;
    let target = site(&b, plaza);
    start_run(&mut b, &target);
    resolve(&mut b, |b, a| {
        assert_ne!(b.game.accessed_card(), Some(pad));
        if !b.game.this_turn.successful.is_empty() {
            return a
                .iter()
                .position(|r| r["access"] == "trash")
                .or_else(|| card(b, a, plaza));
        }
        None
    });
    assert!(has(&b.game.corp.discard, plaza) && has(&b.game.corp.discard, pad));
}

#[test]
fn oversight_creates_a_condition_without_installing_a_card() {
    ruling!(oversight_ai);
    let mut b = setup(Corp);
    let target = install(&mut b, "ice_wall", "rd");
    identity(&mut b, "haas_bioroid_engineering_the_future");
    let op = play(&mut b, "oversight_ai");
    resolve(&mut b, |b, a| card(b, a, target));
    assert_eq!(piece(&b, op).host, Some(target));
    assert_eq!(
        b.game.corp.credits,
        5 - piece(&b, op).id.card().cost.unwrap()
    );
    assert!(!installed(&b, op));
    b.game.return_to_hand(target).unwrap();
    settle(&mut b);
    assert!(has(&b.game.corp.discard, op));
}

#[test]
fn secretary_selects_distinct_targets_before_trashing_any() {
    ruling!(aggressive_secretary);
    let mut b = setup(Runner);
    let secretary = install(&mut b, "aggressive_secretary", "new");
    edit(&mut b, secretary).advancement = 2;
    let [a, other, keep] = ["corroder", "mimic", "yog_0"].map(|p| install(&mut b, p, ""));
    let target = site(&b, secretary);
    start_run(&mut b, &target);
    resolve(&mut b, |b, rows| {
        if card(b, rows, other).is_some() {
            assert!(installed(b, a));
        }
        accept(b)
            .or_else(|| card(b, rows, a))
            .or_else(|| card(b, rows, other))
    });
    assert!(has(&b.game.runner.discard, a) && has(&b.game.runner.discard, other));
    assert!(installed(&b, keep));
}

#[test]
fn blanking_preserves_hosted_conditions_their_granted_actions_and_counters() {
    ruling!(malia_blanking);
    let mut b = setup(Corp);
    let kati = install(&mut b, "kati_jones", "");
    let fall = install(&mut b, "fall_guy", "");
    let wire = play(&mut b, "mca_informant");
    resolve(&mut b, |b, a| card(b, a, kati));
    let malia = install(&mut b, "malia_z0l0k4", "new");
    edit(&mut b, kati).credits = 3;
    b.game.rez(malia, 0).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| card(b, a, kati));
    assert!(b.game.suppressed(kati));
    assert_eq!(piece(&b, kati).credits, 3);
    assert_eq!(piece(&b, wire).host, Some(kati));
    act(&mut b, Runner);
    b.game.runner.clicks = 2;
    assert!(
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..} if *uid==wire))
    );
    b.game.derez(malia).unwrap();
    assert!(!b.game.suppressed(kati));
    b.game.rez(malia, 0).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| card(b, a, fall));
    assert!(!b.game.suppressed(kati) && b.game.suppressed(fall));
}

#[test]
fn councilman_and_malia_resolve_in_active_player_order() {
    ruling!(malia_councilman);
    for active in [Runner, Corp] {
        let mut b = setup(active);
        let council = install(&mut b, "councilman", "");
        let malia = install(&mut b, "malia_z0l0k4", "new");
        b.game.rez(malia, 0).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            card(b, a, council)
                .or_else(|| accept(b))
                .or_else(|| a.iter().position(|v| v["mode"] == "derez"))
        });
        assert_eq!(piece(&b, malia).rezzed, active == Corp);
        assert_eq!(b.game.suppressed(council), active == Corp);
    }
}

#[test]
fn sportsmetal_draws_leave_the_topmost_unvisited_access_next() {
    ruling!(sportsmetal_go_big_or_go_home);
    for count in [0, 3] {
        let mut b = setup(Runner);
        identity(&mut b, "sportsmetal_go_big_or_go_home");
        install(&mut b, "r_d_interface", "");
        install(&mut b, "r_d_interface", "");
        let last = top(&mut b, "breaking_news");
        if count == 0 {
            for _ in 0..2 {
                top(&mut b, "pad_campaign");
            }
        }
        let first = top(&mut b, "hostile_takeover");
        for _ in 0..count {
            top(&mut b, "pad_campaign");
        }
        let mut seen = std::collections::HashSet::new();
        play(&mut b, "the_makers_eye");
        resolve(&mut b, |b, a| {
            if let Some(uid) = b.game.accessed_card()
                && piece(b, uid).id == id("pad_campaign").unwrap()
            {
                assert!(seen.insert(uid));
            }
            a.iter()
                .position(|v| v["access"] == "steal" || v["mode"] == "draw")
        });
        assert!(has(&b.game.runner.scored, first) && has(&b.game.runner.scored, last));
        assert_eq!(seen.len(), count);
    }
}

#[test]
fn sunset_reorders_the_same_public_facedown_ice_handles() {
    ruling!(sunset);
    let mut b = setup(Corp);
    let wall = install(&mut b, "ice_wall", "hq");
    let archer = install(&mut b, "archer", "hq");
    let ids = |b: &Board| {
        let v = frame(b, Runner);
        let site = v["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "hq")
            .unwrap();
        site["ice"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["uid"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let [a, z] = [wall, archer].map(|uid| b.game.uid(uid));
    assert_eq!(ids(&b), [a.clone(), z.clone()]);
    play(&mut b, "sunset");
    resolve(&mut b, |b, a| {
        b.game.actions().iter().position(|r|matches!(r,Action::CorpChoice(crate::corp_extra::orders::Choice::MoveTo(s)) if s=="hq"))
            .or_else(|| card(b, a, archer))
    });
    assert_eq!(ids(&b), [z, a]);
}

#[test]
fn a_draw_phase_score_enables_negotiation_as_the_first_action() {
    ruling!(aggressive_negotiation);
    let mut b = table();
    let target = agenda(&mut b, "hostile_takeover", "new");
    let op = hand(&mut b, "aggressive_negotiation");
    roots::begin(&mut b);
    exact(&mut b, Action::Score(target));
    finish(&mut b);
    assert_eq!(b.game.corp.clicks, 3);
    play_copy(&mut b, op);
    assert_eq!(b.game.corp.clicks, 2);
}

#[test]
fn ark_lockdown_can_name_an_absent_card_with_the_heap_empty() {
    ruling!(ark_lockdown);
    let mut b = setup(Corp);
    let op = hand(&mut b, "ark_lockdown");
    assert!(playable(&b, op));
    play_copy(&mut b, op);
    exact(&mut b, Action::Name(id("sure_gamble").unwrap()));
    assert!(b.game.runner.discard.is_empty());
}

#[test]
fn saraswati_locks_last_through_start_priority_until_the_mandatory_draw() {
    ruling!(saraswati_start_window);
    let mut b = table();
    let source = identity(&mut b, "saraswati_mnemonics_endless_exploration");
    let agenda = hand(&mut b, "hostile_takeover");
    let pad = hand(&mut b, "pad_campaign");
    roots::start(&mut b);
    for target in [agenda, pad] {
        roots::activate(&mut b, source);
        resolve(&mut b, |b, a| {
            card(b, a, target).or_else(|| install_at_new(b, a))
        });
    }
    edit(&mut b, agenda).advancement += 1;
    b.game.serial += 1;
    assert!(!b.game.may_score_installed(piece(&b, agenda)));
    b.game.combined = false;
    b.hold(Corp, "start-window");
    b.game.begin_turn(Corp).unwrap();
    b.game.settle().unwrap();
    let mut checked = false;
    resolve(&mut b, |b, _| {
        if b.game.window() == Some("start-window") {
            checked = true;
            assert!(!b.game.may_score_installed(piece(b, agenda)));
            assert!(
                !b.game
                    .actions()
                    .iter()
                    .any(|x| matches!(x,Action::Rez{uid,..} if *uid==pad))
            );
        }
        None
    });
    assert!(checked);
    assert!(b.game.may_score_installed(piece(&b, agenda)));
    let handle = b.game.uid(pad);
    roots::during(&mut b, |r| r["kind"] == "rez" && r["card"] == handle);
    assert!(piece(&b, pad).rezzed);
}

#[test]
fn skorpios_cannot_remove_strike_but_can_replace_the_clone_chip_cost() {
    ruling!(skorpios_cost_replacement);
    let mut b = setup(Runner);
    identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let strike = play(&mut b, "employee_strike");
    resolve(&mut b, |b, _| accept(b));
    act(&mut b, Corp);
    play(&mut b, "service_outage");
    resolve(&mut b, |b, a| accept(b).or_else(|| card(b, a, strike)));
    assert!(has(&b.game.runner.discard, strike));
    act(&mut b, Runner);
    let chip = install(&mut b, "clone_chip", "");
    let program = discard(&mut b, "corroder");
    let handle = b.game.uid(chip);
    roots::during(&mut b, |v| v["kind"] == "ability" && v["card"] == handle);
    resolve(&mut b, |b, a| {
        card(b, a, chip)
            .or_else(|| card(b, a, program))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.removed, chip));
    assert!(installed(&b, program));
}

#[test]
fn jeeves_counts_extra_clicks_when_grouping_basic_play_actions() {
    ruling!(jeeves_operation_clicks);
    let mut b = roots::with_corp_card("jeeves_model_bioroids");
    live(&mut b, "jeeves_model_bioroids", "new");
    let first = hand(&mut b, "blue_level_clearance");
    let next = hand(&mut b, "beanstalk_royalties");
    roots::start(&mut b);
    for op in [first, next] {
        play_copy(&mut b, op);
        assert_eq!(b.game.corp.clicks, 1);
    }
}

#[test]
fn jeeves_counts_repeated_activations_per_physical_copy() {
    ruling!(jeeves_action_copy);
    for repeat in [false, true] {
        let mut b = roots::with_corp_card("jeeves_model_bioroids");
        live(&mut b, "jeeves_model_bioroids", "new");
        let cards = [(); 3].map(|_| live(&mut b, "marked_accounts", "new"));
        roots::start(&mut b);
        for uid in cards {
            roots::activate(&mut b, if repeat { cards[0] } else { uid });
        }
        assert_eq!(b.game.corp.clicks, u8::from(repeat));
    }
}

#[test]
fn third_city_hall_search_can_spend_jeeves_click_to_play_consulting_visit() {
    ruling!(consulting_visit_jeeves);
    let mut b = roots::with_corp_card("jeeves_model_bioroids");
    live(&mut b, "jeeves_model_bioroids", "new");
    let hall = live(&mut b, "mumbad_city_hall", "new");
    roots::start(&mut b);
    let visit = top(&mut b, "consulting_visit");
    let money = top(&mut b, "beanstalk_royalties");
    for index in 0..3 {
        roots::activate(&mut b, hall);
        if index < 2 {
            resolve(&mut b, |_, _| None);
        } else {
            select(&mut b, visit);
            select(&mut b, money);
        }
    }
    assert!(has(&b.game.corp.discard, visit) && has(&b.game.corp.discard, money));
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn memstrips_reassignment_frees_only_one_ordinary_unit_for_a_two_unit_virus() {
    ruling!(memstrips_reassignment);
    let mut b = setup(Corp);
    install(&mut b, "memstrips", "");
    let hive = install(&mut b, "hivemind", "");
    let yusuf = install(&mut b, "yusuf", "");
    let regular = install(&mut b, "corroder", "");
    install(&mut b, "mimic", "");
    install(&mut b, "gordian_blade", "");
    b.game.runner.tags = 1;
    play(&mut b, "bad_times");
    exact(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Memory {
            virus: 0,
            chess: 0,
            utility: 0,
        }),
    );
    resolve(&mut b, |b, a| {
        if card(b, a, regular).is_some() && card(b, a, hive).is_none() {
            assert!(installed(b, hive) && card(b, a, yusuf).is_none());
        }
        card(b, a, hive).or_else(|| card(b, a, regular))
    });
    assert!(has(&b.game.runner.discard, hive) && has(&b.game.runner.discard, regular));
    assert!(installed(&b, yusuf));
    assert_eq!(runner::memory(&b.game), runner::max_memory(&b.game));
}

#[test]
fn temporary_link_loss_demands_a_memory_decision_before_councilman_can_derez() {
    ruling!(malia_link_loss);
    let mut b = setup(Corp);
    let link = install(&mut b, "maxwell_james", "");
    let council = install(&mut b, "councilman", "");
    let malia = install(&mut b, "malia_z0l0k4", "new");
    install(&mut b, "access_to_globalsec", "");
    let cloud = install(&mut b, "zu_13_key_master", "");
    for _ in 0..4 {
        install(&mut b, "mimic", "");
    }
    b.game.rez(malia, 0).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == council) {
            assert!(has(&b.game.runner.discard, cloud));
        }
        card(b, a, link)
            .or_else(|| card(b, a, cloud))
            .or_else(|| accept(b))
            .or_else(|| a.iter().position(|x| x["mode"] == "derez"))
    });
    assert!(!piece(&b, malia).rezzed);
    assert!(has(&b.game.runner.discard, cloud));
}
