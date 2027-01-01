use super::*;

fn rez(b: &mut Board, uid: Uid) {
    through(b, |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Rez { uid: card, .. } if *card == uid))
    });
    let handle = b.game.uid(uid);
    b.choose(|row| row["kind"] == "rez" && row["card"] == handle);
}

#[test]
fn omar_records_the_diversion_instead_of_an_archives_success() {
    for central in ["hq", "rd"] {
        let mut b = table();
        let me = identity(&mut b, "omar_keung_conspiracy_theorist");
        start(&mut b, Runner);
        choose(&mut b, me);
        through(&mut b, |b| {
            b.offers()
                .iter()
                .any(|a| a["server"] == central || a["mode"] == central)
        });
        destination(&mut b, central);
        assert_eq!(b.game.this_turn.successful.servers(), [central]);
    }
}

#[test]
fn rezzing_neural_katana_reaches_each_identity_at_its_own_window() {
    for print in [
        "barry_baz_wong_tri_maf_veteran",
        "the_foundry_refining_the_process",
        "nero_severn_information_broker",
        "null_whistleblower",
        "thunderbolt_armaments_peace_through_power",
        "ryo_phoenix_ono_out_of_the_ashes",
    ] {
        for pick in 0..=if print.starts_with("the") { 2 } else { 1 } {
            let mut b = table();
            identity(&mut b, print);
            let ice = install(&mut b, "neural_katana", "rd");
            let copy = top(&mut b, "neural_katana");
            let chip = hand(&mut b, "akamatsu_mem_chip");
            let rig = install(&mut b, "cleaver", "");
            run(&mut b, "rd");
            rez(&mut b, ice);
            let take = pick != 0;
            match print {
                "barry_baz_wong_tri_maf_veteran" => {
                    through(&mut b, |b| offered(b, chip));
                    optional(&mut b, chip, take);
                    assert!(has(
                        if take {
                            &b.game.rig
                        } else {
                            &b.game.runner.hand
                        },
                        chip
                    ));
                    assert_eq!(b.game.runner.credits, 5 - pick as i16);
                }
                "the_foundry_refining_the_process" => {
                    through(&mut b, pending);
                    boolean(&mut b, take);
                    if take {
                        assert!(offered(&b, copy));
                        optional(&mut b, copy, pick == 2);
                    }
                    assert_eq!(b.game.side, Runner);
                    assert_eq!(b.game.run.as_ref().unwrap().ice, Some(ice));
                    assert!(has(
                        if pick == 2 {
                            &b.game.corp.hand
                        } else {
                            &b.game.corp.deck
                        },
                        copy
                    ));
                }
                "nero_severn_information_broker" => {
                    through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
                    boolean(&mut b, take);
                    assert_eq!(b.game.run.is_none(), take);
                }
                "null_whistleblower" => {
                    through(&mut b, |b| offered(b, chip));
                    let before = crate::run::strength(&b.game, ice).unwrap();
                    optional(&mut b, chip, take);
                    assert_eq!(
                        crate::run::strength(&b.game, ice),
                        Some(before - 2 * pick as i16)
                    );
                    assert!(has(
                        if take {
                            &b.game.runner.discard
                        } else {
                            &b.game.runner.hand
                        },
                        chip
                    ));
                }
                "thunderbolt_armaments_peace_through_power" => {
                    through(&mut b, |b| {
                        offered(b, rig) && !b.game.actions().contains(&Action::Continue)
                    });
                    optional(&mut b, rig, take);
                    assert!(has(
                        if take {
                            &b.game.runner.discard
                        } else {
                            &b.game.rig
                        },
                        rig
                    ));
                    assert_eq!(b.game.run.is_some(), take);
                }
                "ryo_phoenix_ono_out_of_the_ashes" => {
                    let card = b.game.corp.hand[pick].uid;
                    through(&mut b, |b| offered(b, card));
                    choose(&mut b, card);
                    assert_eq!(b.game.runner.credits, 6);
                    assert!(has(&b.game.corp.discard, card));
                }
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn mti_can_pass_or_install_innermost_before_the_runner_decides_to_approach() {
    for pick in 0..=2 {
        let mut b = table();
        let wall = hand(&mut b, "ice_wall");
        live(&mut b, "neural_katana", "rd");
        identity(&mut b, "mti_mwekundu_life_improved");
        run(&mut b, "rd");
        through(&mut b, |b| offered(b, wall));
        optional(&mut b, wall, pick > 0);
        if pick > 0 {
            assert_eq!(b.game.side, Corp);
            assert_eq!(b.game.phase, Phase::Replace);
            decline(&mut b);
            // The installation resolves after the approach-server paid
            // window. Preserve that phase while the Runner decides whether
            // to approach the new ice, including after restoration.
            b = b.reopen();
            let view = b.game.observe(Runner, &b.game.actions()).unwrap();
            assert_eq!(view.phase, "choice");
            assert_eq!(view.window, None);
            let run = view.run.unwrap();
            assert_eq!(run.phase, "approach-server");
            assert_eq!(run.position, 1);
            boolean(&mut b, pick == 2);
            assert_eq!(site(&b, wall), "rd");
        } else {
            assert!(has(&b.game.corp.hand, wall));
        }
        match pick {
            0 => assert_eq!(b.accesses, ["rd"]),
            1 => assert_eq!(b.game.run.as_ref().unwrap().ice, Some(wall)),
            _ => assert!(b.game.run.is_none()),
        }
    }
}

#[test]
fn khan_discounts_a_breaker_after_passing_unrezzed_ice() {
    for take in [true, false] {
        let mut b = table();
        identity(&mut b, "khan_savvy_skiptracer");
        install(&mut b, "ice_wall", "rd");
        let target = hand(&mut b, "cleaver");
        run(&mut b, "rd");
        through(&mut b, |b| offered(b, target));
        optional(&mut b, target, take);
        assert!(has(
            if take {
                &b.game.rig
            } else {
                &b.game.runner.hand
            },
            target
        ));
        assert_eq!(
            b.game.runner.credits,
            if take { 6 - cost("cleaver") } else { 5 }
        );
    }
}

#[test]
fn aginfusion_trashes_the_approached_ice_and_redirects_to_each_other_server() {
    for server in ["archives", "hq", "rd", "remote1"] {
        let mut b = table();
        let me = identity(&mut b, "aginfusion_new_miracles_for_a_new_world");
        install(&mut b, "nico_campaign", "new");
        let origin = if server == "rd" { "hq" } else { "rd" };
        let wall = install(&mut b, "ice_wall", origin);
        run(&mut b, origin);
        through(&mut b, |b| offered(b, me));
        choose(&mut b, me);
        destination(&mut b, server);
        assert!(has(&b.game.corp.discard, wall));
        assert_eq!(b.game.run.as_ref().unwrap().server, server);
    }
}

#[test]
fn leo_trashes_only_the_selected_bioroid_to_end_a_run() {
    let mut b = table();
    let me = identity(&mut b, "leo_construction_labor_solutions");
    let keep = live(&mut b, "eli_1_0", "rd");
    let trash = hand(&mut b, "eli_1_0");
    b.game.install_corp(trash, "rd".into(), 0).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.phase, Phase::Replace);
    decline(&mut b);
    b.game.rez(trash, 0).unwrap();
    b.hold(Corp, "approach-ice");
    b.game.settle().unwrap();
    run(&mut b, "rd");
    through(&mut b, |b| offered(b, me));
    choose(&mut b, me);
    choose(&mut b, trash);
    assert!(has(&b.game.corp.discard, trash));
    assert_eq!(site(&b, keep), "rd");
    assert!(b.game.run.is_none());
}

#[test]
fn seidr_can_recover_from_archives_after_enigma_takes_a_click() {
    for take in [true, false] {
        let mut b = table();
        identity(&mut b, "seidr_laboratories_destiny_defined");
        live(&mut b, "enigma", "rd");
        let office = discard(&mut b, "offworld_office");
        run(&mut b, "rd");
        through(&mut b, |b| offered(b, office));
        optional(&mut b, office, take);
        assert_eq!(b.game.runner.clicks, 2);
        assert_eq!(b.game.corp.deck[0].uid == office, take);
    }
}

#[test]
fn ordering_inside_job_before_the_first_encounter_subtype_skips_only_the_grant() {
    for grant in [true, false] {
        let mut b = table();
        let kit = identity(&mut b, "rielle_kit_peddler_transhuman");
        let ice = live(&mut b, "ice_wall", "rd");
        let job = hand(&mut b, "inside_job");
        start(&mut b, Runner);
        b.hold(Runner, "movement");
        choose(&mut b, job);
        destination(&mut b, "rd");
        let order = |uid| Action::Encounter(crate::run::Choice::Order(uid));
        through(&mut b, |b| b.game.actions().contains(&order(kit)));
        assert_eq!(b.game.actions(), [order(kit), order(job)]);
        assert!(!b.game.ice_has_type(b.game.piece(ice).unwrap(), "code gate"));
        exact(&mut b, order(if grant { kit } else { job }));
        assert_eq!(b.game.runner_state.this_turn.encounter_count, 1);
        assert_eq!(
            b.game.ice_has_type(b.game.piece(ice).unwrap(), "code gate"),
            grant
        );
        assert!(b.game.run.is_some());
        assert_eq!(
            b.game.run.as_ref().unwrap().phase,
            crate::run::Window::Movement
        );
    }
}

#[test]
fn architects_can_rez_a_different_eli_for_free_after_a_bypass() {
    for take in [true, false] {
        let mut b = table();
        identity(&mut b, "haas_bioroid_architects_of_tomorrow");
        let hq = install(&mut b, "eli_1_0", "hq");
        live(&mut b, "eli_1_0", "rd");
        let job = hand(&mut b, "inside_job");
        start(&mut b, Runner);
        choose(&mut b, job);
        destination(&mut b, "rd");
        through(&mut b, |b| offered(b, hq));
        let bank = b.game.corp.credits;
        optional(&mut b, hq, take);
        assert_eq!(b.game.piece(hq).unwrap().rezzed, take);
        assert_eq!(b.game.corp.credits, bank);
    }
}

#[test]
fn arissana_installs_from_grip_and_loses_the_non_trojan_at_run_end() {
    let mut b = table();
    let me = identity(&mut b, "arissana_rocha_nahu_street_artist");
    let card = hand(&mut b, "cleaver");
    hand(&mut b, "unity");
    live(&mut b, "ice_wall", "rd");
    run(&mut b, "rd");
    through(&mut b, |b| offered(b, me));
    choose(&mut b, me);
    choose(&mut b, card);
    assert!(has(&b.game.rig, card));
    through(&mut b, |b| b.game.run.is_none());
    assert!(has(&b.game.runner.discard, card));
}

#[test]
fn three_net_damage_triggers_one_identity_reaction() {
    for print in [
        "au_co_the_gold_standard_in_clones",
        "jinteki_potential_unleashed",
    ] {
        let mut b = table();
        identity(&mut b, print);
        live(&mut b, "neural_katana", "rd");
        let first = b.game.runner.deck[0].uid;
        let next = b.game.runner.deck[1].uid;
        run(&mut b, "rd");
        through(&mut b, |b| b.game.runner.hand.len() == 2);
        if print.starts_with("au_co") {
            assert_eq!(b.game.corp.identity.power, 1);
        } else {
            assert!(has(&b.game.runner.discard, first));
        }
        assert!(has(&b.game.runner.deck, next));
    }
}

#[test]
fn hq_success_pays_gabriel_or_gives_liza_two_cards_and_a_tag() {
    for print in [
        "gabriel_santiago_consummate_professional",
        "liza_talking_thunder_prominent_legislator",
    ] {
        let mut b = table();
        identity(&mut b, print);
        run(&mut b, "hq");
        success(&mut b, "hq");
        if print.starts_with("gabriel") {
            assert_eq!(b.game.runner.credits, 7);
        } else {
            assert_eq!(b.game.runner.tags, 1);
            assert_eq!(b.game.runner.hand.len(), 7);
        }
    }
}

#[test]
fn padma_charges_a_program_when_initiating_the_run() {
    let mut b = table();
    identity(&mut b, "captain_padma_isbister_intrepid_explorer");
    let card = install(&mut b, "unity", "");
    b.game.piece_mut(card).unwrap().power = 1;
    run(&mut b, "rd");
    choose(&mut b, card);
    assert_eq!(b.game.piece(card).unwrap().power, 2);
}

#[test]
fn jesminder_prevents_the_first_tag_from_a_winning_hunter_trace() {
    let mut b = table();
    identity(&mut b, "jesminder_sareen_girl_behind_the_curtain");
    live(&mut b, "hunter", "rd");
    run(&mut b, "rd");
    through(&mut b, |b| b.game.actions().contains(&Action::Bid(0)));
    exact(&mut b, Action::Bid(0));
    exact(&mut b, Action::Bid(0));
    assert!(b.game.run.as_ref().unwrap().run_effects().tag_attempted);
    assert_eq!(b.game.runner.tags, 0);
}

#[test]
fn advanced_ice_reactions_preserve_the_builder_of_nations_damage() {
    for print in [
        "los_data_hijacker",
        "nasir_meidan_cyber_explorer",
        "rielle_kit_peddler_transhuman",
        "quetzal_free_spirit",
    ] {
        let mut b = table();
        let me = identity(&mut b, print);
        identity(&mut b, "weyland_consortium_builder_of_nations");
        let wall = install(&mut b, "ice_wall", "rd");
        b.game.piece_mut(wall).unwrap().advancement = 1;
        b.hold(Runner, "encounter-ice");
        run(&mut b, "rd");
        rez(&mut b, wall);
        through(&mut b, |b| b.game.window() == Some("encounter-ice"));
        match print {
            "los_data_hijacker" => assert_eq!(b.game.runner.credits, 7),
            "nasir_meidan_cyber_explorer" => assert_eq!(b.game.runner.credits, 1),
            "rielle_kit_peddler_transhuman" => assert!(
                b.game
                    .ice_has_type(b.game.piece(wall).unwrap(), "code gate")
            ),
            "quetzal_free_spirit" => {
                choose(&mut b, me);
                assert!(b.game.run.as_ref().unwrap().subs[0].broken);
            }
            _ => unreachable!(),
        }
        through(&mut b, |b| b.game.runner.hand.len() < 5);
        assert_eq!(b.game.runner.hand.len(), 4);
    }
}

#[test]
fn spark_removes_a_runner_credit_when_an_advertisement_is_rezzed() {
    let mut b = table();
    identity(&mut b, "spark_agency_worldswide_reach");
    let ice = install(&mut b, "pop_up_window", "rd");
    run(&mut b, "rd");
    rez(&mut b, ice);
    assert!(b.game.piece(ice).unwrap().rezzed);
    assert_eq!(b.game.runner.credits, 4);
}
