//! Identity is permanent in Rust. A shuffle rotates private handles, even
//! for cards which end the search in the same place in the stack.
use super::*;

// auditRigSearch:7
#[test]
fn reclaim_must_install_a_legal_target_in_current_and_resumed_older_pools() {
    for pool in [crate::CURRENT_CARD_POOL, 5] {
        let mut b = table();
        b.game.pool_version = pool;
        let source = rig(&mut b, "reclaim");
        let paid = hand(&mut b, "corroder");
        let hardware = discard(&mut b, "plascrete_carapace");
        let location = discard(&mut b, "wyldside");
        ability(&mut b, source);
        if has(&b.game.runner.hand, paid) {
            take(&mut b, paid);
        }
        let mut b = b.reopen();
        assert_eq!(b.game.pool_version, pool);
        assert!(offered(&b, paid).is_some() && offered(&b, hardware).is_some());
        assert!(offered(&b, location).is_none());
        assert_eq!(chooser(&b), None);
        take(&mut b, paid);
        finish(&mut b);
        assert!(installed(&b, paid));
        assert_eq!((b.game.runner.credits, b.game.runner.clicks), (28, 3));
        assert!(has(&b.game.runner.discard, source) && has(&b.game.runner.discard, hardware));
    }
}

// auditRigSearch:30
#[test]
fn reclaim_still_pays_both_costs_with_an_unaffordable_heap() {
    let mut b = table();
    let source = rig(&mut b, "reclaim");
    let paid = hand(&mut b, "corroder");
    b.game.runner.credits = 0;
    ability(&mut b, source);
    if has(&b.game.runner.hand, paid) {
        take(&mut b, paid);
    }
    finish(&mut b);
    assert!(has(&b.game.runner.discard, source) && has(&b.game.runner.discard, paid));
    assert_eq!(b.game.runner.clicks, 3);
}

// auditRigSearch:39
#[test]
fn refusing_the_found_card_shuffles_without_refunding_the_source_cost() {
    for (name, target) in [
        ("artist_colony", "yog_0"),
        ("crypt", "imp"),
        ("rosetta_2_0", "yog_0"),
        ("tyson_observatory", "rabbit_hole"),
    ] {
        let mut b = table();
        let source = rig(&mut b, name);
        let old = rig(&mut b, "corroder");
        let agenda = scored(&mut b, "hostile_takeover", Runner);
        if name == "crypt" {
            edit(&mut b, source).virus = 3;
        }
        let target = top(&mut b, target);
        let handle = piece(&b, target).handle;
        ability(&mut b, source);
        if name == "rosetta_2_0" && installed(&b, old) {
            take(&mut b, old);
        }
        if name == "artist_colony" && offered(&b, agenda).is_some() {
            take(&mut b, agenda);
        }
        assert!(
            offered(&b, target).is_some(),
            "{name} {:?}",
            b.game.actions()
        );
        decline(&mut b);
        finish(&mut b);
        assert!(has(&b.game.runner.deck, target));
        assert_ne!(piece(&b, target).handle, handle);
        assert!(b.game.runner.hand.is_empty());
        assert_eq!(b.game.runner.credits, 30);
        match name {
            "crypt" => assert!(has(&b.game.runner.discard, source)),
            "artist_colony" => assert!(b.game.runner.scored.is_empty()),
            "rosetta_2_0" => assert!(has(&b.game.runner.removed, old)),
            _ => assert_eq!(b.game.runner.clicks, 2),
        }
    }
}

// auditRigSearch:64
#[test]
fn taking_no_matching_copy_after_choosing_to_search_still_shuffles() {
    for name in ["paige_piper", "replicator"] {
        let mut b = table();
        rig(&mut b, name);
        fresh_install(&mut b);
        let target = hand(&mut b, "plascrete_carapace");
        let duplicate = top(&mut b, "plascrete_carapace");
        let handle = piece(&b, duplicate).handle;
        play(&mut b, target);
        order_listeners(&mut b);
        if name == "paige_piper" {
            amount(&mut b, 0);
        } else {
            yes(&mut b);
            decline(&mut b);
        }
        finish(&mut b);
        assert!(has(&b.game.runner.deck, duplicate));
        assert_ne!(piece(&b, duplicate).handle, handle);
        assert!(installed(&b, target));
        assert_eq!(b.game.runner.credits, 27);
    }
}

// auditRigSearch:82
#[test]
fn declining_before_search_keeps_the_complete_stack_and_its_handles() {
    for name in ["logos", "paige_piper", "rabbit_hole"] {
        let mut b = table();
        let p = if name == "logos" {
            rig(&mut b, name)
        } else {
            hand(&mut b, name)
        };
        top(&mut b, name);
        let order = |b: &Board| {
            b.game
                .runner
                .deck
                .iter()
                .map(|p| (p.uid, p.handle))
                .collect::<Vec<_>>()
        };
        let before = order(&b);
        if name == "logos" {
            let agenda = scored(&mut b, "project_atlas", Corp);
            runner::notify_on(&mut b.game, Event::Scored, Some(agenda)).unwrap();
            settle(&mut b);
        } else {
            play(&mut b, p);
        }
        decline(&mut b);
        finish(&mut b);
        assert_eq!(order(&b), before, "{name}");
        assert!(installed(&b, p));
    }
}

// auditRigSearch:95
#[test]
fn declining_at_turn_start_keeps_the_same_noninstalled_hosted_card() {
    for name in ["the_supplier", "asmund_pudlat"] {
        let mut b = table();
        let source = hand(&mut b, name);
        let target = if name == "the_supplier" {
            hand(&mut b, "plascrete_carapace")
        } else {
            top(&mut b, "imp")
        };
        begin_install(&mut b, source);
        if name == "the_supplier" {
            ability(&mut b, source);
            assert_eq!(piece(&b, target).host, Some(source));
        } else {
            take(&mut b, target);
        }
        finish(&mut b);
        assert_eq!(piece(&b, target).host, Some(source));
        assert!(!has(&b.game.runner.hand, target) && !has(&b.game.runner.deck, target));
        start(&mut b);
        decline(&mut b);
        finish(&mut b);
        assert_eq!(piece(&b, target).host, Some(source));
        assert!(has(&b.game.hosted, target) && !installed(&b, target));
        assert_eq!(b.game.runner.credits, 30);
    }
}

// auditRigSearch:112
#[test]
fn madani_spends_the_click_even_when_hosting_nothing() {
    let mut b = table();
    let source = rig(&mut b, "madani");
    let target = hand(&mut b, "corroder");
    ability(&mut b, source);
    decline(&mut b);
    assert!(has(&b.game.runner.hand, target));
    assert!(!b.game.hosted.iter().any(|p| p.host == Some(source)));
    assert_eq!(b.game.runner.clicks, 3);
}

// auditRigSearch:121
#[test]
fn declining_q_loop_keeps_the_revealed_top_but_consumes_its_use() {
    let mut b = table();
    let source = rig(&mut b, "prognostic_q_loop");
    let card = top(&mut b, "corroder");
    ability(&mut b, source);
    decline(&mut b);
    assert_eq!(piece(&b, source).used, Some(b.game.serial));
    assert_eq!(b.game.runner.credits, 29);
    assert_eq!(b.game.runner.deck[0].uid, card);
    for seat in [crate::Side::Corp, crate::Side::Runner] {
        assert_eq!(
            b.game.runner_state.stack.for_seat(seat).top,
            [b.game.runner.deck[0].id]
        );
    }
}

// auditRigSearch:131
#[test]
fn declining_gachapon_still_removes_three_of_the_six_set_aside() {
    let mut b = table();
    let p = rig(&mut b, "gachapon");
    let six = (0..6).map(|_| top(&mut b, "corroder")).collect::<Vec<_>>();
    ability(&mut b, p);
    decline(&mut b);
    for &uid in &six[..3] {
        take(&mut b, uid);
    }
    finish(&mut b);
    assert_eq!(
        six.iter().filter(|&&u| has(&b.game.runner.deck, u)).count(),
        3
    );
    assert_eq!(
        six.iter()
            .filter(|&&u| has(&b.game.runner.removed, u))
            .count(),
        3
    );
    assert_eq!(b.game.runner.credits, 30);
    assert!(has(&b.game.runner.discard, p));
}

// auditRigSearch:141
#[test]
fn declining_recovery_keeps_clone_chip_in_heap_and_removes_the_back() {
    let mut b = table();
    let p = rig(&mut b, "the_back");
    let target = discard(&mut b, "clone_chip");
    edit(&mut b, p).power = 1;
    ability(&mut b, p);
    decline(&mut b);
    assert!(has(&b.game.runner.removed, p));
    assert!(has(&b.game.runner.discard, target));
}

// auditRigSearch:151
#[test]
fn wizard_chest_installs_the_named_copy_or_shuffles_every_card_back() {
    for (name, kind) in [
        ("corroder", crate::Kind::Program),
        ("wyldside", crate::Kind::Resource),
    ] {
        for install in [false, true] {
            let mut b = table();
            let p = rig(&mut b, "the_wizards_chest");
            for site in ["hq", "rd", "archives"] {
                b.game.this_turn.successful.push(site.into());
            }
            let target = top(&mut b, name);
            let other = top(&mut b, name);
            let event = top(&mut b, "sure_gamble");
            let handle = piece(&b, other).handle;
            ability(&mut b, p);
            exact(&mut b, Action::Runner(Pick::Type(kind)));
            if install {
                take(&mut b, target);
            } else {
                decline(&mut b);
            }
            finish(&mut b);
            assert_eq!(installed(&b, target), install);
            assert_eq!(has(&b.game.runner.deck, target), !install);
            assert!(has(&b.game.runner.deck, other) && has(&b.game.runner.deck, event));
            assert_ne!(piece(&b, other).handle, handle);
            assert!(has(&b.game.runner.discard, p));
            assert_eq!(b.game.runner.credits, 30);
        }
    }
}
