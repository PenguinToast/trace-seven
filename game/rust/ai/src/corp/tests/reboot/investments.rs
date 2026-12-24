//! Hard Corp regressions. Passes, scoring rewards and card selections
//! go through the actual seat observation.
use super::{office::pool, *};

#[test]
fn fortress_keeps_the_last_click_for_a_transaction_that_also_draws() {
    let mut t = Office::new();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 16;
    t.add("reboot_scorched_earth");
    let operation = t.add("reboot_green_level_clearance");
    assert_eq!(t.pick().kind, "draw");
    t.own = pool(&[
        ("reboot_hadrians_wall", 4),
        ("enigma", 6),
        ("reboot_scorched_earth", 3),
        ("reboot_green_level_clearance", 3),
        ("hedge_fund", 14),
    ]);
    let before = t.game.corp.deck.len();
    assert_eq!(t.pick().card, t.handle(operation));
    t.act();
    assert_eq!(t.game.corp.deck.len(), before - 2);
    assert_eq!(t.game.corp.credits, 18);
}

#[test]
fn prioritize_net_income_over_the_size_or_order_of_the_payout() {
    let mut t = Office::new();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 10;
    let funds = t.add("restructure");
    t.add("beanstalk_royalties");
    assert_eq!(t.pick().card, t.handle(funds));
    t.game.failed_run = Some(t.game.serial - 1);
    let demonstration = t.add("reboot_successful_demonstration");
    assert_eq!(t.act().id, id("reboot_successful_demonstration").ok());
    assert!(!t.in_hq(demonstration) && t.in_hq(funds));
    assert_eq!(t.game.corp.credits, 16);
}

#[test]
fn invest_in_advancements_then_cash_out_early_only_under_attack() {
    for (counters, credits) in [(1, 8), (2, 4)] {
        let mut t = Office::new();
        t.identity("reboot_cerebral_imaging_infinite_frontiers");
        // Eli competes with the income asset. This list already has plenty
        // of ice and lacks sustained income, so it can afford to wait.
        t.own = pool(&[
            ("reboot_little_engine", 1),
            ("lotus_field", 1),
            ("eli_1_0", 3),
            ("reboot_biotic_labor", 2),
            ("reboot_napd_contract", 2),
            ("reboot_thomas_haas", 3),
            ("reboot_accelerated_beta_test", 3),
        ]);
        t.live("lotus_field", "rd");
        if counters == 1 {
            t.put("reboot_little_engine", "hq");
            t.game.runner.credits = 6;
        } else {
            t.live("reboot_little_engine", "hq");
            t.game.runner.credits = 5;
        }
        t.add("reboot_biotic_labor");
        t.add("reboot_napd_contract");
        t.add("eli_1_0");
        t.add("reboot_biotic_labor");
        let bank = t.add("reboot_thomas_haas");
        t.game.corp.credits = credits;
        t.game.corp.clicks = counters + 1;
        assert_eq!(t.act().id, id("reboot_thomas_haas").ok());
        let site = t.site(bank);
        for n in 1..=counters {
            let advance = t.step();
            assert_eq!(advance.kind, "advance");
            assert_eq!(t.piece(bank).advancement, i16::from(n));
            if n == 1 {
                assert_ne!(t.pick().kind, "rez");
                t.settle();
            }
        }
        if counters == 1 {
            super::super::rez_assets::window(&mut t, &site, "initiation");
        } else {
            assert_eq!(t.step().kind, "rez");
            assert_eq!(t.step().kind, "ability");
        }
        assert!(t.game.corp.discard.iter().any(|p| p.uid == bank));
        assert_eq!(
            t.game.corp.credits,
            credits - i16::from(counters) - 1 + 3 * i16::from(counters)
        );
    }
}

#[test]
fn fast_score_uses_the_first_equal_room_and_installs_the_costlier_free_ice_first() {
    let mut t = Office::new();
    t.identity("reboot_cerebral_imaging_infinite_frontiers");
    let guard = t.put("reboot_rototurret", "new");
    let room = t.site(guard);
    t.game.corp.credits = 7;
    t.game.corp.clicks = 3;
    t.add("reboot_biotic_labor");
    let agenda = t.add("reboot_accelerated_beta_test");
    let next = t.top("next_bronze");
    let eli = t.top("eli_1_0");
    let install = t.act();
    assert_eq!(install.server.as_deref(), Some(room.as_str()));
    assert_eq!(t.site(agenda), room);
    for _ in 0..4 {
        t.act();
    }
    assert_eq!(t.game.corp.credits, 0);
    t.apply(Action::Score(agenda));
    assert_eq!(t.step().answer, Some(true));
    assert_eq!(t.step().id, id("eli_1_0").ok());
    t.settle();
    assert!(t.piece(eli).rezzed && t.piece(next).rezzed);
    assert!(!t.piece(guard).rezzed);
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn decide_before_looking_using_printed_count_and_archives_risk() {
    for (name, left, points, recycle, accept) in [
        ("accelerated_beta_test", 3, 0, false, false),
        ("reboot_accelerated_beta_test", 3, 0, false, true),
        ("reboot_accelerated_beta_test", 8, 3, false, false),
        ("reboot_accelerated_beta_test", 8, 3, true, true),
    ] {
        for first in ["ice_wall", "send_a_message"] {
            let mut t = Office::new();
            t.game.runner.points = points;
            t.game.corp.deck.truncate(left - 1);
            t.top(first);
            if recycle {
                t.put("spin_doctor", "new");
            }
            let uid = t.put(name, "new");
            t.game.piece_mut(uid).unwrap().advancement = 3;
            t.apply(Action::Score(uid));
            assert_eq!(
                t.pick().answer,
                Some(accept),
                "{name} {left} {points} {recycle}"
            );
        }
    }
}

#[test]
fn cash_out_the_largest_funded_tier_and_save_a_single_counter_until_threatened() {
    let mut t = Office::standard();
    let bank = t.put("ngo_front", "new");
    t.game.piece_mut(bank).unwrap().advancement = 2;
    t.game.corp.clicks = 0;
    t.game.corp.credits = 0;
    assert_eq!(t.step().kind, "rez");
    assert_eq!(t.step().kind, "ability");
    assert_eq!(t.game.corp.credits, 8);

    let mut t = Office::standard();
    let bank = t.put("ngo_front", "new");
    t.game.piece_mut(bank).unwrap().advancement = 1;
    t.game.corp.clicks = 0;
    t.game.corp.credits = 2;
    assert_ne!(t.pick().kind, "rez");
    let site = t.site(bank);
    super::super::rez_assets::window(&mut t, &site, "initiation");
    assert!(t.game.corp.discard.iter().any(|p| p.uid == bank));
    assert_eq!(t.game.corp.credits, 7);
}
