use super::*;
use trace7_cards::Subroutine;

#[test]
fn run_strength_grants_snapshot_even_unrezzed_ice_but_skip_later_installs() {
    let mut g = table();
    let inner = install(&mut g, "ice_wall");
    g.piece_mut(inner).unwrap().rezzed = false;
    install(&mut g, "red_tape");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    g.piece_mut(inner).unwrap().rezzed = true;
    let later = install(&mut g, "ice_wall");
    assert_eq!(strength(&g, inner), Some(4));
    assert_eq!(strength(&g, later), Some(1));
    pass(&mut g, Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(strength(&g, inner), Some(1));
}

#[test]
fn repeated_tolls_resume_at_the_next_row_and_only_offer_affordable_payments() {
    use trace7_cards::ice::Penalty;

    let mut g = table();
    install(&mut g, "pup");
    g.runner.credits = 1;
    let grip = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::IceToll);
    let pay = Encounter(Choice::Pay(1));
    let suffer = Encounter(Choice::Resolve(Penalty::NetDamage(1)));
    assert_eq!(g.actions(), [pay.clone(), suffer.clone()]);
    let mut paid = restore(&g);
    paid.apply(pay.clone()).unwrap();
    assert_eq!(active(&paid).unwrap().phase, Window::Movement);
    assert_eq!(paid.runner.credits, 0);
    assert_eq!(paid.runner.hand.len(), grip - 1);
    g.apply(suffer).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::IceToll);
    assert!(active(&g).unwrap().subs.iter().all(|s| s.fired));
    let mut resumed = restore(&g);
    resumed.apply(pay).unwrap();
    assert_eq!(active(&resumed).unwrap().phase, Window::Movement);
    assert_eq!(resumed.runner.credits, 0);
    assert_eq!(resumed.runner.hand.len(), grip - 1);
}

#[test]
fn encounter_grants_keep_their_initial_grip_count_as_damage_is_dealt() {
    let mut g = table();
    let uid = install(&mut g, "komainu");
    let count = g.runner.hand.len();
    assert!(count > 1);
    assert_eq!(live_subroutines(&g, g.piece(uid).unwrap()).count(), 0);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(live_subroutines(&g, g.piece(uid).unwrap()).count(), count);
    let mut g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.discard.len(), count);
    assert!(g.runner.hand.is_empty() && g.winner.is_none());
}

#[test]
fn rez_quotes_count_only_other_qualifying_ice_and_spend_the_quoted_cost() {
    let mut g = table();
    install(&mut g, "enigma");
    let other = install(&mut g, "ice_wall");
    let uid = install(&mut g, "reverb");
    g.piece_mut(uid).unwrap().rezzed = false;
    g.piece_mut(other).unwrap().rezzed = false;
    g.corp.credits = 3;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    g.apply(Continue).unwrap();
    let rez = Action::Rez { uid, cost: 3 };
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&rez));
    g.apply(rez).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert!(g.piece(uid).unwrap().rezzed);
}

#[test]
fn entry_tolls_restore_priority_before_firing_and_only_ask_when_affordable() {
    let mut g = table();
    install(&mut g, "data_ward");
    g.runner.credits = 3;
    let mut broke = g.clone();
    broke.runner.credits = 2;
    for game in [&mut g, &mut broke] {
        game.apply(Action::Run("hq".into())).unwrap();
    }
    pass(&mut g, Window::EncounterToll);
    let mut paid = restore(&g);
    paid.apply(Encounter(Choice::Pay(3))).unwrap();
    assert_eq!(active(&paid).unwrap().phase, Window::EncounterIce);
    assert_eq!(paid.runner.credits, 0);
    assert_eq!(paid.runner.tags, 0);
    pass(&mut paid, Window::Movement);
    pass(&mut broke, Window::EncounterIce);
    assert_eq!(broke.runner.tags, 1);
    assert_eq!(broke.runner.credits, 2);
}

#[test]
fn resolving_a_repeated_card_owned_row_keeps_the_correct_ordinal_after_recovery() {
    let mut g = table();
    install(&mut g, "errand_boy");
    let credits = g.corp.credits;
    let hand = g.corp.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    for answer in [true, false, true] {
        assert_eq!(g.side, Corp);
        assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
        g = restore(&g);
        g.apply(Action::Answer(answer)).unwrap();
    }
    assert_eq!(g.corp.credits, credits + 2);
    assert_eq!(g.corp.hand.len(), hand + 1);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn free_install_from_archives_preserves_the_discount_until_server_selection() {
    let mut g = table();
    install(&mut g, "drafter");
    let mut target = g.corp.hand.pop().unwrap();
    target.id = id("ice_wall").unwrap();
    let uid = target.uid;
    g.corp.discard.push(target);
    g.corp.credits = 0;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Fire);
    g.apply(Action::Answer(false)).unwrap();
    g.apply(Action::Select(uid)).unwrap();
    let g = restore(&g);
    assert!(g.actions().contains(&Action::Install {
        uid,
        server: Some("hq".into()),
        cost: 0,
    }));
}

#[test]
fn rez_observers_count_themselves_and_only_matching_subsequent_rezzes() {
    let mut g = table();
    let first = install(&mut g, "echo");
    let second = install(&mut g, "echo");
    let unrelated = install(&mut g, "ice_wall");
    for uid in [first, second, unrelated] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    for uid in [first, unrelated, second] {
        g.rez(uid, 0).unwrap();
        g.settle().unwrap();
    }
    for (uid, expected) in [(first, 2), (second, 1)] {
        let p = g.piece(uid).unwrap();
        assert_eq!(live_subroutines(&g, p).count(), expected);
    }
}

#[test]
fn trashing_the_stack_is_one_batch_before_the_ice_leaves_play() {
    let mut g = table();
    let uid = install(&mut g, "aimor");
    g.runner.deck.truncate(2);
    let top: Vec<_> = g.runner.deck.iter().map(|p| p.uid).collect();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    assert!(g.runner.deck.is_empty());
    assert_eq!(g.runner_state.first_trash, Some((g.serial, top)));
    assert!(g.runner.discard.iter().all(|p| p.faceup));
    assert_eq!(g.corp.discard.last().unwrap().uid, uid);
    assert_eq!(active(&g).unwrap().passed, 0);
}

#[test]
fn damage_follow_up_uses_only_the_first_card_lost_to_that_hit() {
    let mut g = table();
    let uid = install(&mut g, "diviner");
    let Subroutine::Damage(hit) = live_subroutines(&g, g.piece(uid).unwrap())
        .next()
        .unwrap()
        .instruction
    else {
        panic!("Expected a damage subroutine")
    };
    let mut report = trace7_cards::behavior::DamageReport::default();
    assert!(!hit.ends_run(&report));
    report
        .trashed
        .extend([id("jailbreak").unwrap(), id("sure_gamble").unwrap()]);
    assert!(!hit.ends_run(&report));
    report.trashed.reverse();
    assert!(hit.ends_run(&report));
}

#[test]
fn optional_install_uses_its_printed_zones_after_recovery() {
    for (ice, archives, prompt) in [
        ("scatter_field", false, "Install a card"),
        ("ansel_1_0", true, "Install from HQ or Archives?"),
    ] {
        let mut g = table();
        install(&mut g, ice);
        let mut card = g.corp.hand.pop().unwrap();
        card.id = id("nico_campaign").unwrap();
        let discard = card.uid;
        g.corp.discard.push(card);
        g.corp.hand[0].id = id("tithe").unwrap();
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Install);
        let g = restore(&g);
        let menu = g.actions();
        assert_eq!(g.side, Corp);
        assert!(menu.contains(&Action::Select(g.corp.hand[0].uid)));
        assert_eq!(menu.contains(&Action::Select(discard)), archives);
        assert!(menu.contains(&Encounter(Choice::Decline)));
        assert_eq!(crate::view::view(&g, Corp, &menu)["prompt"], prompt);
        assert!(
            crate::view::view(&g, Runner, &menu)["actions"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn installed_trash_filters_programs_and_preserves_the_pending_payout() {
    for (ice, programs_only, gain) in [("bumi_1_0", true, 0), ("tyr", false, 3)] {
        let mut g = table();
        install(&mut g, ice);
        let program = install(&mut g, "cleaver");
        let hardware = install(&mut g, "pennyshaver");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::SelectTrash);
        let mut g = restore(&g);
        let menu = g.actions();
        assert!(menu.contains(&Action::Select(program)));
        assert_eq!(menu.contains(&Action::Select(hardware)), !programs_only);
        let before = g.corp.credits;
        g.apply(Action::Select(if programs_only {
            program
        } else {
            hardware
        }))
        .unwrap();
        assert_eq!(g.corp.credits, before + gain);
    }
}

#[test]
fn mandatory_encounter_payment_resumes_without_replaying_the_encounter() {
    let mut g = table();
    install(&mut g, "tollbooth");
    g.runner.credits = 3;
    g.bad_pub = 2;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(
        g.actions(),
        [Action::Funding(2), Action::Funding(1), Action::Funding(0)]
    );
    assert_eq!(g.runner.credits, 3);
    for run_spent in [0, 2] {
        let mut paid = restore(&g);
        paid.apply(Action::Funding(run_spent)).unwrap();
        assert_eq!(paid.runner.credits, run_spent);
        assert_eq!(active(&paid).unwrap().credits, 2 - run_spent);
        assert_eq!(active(&paid).unwrap().phase, Window::EncounterIce);
        assert!(paid.funding.is_none());
        assert!(paid.actions().contains(&Continue));
    }
}

#[test]
fn unaffordable_encounter_ends_before_breaking_without_partial_payment() {
    let mut g = table();
    install(&mut g, "tollbooth");
    install(&mut g, "unity");
    g.runner.credits = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    while g.run.is_some() {
        assert!(g.actions().contains(&Continue));
        assert_ne!(active(&g).unwrap().phase, Window::EncounterIce);
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.runner.credits, 2);
}
