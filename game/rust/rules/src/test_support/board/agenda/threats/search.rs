//! Search and resolution choices through a saved and reopened board.
//! A physical UID persists when a hidden card's displayed handle changes.
use super::*;
use crate::Uid;

fn operation(print: &str) -> Value {
    let mut p = fixture(print);
    p["corp"]["hand"] = json!([
        print,
        "pad_campaign",
        "enigma",
        "hostile_takeover",
        "ice_wall",
        "rototurret"
    ]);
    p["corp"]["deck"] = json!([
        "hunter",
        "ipo",
        "eli_1_0",
        "government_subsidy",
        "ice_wall",
        "enigma",
        "hedge_fund",
        "hedge_fund",
        "ice_wall",
        "hedge_fund",
        "pad_campaign"
    ]);
    p
}

fn begin(p: Value) -> Board {
    let mut b = Board::open(p);
    let op = b.game.corp.hand[0].uid;
    choose_copy(&mut b, op);
    b
}

fn choose_action(b: &mut Board, choice: Action) {
    let i = b
        .game
        .actions()
        .iter()
        .position(|a| *a == choice)
        .unwrap_or_else(|| panic!("missing {choice:?}: {:?}", b.game.actions()));
    b.choose_index(i, None)
}

fn same_card(pile: &[Piece], uid: Uid) -> bool {
    pile.iter().any(|p| p.uid == uid)
}
fn uids(pile: &[Piece]) -> Vec<Uid> {
    pile.iter().map(|p| p.uid).collect()
}

fn one_pick(b: &Board) {
    let seat = crate::view::view(&b.game, b.game.side, &b.game.actions());
    assert_eq!(seat["pickProgress"]["picked"].as_array().unwrap().len(), 1);
}

#[test]
fn finishing_a_partial_selection_does_not_commit_the_other_matching_copy() {
    for (print, from, to, income) in [
        ("attitude_adjustment", "hand", "deck", 2),
        ("reuse", "hand", "discard", 2),
        ("celebrity_gift", "hand", "hand", 2),
        ("special_report", "hand", "redrawn", 0),
        ("liquidation", "installed", "discard", 3),
        ("mutually_assured_destruction", "installed", "discard", 0),
        ("genotyping", "discard", "deck", 0),
        ("reclamation_order", "discard", "hand", 0),
        ("invasion_of_privacy", "grip", "discard", 0),
    ] {
        let mut p = operation(print);
        match from {
            "grip" => {
                p["runner"]["hand"] =
                    json!(["sure_gamble", "sure_gamble", "diesel", "diesel", "diesel"])
            }
            "installed" => p["servers"] = json!([{"id":"rd","ice":["ice_wall","ice_wall"]}]),
            zone => {
                let copies = json!(["offworld_office", "offworld_office"]);
                if zone == "hand" {
                    p["corp"][zone]
                        .as_array_mut()
                        .unwrap()
                        .extend(copies.as_array().unwrap().clone());
                } else {
                    p["corp"][zone] = copies;
                }
            }
        }
        let mut b = Board::open(p);
        let pile = |g: &Game| -> Vec<Uid> {
            match from {
                "installed" => uids(&g.server("rd").unwrap().ice),
                "grip" => uids(&g.runner.hand),
                "hand" => g
                    .corp
                    .hand
                    .iter()
                    .filter(|p| p.id.name() == "offworld_office")
                    .map(|p| p.uid)
                    .collect(),
                _ => uids(&g.corp.discard),
            }
        };
        let targets = pile(&b.game);
        let (one, two) = (targets[1], targets[0]);
        let old = b.game.uid(one);
        let op = b.game.corp.hand[0].uid;
        choose_copy(&mut b, op);
        if print == "invasion_of_privacy" {
            amount(&mut b, 0);
            amount(&mut b, 0);
        }
        if print == "reclamation_order" {
            choose_action(&mut b, Action::Name(id("offworld_office").unwrap()));
        }
        choose_copy(&mut b, one);
        one_pick(&b);
        pick(&mut b, "decline");
        let owner = if from == "grip" {
            &b.game.runner
        } else {
            &b.game.corp
        };
        match to {
            "deck" => assert!(same_card(&owner.deck, one)),
            "hand" => assert!(same_card(&owner.hand, one)),
            "discard" => assert!(same_card(&owner.discard, one)),
            "redrawn" => assert_ne!(old, b.game.uid(one)),
            _ => unreachable!(),
        }
        assert!(pile(&b.game).contains(&two), "{print}");
        assert_eq!(
            b.game.corp.credits,
            30 - id(print).unwrap().card().cost.unwrap() + income,
            "{print}"
        );
        if print == "mutually_assured_destruction" {
            assert_eq!(b.game.runner.tags, 1);
        }
    }
}

#[test]
fn physical_copies_survive_recovery_during_a_multi_pick_search() {
    for (print, from, to, count) in [
        ("heritage_committee", "hand", "deck", 1),
        ("hansei_review", "hand", "discard", 1),
        ("rework", "hand", "deck", 1),
        ("sprint", "hand", "deck", 2),
        ("peer_review", "hand", "hand", 1),
        ("archived_memories", "discard", "hand", 1),
        ("preemptive_action", "discard", "deck", 3),
    ] {
        let mut p = operation(print);
        if from == "discard" {
            p["corp"]["discard"] = json!([]);
        }
        let zone = p["corp"][from].as_array_mut().unwrap();
        zone.push(json!("offworld_office"));
        zone.extend(vec![json!("hedge_fund"); count]);
        let mut b = Board::open(p);
        let corp = &b.game.corp;
        let zone = if from == "hand" {
            &corp.hand
        } else {
            &corp.discard
        };
        let leave = zone[zone.len() - count - 1].uid;
        let cards = uids(&zone[zone.len() - count..]);
        let op = corp.hand[0].uid;
        choose_copy(&mut b, op);
        for &card in &cards {
            choose_copy(&mut b, card);
        }
        if print == "peer_review" {
            pick(&mut b, "decline");
            assert_eq!(b.game.corp.credits, 33);
        }
        let corp = &b.game.corp;
        assert!(same_card(
            if from == "hand" {
                &corp.hand
            } else {
                &corp.discard
            },
            leave
        ));
        let destination = match to {
            "hand" => &corp.hand,
            "discard" => &corp.discard,
            _ => &corp.deck,
        };
        for &uid in &cards {
            assert!(same_card(destination, uid), "{print}");
        }
        if print == "heritage_committee" {
            assert_eq!(corp.deck[0].uid, cards[0]);
        }
    }
}

#[test]
fn finishing_the_hq_trash_step_opens_a_fresh_archive_selection() {
    for print in ["simulation_reset", "kakurenbo", "distract_the_masses"] {
        let mut p = operation(print);
        p["corp"]["hand"]
            .as_array_mut()
            .unwrap()
            .push(json!("hedge_fund"));
        p["corp"]["discard"] = json!(["ice_wall", "offworld_office"]);
        let mut b = Board::open(p);
        let trash = b.game.corp.hand.last().unwrap().uid;
        let saved = b.game.corp.discard[0].uid;
        let op = b.game.corp.hand[0].uid;
        choose_copy(&mut b, op);
        let before = b.game.corp.hand.len();
        choose_copy(&mut b, trash);
        one_pick(&b);
        pick(&mut b, "decline");
        assert_eq!(b.game.corp.hand.len(), before - 1);
        if print == "simulation_reset" {
            choose_copy(&mut b, saved);
        } else {
            pick(&mut b, "decline");
        }
        assert!(same_card(&b.game.corp.removed, op));
        assert!(same_card(&b.game.corp.discard, trash));
        assert_eq!(
            same_card(&b.game.corp.discard, saved),
            print != "simulation_reset"
        );
    }
}

#[test]
fn private_reordering_applies_to_the_cards_left_after_the_trash_and_take() {
    for print in ["precognition", "cultivate"] {
        let mut b = begin(operation(print));
        let mut order = uids(&b.game.corp.deck[..5]);
        if print == "cultivate" {
            let trash = order.remove(0);
            let take = order.remove(0);
            choose_copy(&mut b, trash);
            choose_copy(&mut b, take);
            assert!(same_card(&b.game.corp.discard, trash));
            assert!(same_card(&b.game.corp.hand, take));
        }
        order.reverse();
        for &uid in &order[..order.len() - 1] {
            choose_copy(&mut b, uid);
        }
        assert_eq!(uids(&b.game.corp.deck[..order.len()]), order);
    }
}

#[test]
fn hasty_relocation_places_exact_cards_on_top_in_selection_order() {
    let mut b = Board::open(operation("hasty_relocation"));
    let trash = b.game.corp.deck[1].uid;
    let order = uids(&b.game.corp.hand[1..4]);
    // The reference fixture enters this action after the mandatory draw.
    b.game.draw(Side::Corp, 1).unwrap();
    let op = b.game.corp.hand[0].uid;
    choose_copy(&mut b, op);
    for &uid in &order {
        choose_copy(&mut b, uid);
    }
    assert!(same_card(&b.game.corp.discard, trash));
    assert_eq!(uids(&b.game.corp.deck[..3]), order);
}

#[test]
fn mise_en_place_arranges_the_deck_after_the_selected_card_was_shuffled_in() {
    let mut p = operation("reboot_mise_en_place");
    p["corp"]["hand"]
        .as_array_mut()
        .unwrap()
        .push(json!("hedge_fund"));
    let mut b = begin(p);
    let t = b.game.corp.hand.last().unwrap().uid;
    pick(&mut b, "draw");
    choose_copy(&mut b, t);
    pick(&mut b, "arrange");
    let mut order = uids(&b.game.corp.deck[..3]);
    order.rotate_left(1);
    choose_copy(&mut b, order[0]);
    choose_copy(&mut b, order[1]);
    assert_eq!(uids(&b.game.corp.deck[..3]), order);
    assert!(same_card(&b.game.corp.deck, t));
}

#[test]
fn a_zero_rate_hike_bid_can_still_fetch_the_exact_card() {
    let mut b = begin(operation("reboot_rate_hike"));
    let t = b.game.corp.deck[3].uid;
    amount(&mut b, 0);
    answer(&mut b, true);
    assert!(b.offers().iter().any(|a| a["card"] == b.game.uid(t)));
    choose_copy(&mut b, t);
    assert!(same_card(&b.game.corp.hand, t));
    assert_eq!(b.game.corp.credits, 30);
}

#[test]
fn declining_the_next_install_or_play_does_not_consume_a_card() {
    for print in [
        "ultraviolet_clearance",
        "friends_in_high_places",
        "shipment_from_mirrormorph",
        "subcontract",
        "accelerated_diagnostics",
    ] {
        let mut p = operation(print);
        p["runner"]["tags"] = 1.into();
        p["corp"]["hand"]
            .as_array_mut()
            .unwrap()
            .push(json!("hedge_fund"));
        p["corp"]["discard"] = json!(["ice_wall"]);
        p["corp"]["deck"] = json!(vec!["hedge_fund"; 12]);
        let mut b = Board::open(p);
        let op = b.game.corp.hand[0].uid;
        let target = b.game.corp.hand.last().unwrap().uid;
        let ice = b.game.corp.discard[0].uid;
        choose_copy(&mut b, op);
        pick(&mut b, "decline");
        assert!(
            b.game
                .installed()
                .all(|card| card.id.card().side != Side::Corp)
        );
        assert!(same_card(&b.game.corp.hand, target));
        assert!(same_card(&b.game.corp.discard, ice));
        assert!(same_card(&b.game.corp.discard, op));
        let gain = if print == "ultraviolet_clearance" {
            10
        } else {
            0
        };
        assert_eq!(
            b.game.corp.credits,
            30 - id(print).unwrap().card().cost.unwrap() + gain
        );
    }
}

#[test]
fn modal_install_and_income_apply_independently_to_the_selected_ice() {
    for print in ["key_performance_indicators", "red_level_clearance"] {
        for place in [true, false] {
            let mut b = begin(operation(print));
            let target = b
                .game
                .corp
                .hand
                .iter()
                .find(|p| p.id.name() == "ice_wall")
                .unwrap()
                .uid;
            let before = b.game.corp.hand.len();
            if print == "key_performance_indicators" {
                if place {
                    pick(&mut b, "install-ice-for-free");
                    assert_eq!(b.game.corp.hand.len(), before);
                    assert!(b.offers().iter().any(|a| a["card"] == b.game.uid(target)));
                    choose_copy(&mut b, target);
                    pick(&mut b, "hq");
                    pick(&mut b, "place-1-advancement-counter");
                    assert_eq!(b.game.piece(target).unwrap().advancement, 1);
                } else {
                    pick(&mut b, "gain-2-credits");
                    pick(&mut b, "draw-and-shuffle");
                    choose_copy(&mut b, target);
                    assert!(same_card(&b.game.corp.deck, target));
                }
            } else {
                pick(&mut b, "draw-2-cards");
                if place {
                    pick(&mut b, "install-a-non-agenda");
                    choose_copy(&mut b, target);
                    pick(&mut b, "hq");
                } else {
                    pick(&mut b, "gain-2-credits");
                }
                assert_eq!(b.game.corp.hand.len(), before + if place { 1 } else { 2 });
            }
            assert_eq!(same_card(&b.game.server("hq").unwrap().ice, target), place);
            assert_eq!(b.game.corp.credits, if place { 29 } else { 31 });
        }
    }
}

#[test]
fn red_level_clearance_can_refund_the_click_and_pay_two() {
    let mut b = begin(operation("red_level_clearance"));
    pick(&mut b, "gain-1-click");
    pick(&mut b, "gain-2-credits");
    assert_eq!(b.game.corp.clicks, 3);
    assert_eq!(b.game.corp.credits, 31);
}

#[test]
fn a_protected_occupied_remote_adds_one_fully_operational_choice() {
    let mut p = operation("fully_operational");
    p["servers"] = json!([{"id":"remote1","root":["nico_campaign"],"ice":["ice_wall"]}]);
    let mut b = begin(p);
    let before = b.game.corp.hand.len();
    pick(&mut b, "draw-2-cards");
    pick(&mut b, "gain-2-credits");
    assert_eq!(b.game.corp.hand.len(), before + 2);
    assert_eq!(b.game.corp.credits, 31);
}

#[test]
fn predictive_planogram_preserves_each_permitted_order_of_the_two_benefits() {
    for mode in ["gain", "draw", "gain-draw", "draw-gain"] {
        let mut p = operation("predictive_planogram");
        p["runner"]["tags"] = 1.into();
        let mut b = begin(p);
        let before = b.game.corp.hand.len();
        pick(&mut b, mode);
        assert_eq!(
            b.game.corp.hand.len(),
            before + if mode == "gain" { 0 } else { 3 }
        );
        assert_eq!(b.game.corp.credits, if mode == "draw" { 30 } else { 33 });
    }
}
