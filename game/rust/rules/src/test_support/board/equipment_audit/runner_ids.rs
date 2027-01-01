use super::*;

fn optional_prompt(b: &Board) -> bool {
    matches!(b.game.phase, Phase::Choice | Phase::Runner)
        || b.game.actions().contains(&Action::Answer(true))
}

// IdentityOptional:99
#[test]
fn argus_can_inflict_two_meat_damage_in_place_of_a_tag_on_atlas() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "argus_security_protection_guaranteed");
    let grip = b.game.runner.hand.len();
    let card = top(&mut b, "project_atlas");
    active(&mut b, Runner);
    b.run("rd");
    steal(&mut b);
    through(&mut b, optional_prompt);
    boolean(&mut b, false);
    assert!(has(&b.game.runner.scored, card));
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.runner.hand.len(), grip - 2);
}

// IdentityOptional:351
#[test]
fn null_can_save_the_grip_card_and_reduction_for_a_later_encounter() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "null_whistleblower");
    let wall = live(&mut b, "wall_of_thorns", "rd");
    let cost = hand(&mut b, "sure_gamble");
    let before = run::strength(&b.game, wall).unwrap();
    b.hold(Runner, "encounter-ice");
    for take in [false, true] {
        active(&mut b, Runner);
        b.run("rd");
        through(&mut b, |b| offered(b, cost));
        if take {
            choose(&mut b, cost);
        } else {
            identity::decline(&mut b);
        }
        assert_eq!(
            run::strength(&b.game, wall),
            Some(before - if take { 2 } else { 0 })
        );
        assert!(has(
            if take {
                &b.game.runner.discard
            } else {
                &b.game.runner.hand
            },
            cost
        ));
        if !take {
            finish(&mut b);
        }
    }
}

// IdentityOptional:367
#[test]
fn nero_can_take_one_success_before_jacking_out_from_the_same_sentry() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "nero_severn_information_broker");
    live(&mut b, "shadow", "rd");
    top(&mut b, "hedge_fund");
    for jack in [false, true] {
        active(&mut b, Runner);
        b.run("rd");
        through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
        boolean(&mut b, jack);
        finish(&mut b);
        assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
    }
}

// IdentityOptional:379
#[test]
fn akiko_only_reaches_atlas_if_the_private_bids_match() {
    for corp in [1, 2] {
        let mut b = fixture(Runner);
        set_identity(&mut b, "akiko_nisei_head_case");
        let second = top(&mut b, "project_atlas");
        top(&mut b, "ice_wall");
        active(&mut b, Runner);
        b.run("rd");
        through(&mut b, |b| b.game.actions().contains(&Action::Bid(0)));
        for _ in 0..2 {
            let bid = if b.game.side == Corp { corp } else { 2 };
            choose_action(&mut b, Action::Bid(bid));
        }
        if corp == 2 {
            steal(&mut b);
        }
        finish(&mut b);
        assert_eq!(b.game.runner.credits, 3);
        assert_eq!(b.game.corp.credits, 5 - corp);
        assert_eq!(has(&b.game.runner.scored, second), corp == 2);
    }
}

// IdentityOptional:393
#[test]
fn omar_redirects_success_and_the_theft_to_hq() {
    let mut b = fixture(Runner);
    let source = set_identity(&mut b, "omar_keung_conspiracy_theorist");
    b.game.corp.deck.append(&mut b.game.corp.hand);
    let stolen = hand(&mut b, "hostile_takeover");
    let untouched = identity::discard(&mut b, "project_atlas");
    activate(&mut b, source);
    during(&mut b, |a| a["server"] == "hq" || a["mode"] == "hq");
    steal(&mut b);
    finish(&mut b);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert!(has(&b.game.runner.scored, stolen));
    assert!(has(&b.game.corp.discard, untouched));
}

// IdentityOptional:409
#[test]
fn mercury_and_zahya_can_wait_for_a_second_run_to_take_the_bonus() {
    for print in [
        "mercury_chrome_libertador",
        "zahya_sadeghi_versatile_smuggler",
    ] {
        let mut b = fixture(Runner);
        set_identity(&mut b, print);
        let second = top(&mut b, "project_atlas");
        top(&mut b, "hedge_fund");
        for take in [false, true] {
            active(&mut b, Runner);
            b.run("rd");
            through(&mut b, optional_prompt);
            boolean(&mut b, take);
            if take && print.starts_with("mercury") {
                steal(&mut b);
            }
            finish(&mut b);
            if !take {
                assert!(has(&b.game.corp.deck, second));
                assert_eq!(b.game.runner.credits, 5);
                assert_eq!(b.accesses, ["rd"]);
            }
        }
        assert_eq!(
            has(&b.game.runner.scored, second),
            print.starts_with("mercury")
        );
        assert_eq!(
            b.game.runner.credits,
            5 + i16::from(print.starts_with("zahya"))
        );
    }
}

// IdentityOptional:425
#[test]
fn mti_can_defer_the_install_to_the_second_archives_run() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "mti_mwekundu_life_improved");
    let wall = hand(&mut b, "ice_wall");
    for take in [false, true] {
        active(&mut b, Runner);
        b.run("archives");
        through(&mut b, |b| offered(b, wall));
        let observation = b.game.observe(Corp, &b.game.actions()).unwrap();
        assert!(
            observation
                .offers
                .iter()
                .any(|offer| offer.mode.as_deref() == Some("decline") && offer.answer.is_none())
        );
        if take {
            choose(&mut b, wall);
            assert!(installed(&b, wall));
            assert_eq!(site(&b, wall), "archives");
        } else {
            b.choose(|a| {
                a["mode"] == "decline" && a["defaultDecline"] == true && a.get("answer").is_none()
            });
            finish(&mut b);
            assert!(has(&b.game.corp.hand, wall));
        }
    }
}

// IdentityOptional:437
#[test]
fn hayley_and_khan_can_pass_without_paying_for_mimic() {
    for print in ["hayley_kaplan_universal_scholar", "khan_savvy_skiptracer"] {
        let mut b = fixture(Runner);
        set_identity(&mut b, print);
        let extra = hand(&mut b, "mimic");
        install(&mut b, "ice_wall", "archives");
        if print.starts_with("hayley") {
            rig(&mut b, "datasucker");
        } else {
            active(&mut b, Runner);
            b.run("archives");
        }
        through(&mut b, |b| offered(b, extra));
        identity::decline(&mut b);
        finish(&mut b);
        assert!(has(&b.game.runner.hand, extra));
        assert_eq!(b.game.runner.credits, 5);
    }
}

// IdentityOptional:453
#[test]
fn passing_the_first_hq_opportunity_never_discloses_the_wall_on_rd() {
    for print in [
        "laramy_fisk_savvy_investor",
        "pravdivost_consulting_political_solutions",
        "steve_cambridge_master_grifter",
        "silhouette_stealth_operative",
    ] {
        let mut b = fixture(Runner);
        set_identity(&mut b, print);
        let wall = install(&mut b, "ice_wall", "rd");
        let first = identity::discard(&mut b, "sure_gamble");
        let second = identity::discard(&mut b, "cleaver");
        b.game.corp.deck.append(&mut b.game.corp.hand);
        hand(&mut b, "hedge_fund");
        active(&mut b, Runner);
        b.run("hq");
        through(&mut b, optional_prompt);
        identity::decline(&mut b);
        finish(&mut b);
        assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
        assert_eq!(b.game.corp.hand.len(), 1);
        assert!(has(&b.game.runner.discard, first) && has(&b.game.runner.discard, second));
        assert_eq!(piece(&b, wall).advancement, 0);
        assert!(!piece(&b, wall).runner_seen);
        assert!(!b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id("ice_wall").unwrap()))));
    }
}

// IdentityOptional:472
#[test]
fn esa_may_decline_or_sabotage_two_from_rd_after_core_damage() {
    for sabotage in [false, true] {
        let mut b = fixture(Runner);
        set_identity(&mut b, "esa_afontov_eco_insurrectionist");
        let top = [b.game.corp.deck[0].uid, b.game.corp.deck[1].uid];
        let grip = b.game.runner.hand.len();
        let hq = b.game.corp.hand.len();
        b.game.damage(1, Damage::Core).unwrap();
        settle(&mut b);
        boolean(&mut b, sabotage);
        if sabotage {
            identity::decline(&mut b);
        }
        assert_eq!(b.game.runner.core, 1);
        assert_eq!(b.game.runner.hand.len(), grip - usize::from(!sabotage));
        assert_eq!(b.game.corp.hand.len(), hq);
        for uid in top {
            assert!(has(
                if sabotage {
                    &b.game.corp.discard
                } else {
                    &b.game.corp.deck
                },
                uid
            ));
        }
    }
}

// IdentityOptional:487
#[test]
fn full_memory_does_not_force_dewi_to_flip_on_the_first_run() {
    let mut b = fixture(Runner);
    let me = set_identity(&mut b, "dewi_subrotoputri_pedagogical_dhalang");
    for card in ["unity", "cleaver", "leech", "fermenter"] {
        rig(&mut b, card);
    }
    let before = b.game.runner.credits;
    for take in [false, true] {
        active(&mut b, Runner);
        b.run("archives");
        through(&mut b, |b| offered(b, me) || optional_prompt(b));
        if offered(&b, me) {
            choose(&mut b, me);
        }
        boolean(&mut b, take);
        finish(&mut b);
        assert_eq!(piece(&b, me).face, u8::from(take));
        assert_eq!(b.game.runner.credits, before + i16::from(take));
    }
}

// IdentityOptional:501
#[test]
fn lat_can_keep_matched_hands_and_magdalene_can_leave_the_discarded_program() {
    let mut b = fixture(Runner);
    let lat = set_identity(&mut b, "lat_ethical_freelancer");
    assert_eq!(b.game.runner.hand.len(), b.game.corp.hand.len());
    trigger(&mut b, lat, crate::Event::DiscardEnded);
    identity::decline(&mut b);
    assert_eq!(b.game.runner.hand.len(), b.game.corp.hand.len());
    set_identity(&mut b, "magdalene_keino_chemutai_cryptarchitect");
    let spare = hand(&mut b, "cleaver");
    b.game.discard_step().unwrap();
    choose_action(&mut b, Action::Discard(spare));
    assert!(offered(&b, spare));
    identity::decline(&mut b);
    assert!(has(&b.game.runner.discard, spare));
    assert_eq!(b.game.runner.credits, 5);
}

// IdentityOptional:516
#[test]
fn kabonesa_can_pay_and_shuffle_even_with_an_available_breaker() {
    let mut b = fixture(Runner);
    let me = set_identity(&mut b, "kabonesa_wu_netspace_thrillseeker");
    let prog = top(&mut b, "cleaver");
    let before = b.game.uid(prog);
    activate(&mut b, me);
    assert!(offered(&b, prog));
    identity::decline(&mut b);
    assert!(b.game.rig.is_empty());
    assert_eq!(b.game.runner.credits, 5);
    assert_eq!(b.game.runner.clicks, 3);
    assert!(has(&b.game.runner.deck, prog));
    assert_ne!(b.game.uid(prog), before);
}

// IdentityOptional:542
#[test]
fn thunderbolts_extra_subroutine_can_end_the_run_while_cleaver_stays_installed() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "thunderbolt_armaments_peace_through_power");
    let ice = install(&mut b, "neural_katana", "rd");
    let prog = rig(&mut b, "cleaver");
    active(&mut b, Runner);
    b.run("rd");
    let handle = b.game.uid(ice);
    during(&mut b, |a| a["kind"] == "rez" && a["card"] == handle);
    through(&mut b, |b| {
        offered(b, prog) && !b.game.actions().contains(&Action::Continue)
    });
    identity::decline(&mut b);
    finish(&mut b);
    assert!(piece(&b, ice).rezzed);
    assert!(b.game.this_turn.successful.is_empty());
    assert!(installed(&b, prog));
    assert_eq!(b.game.runner.hand.len(), 2);
}

// IdentityOptional:555
#[test]
fn pass_on_charge_and_discounted_resource_installs_as_the_cause_resolves() {
    for print in [
        "captain_padma_isbister_intrepid_explorer",
        "barry_baz_wong_tri_maf_veteran",
        "sebastiao_souza_pessoa_activist_organizer",
    ] {
        let mut b = fixture(Runner);
        set_identity(&mut b, print);
        let t = install(&mut b, "anoetic_void", "hq");
        let power = rig(&mut b, "unity");
        edit(&mut b, power).power = 1;
        let spare = hand(&mut b, "kati_jones");
        let wall = install(&mut b, "ice_wall", "hq");
        top(&mut b, "hedge_fund");
        if print.starts_with("captain") {
            active(&mut b, Runner);
            b.run("rd");
        } else if print.starts_with("barry") {
            b.game.rez(wall, 1).unwrap();
            settle(&mut b);
        } else {
            b.game.tag_from(t, 1).unwrap();
            settle(&mut b);
        }
        through(&mut b, |b| {
            offered(
                b,
                if print.starts_with("captain") {
                    power
                } else {
                    spare
                },
            )
        });
        identity::decline(&mut b);
        finish(&mut b);
        assert_eq!(piece(&b, power).power, 1);
        assert!(has(&b.game.runner.hand, spare));
        assert_eq!(b.game.runner.credits, 5);
        assert_eq!(
            b.game.runner.tags,
            u16::from(print.starts_with("sebastiao"))
        );
    }
}
