use super::*;

// Turn-start choices precede the action phase. Enter a Runner turn directly
// in the same way as super::start, stopping before the first such choice.
fn runner_opening(b: &mut Board) {
    b.kind("keep");
    b.game.begin_turn(Runner).unwrap();
    b.game.settle().unwrap();
    b.present();
}

#[test]
fn empty_optional_identity_picks_do_not_interrupt_the_mandatory_draw() {
    for manual in [false, true] {
        for print in [
            "blue_sun_powering_the_future",
            "tennin_institute_the_secrets_within",
        ] {
            let mut b = table();
            identity(&mut b, print);
            b.game.manual_windows = [manual; 2];
            if print == "blue_sun_powering_the_future" {
                // There is installed ice, but no rezzed card to return.
                install(&mut b, "ice_wall", "rd");
            }
            let hand = b.game.corp.hand.len();
            if manual {
                b.game.apply(Action::Keep).unwrap();
                b.game.apply(Action::Keep).unwrap();
                for phase in [Phase::Start, Phase::Response] {
                    assert_eq!(b.game.phase, phase);
                    b.game.apply(Action::Continue).unwrap();
                    b.game.apply(Action::Continue).unwrap();
                }
                assert_eq!(b.game.phase, Phase::Action);
            } else {
                start(&mut b, Corp);
            }
            assert_eq!(b.game.corp.hand.len(), hand + 1);
            assert!(b.game.actions().contains(&Action::Credit));
        }
    }
}

#[test]
fn runner_setup_waits_until_the_corp_finishes_its_opening_installs() {
    for accept in [false, true] {
        let mut b = table();
        identity(&mut b, "reboot_next_design_guarding_the_net");
        identity(&mut b, "reboot_valencia_estevez_the_angel_of_cayambe");
        let card = hand(&mut b, "ice_wall");
        through(&mut b, pending);
        assert_eq!(b.game.bad_pub, 0);
        b = b.reopen();
        optional(&mut b, card, accept);
        if accept {
            assert_eq!(b.game.bad_pub, 0);
            destination(&mut b, "hq");
            decline(&mut b);
        }
        assert_eq!(b.game.bad_pub, 1);
        assert_eq!(b.reopen().game.bad_pub, 1);
    }
}

#[test]
fn opening_identity_abilities_offer_both_the_effect_and_a_decline() {
    for print in [
        "au_co_the_gold_standard_in_clones",
        "tennin_institute_the_secrets_within",
        "next_design_guarding_the_net",
        "blue_sun_powering_the_future",
        "apex_invasive_predator",
    ] {
        for accept in [true, false] {
            let mut b = table();
            identity(&mut b, print);
            let wall = live(&mut b, "ice_wall", "rd");
            let apex = print.starts_with("apex");
            let card = hand(&mut b, if apex { "sure_gamble" } else { "ice_wall" });
            if print.starts_with("au_co") {
                b.game.corp.identity.power = 2;
            }
            if apex {
                runner_opening(&mut b);
            }
            through(&mut b, pending);
            if print.starts_with("au_co") {
                let third = b.game.corp.deck[2].uid;
                boolean(&mut b, accept);
                assert_eq!(b.game.corp.identity.power, if accept { 0 } else { 2 });
                if accept {
                    choose(&mut b, third);
                }
                assert!(has(
                    if accept {
                        &b.game.corp.discard
                    } else {
                        &b.game.corp.deck
                    },
                    third
                ));
            } else if print.starts_with("tennin") {
                optional(&mut b, wall, accept);
                assert_eq!(b.game.piece(wall).unwrap().advancement, i16::from(accept));
            } else if print.starts_with("blue_sun") {
                let before = b.game.corp.credits;
                optional(&mut b, wall, accept);
                assert_eq!(b.game.corp.credits, before + i16::from(accept));
                if accept {
                    assert!(has(&b.game.corp.hand, wall));
                } else {
                    assert_eq!(site(&b, wall), "rd");
                }
            } else {
                optional(&mut b, card, accept);
                if apex {
                    assert!(has(
                        if accept {
                            &b.game.rig
                        } else {
                            &b.game.runner.hand
                        },
                        card
                    ));
                } else {
                    if accept {
                        destination(&mut b, "hq");
                        decline(&mut b);
                    }
                    assert_eq!(b.game.phase, Phase::Action);
                    assert_eq!(b.game.corp.clicks, 3);
                    let hq = b.game.servers.iter().find(|s| s.id == "hq").unwrap();
                    assert_eq!(
                        hq.ice.iter().map(|p| p.uid).collect::<Vec<_>>(),
                        if accept { vec![card] } else { vec![] }
                    );
                    assert_eq!(has(&b.game.corp.hand, card), !accept);
                }
            }
        }
    }
}

#[test]
fn azmari_only_pays_for_the_type_actually_installed() {
    use Kind::*;
    for pick in [
        Some(Agenda),
        Some(Asset),
        None,
        Some(Event),
        Some(Hardware),
        Some(Ice),
        Some(Identity),
        Some(Operation),
        Some(Program),
        Some(Resource),
        Some(Upgrade),
    ] {
        let mut b = table();
        identity(&mut b, "azmari_edtech_shaping_the_future");
        let target = hand(&mut b, "cleaver");
        through(&mut b, pending);
        exact(
            &mut b,
            Action::CorpChoice(pick.map_or(Choice::Decline, Choice::Type)),
        );
        turn(&mut b, Runner);
        let bank = b.game.corp.credits;
        choose(&mut b, target);
        assert!(has(&b.game.rig, target));
        assert_eq!(
            b.game.corp.credits,
            bank + if pick == Some(Program) { 2 } else { 0 }
        );
    }
}

#[test]
fn end_of_turn_advancements_charge_only_the_optional_pt_payment() {
    for (print, advancement, price) in [
        ("pt_untaian_lifes_building_blocks", 1, 1),
        ("sso_industries_fueling_innovation", 2, 0),
    ] {
        for accept in [true, false] {
            let mut b = table();
            let wall = install(&mut b, "ice_wall", "hq");
            let faceup = install(&mut b, "oaktown_renovation", "new");
            assert!(b.game.piece(faceup).unwrap().faceup);
            b.game.corp.deck.append(&mut b.game.corp.hand);
            identity(&mut b, print);
            start(&mut b, Corp);
            through(&mut b, |b| pending(b) && offered(b, wall));
            let bank = b.game.corp.credits;
            optional(&mut b, wall, accept);
            assert_eq!(
                b.game.piece(wall).unwrap().advancement,
                if accept { advancement } else { 0 }
            );
            assert_eq!(b.game.corp.credits, bank - if accept { price } else { 0 });
        }
    }
}

#[test]
fn discarding_to_hand_size_precedes_the_optional_install_or_draw() {
    for (print, draw) in [
        ("magdalene_keino_chemutai_cryptarchitect", false),
        ("lat_ethical_freelancer", true),
    ] {
        for take in [true, false] {
            let mut b = table();
            let target = hand(&mut b, "cleaver");
            identity(&mut b, print);
            start(&mut b, Runner);
            through(&mut b, |b| b.game.phase == Phase::Discard);
            exact(&mut b, Action::Discard(target));
            through(&mut b, pending);
            if draw {
                boolean(&mut b, take);
            } else {
                optional(&mut b, target, take);
            }
            assert!(has(
                if take && !draw {
                    &b.game.rig
                } else {
                    &b.game.runner.discard
                },
                target
            ));
            assert_eq!(b.game.runner.hand.len(), 5 + usize::from(take && draw));
        }
    }
}

#[test]
fn muslihat_can_leave_the_breaker_on_the_stack_or_take_it() {
    for draw in [true, false] {
        let mut b = table();
        identity(&mut b, "muslihat_multifarious_marketeer");
        let t = top(&mut b, "cleaver");
        runner_opening(&mut b);
        through(&mut b, pending);
        boolean(&mut b, draw);
        assert_eq!(revealed(&b).contains(&id("cleaver").unwrap()), draw);
        assert!(has(
            if draw {
                &b.game.runner.hand
            } else {
                &b.game.runner.deck
            },
            t
        ));
    }
}

#[test]
fn ayla_retrieves_the_chosen_copy_after_returning_two_to_the_stack() {
    let mut b = deal("ayla", "ayla_bios_rahim_simulant_specialist", "starter");
    for _ in 0..2 {
        b.choose_index(0, None);
    }
    start(&mut b, Runner);
    let me = b.game.runner.identity.uid;
    let card = b.game.hosted[1].uid;
    choose(&mut b, me);
    choose(&mut b, card);
    assert!(has(&b.game.runner.hand, card));
    assert_eq!(
        b.game.hosted.iter().filter(|p| p.host == Some(me)).count(),
        3
    );
}

#[test]
fn mako_can_spend_the_fourth_counter_or_retain_all_five_events() {
    for play in [true, false] {
        let mut b = deal(
            "mako",
            "reboot_mako_shuusei_black_sheep",
            "history:reboot-new_normal:",
        );
        let event = id("reboot_market_disruption").unwrap();
        exact(&mut b, Action::Name(event));
        for _ in 0..4 {
            b.choose_index(0, None);
        }
        let target = b.game.hosted.iter().find(|p| p.id == event).unwrap().uid;
        b.game.runner.identity.virus = 3;
        run(&mut b, "archives");
        through(&mut b, |b| offered(b, target));
        let bank = b.game.corp.credits;
        optional(&mut b, target, play);
        assert_eq!(b.game.hosted.len(), if play { 4 } else { 5 });
        assert_eq!(b.game.runner.identity.virus, if play { 0 } else { 4 });
        assert_eq!(b.game.corp.credits, bank - if play { 2 } else { 0 });
    }
}

#[test]
fn adam_installs_only_the_three_remaining_directives() {
    let mut b = deal("adam", "adam_compulsive_hacker", "starter");
    let omitted = id("neutralize_all_threats").unwrap();
    exact(&mut b, Action::Name(omitted));
    turn(&mut b, Corp);
    assert_eq!(b.game.rig.len(), 3);
    assert!(b.game.rig.iter().all(|p| p.id != omitted));
}

#[test]
fn biotech_keeps_the_facility_secret_until_flipped_and_resolves_its_effect() {
    for n in 1..=3 {
        let mut b = table();
        let target = install(&mut b, "offworld_office", "new");
        install(&mut b, "ice_wall", "rd");
        let old = discard(&mut b, "hedge_fund");
        let me = identity(&mut b, "jinteki_biotech_life_imagined");
        through(&mut b, pending);
        assert_eq!(b.game.actions().len(), 3);
        exact(&mut b, Action::CorpChoice(Choice::Amount(n)));
        turn(&mut b, Corp);
        let before = frame(&b, Runner);
        for seat in [Corp, Runner] {
            let view = frame(&b, seat);
            let choices = view["choices"].as_array().into_iter().flatten();
            assert_eq!(
                choices
                    .into_iter()
                    .any(|choice| choice["id"] == "jinteki_biotech_life_imagined"),
                seat == Corp
            );
        }
        assert_eq!(
            before["corp"]["identity"]["id"],
            "jinteki_biotech_life_imagined"
        );
        assert!(before["corp"]["identity"]["face"].is_null());
        choose(&mut b, me);
        assert_eq!(b.game.corp.clicks, 0);
        assert_eq!(b.game.corp.identity.face, n as u8);
        assert_eq!(frame(&b, Runner)["corp"]["identity"]["face"], n);
        if n == 3 {
            choose(&mut b, target);
        }
        assert_eq!(b.game.runner.hand.len(), if n == 1 { 3 } else { 5 });
        assert!(has(
            if n == 2 {
                &b.game.corp.deck
            } else {
                &b.game.corp.discard
            },
            old
        ));
        assert_eq!(
            b.game.piece(target).unwrap().advancement,
            if n == 3 { 4 } else { 0 }
        );
    }
}

#[test]
fn grndl_and_valencia_stack_bad_publicity_on_the_corp() {
    let mut b = table();
    identity(&mut b, "grndl_power_unleashed");
    identity(&mut b, "valencia_estevez_the_angel_of_cayambe");
    turn(&mut b, Corp);
    assert_eq!(b.game.bad_pub, 2);
    assert_eq!(b.game.corp.credits, 10);
}

#[test]
fn runner_start_checks_the_top_cards_mark_grip_size_or_score_deficit() {
    for print in [
        "maxx_maximum_punk_rock",
        "nyusha_sable_sintashta_symphonic_prodigy",
        "nathaniel_gnat_hall_one_of_a_kind",
        "iain_stirling_retired_spook",
    ] {
        let mut b = table();
        identity(&mut b, print);
        if print.starts_with("iain") {
            let mut office = copy(&mut b, "offworld_office");
            office.faceup = true;
            b.game.corp.scored.push(office);
            b.game.corp.points = 2;
        }
        if print.starts_with("nathaniel") {
            b.game.runner.deck.extend(b.game.runner.hand.drain(2..));
        }
        let top = b.game.runner.deck[..3]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        start(&mut b, Runner);
        if print.starts_with("maxx") {
            assert!(has(&b.game.runner.discard, top[0]));
            assert!(has(&b.game.runner.discard, top[1]));
            assert!(has(&b.game.runner.hand, top[2]));
        } else if print.starts_with("nyusha") {
            let mark = b.game.runner_state.this_turn.mark.clone().unwrap();
            assert!(matches!(mark.as_str(), "archives" | "hq" | "rd"));
            b.run(&mark);
            success(&mut b, &mark);
            assert_eq!(b.game.runner.clicks, 4);
        } else {
            assert_eq!(
                b.game.runner.credits,
                if print.starts_with("iain") { 7 } else { 6 }
            );
        }
    }
}

#[test]
fn sync_spends_a_second_click_while_earth_station_resets_on_hq_success() {
    for print in [
        "earth_station_sea_headquarters",
        "sync_everything_everywhere",
    ] {
        let mut b = table();
        let me = identity(&mut b, print);
        start(&mut b, Corp);
        choose(&mut b, me);
        assert_ne!(b.game.corp.identity.face, 0);
        assert_eq!(b.game.corp.clicks, 2);
        if print.starts_with("sync") {
            choose(&mut b, me);
            assert_eq!(b.game.corp.clicks, 1);
        } else {
            turn(&mut b, Runner);
            b.run("hq");
            success(&mut b, "hq");
            assert_eq!(b.game.runner.credits, 5);
        }
        assert_eq!(b.game.corp.identity.face, 0);
    }
}

#[test]
fn restoring_humanity_and_hoshiko_have_independent_end_conditions() {
    let mut b = table();
    identity(&mut b, "jinteki_restoring_humanity");
    identity(&mut b, "hoshiko_shiro_untold_protagonist");
    top(&mut b, "hedge_fund");
    run(&mut b, "rd");
    turn(&mut b, Corp);
    assert_ne!(b.game.runner.identity.face, 0);
    assert_eq!(b.game.runner.credits, 10);
    turn(&mut b, Runner);
    assert!(b.game.corp.discard.iter().any(|p| !p.faceup));
    assert_eq!(b.game.corp.credits, 9);
    assert_eq!(b.game.runner.hand.len(), 6);
    assert_eq!(b.game.runner.credits, 9);
}

#[test]
fn nebula_refunds_the_following_operation_click_until_hq_success() {
    let mut b = table();
    let me = identity(&mut b, "nebula_talent_management_making_stars");
    let second = top(&mut b, "hedge_fund");
    let first = top(&mut b, "hedge_fund");
    start(&mut b, Corp);
    choose(&mut b, first);
    turn(&mut b, Runner);
    assert_ne!(b.game.piece(me).unwrap().face, 0);
    assert_eq!(b.game.corp.credits, 12);
    turn(&mut b, Corp);
    choose(&mut b, second);
    assert_eq!(b.game.corp.clicks, 3);
    turn(&mut b, Runner);
    b.run("hq");
    success(&mut b, "hq");
    assert_eq!(b.game.corp.identity.face, 0);
}
