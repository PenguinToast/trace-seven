use super::*;
use crate::Event::{Scored, TurnStarted};

#[test]
fn reboot_haarpsichord_exempts_archives_from_both_fields_of_the_limit() {
    for reboot in [false, true] {
        let mut b = board(Runner);
        identity(
            &mut b,
            if reboot {
                "reboot_haarpsichord_studios_entertainment_unleashed"
            } else {
                "haarpsichord_studios_entertainment_unleashed"
            },
        );
        let first = discard(&mut b, "hostile_takeover");
        let hq = hand(&mut b, "hostile_takeover");
        let other = discard(&mut b, "hostile_takeover");
        let rd = top(&mut b, "hostile_takeover");
        let blocked = |b: &Board, uid| {
            let p = piece(b, uid);
            b.game.cannot_steal(p, &b.game.steal_taxes(p))
        };
        b.game.steal(first).unwrap();
        settle(&mut b);
        assert_eq!(blocked(&b, hq), !reboot);
        if reboot {
            b.game.steal(hq).unwrap();
            settle(&mut b);
            assert!(!blocked(&b, other));
            assert!(blocked(&b, rd));
        }
    }
}

#[test]
fn reboot_astroscript_excludes_new_installations() {
    for reboot in [false, true] {
        let mut b = board(Corp);
        let agenda = scored(
            &mut b,
            Corp,
            if reboot {
                "reboot_astroscript_pilot_program"
            } else {
                "astroscript_pilot_program"
            },
        );
        edit(&mut b, agenda).agenda = 1;
        let old = install(&mut b, "ice_wall", "rd");
        edit(&mut b, old).installed = b.game.serial - 1;
        let fresh = install(&mut b, "project_atlas", "new");
        ability(&mut b, agenda, 0);
        resolve(&mut b, |b, a| card(b, a, fresh).or_else(|| card(b, a, old)));
        assert_eq!(piece(&b, if reboot { old } else { fresh }).advancement, 1);
        assert_eq!(piece(&b, agenda).agenda, 0);
    }
}

#[test]
fn all_three_distinct_forfeits_leave_before_the_first_advance_and_keep_their_values() {
    let mut b = board(Corp);
    identity(&mut b, "jemison_astronautics_sacrifice_audacity_success");
    let wall = install(&mut b, "ice_wall", "rd");
    let targets = ["domestic_sleepers", "hostile_takeover", "project_beale"]
        .map(|name| scored(&mut b, Corp, name));
    play(&mut b, "reboot_24_7_news_cycle");
    let mut ordered = Vec::new();
    resolve(&mut b, |b, a| {
        if a.iter().any(|row| row["triggerSubject"].is_string()) {
            assert!(a.iter().all(|row| row["trigger"] == "forfeit"));
            assert!(targets.iter().all(|t| has(&b.game.corp.removed, *t)));
            assert_eq!(
                piece(b, wall).advancement,
                if ordered.is_empty() { 0 } else { 3 }
            );
            let target = targets[2 - ordered.len()];
            ordered.push(target);
            let subject = b.game.handle(piece(b, target));
            return Some(
                a.iter()
                    .position(|row| row["triggerSubject"] == subject)
                    .unwrap(),
            );
        }
        if let Some(i) = card(b, a, wall) {
            assert!(targets.iter().all(|t| has(&b.game.corp.removed, *t)));
            return Some(i);
        }
        targets.iter().find_map(|t| card(b, a, *t))
    });
    assert!(targets.iter().all(|t| has(&b.game.corp.removed, *t)));
    assert_eq!(ordered, [targets[2], targets[1]]);
    assert_eq!(piece(&b, wall).advancement, 6);
}

#[test]
fn a_requisition_can_skip_all_or_rez_two_archers_and_a_license_installs_and_rezzes_twice() {
    let mut b = board(Corp);
    let [a, c, d] = ["rd", "hq", "archives"].map(|server| install(&mut b, "archer", server));
    b.game.corp.credits = 0;
    let p = add(&mut b, "reboot_priority_requisition", 0);
    emit(&mut b, p, Scored);
    resolve(&mut b, |_, _| None);
    assert!([a, c, d].into_iter().all(|uid| !piece(&b, uid).rezzed));
    exact(&mut b, Action::Score(p));
    resolve(&mut b, |b, options| {
        card(b, options, a).or_else(|| card(b, options, c))
    });
    assert!(piece(&b, a).rezzed && piece(&b, c).rezzed && !piece(&b, d).rezzed);
    assert!(has(&b.game.corp.scored, p));
    let hand = hand(&mut b, "pad_campaign");
    let archive = discard(&mut b, "pad_campaign");
    claim(&mut b, "reboot_license_acquisition", 0);
    resolve(&mut b, |b, a| {
        card(b, a, hand)
            .or_else(|| card(b, a, archive))
            .or_else(|| mode(a, "new"))
            .or_else(|| accept(b))
    });
    assert!(piece(&b, hand).rezzed && piece(&b, archive).rezzed);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn resequencing_can_skip_or_add_an_agenda_counter_to_itself_and_the_older_agenda() {
    let mut b = board(Corp);
    let atlas = scored(&mut b, Corp, "project_atlas");
    edit(&mut b, atlas).agenda = 2;
    let gene = add(&mut b, "reboot_genetic_resequencing", 0);
    emit(&mut b, gene, Scored);
    resolve(&mut b, |_, _| None);
    assert_eq!(piece(&b, atlas).agenda, 2);
    exact(&mut b, Action::Score(gene));
    resolve(&mut b, |b, _| accept(b));
    assert_eq!((piece(&b, atlas).agenda, piece(&b, gene).agenda), (3, 1));
}

#[test]
fn reboot_beta_test_and_diagnostics_leave_the_third_card_in_rd() {
    for (reboot, agenda) in [
        ("reboot_accelerated_beta_test", true),
        ("reboot_accelerated_diagnostics", false),
    ] {
        let mut b = board(Corp);
        let third = top(&mut b, "hedge_fund");
        let second = top(&mut b, "pad_campaign");
        let first = top(&mut b, "pad_campaign");
        if agenda {
            score(&mut b, reboot);
        } else {
            play(&mut b, reboot);
        }
        resolve(&mut b, |b, _| accept(b));
        assert_eq!(b.game.corp.deck[0].uid, third);
        assert!(has(&b.game.corp.discard, first) && has(&b.game.corp.discard, second));
    }
}

#[test]
fn reboot_prints_pay_their_own_credit_card_and_counter_quantities() {
    for (name, credits, draws) in [
        ("reboot_green_level_clearance", 3, 2),
        ("reboot_blue_level_clearance", 6, 2),
        ("reboot_successful_demonstration", 8, 0),
    ] {
        let mut b = board(Corp);
        let op = hand(&mut b, name);
        let card = b.game.take(op).unwrap();
        let bank = b.game.corp.credits;
        let n = b.game.corp.hand.len();
        b.game.play_card(card).unwrap();
        settle(&mut b);
        assert_eq!(b.game.corp.credits - bank, credits, "{name}");
        assert_eq!(b.game.corp.hand.len() - n, draws, "{name}");
    }
    for (name, count) in [
        ("reboot_braintrust", 2),
        ("reboot_project_wotan", 6),
        ("reboot_firmware_updates", 5),
        ("reboot_executive_retreat", 2),
    ] {
        let mut b = board(Corp);
        let p = add(&mut b, name, 0);
        if name == "reboot_braintrust" {
            edit(&mut b, p).advancement = 5;
        }
        exact(&mut b, Action::Score(p));
        resolve(&mut b, |_, _| None);
        assert_eq!(piece(&b, p).agenda, count, "{name}");
    }
}

#[test]
fn each_reboot_trace_uses_the_printed_base_at_the_trace_window() {
    for (name, base) in [
        ("reboot_matrix_analyzer", 4),
        ("reboot_draco", 3),
        ("reboot_burke_bugs", 4),
        ("reboot_data_hound", 6),
        ("reboot_snoop", 5),
        ("reboot_sagittarius", 4),
        ("reboot_gemini", 4),
        ("reboot_checkpoint", 7),
    ] {
        let mut b = board(Runner);
        let source = install(&mut b, name, "rd");
        let p = edit(&mut b, source);
        p.rezzed = true;
        p.faceup = true;
        start_run(&mut b, "rd");
        for _ in 0..25 {
            if next(&b, Action::Bid(0)).is_some() {
                break;
            }
            let a = b.offers();
            let i = pass(&a).unwrap_or_else(|| panic!("{name}: {a:?}"));
            b.choose_index(i, None);
        }
        assert_eq!(frame(&b, Corp)["traceBid"]["base"], base, "{name}");
        assert!(next(&b, Action::Bid(0)).is_some());
    }
}

#[test]
fn hudson_blocks_every_access_without_ending_the_run() {
    let mut b = board(Runner);
    live(&mut b, "reboot_hudson_1_0", "rd");
    let target = top(&mut b, "hostile_takeover");
    b.hold(Runner, "movement");
    start_run(&mut b, "rd");
    roots::through(&mut b, |b| {
        b.game.run.as_ref().is_some_and(|r| r.access_blocked())
    });
    resolve(&mut b, |b, _| {
        assert!(take(b).is_none());
        None
    });
    assert!(!b.game.this_turn.successful.is_empty());
    assert!(has(&b.game.corp.deck, target));
}

#[test]
fn it_department_limits_its_paid_boost_separately_from_the_click() {
    let mut b = board(Corp);
    let dept = live(&mut b, "reboot_it_department", "new");
    let wall = live(&mut b, "ice_wall", "hq");
    edit(&mut b, dept).power = 4;
    let available = |b: &Board| {
        b.game
            .actions()
            .iter()
            .filter(|a| matches!(a,Action::Ability{uid,..} if *uid==dept))
            .count()
    };
    let base = run::strength(&b.game, wall).unwrap();
    act(&mut b, Corp);
    ability(&mut b, dept, 0);
    finish(&mut b);
    act(&mut b, Corp);
    assert_eq!(available(&b), 2);
    ability(&mut b, dept, 1);
    resolve(&mut b, |b, a| card(b, a, wall));
    act(&mut b, Corp);
    assert_eq!(run::strength(&b.game, wall), Some(base + 5));
    assert_eq!(available(&b), 1);
    pass_turn(&mut b);
    assert_eq!(run::strength(&b.game, wall), Some(base));
    pass_turn(&mut b);
    act(&mut b, Corp);
    assert_eq!(available(&b), 2);
}

#[test]
fn constellation_leaves_four_on_decline_or_zero_and_moves_at_most_three() {
    let mut b = board(Corp);
    let root = live(&mut b, "reboot_constellation_protocol", "new");
    let from = install(&mut b, "ice_wall", "hq");
    let to = install(&mut b, "ice_wall", "rd");
    edit(&mut b, from).advancement = 4;
    for n in [None, Some(0), Some(3)] {
        emit(&mut b, root, TurnStarted);
        assert_ne!(b.game.phase, Phase::Action);
        resolve(&mut b, |b, a| {
            let n = n?;
            number(a, n)
                .or_else(|| card(b, a, from))
                .or_else(|| card(b, a, to))
        });
        assert_eq!(piece(&b, from).advancement, 4 - n.unwrap_or_default());
        assert_eq!(piece(&b, to).advancement, n.unwrap_or_default());
    }
}

#[test]
fn future_retrieves_two_chosen_copies_and_hades_bottoms_both_in_choice_order() {
    let mut b = board(Corp);
    let future = add(&mut b, "reboot_the_future_is_now", 0);
    let first = top(&mut b, "ice_wall");
    let second = top(&mut b, "hedge_fund");
    let n = b.game.corp.hand.len();
    emit(&mut b, future, Scored);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.hand.len(), n);
    exact(&mut b, Action::Score(future));
    resolve(&mut b, |b, a| {
        card(b, a, first).or_else(|| card(b, a, second))
    });
    for target in [first, second] {
        assert!(has(&b.game.corp.hand, target));
        let card = b.game.take(target).unwrap();
        b.game.corp.discard.push(card);
    }
    let hades = scored(&mut b, Corp, "reboot_hades_fragment");
    emit(&mut b, hades, TurnStarted);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.discard, first) && has(&b.game.corp.discard, second));
    emit(&mut b, hades, TurnStarted);
    resolve(&mut b, |b, a| {
        card(b, a, first).or_else(|| card(b, a, second))
    });
    assert!(ids(&b.game.corp.deck).ends_with(&[first, second]));
}

#[test]
fn aggressive_negotiation_needs_a_score_and_recovers_both_matching_copies() {
    let mut b = board(Corp);
    let op = hand(&mut b, "reboot_aggressive_negotiation");
    let first = top(&mut b, "ice_wall");
    let second = top(&mut b, "ice_wall");
    assert!(!playable(&b, op));
    score(&mut b, "project_atlas");
    finish(&mut b);
    assert!(playable(&b, op));
    play_copy(&mut b, op);
    resolve(&mut b, |b, a| {
        card(b, a, first).or_else(|| card(b, a, second))
    });
    assert!(has(&b.game.corp.hand, first) && has(&b.game.corp.hand, second));
}

#[test]
fn character_assassination_can_skip_or_trash_one_or_two_through_fall_guy() {
    for n in 0..=2 {
        let mut b = board(Corp);
        let shield = install(&mut b, "fall_guy", "");
        let targets = ["daily_casts", "kati_jones"].map(|name| install(&mut b, name, ""));
        score(&mut b, "reboot_character_assassination");
        resolve(&mut b, |b, a| {
            if !b.game.actions().contains(&Action::Continue) {
                assert_eq!(b.game.side, Corp)
            }
            targets[..n].iter().find_map(|t| card(b, a, *t))
        });
        assert!(installed(&b, shield));
        for (i, t) in targets.iter().enumerate() {
            assert_eq!(has(&b.game.runner.discard, *t), i < n);
            assert_eq!(installed(&b, *t), i >= n);
        }
    }
}

#[test]
fn veterans_removes_at_most_three_or_the_current_publicity() {
    for (bad, remove) in [(2, 0), (2, 1), (4, 3)] {
        let mut b = board(Corp);
        b.game.bad_pub = bad;
        score(&mut b, "reboot_veterans_program");
        assert_eq!(b.game.actions().len(), usize::from(bad.min(3)) + 1);
        amount(&mut b, i16::from(remove));
        assert_eq!(b.game.bad_pub, bad - remove);
    }
}

#[test]
fn a_recovered_data_hound_trace_keeps_the_three_card_choice_private_and_orders_survivors() {
    let mut b = setup(Runner);
    live(&mut b, "reboot_data_hound", "rd");
    act(&mut b, Runner);
    exact(&mut b, Action::Credit);
    b.run("rd");
    roots::through(&mut b, |b| next(b, Action::Bid(0)).is_some());
    let before = ids(&b.game.runner.deck[..4]);
    exact(&mut b, Action::Bid(0));
    exact(&mut b, Action::Bid(3));
    assert_eq!(frame(&b, Corp)["actions"].as_array().unwrap().len(), 3);
    assert!(frame(&b, Runner)["actions"].as_array().unwrap().is_empty());
    b.choose_index(0, None);
    assert!(has(&b.game.runner.discard, before[0]));
    b.choose_index(1, None);
    assert_eq!(
        ids(&b.game.runner.deck[..3]),
        [before[2], before[1], before[3]]
    );
}

#[test]
fn an_inherited_enforcer_rez_can_resume_on_the_specific_forfeit() {
    let mut b = board(Runner);
    let ice = install(&mut b, "reboot_enforcer_1_0", "hq");
    let keep = scored(&mut b, Corp, "project_beale");
    let spend = scored(&mut b, Corp, "hostile_takeover");
    b.game.corp.credits = 10;
    act(&mut b, Runner);
    b.hold(Runner, "approach-ice");
    b.run("hq");
    assert!(b.game.additional_rez_cost(ice));
    roots::during(&mut b, |a| a["kind"] == "rez");
    choose(&mut b, spend);
    assert!(piece(&b, ice).rezzed);
    assert_eq!(ids(&b.game.corp.scored), [keep]);
}
