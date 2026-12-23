//! Multiple abilities on the same copy, from auditAssetActions.test.ts.
use super::*;

#[test]
fn jackson_draws_two_then_recycles_one_archived_agenda() {
    for pool in [4, 5] {
        let mut b = table();
        let root = live(&mut b, "jackson_howard", "new");
        b.game.pool_version = pool;
        let agenda = archived(&mut b, "hostile_takeover");
        start(&mut b);
        let drawn = [b.game.corp.deck[0].uid, b.game.corp.deck[1].uid];
        ability(&mut b, root, 0);
        assert!(drawn.into_iter().all(|uid| has(&b.game.corp.hand, uid)));
        ability(&mut b, root, 1);
        select(&mut b, root, agenda);
        finish(&mut b);
        assert_eq!(b.game.corp.clicks, 2);
        assert!(has(&b.game.corp.removed, root));
        assert!(has(&b.game.corp.deck, agenda));
    }
}

#[test]
fn shannon_replaces_exactly_the_bottom_card_with_the_archived_agenda() {
    let mut b = table();
    let root = live(&mut b, "shannon_claire", "new");
    let agenda = archived(&mut b, "hostile_takeover");
    start(&mut b);
    let deck = |b: &Board| b.game.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>();
    let mut expected = deck(&b);
    let last = expected.pop().unwrap();
    expected.push(agenda);
    ability(&mut b, root, 0);
    assert!(has(&b.game.corp.hand, last));
    ability(&mut b, root, 1);
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    answer(&mut manual, root, false);
    assert_eq!(manual.game.actions(), [Action::Select(agenda)]);
    choose_action(&mut manual, Action::Select(agenda));
    answer(&mut b, root, false);
    finish(&mut b);
    assert_eq!(deck(&manual), deck(&b));
    assert_eq!(b.game.corp.clicks, 2);
    assert!(has(&b.game.corp.discard, root));
    assert_eq!(deck(&b), expected);
}

#[test]
fn yale_rewards_a_spent_counter_but_not_his_own_trash() {
    let mut b = table();
    let root = live(&mut b, "mark_yale", "new");
    hold_agendas(&mut b, "project_atlas", 1, 2);
    start(&mut b);
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    ability(&mut manual, root, 1);
    let agenda = manual.game.corp.scored[0].uid;
    assert_eq!(manual.game.actions(), [Action::Select(agenda)]);
    choose_action(&mut manual, Action::Select(agenda));
    ability(&mut b, root, 1);
    finish(&mut b);
    assert_eq!(manual.game.corp.credits, b.game.corp.credits);
    assert_eq!((b.game.corp.scored[0].agenda, b.game.corp.credits), (1, 8));
    ability(&mut b, root, 0);
    assert_eq!((b.game.corp.scored[0].agenda, b.game.corp.credits), (1, 10));
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn vault_deposit_fee_withdrawal_and_partial_cash_out_are_distinct() {
    let mut b = table();
    let root = live(&mut b, "sealed_vault", "new");
    b.game.corp.credits = 10;
    start(&mut b);
    for (mode, n, pool, held) in [(0, 7, 2, 7), (1, 2, 4, 5), (2, 4, 8, 0)] {
        ability(&mut b, root, mode);
        amount(&mut b, root, n);
        finish(&mut b);
        assert_eq!(b.game.corp.credits, pool);
        if mode != 2 {
            assert_eq!(piece(&b, root).credits, held);
        }
    }
    assert_eq!(b.game.corp.clicks, 2);
    assert!(has(&b.game.corp.discard, root));
}

#[test]
fn department_boost_counts_the_spent_power_and_updates_after_placement() {
    let mut b = table();
    let root = live(&mut b, "it_department", "new");
    let ice = live(&mut b, "ice_wall", "rd");
    edit(&mut b, root).power = 1;
    start(&mut b);
    let strength = |b: &Board| crate::run::strength(&b.game, ice).unwrap();
    let base = strength(&b);
    ability(&mut b, root, 0);
    ability(&mut b, root, 1);
    finish(&mut b);
    assert_eq!((b.game.corp.clicks, piece(&b, root).power), (2, 1));
    assert_eq!(strength(&b), base + 2);
    ability(&mut b, root, 0);
    assert_eq!(strength(&b), base + 3);
}

#[test]
fn austerity_loses_a_runner_click_even_after_cashing_out() {
    let mut b = table();
    let root = live(&mut b, "mca_austerity_policy", "new");
    edit(&mut b, root).power = 3;
    start(&mut b);
    ability(&mut b, root, 0);
    assert_eq!(piece(&b, root).power, 4);
    assert_eq!(abilities(&b, root), [1]);
    ability(&mut b, root, 1);
    assert_eq!(b.game.corp.clicks, 5);
    assert!(has(&b.game.corp.discard, root));
    for _ in 0..5 {
        b.kind("credit");
    }
    b.kind("end-turn");
    identity::turn(&mut b, Runner);
    assert_eq!(b.game.runner.clicks, 3);
}

#[test]
fn both_ngo_prices_are_available_only_after_the_second_advance() {
    for (mode, gain) in [(0, 5), (1, 8)] {
        let mut b = table();
        let root = install(&mut b, "ngo_front", "new");
        start(&mut b);
        choose_action(&mut b, Action::Advance(root));
        rez(&mut b, root);
        assert_eq!(abilities(&b, root), [0]);
        choose_action(&mut b, Action::Advance(root));
        let before = b.game.corp.credits;
        ability(&mut b, root, mode);
        assert!(has(&b.game.corp.discard, root));
        assert_eq!(
            (b.game.corp.clicks, b.game.corp.credits),
            (1, before + gain)
        );
    }
}

#[test]
fn shell_on_rd_can_load_or_take_its_six_but_cannot_use_both() {
    for (mode, pool, held) in [(0, 5, 9), (1, 11, 0)] {
        let mut b = table();
        let root = live(&mut b, "shell_corporation", "rd");
        edit(&mut b, root).credits = 6;
        start(&mut b);
        ability(&mut b, root, mode);
        finish(&mut b);
        assert_eq!(
            (
                piece(&b, root).credits,
                b.game.corp.credits,
                b.game.corp.clicks
            ),
            (held, pool, 2)
        );
        assert!(!b.offers().iter().any(|a| a["card"] == b.game.uid(root)));
    }
}

#[test]
fn the_sole_austerity_cash_out_retains_its_terms_on_pool_four_after_restore() {
    // Native authentication signs the semantic terms, even when the menu
    // has just one ability. Old TypeScript signatures are never deserialized.
    let mut b = table();
    b.game.pool_version = 4;
    let root = live(&mut b, "mca_austerity_policy", "new");
    edit(&mut b, root).power = 2;
    start(&mut b);
    let terms = |b: &Board, index| {
        let action = Action::Ability { uid: root, index };
        serde_json::to_vec(&(b.game.decision_scope(), b.game.offer_terms(&action))).unwrap()
    };
    let stale = terms(&b, 0);
    ability(&mut b, root, 0);
    assert_eq!(abilities(&b, root), [1]);
    let offer = terms(&b, 1);
    let mut cold = b.reopen();
    assert_eq!(abilities(&cold, root), [1]);
    assert_eq!(terms(&cold, 1), offer);
    assert_ne!(offer, stale);
    ability(&mut cold, root, 1);
    assert_eq!(cold.game.corp.clicks, 5);
    assert!(has(&cold.game.corp.discard, root));
}
