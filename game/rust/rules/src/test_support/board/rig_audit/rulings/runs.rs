//! Core run, approach and breach interactions.
use super::*;

// Runs:25
#[test]
fn redirected_success_never_claims_a_reward_for_the_declared_central() {
    for print in [
        "transfer_of_wealth",
        "illumination",
        "joy_ride",
        "eye_for_an_eye",
        "take_a_dive",
        "jailbreak",
    ] {
        let mut b = fixture(Runner);
        let agenda = redirect(&mut b);
        live(&mut b, "engram_flush", "archives");
        deck(&mut b, "sure_gamble", 6);
        let breaker = hand(&mut b, "cleaver");
        cast(&mut b, print, &[Card(agenda), Card(breaker)]);
        assert_eq!(b.game.successful.servers(), ["archives"], "{print}");
        assert_eq!(b.game.breached, ["archives"], "{print}");
        assert_eq!(
            (b.game.runner.tags, b.game.bad_pub, b.game.corp.credits),
            (0, 0, 20),
            "{print}"
        );
        assert_eq!(b.game.runner.deck.len(), 6, "{print}");
        assert!(b.game.rig.is_empty(), "{print}");
    }
}

// Runs:49
#[test]
fn red_team_remembers_which_servers_were_unvisited_at_declaration() {
    for previous in [false, true] {
        let mut b = fixture(Runner);
        let team = put(&mut b, "red_team");
        if previous {
            b.game.ran.push("archives".into());
        }
        let agenda = redirect(&mut b);
        ability(&mut b, team);
        complete(&mut b, &[Card(agenda), Site("hq")]);
        assert_eq!(b.game.successful.servers(), ["archives"]);
        assert_eq!(piece(&b, team).credits, if previous { 12 } else { 9 });
    }
}

#[test]
fn a_run_source_blanked_on_approach_cannot_collect_its_success_reward() {
    let mut b = fixture(Runner);
    let team = put(&mut b, "red_team");
    let ice = install(&mut b, "klevetnik", "hq");
    b.hold(Corp, "approach-ice");
    ability(&mut b, team);
    let rez = |b: &Board| {
        b.game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez {uid, ..} if *uid == ice))
    };
    until(&mut b, &[Site("hq")], |b| rez(b).is_some());
    let action = rez(&b).unwrap();
    exact(&mut b, action);
    take(&mut b, team);
    assert!(b.game.suppressed(team));
    let credits = b.game.runner.credits;
    // The suppression survives removal of the ice. The run can succeed,
    // but the blank resource has no ability at that instant.
    b.game.trash(ice).unwrap();
    b.game.settle().unwrap();
    complete(&mut b, &[]);
    assert!(successful(&b, "hq"));
    assert_eq!(piece(&b, team).credits, 12);
    assert_eq!(b.game.runner.credits, credits);
}

// Runs:60
#[test]
fn only_the_chosen_breach_replacement_spends_its_counter_or_trashes_a_card() {
    for trash in [true, false] {
        let mut b = fixture(Runner);
        let gate = put(&mut b, "stargate");
        let cat = put(&mut b, "cataloguer");
        deck(&mut b, "hedge_fund", 5);
        ability(&mut b, gate);
        complete(
            &mut b,
            &[Card(if trash { gate } else { cat }), Answer(true)],
        );
        assert!(b.game.breached.is_empty());
        assert_eq!(b.game.corp.discard.len(), usize::from(trash));
        assert_eq!(piece(&b, cat).power, 1 + i16::from(trash));
    }
}

// Runs:72
#[test]
fn beatriz_converts_only_the_paid_bonus_and_does_not_breach_the_mark() {
    let mut b = fixture(Runner);
    let source = put(&mut b, "beatriz_friere_gonzalez");
    put(&mut b, "mu_safecracker");
    let stealth = put(&mut b, "mantle");
    put(&mut b, "virtuoso");
    b.game.runner_state.mark = Some("hq".into());
    deck(&mut b, "hedge_fund", 5);
    ability(&mut b, source);
    complete(&mut b, &[Site("rd"), Answer(true)]);
    assert_eq!(piece(&b, stealth).credits, 0);
    assert_eq!(b.game.breached, ["rd"]);
    assert_eq!(b.accesses, ["rd", "rd"]);
}

// Runs:135
#[test]
fn stealth_requirements_can_combine_two_eligible_accounts_but_never_publicity() {
    let mut b = fixture(Runner);
    let program = put(&mut b, "afterimage");
    let taka = put(&mut b, "trickster_taka");
    let mantle = put(&mut b, "mantle");
    edit(&mut b, taka).credits = 1;
    let hardware = hand(&mut b, "mu_safecracker");
    b.game.bad_pub = 4;
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    assert_eq!(pay::stealth(&b.game, program), 2);
    assert_eq!(pay::stealth(&b.game, hardware), 1);
    pay::stealth_pay(&mut b.game, program, 2).unwrap();
    assert_eq!(piece(&b, taka).credits, 0);
    assert_eq!(piece(&b, mantle).credits, 0);
    assert_eq!(b.game.runner.credits, 20);
    assert_eq!(b.game.run.as_ref().unwrap().credits, 4);
}

// Runs:174
#[test]
fn declining_a_granted_rez_additional_cost_keeps_the_install_and_reveals_the_card() {
    let mut b = fixture(Corp);
    let ice = hand(&mut b, "piranhas");
    b.game.begin_recording();
    b.game.install_and_rez(ice, "hq".into(), 0, 3).unwrap();
    settle(&mut b);
    complete(&mut b, &[Answer(false)]);
    assert!(installed(&b, ice));
    assert!(!piece(&b, ice).rezzed);
    assert_eq!(b.game.bad_pub, 0);
    assert!(b.game.activity().events.iter().any(
        |event| matches!(&event.fact, Occurrence::Reveal{ids,..} if ids.contains(&piece(&b,ice).id))
    ));
}

// Runs:212
#[test]
fn daniela_follows_the_attacked_server_only_until_the_run_ends() {
    for attacking in [false, true] {
        let mut b = fixture(Runner);
        grip(&mut b, "sure_gamble", 2);
        let tax = live(&mut b, "daniela_jorge_inacio", "hq");
        let prize = hand(&mut b, "offworld_office");
        complete(&mut b, &[]);
        let choices = &[Card(tax), Access("trash"), Access("steal")];
        if attacking {
            b.run("hq");
            complete(&mut b, choices);
        } else {
            breach(&mut b, Central::Hq, choices);
        }
        assert!(has(&b.game.corp.discard, tax));
        assert_eq!(has(&b.game.runner.scored, prize), !attacking);
        assert!(b.game.runner.hand.is_empty());
        if attacking {
            breach(&mut b, Central::Hq, &[Access("steal")]);
            assert!(has(&b.game.runner.scored, prize));
        }
    }
}

// Runs:251
#[test]
fn redirect_during_a_forced_encounter_keeps_the_original_ice_firing() {
    let mut b = fixture(Runner);
    let ice = live(&mut b, "tithe", "rd");
    let agenda = redirect(&mut b);
    hand(&mut b, "cleaver");
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    run::encounter_ice(&mut b.game, ice).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(agenda)]);
    assert_eq!(b.game.successful.servers(), ["archives"]);
    assert_eq!(piece(&b, agenda).agenda, 0);
    assert_eq!(b.game.corp.credits, 21);
    assert!(b.game.runner.hand.is_empty());
}

// Runs:274
#[test]
fn short_stack_needs_a_replacement_choice_only_on_the_first_draw() {
    ruling!(
        [373],
        "The Class Act looks at a short stack only if its late draw is the first of the turn"
    );
    for drew in [false, true] {
        let mut b = fixture(Runner);
        deck(&mut b, "sure_gamble", 3);
        if drew {
            b.game.draw(Runner, 1).unwrap();
            settle(&mut b);
        }
        put(&mut b, "the_class_act");
        runner::turn_end(&mut b.game).unwrap();
        settle(&mut b);
        if drew {
            assert!(done(&b));
        } else {
            assert_eq!(b.game.actions().len(), 3);
            b.choose_index(0, None);
        }
        assert_eq!(b.game.runner.hand.len(), 3);
    }
}

// Runs:289
#[test]
fn companion_upkeep_publishes_one_program_trash_from_the_grip() {
    ruling!(
        [405],
        "Mystic Maemi can trash a grip program and trigger District 99 (fixture)"
    );
    let mut b = fixture(Runner);
    let resource = put(&mut b, "mystic_maemi");
    let program = hand(&mut b, "cleaver");
    edit(&mut b, resource).credits = 3;
    runner::turn_end(&mut b.game).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(program), Answer(true)]);
    assert!(installed(&b, resource));
    assert!(has(&b.game.runner.discard, program));
    assert_eq!(
        b.game
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact,Occurrence::Trash{card,..} if card.uid==program))
            .count(),
        1
    );
}

// Runs:263
#[test]
fn pumping_between_runs_spends_the_stealth_banks_then_immediately_expires() {
    ruling!(
        [624],
        "Cleaver can spend two Mantle credits on a boost that expires outside a run"
    );
    let mut b = fixture(Runner);
    let twin = put(&mut b, "the_twinning");
    let program = put(&mut b, "cleaver");
    let a = put(&mut b, "mantle");
    let c = put(&mut b, "mantle");
    let before = strength(&b, program);
    let boost = Action::Encounter(AccessChoice::Pump {
        uid: program,
        cost: 2,
        amount: 1,
    });
    exact(&mut b, boost);
    complete(&mut b, &[]);
    assert_eq!(piece(&b, a).credits + piece(&b, c).credits, 0);
    assert_eq!(b.game.runner.credits, 20);
    assert_eq!(piece(&b, twin).power, 1);
    assert_eq!(strength(&b, program), before);
}

// Runs:150
#[test]
fn the_install_bank_can_preserve_the_entire_discount_for_the_rez() {
    for manual in [false, true] {
        let mut b = fixture(Corp);
        live(&mut b, "palisade", "hq");
        let bank = live(&mut b, "cybersand_harvester", "new");
        let grid = live(&mut b, "tucana", "new");
        let server = site(&b, grid);
        let source = install(&mut b, "offworld_office", &server);
        edit(&mut b, source).advancement = 4;
        let ice = top(&mut b, "colossus");
        edit(&mut b, bank).credits = 1;
        b.game.corp.credits = 3;
        b.game.manual_funding[Corp as usize] = manual;
        exact(&mut b, Action::Score(source));
        let mut split = false;
        until(
            &mut b,
            &[Card(ice), Site("hq"), Card(grid), Answer(true)],
            |b| {
                split |= b.game.actions().contains(&Action::CorpChoice(
                    crate::corp_extra::orders::Choice::Amount(0),
                )) && b.game.install_discount(3, 1).is_some();
                done(b)
            },
        );
        assert_eq!(split, manual);
        assert_eq!(site(&b, ice), "hq");
        assert!(piece(&b, ice).rezzed);
        assert_eq!(piece(&b, bank).credits, 2);
        assert_eq!(b.game.corp.credits, 7);
    }
}

// Runs:183
#[test]
fn a_subsequent_non_run_archives_breach_does_not_retrigger_the_trap() {
    ruling!(
        [443],
        "Ganked! via Deep Dive ends only the encounter, then a second card can be accessed"
    );
    let mut b = fixture(Runner);
    live(&mut b, "palisade", "archives");
    let trap = archived(&mut b, "ganked");
    edit(&mut b, trap).faceup = true;
    b.game.begin_recording();
    run::breach_server(&mut b.game, Central::Archives, false).unwrap();
    settle(&mut b);
    until(&mut b, &[], |b| {
        assert!(!b.game.actions().contains(&Action::Answer(true)));
        assert!(
            !b.game
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact, Occurrence::Encountered { .. }))
        );
        done(b)
    });
}

#[test]
fn zero_power_neither_replaces_rd_nor_spends_the_trash_and_breach_ability() {
    let mut b = fixture(Runner);
    let cat = put(&mut b, "cataloguer");
    let nga = put(&mut b, "nga");
    edit(&mut b, cat).power = 0;
    edit(&mut b, nga).power = 0;
    deck(&mut b, "hedge_fund", 5);
    exact(&mut b, Action::Run("rd".into()));
    until(&mut b, &[], |b| {
        let g = &b.game;
        let visible = g.observe(g.side, &g.actions()).unwrap();
        let focus = visible.focus.as_ref().and_then(|p| p.id).map(|p| p.name());
        assert!(!matches!(focus, Some("nga" | "cataloguer")));
        done(b)
    });
    assert_eq!(b.game.breached, ["rd"]);
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..} if *uid==cat))
    );
    edit(&mut b, cat).power = 1;
    ability(&mut b, cat);
    complete(&mut b, &[]);
    assert!(b.game.runner.discard.iter().any(|p| p.uid == cat));
    assert_eq!(b.game.breached, ["rd", "rd"]);
}
