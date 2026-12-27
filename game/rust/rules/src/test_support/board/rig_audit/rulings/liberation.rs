use super::*;

// Liberation:22
#[test]
fn attacking_hq_with_beatriz_and_wake_satisfies_amelia_but_not_conduit() {
    ruling!(
        [844, 845, 1011],
        "Beatriz and WAKE access R&D three times on HQ for Amelia but not Conduit"
    );
    let mut b = fixture(Runner);
    let run = put(&mut b, "beatriz_friere_gonzalez");
    let conduit = put(&mut b, "conduit");
    hand(&mut b, "sure_gamble");
    let wake = put(&mut b, "wake_implant_v2a_jrj");
    let amelia = put(&mut b, "amelia_earhart");
    deck(&mut b, "hedge_fund", 4);
    ability(&mut b, run);
    assert_eq!(
        vantage::finish_central(&mut b, &[Number(1), Branch(true)], "rd"),
        3
    );
    assert_eq!(piece(&b, amelia).power, 1);
    assert_eq!(piece(&b, wake).power, 0);
    assert_eq!(piece(&b, conduit).virus, 0);
    assert!(successful(&b, "hq") && b.game.breached.iter().any(|s| s == "rd"));
}

// Liberation:37
#[test]
fn a_blanked_trojan_but_not_a_virus_is_returnable_by_urban_art() {
    ruling!(
        [846, 847],
        "Urban Art accepts a blanked non-virus trojan on ice (Magnet fixture)"
    );
    let mut b = fixture(Runner);
    let ice = live(&mut b, "palisade", "hq");
    let art = put(&mut b, "urban_art_vernissage");
    let trojan = put(&mut b, "monkeywrench");
    let virus = put(&mut b, "botulus");
    b.game.runner_state.muted.push((trojan, b.game.serial));
    assert_eq!(piece(&b, trojan).host, Some(ice));
    start(&mut b);
    until(&mut b, &[Card(art), Branch(true)], |b| {
        offered(b, trojan).is_some()
    });
    assert!(offered(&b, virus).is_none());
    take(&mut b, trojan);
    complete(&mut b, &[]);
    assert_eq!(piece(&b, art).credits, 2);
    assert!(has(&b.game.runner.hand, trojan));
}

// Liberation:54
#[test]
fn strike_fund_pays_for_a_trash_before_a_discounted_install_and_not_for_a_discard() {
    ruling!(
        [849, 851, 852],
        "Strike Fund pays between trash and next instruction, never for a discard (Labor Rights and Patchwork fixtures)"
    );
    let mut b = fixture(Runner);
    let fund = discard(&mut b, "strike_fund");
    let program = hand(&mut b, "cleaver");
    assert_eq!(b.game.runner.credits, 20);
    let p = b.game.runner.discard.pop().unwrap();
    b.game.runner.deck.push(p);
    b.game.trash_by(Runner, fund).unwrap();
    settle(&mut b);
    complete(&mut b, &[Answer(true)]);
    assert_eq!(b.game.runner.credits, 22);
    let p = b.game.take(fund).unwrap();
    b.game.runner.deck.push(p);
    b.game.shuffle(Runner);
    b.game.draw(Runner, 1).unwrap();
    assert!(has(&b.game.runner.hand, fund));
    b.game.runner.credits = 0;
    b.game.trash_by(Runner, fund).unwrap();
    settle(&mut b);
    complete(&mut b, &[Answer(true)]);
    b.game.runner_state.offer_install_discount(2);
    let install = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..}if *uid==program))
        .unwrap();
    exact(&mut b, install);
    complete(&mut b, &[Answer(true)]);
    assert!(installed(&b, program));
    assert_eq!(b.game.runner.credits, 1);
}

// Liberation:73
#[test]
fn archives_is_the_attacked_server_for_extra_rd_accesses_and_the_campus() {
    ruling!(
        [867, 869, 1342],
        "Archives attack grants Eru and Mercury accesses in R&D and activates the Archives campus (Divide and Conquer fixture)"
    );
    for direct in [true, false] {
        let mut b = fixture(Runner);
        let source = put(&mut b, "eru_ayase_pessoa");
        identity(&mut b, "mercury_chrome_libertador");
        let campus = identity(&mut b, "melies_u_only_the_brightest");
        b.game.secret_server = Some(Central::Archives);
        scored(&mut b, "send_a_message", Runner);
        deck(&mut b, "hedge_fund", 4);
        if direct {
            ability(&mut b, source);
        } else {
            run::start(&mut b.game, "archives", None, trace7_cards::Run::ANY).unwrap();
            b.game.begin_recording();
            // Divide and Conquer grants an extra breach within the Archives attack.
            run::additional_breach(&mut b.game, "rd").unwrap();
            settle(&mut b);
        }
        assert_eq!(
            vantage::finish_central(&mut b, &[Branch(true), Answer(true), Mode("draw")], "rd"),
            3,
            "{direct}"
        );
        if direct {
            assert_eq!(piece(&b, campus).face, 3);
            assert_eq!(b.game.corp.hand.len(), 1);
        }
    }
}

// Liberation:98
#[test]
fn hannah_gives_no_tag_for_a_vanished_remote_and_can_cash_out_untagged() {
    ruling!(
        [871, 873],
        "Hannah takes no tag when the remote vanishes and can cash out untagged"
    );
    let mut b = fixture(Runner);
    let hannah = put(&mut b, "hannah_wheels_pilintra");
    let nico = live(&mut b, "nico_campaign", "new");
    let remote = site(&b, nico);
    b.hold(Runner, "approachServer");
    ability(&mut b, hannah);
    until(&mut b, &[Site(&remote)], |b| b.game.run.is_some());
    b.game.trash_by(Corp, nico).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.tags, 0);
    assert!(b.game.successful.is_empty());
    ability(&mut b, hannah);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, hannah));
    assert_eq!(b.game.runner.clicks, 4);
}

// Liberation:116
#[test]
fn shelter_mills_the_last_card_with_no_draw_left() {
    ruling!(
        [874],
        "Shelter can mill the last stack card even when the later draw will be empty"
    );
    let mut b = fixture(Corp);
    put(&mut b, "lago_paranoa_shelter");
    let fund = top(&mut b, "strike_fund");
    install(&mut b, "nico_campaign", "new");
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert!(has(&b.game.runner.discard, fund));
    assert_eq!(b.game.runner.credits, 22);
}

fn rez(b: &mut Board, target: Uid) {
    let rez = |a: &Action| matches!(a,Action::Rez{uid,..}if *uid==target);
    until(b, &[], |b| b.game.actions().iter().any(rez));
    exact(b, b.game.actions().into_iter().find(rez).unwrap());
}

// Liberation:124
#[test]
fn ozetti_cannot_discount_its_own_rez_at_threat_four() {
    ruling!([887], "Ozetti cannot discount its own rez at threat four");
    let mut b = fixture(Corp);
    b.game.runner.points = 4;
    let target = install(&mut b, "vovo_ozetti", "hq");
    rez(&mut b, target);
    assert_eq!(b.game.corp.credits, 19);
}

// Liberation:132
#[test]
fn armed_asset_counts_distinct_faceup_types_and_digital_life_excludes_itself() {
    ruling!(
        [898, 929],
        "Armed Asset counts five distinct faceup types and Digital Life excludes itself"
    );
    let mut b = fixture(Corp);
    for print in [
        "offworld_office",
        "nico_campaign",
        "palisade",
        "hedge_fund",
        "hedge_fund",
        "perfect_recall",
    ] {
        let id = archived(&mut b, print);
        edit(&mut b, id).faceup = true;
    }
    cast(&mut b, "armed_asset_protection", &[]);
    assert_eq!(b.game.corp.credits, 28);
    grip(&mut b, "hedge_fund", 4);
    cast(&mut b, "your_digital_life", &[]);
    assert_eq!(b.game.corp.credits, 30);
}

// Liberation:149
#[test]
fn pivot_permits_an_operation_not_expend_and_its_granted_play_is_not_an_action() {
    ruling!(
        [899, 900],
        "Pivot can play an operation but is a single action and offers no expend ability"
    );
    let mut b = fixture(Corp);
    live(&mut b, "wage_workers", "new");
    scored(&mut b, "send_a_message", Runner);
    let pivot = hand(&mut b, "pivot");
    let expend = hand(&mut b, "slash_and_burn_agriculture");
    deck(&mut b, "hedge_fund", 3);
    b.game.repeats = Some(Vec::new());
    complete(&mut b, &[]);
    play(&mut b, pivot);
    let mut plays = vec![];
    let mut chose = false;
    for _ in 0..24 {
        for event in &b.game.activity().events {
            if let Occurrence::Played { card, .. } = event.fact {
                plays.push(card.uid);
            }
        }
        if done(&b) {
            break;
        }
        let a = b.game.actions();
        assert!(
            !a.iter()
                .any(|a| matches!(a,Action::Ability{uid,..}if *uid==expend))
        );
        if let Some(q) = a.iter().find_map(|a| match a {
            Action::Select(uid) if piece(&b, *uid).id.name() == "hedge_fund" => Some(*uid),
            _ => None,
        }) {
            chose = true;
            exact(&mut b, Action::Select(q));
        } else {
            step(&mut b, &[Print("hedge_fund"), Branch(true)]);
        }
    }
    assert!(done(&b) && chose);
    assert_eq!(b.game.action_count(), 1);
    assert_eq!(plays.len(), 2);
    assert_eq!(plays[0], pivot);
    assert_eq!(piece(&b, plays[1]).id.name(), "hedge_fund");
}

// Liberation:169
#[test]
fn angelique_can_expend_from_hq_or_rez_at_approach_server_and_damage_on_access() {
    ruling!(
        [901, 902],
        "Angelique expends from HQ or rezzes in the last approach window before damaging on access"
    );
    let mut b = fixture(Corp);
    let expend = hand(&mut b, "angelique_garza_correa");
    scored(&mut b, "send_a_message", Runner);
    grip(&mut b, "sure_gamble", 4);
    ability(&mut b, expend);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), 3);
    let ambush = install(&mut b, "angelique_garza_correa", "hq");
    complete(&mut b, &[]);
    action(&mut b, Runner);
    b.run("hq");
    until(&mut b, &[], |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::ApproachServer)
    });
    rez(&mut b, ambush);
    complete(&mut b, &[Card(ambush), Branch(true)]);
    assert_eq!(b.game.runner.hand.len(), 1);
}

// Liberation:183
#[test]
fn tucana_splits_a_discount_and_checks_forfeiture_and_affordability_after_install() {
    ruling!(
        [903, 904, 905, 906, 1246],
        "Tucana splits the discount, resolves install before mandatory rez, forfeits if needed and reveals unaffordable ice (419 fixture)"
    );
    for (print, budget, expected) in [
        ("colossus", 4, true),
        ("colossus", 1, false),
        ("biawak", 2, true),
    ] {
        let mut b = fixture(Corp);
        let grid = live(&mut b, "tucana", "new");
        live(&mut b, "palisade", "hq");
        let ice = top(&mut b, print);
        let agenda = scored(&mut b, "offworld_office", Corp);
        b.game.corp.credits = budget;
        complete(&mut b, &[]);
        b.game.begin_recording();
        b.game.trigger(grid, Event::ScoredFromServer).unwrap();
        settle(&mut b);
        let mut installed = false;
        let mut rezzed = false;
        let mut revealed = false;
        until(
            &mut b,
            &[Card(ice), Site("hq"), Card(agenda), Branch(true)],
            |b| {
                for e in &b.game.activity().events {
                    match &e.fact {
                        Occurrence::Installed { card, .. } if card.uid == ice => {
                            assert!(!rezzed);
                            installed = true;
                        }
                        Occurrence::Rezzed { card, .. } if card.uid == ice => {
                            assert!(installed);
                            rezzed = true;
                        }
                        Occurrence::Reveal { ids, .. } if ids.contains(&piece(b, ice).id) => {
                            revealed = true
                        }
                        _ => (),
                    }
                }
                done(b)
            },
        );
        assert!(installed);
        assert_eq!((piece(&b, ice).rezzed, rezzed), (expected, expected));
        assert_eq!(b.game.corp.credits, if expected { 0 } else { 1 });
        if !expected {
            assert!(revealed);
            assert!(piece(&b.reopen(), ice).runner_seen);
        }
        if print == "biawak" {
            assert!(has(&b.game.corp.removed, agenda));
        }
    }
}

// Liberation:212
#[test]
fn reality_plus_can_fund_the_second_tag_instruction_before_oppo_ends_the_turn() {
    ruling!(
        [924, 926, 927, 928],
        "Oppo resolves two distinct tag instructions, can fund the second from Reality Plus and stays terminal (No One Home fixture)"
    );
    let mut b = fixture(Corp);
    identity(&mut b, "nbn_reality_plus");
    b.game.stolen_last_turn = true;
    b.game.interference_last_turn = true;
    b.game.runner.points = 4;
    b.game.corp.credits = 5;
    launch(&mut b, "oppo_research");
    let mut tags = vec![];
    until(&mut b, &[Branch(true)], |b| {
        for e in &b.game.activity().events {
            if let Occurrence::Tags { delta, .. } = e.fact {
                tags.push(delta)
            }
        }
        done(b)
    });
    assert_eq!(tags, [2, 2]);
    assert_eq!(
        (b.game.runner.tags, b.game.corp.credits, b.game.corp.clicks),
        (4, 0, 0)
    );
}

// Liberation:231
#[test]
fn mindscaping_can_choose_zero_damage_and_checks_the_three_tag_cap() {
    ruling!(
        [957, 958],
        "Mindscaping damage is fixed at tags capped at three and may be chosen at zero"
    );
    for n in [0, 1, 5] {
        let mut b = fixture(Corp);
        b.game.runner.tags = n;
        grip(&mut b, "cleaver", 5);
        launch(&mut b, "mindscaping");
        exact(&mut b, Action::Answer(false));
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.hand.len(), 5 - n.min(3) as usize);
    }
}

// Liberation:240
#[test]
fn a_runner_unable_to_spend_gets_one_zero_bid_option_and_a_psi_result() {
    ruling!(
        [959],
        "Adrian psi limits an opponent unable to spend credits to zero (RSVP fixture)"
    );
    let mut b = fixture(Runner);
    live(&mut b, "adrian_seis", "hq");
    complete(&mut b, &[]);
    run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    b.game.run.as_mut().unwrap().no_spend = true;
    settle(&mut b);
    let mut result = false;
    let mut bid = false;
    until(&mut b, &[Branch(true)], |b| {
        let menu = b.game.actions();
        if b.game.side == Runner && menu.contains(&Action::Bid(0)) {
            assert_eq!(menu, [Action::Bid(0)]);
            bid = true;
        }
        for e in &b.game.activity().events {
            if let Occurrence::Psi(round) = &e.fact {
                assert_eq!(round.runner, 0);
                result = true;
            }
        }
        done(b)
    });
    assert!(bid && result);
}

// Liberation:260
#[test]
fn daniela_trash_requires_two_random_cards_in_sampled_order() {
    ruling!(
        [960, 1247],
        "Charm Offensive must pay Daniela with two randomly selected grip cards in sampled order"
    );
    let mut b = fixture(Runner);
    let daniela = live(&mut b, "daniela_jorge_inacio", "hq");
    archived(&mut b, "daniela_jorge_inacio");
    top(&mut b, "sure_gamble");
    let a = hand(&mut b, "cleaver");
    let second = hand(&mut b, "carmen");
    let third = hand(&mut b, "unity");
    complete(&mut b, &[]);
    let mut matched = false;
    for _ in 0..64 {
        let mut probe = b.reopen();
        if probe.game.random(3) == 1 && probe.game.random(2) == 0 {
            matched = true;
            break;
        }
        b.game.random(2);
    }
    assert!(matched);
    let initial = b.game.random_index;
    cast(&mut b, "charm_offensive", &[Card(daniela)]);
    assert!(has(&b.game.corp.discard, daniela));
    assert_eq!(b.game.random_index, initial + 2);
    assert_eq!(
        b.game
            .runner
            .deck
            .iter()
            .skip(1)
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [second, third]
    );
    assert_eq!(
        b.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [a]
    );
}

// Liberation:279
#[test]
fn eye_for_an_eye_trashes_multiple_operations_without_printed_costs() {
    ruling!(
        [982, 983],
        "Eye for an Eye trashes multiple accessed operations without a printed trash cost"
    );
    let mut b = fixture(Runner);
    grip(&mut b, "sure_gamble", 2);
    grip(&mut b, "hedge_fund", 2);
    launch(&mut b, "eye_for_an_eye");
    for _ in 0..64 {
        if done(&b) {
            break;
        }
        if let Some(a) = b
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Encounter(AccessChoice::TrashWithGrip { .. })))
        {
            exact(&mut b, a);
        } else {
            step(&mut b, &[Mode("trash"), Branch(true)]);
        }
    }
    assert!(done(&b));
    assert_eq!(b.game.corp.discard.len(), 2);
    assert!(b.game.runner.hand.is_empty());
}
