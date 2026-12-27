//! The alternate branches from auditAssetModes.test.ts.
use super::*;
use crate::corp_extra::orders::Choice;

#[test]
fn rex_can_remove_a_bad_publicity_on_its_third_turn() {
    let mut b = table();
    let root = live(&mut b, "rex_campaign", "new");
    b.game.bad_pub = 2;
    for _ in 0..3 {
        turn_start(&mut b, Corp);
    }
    answer(&mut b, root, false);
    assert_eq!((b.game.bad_pub, b.game.corp.credits), (1, 5));
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn clyde_can_save_the_top_card_now_and_trash_the_same_copy_later() {
    let mut b = table();
    let root = live(&mut b, "clyde_van_rite", "new");
    let top = b.game.runner.deck[0].uid;
    for pay in [true, false] {
        turn_start(&mut b, Corp);
        answer(&mut b, root, pay);
        let r = &b.game.runner;
        assert_eq!(r.credits, 4);
        assert_eq!(has(&r.deck, top), pay);
        assert_eq!(has(&r.discard, top), !pay);
    }
}

#[test]
fn a_second_rezzed_asset_limits_wall_to_wall_to_just_the_advance() {
    let mut b = table();
    let ice = install(&mut b, "palisade", "rd");
    let root = live(&mut b, "wall_to_wall", "new");
    live(&mut b, "cybernetics_court", "new");
    let first = b.game.corp.deck[0].uid;
    turn_start(&mut b, Corp);
    b.choose(|a| a["mode"] == "advance");
    if offered(&b, ice) {
        select(&mut b, root, ice);
    }
    finish(&mut b);
    assert_eq!(piece(&b, ice).advancement, 1);
    assert!(has(&b.game.corp.deck, first));
    assert_eq!(b.game.corp.credits, 5);
}

#[test]
fn an_incorrect_coverage_guess_is_a_private_look_and_pays_nothing() {
    ruling!(
        [913, 914],
        "Balanced Coverage allows wrong-side types, credits require public reveal"
    );
    let mut b = table();
    live(&mut b, "balanced_coverage", "new");
    let first = b.game.corp.deck[0].uid;
    turn_start(&mut b, Corp);
    choose_action(
        &mut b,
        Action::CorpChoice(Choice::Predict(crate::Kind::Resource)),
    );
    private_top(&b, Corp, first);
    assert_eq!(b.game.corp.credits, 5);
}

#[test]
fn cohort_can_reveal_its_own_prior_discard_for_an_advancement() {
    let mut b = table();
    let root = live(&mut b, "cohort_guidance_program", "new");
    let card = hand(&mut b, "hedge_fund");
    let first = b.game.corp.deck[0].uid;
    turn_start(&mut b, Corp);
    select(&mut b, root, card);
    assert!(has(&b.game.corp.discard, card) && !piece(&b, card).faceup);
    assert!(has(&b.game.corp.hand, first));
    assert_eq!(b.game.corp.credits, 7);
    turn_start(&mut b, Corp);
    select(&mut b, root, card);
    if offered(&b, root) {
        select(&mut b, root, root);
    }
    assert!(piece(&b, card).faceup);
    assert_eq!((piece(&b, root).advancement, b.game.corp.credits), (1, 7));
}

#[test]
fn paying_for_shi_kyu_in_archives_can_deal_damage_without_changing_the_score() {
    let mut b = table();
    let trap = archived(&mut b, "shi_kyu");
    runner(&mut b);
    b.run("archives");
    amount(&mut b, trap, 3);
    answer(&mut b, trap, true);
    finish(&mut b);
    assert_eq!(
        (
            b.game.corp.credits,
            b.game.runner.hand.len(),
            b.game.runner.points
        ),
        (2, 2, 0)
    );
    assert!(has(&b.game.corp.discard, trap));
}

#[test]
fn taking_two_news_team_tags_leaves_the_copy_in_rd() {
    let mut b = table();
    let trap = top(&mut b, "news_team");
    runner(&mut b);
    b.run("rd");
    answer(&mut b, trap, true);
    finish(&mut b);
    assert_eq!((b.game.runner.tags, b.game.runner.points), (2, 0));
    assert!(has(&b.game.corp.deck, trap));
}

#[test]
fn an_empty_credit_pool_does_not_prevent_zaibatsu_trashing_itself() {
    let mut b = table();
    let root = live(&mut b, "zaibatsu_loyalty", "new");
    let trap = install(&mut b, "project_junebug", "new");
    b.game.corp.credits = 0;
    expose(&mut b, trap);
    choose_action(&mut b, Action::CorpChoice(Choice::Amount(0)));
    assert!(has(&b.game.corp.discard, root));
    assert!(!piece(&b, trap).runner_seen);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn discounts_cannot_pay_the_additional_cost_for_a_duplicate_event() {
    let mut b = table();
    let sacrifice = hand(&mut b, "easy_mark");
    let event = hand(&mut b, "easy_mark");
    install(&mut b, "ghosttongue", "");
    let patch = install(&mut b, "patchwork", "");
    live(&mut b, "student_loans", "new");
    live(&mut b, "student_loans", "new");
    identity::discard(&mut b, "easy_mark");
    b.game.runner.credits = 3;
    runner(&mut b);
    assert_eq!(crate::runner::cost(&b.game, piece(&b, event)), 4);
    assert!(!offered(&b, event));
    b.game.runner.credits = 4;
    // The optional grip trash still precedes any split between recurring
    // credits and pool credits, even when it cannot reduce the price.
    let mut branch = b.reopen();
    let prepaid = install(&mut branch, "prepaid_voicepad", "");
    edit(&mut branch, prepaid).credits = 1;
    let play = Action::Play {
        uid: event,
        cost: 4,
    };
    assert!(!crate::pay::reserve(&mut branch.game, &play).unwrap());
    edit(&mut branch, patch).used = Some(branch.game.serial);
    assert!(crate::pay::reserve(&mut branch.game, &play).unwrap());
    identity::choose(&mut b, event);
    let mut discounted = b.reopen();
    // The reserved event stays in grip until payment. Only the other
    // physical copy can pay for Patchwork, even after reconnecting.
    assert!(has(&discounted.game.runner.hand, event));
    assert!(
        !discounted
            .game
            .actions()
            .contains(&Action::Runner(crate::runner::Choice::Pick(event)))
    );
    choose_action(
        &mut discounted,
        Action::Runner(crate::runner::Choice::Pick(sacrifice)),
    );
    assert!(has(&discounted.game.runner.discard, sacrifice));
    assert!(has(&discounted.game.runner.discard, event));
    assert_eq!(discounted.game.runner.credits, 3);
    choose_action(&mut b, Action::Runner(crate::runner::Choice::Pass));
    finish(&mut b);
    assert!(has(&b.game.runner.discard, event));
    assert!(has(&b.game.runner.hand, sacrifice));
    assert_eq!(b.game.runner.credits, 3);
}

#[test]
fn planned_assault_waives_student_loans_only_for_the_granted_run() {
    let mut b = table();
    let plan = hand(&mut b, "planned_assault");
    let legwork = top(&mut b, "legwork");
    live(&mut b, "student_loans", "new");
    identity::discard(&mut b, "legwork");
    act(&mut b, Runner);
    // The live play action also charges the basic click before the extra click.
    b.game.runner.clicks = 2;
    b.game.runner.credits = [plan, legwork]
        .into_iter()
        .map(|uid| piece(&b, uid).id.card().cost.unwrap())
        .sum();
    identity::choose(&mut b, plan);
    choose_action(
        &mut b,
        Action::Runner(crate::runner::Choice::Reveal(legwork)),
    );
    end_paid_run(&mut b);
    assert!(has(&b.game.runner.discard, legwork));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner_state.played_run, Some(b.game.serial));
}

#[test]
fn bribery_quotes_the_discounted_bid_plus_the_full_student_loans_cost() {
    for x in [0, 1, 2] {
        let mut b = table();
        let event = hand(&mut b, "bribery");
        install(&mut b, "ghosttongue", "");
        live(&mut b, "student_loans", "new");
        identity::discard(&mut b, "bribery");
        b.game.runner.credits = 3;
        runner(&mut b);
        identity::choose(&mut b, event);
        let offer = b
            .offers()
            .into_iter()
            .find(|a| a["amountOffer"]["value"] == x)
            .unwrap();
        let pay = offer["amountOffer"]["pay"].as_i64().unwrap() as i16;
        b.choose(|a| a["amountOffer"]["value"] == x);
        end_paid_run(&mut b);
        assert_eq!(pay, 3 - b.game.runner.credits);
        assert_eq!(b.game.runner.credits, if x == 2 { 0 } else { 1 });
        assert!(has(&b.game.runner.discard, event));
    }
}

// Keep the run event's payment isolated from all optional access costs.
fn end_paid_run(b: &mut Board) {
    if b.game.run.is_none()
        && b.game.phase != Phase::Action
        && b.offers().iter().any(|a| a["mode"] == "archives")
    {
        b.choose(|a| a["mode"] == "archives");
    }
    for _ in 0..40 {
        if b.game.run.is_none() && b.game.phase == Phase::Action {
            return;
        }
        b.choose(|a| {
            a["kind"] == "continue"
                || a["access"] == "leave"
                || a["access"] == "steal"
                || a["answer"] == false
        });
    }
    panic!("run event stalled");
}

#[test]
fn both_fund_orders_follow_a_pair_of_keep_decisions_on_current_and_older_pools() {
    for pool in [4, trace7_catalog::CURRENT_CARD_POOL] {
        let mut b = table();
        b.game.pool_version = pool;
        let root = live(&mut b, "c_i_fund", "new");
        edit(&mut b, root).credits = 3;
        begin(&mut b);
        through(&mut b, |b| !b.game.corp_instructions().is_empty());
        for (trigger, held) in [("fundDeposit", 8), ("fundInterest", 6)] {
            let mut branch = b.reopen();
            branch.choose(|a| a["trigger"] == trigger);
            amount(&mut branch, root, 3);
            finish(&mut branch);
            assert_eq!(
                (piece(&branch, root).credits, branch.game.corp.credits),
                (held, 2)
            );
        }
    }
}
