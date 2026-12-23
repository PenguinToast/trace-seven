use super::*;

// redCorp:32
#[test]
fn quarantine_forfeits_before_jemison_and_rezzes_the_selected_ice_at_a_discount() {
    let mut b = table();
    identity(&mut b, "jemison_astronautics_sacrifice_audacity_success");
    let x = live(&mut b, "quarantine_system", "new");
    let wall = install(&mut b, "ice_wall", "rd");
    let eli = install(&mut b, "eli_1_0", "hq");
    let agenda = scored(&mut b, Corp, "hostile_takeover");
    scored(&mut b, Corp, "project_atlas");
    start(&mut b);
    let cash = b.game.corp.credits;
    ability(&mut b, x, 0);
    resolve(&mut b, &[agenda, wall, eli], "new");
    assert_eq!(piece(&b, wall).advancement, 2);
    assert!(piece(&b, eli).rezzed);
    assert_eq!(b.game.corp.credits, cash - 1);
}

// redCorp:48
#[test]
fn oberth_bonuses_only_the_first_advance_and_sacrifice_converts_points_to_publicity_and_money() {
    let mut b = corp();
    b.game.corp.credits = 20;
    let a = scored(&mut b, Corp, "hostile_takeover");
    let atlas = scored(&mut b, Corp, "project_atlas");
    let second = scored(&mut b, Corp, "hostile_takeover");
    let up = install(&mut b, "oberth_protocol", "rd");
    let wall = install(&mut b, "ice_wall", "rd");
    install(&mut b, "ice_wall", "hq");
    let cost = b.game.discounted_rez_cost(piece(&b, up), 0).unwrap();
    choose_action(&mut b, Action::Rez { uid: up, cost });
    resolve(&mut b, &[a], "rd");
    assert!(piece(&b, up).rezzed);
    assert!(!has(&b.game.corp.scored, a));
    play(&mut b, "success");
    resolve(&mut b, &[second, wall], "rd");
    assert_eq!(piece(&b, wall).advancement, 3);
    scored(&mut b, Corp, "hostile_takeover");
    b.game.bad_pub = 3;
    let cash = b.game.corp.credits;
    play(&mut b, "sacrifice");
    resolve(&mut b, &[atlas], "rd");
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.corp.credits, cash + 2 - face_cost("sacrifice"));
}

// redCorp:71
#[test]
fn shipment_and_audacity_split_advancements_then_couriers_consolidates_them() {
    let mut b = corp();
    let wall = install(&mut b, "ice_wall", "rd");
    let agenda = install(&mut b, "hostile_takeover", "new");
    b.game.corp.credits = 30;
    b.game.turn = 2;
    play(&mut b, "shipment_from_tennin");
    resolve(&mut b, &[wall], "rd");
    play(&mut b, "audacity");
    resolve(&mut b, &[agenda], "new");
    assert!(b.game.corp.hand.is_empty());
    assert_eq!(piece(&b, wall).advancement, 2);
    assert_eq!(piece(&b, agenda).advancement, 2);
    let cash = b.game.corp.credits;
    play(&mut b, "mass_commercialization");
    resolve(&mut b, &[], "rd");
    assert_eq!(
        b.game.corp.credits,
        cash + 4 - face_cost("mass_commercialization")
    );
    play(&mut b, "red_planet_couriers");
    resolve(&mut b, &[agenda], "new");
    assert_eq!(piece(&b, agenda).advancement, 4);
}

// redCorp:90
#[test]
fn replanting_returns_the_original_then_construction_advances_a_new_remote_layer() {
    let mut b = table();
    let asset = live(&mut b, "pad_campaign", "new");
    let wall = hand(&mut b, "ice_wall");
    install(&mut b, "pad_campaign", "new");
    let op = hand(&mut b, "replanting");
    start(&mut b);
    play_copy(&mut b, op);
    resolve(&mut b, &[asset, wall], "new");
    assert!(installed(&b, asset));
    assert!(installed(&b, wall));
    let eli = hand(&mut b, "eli_1_0");
    hand(&mut b, "ice_wall");
    b.game.corp.clicks = 3;
    play(&mut b, "priority_construction");
    resolve(&mut b, &[eli], "new");
    assert_eq!(piece(&b, eli).advancement, 3);
}

// redCorp:107
#[test]
fn open_forum_returns_a_card_then_bamboo_dome_leaves_the_selected_card_on_top() {
    let mut b = corp();
    let dome = live(&mut b, "bamboo_dome", "rd");
    live(&mut b, "open_forum", "new");
    let old = b.game.corp.hand[0].uid;
    let drawn = b.game.corp.deck[0].uid;
    b.game
        .trigger_rezzed_roots(Event::AfterMandatoryDraw)
        .unwrap();
    b.game.settle().unwrap();
    resolve(&mut b, &[old], "rd");
    assert_eq!(b.game.corp.deck[0].uid, old);
    assert!(has(&b.game.corp.hand, drawn));
    let second = b.game.corp.deck[1].uid;
    let third = b.game.corp.deck[2].uid;
    b.game.corp.clicks = 3;
    ability(&mut b, dome, 0);
    resolve(&mut b, &[second, third], "rd");
    assert!(has(&b.game.corp.hand, second));
    assert_eq!(b.game.corp.deck[0].uid, third);
}

#[test]
fn open_forums_order_after_the_draw_and_reveal_the_card_returned_by_the_first() {
    let mut b = table();
    let first = live(&mut b, "open_forum", "new");
    let second = live(&mut b, "open_forum", "new");
    let mandatory = b.game.corp.deck[0].uid;
    let shown = b.game.corp.deck[1].uid;
    begin(&mut b);
    through(&mut b, |b| b.game.prompt.is_some());
    assert!(has(&b.game.corp.hand, mandatory));
    assert_eq!(b.game.corp.deck[0].uid, shown);
    let offers = b.offers();
    assert_eq!(offers.len(), 2);
    assert!(offers.iter().all(|a| a["trigger"] == "afterMandatoryDraw"));
    let revealed = |b: &Board, source, card| {
        let print = piece(b, card).id;
        let events = &b.game.activity().events;
        let reveal = events.iter().find(|e| {
            matches!(&e.fact, crate::Occurrence::Reveal { side: Corp, ids, .. } if ids == &[print])
                && e.origin.cause.source().is_some_and(|s| s.uid == source)
        }).unwrap();
        let actual = crate::Source::from(piece(b, card));
        assert!(events.iter().any(|e| {
            e.parent == Some(reveal.id)
                && e.origin == reveal.origin
                && matches!(&e.fact, crate::Occurrence::ToHand {
                    card, from:crate::Location::Deck, public:true, revealed:true
                } if *card == actual)
        }));
    };
    for (chosen, next) in [(first, second), (second, first)] {
        let mut fork = b.reopen();
        let handle = fork.game.uid(chosen);
        fork.choose(|a| a["card"] == handle);
        assert!(has(&fork.game.corp.hand, shown));
        revealed(&fork, chosen, shown);
        select(&mut fork, chosen, mandatory);
        assert!(has(&fork.game.corp.hand, mandatory));
        revealed(&fork, next, mandatory);
        select(&mut fork, next, shown);
        finish(&mut fork);
        assert_eq!(fork.game.corp.deck[0].uid, shown);
        assert!(has(&fork.game.corp.hand, mandatory));
        assert_eq!(fork.game.corp.hand.len(), 6);
    }
}

// redCorp:262
#[test]
fn restore_rezzes_only_the_chosen_copy_and_removes_the_duplicate() {
    let mut b = table();
    let source = archived(&mut b, "pad_campaign");
    let duplicate = archived(&mut b, "pad_campaign");
    let op = hand(&mut b, "restore");
    start(&mut b);
    b.game.corp.credits = 12;
    play_copy(&mut b, op);
    resolve(&mut b, &[source], "new");
    assert!(piece(&b, source).rezzed);
    assert!(has(&b.game.corp.removed, duplicate));
}
