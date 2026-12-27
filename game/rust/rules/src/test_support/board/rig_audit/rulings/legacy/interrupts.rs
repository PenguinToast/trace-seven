use super::*;

// Legacy:750
#[test]
fn noble_path_prevents_success_damage_but_not_the_post_run_response_team() {
    ruling!(
        [180, 1082],
        "Noble Path protects against Checkpoint on success but not damage after the run"
    );
    for response in [true, false] {
        let mut b = runner_board();
        live(&mut b, "checkpoint", "hq");
        if response {
            live(&mut b, "dedicated_response_team", "new");
        }
        b.game.runner.tags = 1;
        let event = hand(&mut b, "the_noble_path");
        complete(&mut b, &[]);
        assert!(playable(&b, event));
        play(&mut b, event);
        complete(&mut b, &[Site("hq")]);
        assert_eq!(b.game.reason.as_deref(), response.then_some("flatline"));
        assert!(successful(&b, "hq"));
    }
}

// Legacy:765
#[test]
fn emptied_mind_checks_grip_after_the_earlier_start_of_turn_run() {
    ruling!(
        [181],
        "Emptied Mind checks after the earlier Out of the Ashes run empties the grip"
    );
    let mut b = runner_board();
    let ashes = discard(&mut b, "out_of_the_ashes");
    put(&mut b, "emptied_mind");
    let target = hand(&mut b, "sure_gamble");
    start(&mut b);
    until(&mut b, &[Card(ashes), Branch(true), Answer(true)], |b| {
        b.game.run.is_some()
    });
    b.game.trash_by(Runner, target).unwrap();
    settle(&mut b);
    complete(&mut b, &[Answer(true), Branch(true)]);
    assert_eq!((b.game.runner.hand.len(), b.game.runner.clicks), (0, 5));
}

// Legacy:778
#[test]
fn sifting_requires_nonempty_piles_and_never_adds_new_arrivals_to_a_chosen_pile() {
    ruling!(
        [182],
        "Sifting needs two nonempty piles and excludes new arrivals in HQ"
    );
    for single in [true, false] {
        let mut b = runner_board();
        let atlas = hand(&mut b, "project_atlas");
        let second = if !single {
            let other = hand(&mut b, "hostile_takeover");
            hand(&mut b, "hedge_fund");
            other
        } else {
            atlas
        };
        launch(&mut b, "information_sifting");
        let mut added = false;
        let mut choice = false;
        for _ in 0..40 {
            if done(&b) {
                break;
            }
            if offered(&b, atlas).is_some() {
                assert!(!b.game.actions().contains(&Action::Answer(false)));
            }
            if b.game.side == Runner
                && choose_preferred(&b, &[Number(0)]).is_some()
                && b.game.actions().len() == 3
            {
                assert!(choose_preferred(&b, &[Number(2)]).is_some());
                choice = true
            }
            if !added && b.game.run.as_ref().is_some_and(|r| r.access.is_some()) {
                hand(&mut b, "project_atlas");
                added = true;
            }
            step(
                &mut b,
                &[
                    Card(atlas),
                    Card(second),
                    Mode("decline"),
                    Number(0),
                    Access("steal"),
                ],
            );
        }
        assert!(done(&b));
        assert_eq!((added, choice), (!single, !single));
        assert_eq!(b.game.runner.points, if single { 0 } else { 3 });
        assert_eq!(b.game.corp.hand.len(), if single { 1 } else { 2 });
    }
}

// Legacy:806
#[test]
fn corp_can_cancel_chela_before_the_runner_would_win() {
    ruling!(
        [183],
        "The Corp can cancel Chela before a potential Runner victory"
    );
    let mut b = runner_board();
    let chela = put(&mut b, "liberated_chela");
    let mut site = copy(&mut b, "fan_site");
    site.score_value = Some(0);
    let fan = site.uid;
    b.game.add_to_score_area(site, Runner, false).unwrap();
    settle(&mut b);
    let atlas = scored(&mut b, "project_atlas", Corp);
    b.game.runner.points = 5;
    b.game.goal = 7;
    b.game.runner.clicks = 5;
    ability(&mut b, chela);
    complete(
        &mut b,
        &[Card(atlas), Card(fan), Branch(true), Answer(true)],
    );
    assert!(has(&b.game.runner.removed, chela));
    assert_eq!((b.game.runner.points, b.game.corp.points), (5, 0));
    assert!(b.game.winner.is_none());
}

// Legacy:823
#[test]
fn rebirth_excludes_draft_only_criminals_and_resolves_for_singleton_factions() {
    ruling!([184], "Rebirth excludes draft-only Criminal identities");
    let mut b = runner_board();
    identity(&mut b, "andromeda_dispossessed_ristie");
    launch(&mut b, "rebirth");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Name(id)if id.name().contains("boris")))
    );
    let new = crate::id("gabriel_santiago_consummate_professional").unwrap();
    exact(&mut b, Action::Name(new));
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.identity.id, new);
    for print in [
        "adam_compulsive_hacker",
        "apex_invasive_predator",
        "sunny_lebeau_security_specialist",
    ] {
        identity(&mut b, print);
        let copy = hand(&mut b, "rebirth");
        assert!(playable(&b, copy));
        play(&mut b, copy);
        complete(&mut b, &[]);
        assert!(has(&b.game.runner.removed, copy));
        assert_eq!(b.game.runner.identity.id.name(), print);
    }
}

// Legacy:841
#[test]
fn a_conditional_prevention_ability_can_interrupt_before_guru() {
    ruling!(
        [185],
        "A simultaneous conditional interrupt can prevent damage before Guru Davinder"
    );
    for (kind, print, cost) in [
        (Damage::Net, "net_shield", 1),
        (Damage::Meat, "muresh_bodysuit", 0),
    ] {
        let mut b = runner_board();
        let guru = put(&mut b, "guru_davinder");
        let shield = put(&mut b, print);
        damage(&mut b, 1, kind, &[Card(shield), Branch(true), Answer(true)]);
        assert!(installed(&b, guru));
        assert_eq!(b.game.runner.credits, 30 - cost);
    }
}

fn activate_wheel(b: &mut Board, wheel: Uid, server: &str) {
    until(b, &[], |b| offered(b, wheel).is_some());
    take(b, wheel);
    if b.game
        .actions()
        .contains(&Action::Runner(Pick::Assign(Some(server.into()))))
    {
        assign(b, Some(server));
    } else {
        step(b, &[Mode(server), Site(server)]);
    }
}

// Legacy:854
#[test]
fn each_wheel_activation_increases_only_the_chosen_central() {
    ruling!(
        [186, 321],
        "Each use of The Turning Wheel boosts only the chosen central"
    );
    let mut b = runner_board();
    let wheel = put(&mut b, "the_turning_wheel");
    edit(&mut b, wheel).power = 4;
    b.run("rd");
    activate_wheel(&mut b, wheel, "hq");
    assert_eq!(b.game.run.as_ref().unwrap().central_access, [1, 0]);
    activate_wheel(&mut b, wheel, "rd");
    assert_eq!(b.game.run.as_ref().unwrap().central_access, [1, 1]);
    complete(&mut b, &[]);
    assert_eq!(b.accesses.len(), 2);
}

// Legacy:867
#[test]
fn the_wheel_cannot_change_an_in_progress_breach_during_an_archangel_encounter() {
    ruling!(
        [1083],
        "A Turning Wheel activation during Archangel cannot enlarge a breach already underway"
    );
    let mut b = runner_board();
    let wheel = put(&mut b, "the_turning_wheel");
    edit(&mut b, wheel).power = 2;
    let atlas = top(&mut b, "project_atlas");
    top(&mut b, "archangel");
    b.run("rd");
    until(&mut b, &[Branch(true), Answer(true)], |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
    });
    activate_wheel(&mut b, wheel, "rd");
    complete(&mut b, &[Access("steal")]);
    assert!(has(&b.game.corp.deck, atlas));
    assert_eq!(b.game.runner.points, 0);
}

// Legacy:886
#[test]
fn black_file_blocks_the_corp_point_win_but_keeps_the_runner_win() {
    ruling!([189], "Black File bars a simultaneous Corp point victory");
    let mut b = runner_board();
    put(&mut b, "the_black_file");
    b.game.goal = 7;
    b.game.corp.points = 7;
    b.game.runner.points = 6;
    assert!(!b.game.has_winning_score(Corp));
    scored(&mut b, "hostile_takeover", Runner);
    assert_eq!((b.game.corp.points, b.game.runner.points), (7, 7));
    assert_eq!(
        (b.game.winner, b.game.reason.as_deref()),
        (Some(Runner), Some("points"))
    );
}

// Legacy:896
#[test]
fn price_of_freedom_stops_advancing_but_not_placing_advancement_tokens() {
    ruling!(
        [190],
        "Price of Freedom prevents advancing but allows counters from a card effect"
    );
    let mut b = runner_board();
    let contact = put(&mut b, "tech_trader");
    cast(&mut b, "the_price_of_freedom", &[Card(contact)]);
    b.game.begin_turn(Corp).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    let atlas = install(&mut b, "project_atlas", "new");
    assert!(!b.game.can_advance_now(piece(&b, atlas)));
    b.game.place_advancement(atlas, 1).unwrap();
    assert_eq!(piece(&b, atlas).advancement, 1);
}

// Legacy:908
#[test]
fn spear_phishing_bypasses_the_repeated_inner_ice_encounter() {
    ruling!(
        [201],
        "Spear Phishing bypasses the inner ice again when The Twins repeats the encounter"
    );
    let mut b = runner_board();
    live(&mut b, "ice_wall", "hq");
    let copy = hand(&mut b, "ice_wall");
    live(&mut b, "the_twins", "hq");
    cast(
        &mut b,
        "spear_phishing",
        &[Site("hq"), Card(copy), Branch(true)],
    );
    assert!(has(&b.game.corp.discard, copy));
    assert!(successful(&b, "hq"));
}

// Legacy:919
#[test]
fn syn_attack_forces_a_draw_with_only_one_card_in_hq() {
    ruling!(
        [202],
        "Syn Attack forces a draw with fewer than two cards in HQ"
    );
    let mut b = runner_board();
    hand(&mut b, "hedge_fund");
    cast(&mut b, "syn_attack", &[]);
    assert_eq!(b.game.corp.hand.len(), 5);
}

// Legacy:926
#[test]
fn charlatan_cannot_bypass_ice_rezzed_after_the_approach_trigger() {
    ruling!(
        [204],
        "Charlatan cannot bypass ice rezzed after the approach trigger"
    );
    let mut b = runner_board();
    let wall = install(&mut b, "ice_wall", "hq");
    let program = put(&mut b, "charlatan");
    ability(&mut b, program);
    complete(
        &mut b,
        &[Site("hq"), Kind("rez"), Answer(true), Branch(true)],
    );
    assert!(piece(&b, wall).rezzed);
    assert!(b.game.successful.is_empty());
    assert_eq!(b.game.runner.credits, 30);
}

// Legacy:937
#[test]
fn deep_data_mining_adds_four_accesses_to_the_base_access() {
    ruling!(
        [206],
        "Four unused MU grant four extra R&D accesses on top of the normal access"
    );
    let mut b = runner_board();
    cast(&mut b, "deep_data_mining", &[]);
    assert_eq!(b.accesses, ["rd"; 5]);
}

// Legacy:947
#[test]
fn the_lab_excludes_events_and_can_bottom_all_four_in_any_order() {
    ruling!(
        [209],
        "Levy excludes non-programs and bottoms all four cards if declined"
    );
    let mut b = runner_board();
    let lab = put(&mut b, "levy_advanced_research_lab");
    let mut picks = vec![top(&mut b, "corroder")];
    for _ in 0..3 {
        picks.push(top(&mut b, "sure_gamble"));
    }
    ability(&mut b, lab);
    assert!(offered(&b, picks[0]).is_some());
    for event in &picks[1..] {
        assert!(offered(&b, *event).is_none());
    }
    complete(&mut b, &[Mode("decline"), Answer(false), Branch(false)]);
    assert!(b.game.runner.hand.is_empty());
    let deck = &b.game.runner.deck;
    let mut bottom = hand_ids(&deck[deck.len() - 4..]);
    picks.sort_unstable();
    bottom.sort_unstable();
    assert_eq!(bottom, picks);
}

// Legacy:962
#[test]
fn dean_lister_expires_outside_a_run_and_reacts_to_changes_in_grip_during_the_run() {
    ruling!(
        [210],
        "Dean Lister expires immediately when activated outside a run"
    );
    let mut b = runner_board();
    let breaker = put(&mut b, "corroder");
    let dean = put(&mut b, "dean_lister");
    hand(&mut b, "sure_gamble");
    ability(&mut b, dean);
    complete(&mut b, &[Card(breaker)]);
    assert!(has(&b.game.runner.discard, dean));
    assert_eq!(strength(&b, breaker), 2);
    let second = put(&mut b, "dean_lister");
    b.run("rd");
    until(&mut b, &[], |b| offered(b, second).is_some());
    take(&mut b, second);
    until(&mut b, &[Card(breaker)], |b| b.game.phase == Phase::Run);
    assert_eq!(strength(&b, breaker), 3);
    hand(&mut b, "sure_gamble");
    assert_eq!(strength(&b, breaker), 4);
}

// Legacy:977
#[test]
fn biometric_spoofing_prevents_one_point_of_damage() {
    ruling!(
        [211],
        "Biometric Spoofing can prevent a single damage point"
    );
    let mut b = runner_board();
    let source = put(&mut b, "biometric_spoofing");
    damage(
        &mut b,
        1,
        Damage::Net,
        &[Answer(true), Branch(true), Card(source)],
    );
    assert!(has(&b.game.runner.discard, source));
    assert!(b.game.winner.is_none());
}

// Legacy:985
#[test]
fn shadow_net_cannot_play_a_priority_event_as_its_first_action() {
    ruling!(
        [212],
        "The Shadow Net cannot play a priority event even as the first action"
    );
    let mut b = runner_board();
    let source = put(&mut b, "the_shadow_net");
    let atlas = scored(&mut b, "project_atlas", Runner);
    let priority = discard(&mut b, "by_any_means");
    let other = discard(&mut b, "sure_gamble");
    ability(&mut b, source);
    until(&mut b, &[Card(atlas), Card(other)], |b| {
        assert!(offered(b, priority).is_none());
        done(b)
    });
    assert_eq!(b.game.runner.credits, 39);
}
