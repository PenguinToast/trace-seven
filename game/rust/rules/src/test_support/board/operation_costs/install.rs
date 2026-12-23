//! Choosing a remote or a central must keep the selected physical copy
//! through installation, rez, reveal and any subsequent archive cleanup.
use super::super::{
    identity::{decline, identity},
    roots::{activate, site},
};
use super::*;

#[test]
fn reanimation_only_adds_publicity_for_non_liabilities() {
    for liability in [true, false] {
        let mut b = fixture();
        let grubber = discard(&mut b, "grubber");
        let ice = discard(&mut b, "palisade");
        let (target, other) = if liability {
            (grubber, ice)
        } else {
            (ice, grubber)
        };
        b.game.corp.credits = 20;
        play(&mut b, "reanimation_protocol");
        install_from_offer(&mut b, target);
        assert!(piece(&b, target).rezzed);
        assert!(has(&b.game.corp.discard, other));
        assert_eq!(b.game.bad_pub, u8::from(!liability));
        assert_eq!(b.game.corp.credits, 20 - cost("reanimation_protocol"));
    }
}

#[test]
fn restoring_and_trusting_distinguish_reveals_rez_prices_and_other_copies() {
    for print in ["restore", "trust_operation"] {
        for agenda in [true, false] {
            let mut b = fixture();
            b.game.corp.credits = 20;
            b.game.runner.tags = 1;
            let atlas = discard(&mut b, "project_atlas");
            let pad = discard(&mut b, "pad_campaign");
            let (target, other) = if agenda { (atlas, pad) } else { (pad, atlas) };
            let target_name = piece(&b, target).id.name();
            let second = discard(&mut b, target_name);
            play(&mut b, print);
            install_from_offer(&mut b, target);
            assert_eq!(piece(&b, target).rezzed, !agenda);
            if agenda {
                assert!(super::targets::revealed(&b, target), "{print}");
            }
            let price = if !agenda && print == "restore" {
                cost("pad_campaign")
            } else {
                0
            };
            assert_eq!(b.game.corp.credits, 20 - cost(print) - price);
            assert_eq!(has(&b.game.corp.removed, second), print == "restore");
            assert!(has(&b.game.corp.discard, other));
        }
    }
}

#[test]
fn a_new_remote_and_a_protected_remote_both_accept_the_install_with_its_bonus() {
    for print in [
        "fast_break",
        "priority_construction",
        "psychokinesis",
        "saraswati_mnemonics_endless_exploration",
    ] {
        for create in [true, false] {
            let mut b = fixture();
            b.game.corp.credits = 20;
            scored(&mut b, Runner, "hostile_takeover");
            let guard = install(&mut b, "palisade", "new");
            let target = match print {
                "priority_construction" => hand(&mut b, "ice_wall"),
                "psychokinesis" => top(&mut b, "project_atlas"),
                _ => hand(&mut b, "project_atlas"),
            };
            let advancement = match print {
                "saraswati_mnemonics_endless_exploration" => {
                    let source = identity(&mut b, print);
                    super::super::roots::finish(&mut b);
                    activate(&mut b, source);
                    1
                }
                "fast_break" => {
                    play(&mut b, print);
                    amount(&mut b, 0);
                    0
                }
                "priority_construction" => {
                    play(&mut b, print);
                    3
                }
                _ => {
                    play(&mut b, print);
                    0
                }
            };
            if b.game.actions().contains(&Action::Select(target)) {
                select(&mut b, target);
            }
            let destination = if create {
                "new".to_string()
            } else {
                site(&b, guard)
            };
            b.choose(|a| a["server"] == destination || a["mode"] == destination);
            if b.game.phase == Phase::Replace {
                decline(&mut b);
            }
            assert!(installed(&b, target), "{print}");
            assert_eq!(site(&b, target) == site(&b, guard), !create);
            assert_eq!(b.game.servers.len(), if create { 5 } else { 4 });
            assert_eq!(piece(&b, target).advancement, advancement);
            if print == "priority_construction" {
                assert_eq!(b.game.corp.credits, 19);
            }
        }
    }
}

#[test]
fn secure_and_protect_discounts_only_the_ice_install_fee_on_each_central() {
    for destination in ["hq", "rd", "archives"] {
        let mut b = fixture();
        for _ in 0..4 {
            install(&mut b, "palisade", "hq");
        }
        let ice = top(&mut b, "ice_wall");
        play(&mut b, "secure_and_protect");
        select(&mut b, ice);
        b.choose(|a| a["server"] == destination || a["mode"] == destination);
        if b.game.phase == Phase::Replace {
            decline(&mut b);
        }
        assert_eq!(site(&b, ice), destination);
        assert_eq!(
            b.game.corp.credits,
            5 - cost("secure_and_protect") - i16::from(destination == "hq")
        );
    }
}

#[test]
fn ad_blitz_installs_and_rezzes_one_advertisement_of_each_kind() {
    for target_index in 0..3 {
        let mut b = fixture();
        b.game.corp.credits = 15;
        let ads = [
            hand(&mut b, "pop_up_window"),
            discard(&mut b, "pad_campaign"),
            hand(&mut b, "product_placement"),
        ];
        let target = ads[target_index];
        play(&mut b, "ad_blitz");
        amount(&mut b, 1);
        install_from_offer(&mut b, target);
        assert_eq!(b.game.corp.credits, 14 - cost(piece(&b, target).id.name()));
        assert!(piece(&b, target).rezzed);
        assert_eq!(
            has(&b.game.servers.last().unwrap().ice, target),
            target_index == 0
        );
        assert_eq!(b.game.installed().count(), 1);
    }
}

#[test]
fn replanting_returns_one_copy_to_hq_and_installs_two_others_separately() {
    let mut b = fixture();
    let wall = live(&mut b, "ice_wall", "rd");
    let pad = live(&mut b, "pad_campaign", "new");
    let hostile = hand(&mut b, "hostile_takeover");
    let atlas = hand(&mut b, "project_atlas");
    play(&mut b, "replanting");
    select(&mut b, pad);
    install_from_offer(&mut b, hostile);
    install_from_offer(&mut b, atlas);
    assert!(has(&b.game.corp.hand, pad));
    assert!(piece(&b, wall).rezzed);
    assert_ne!(site(&b, hostile), site(&b, atlas));
}
