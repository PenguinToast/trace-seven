//! A forecast needs to carry both agenda costs and the first payout to the
//! following turn. Assessing a move must not commit the seat's memory.
use super::office::*;
use trace7_rules::{Action, Phase, Side::Runner};

#[test]
fn office_funds_a_second_install_and_the_last_required_draw() {
    let mut t = Office::standard();
    t.game.turn = 3;
    t.game.corp.points = t.game.goal - 5;
    t.live("palisade", "hq");
    t.live("palisade", "rd");
    t.put("palisade", "new");
    let office = t.add("offworld_office");
    let message = t.add("send_a_message");
    t.game.corp.deck.truncate(3);
    let v = t.observe();
    t.memory.knowledge.observe(&v, 2, true);
    t.game.turn += 1;
    for (cash, expected) in [(8, office), (11, message)] {
        t.game.corp.credits = cash;
        let v = t.observe();
        let review = crate::decide(&v, &t.memory, t.context()).unwrap();
        assert_eq!(t.memory.knowledge.flood_turns(), 1);
        assert_eq!(t.pick().card, v.offers[review.index].card);
        assert_eq!(v.offers[review.index].card, t.handle(expected));
        if cash == 8 {
            let seat = crate::Seat::new(&v, &review.memory, t.context());
            let room = seat.server(v.offers[review.index].server.as_deref().unwrap());
            let targets = [office, message].map(|uid| {
                v.hand
                    .iter()
                    .find(|p| Some(&p.uid) == t.handle(uid).as_ref())
                    .unwrap()
            });
            let forecast = seat
                .bank()
                .schedule(targets, seat.guard(room, cash.into()).paid);
            let line = [0, 1].map(|i| (targets[i].id.unwrap().name(), forecast[i].unwrap().score));
            assert_eq!(line, [("offworld_office", 1), ("send_a_message", 3)]);
        }
    }
}

#[test]
fn fill_one_more_protected_room_to_score_with_flood_and_nanomanagement() {
    let mut t = Office::standard();
    t.live("pharos", "hq");
    for i in 0..4 {
        let wall = t.live("palisade", "new");
        if i < 2 {
            t.live("nico_campaign", &t.site(wall));
        }
    }
    let asset = t.add("tiered_subscription");
    let agenda = t.add("melies_city_luxury_line");
    t.add("flood_the_market");
    t.add("nanomanagement");
    t.game.corp.credits = 9;
    t.own = pool(&[
        ("nico_campaign", 2),
        ("fully_operational", 3),
        ("nanomanagement", 1),
        ("flood_the_market", 2),
        ("tiered_subscription", 1),
        ("melies_city_luxury_line", 3),
        ("palisade", 4),
        ("pharos", 1),
    ]);
    assert_eq!(t.act().id, Some(t.piece(asset).id));
    for _ in 0..6 {
        if t.game.corp.clicks == 0 {
            break;
        }
        t.act();
    }
    assert!(t.in_hq(agenda));
    t.next_turn();
    for _ in 0..8 {
        if t.game.corp.points > 0 {
            break;
        }
        t.act();
    }
    assert_eq!(t.game.corp.points, 3);
}

#[test]
fn an_optional_shuffle_keeps_both_prizes_and_returns_the_duplicate() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    let stolen = t.add("next_big_thing");
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run("hq".into()));
    for _ in 0..64 {
        if t.game.phase == Phase::Action && t.game.run.is_none() {
            break;
        }
        let menu = t.game.actions();
        t.apply(
            menu.iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or(&menu[0])
                .clone(),
        );
    }
    assert_eq!(t.piece(stolen).agenda, 1);
    t.game.active = trace7_rules::Side::Corp;
    t.game.side = trace7_rules::Side::Corp;
    t.game.phase = Phase::Response;
    t.game.combine().unwrap();
    t.game.corp.points = t.game.goal - 5;
    t.live("palisade", "hq");
    t.live("palisade", "new");
    t.add("offworld_office");
    t.add("offworld_office");
    t.add("send_a_message");
    t.turn(1);
    assert_eq!(t.piece(stolen).agenda, 0);
    let mut kept: Vec<_> = t
        .game
        .corp
        .hand
        .iter()
        .filter(|p| p.id.card().kind == trace7_rules::Kind::Agenda)
        .map(|p| p.id.name())
        .collect();
    kept.sort_unstable();
    assert_eq!(kept, ["offworld_office", "send_a_message"]);
}

#[test]
fn complete_a_protected_room_if_the_counter_gain_alone_funds_a_score() {
    for bank in [0, 5] {
        let mut t = Office::standard();
        t.live("pharos", "hq");
        for i in 0..4 {
            let wall = t.live("palisade", "new");
            if i < 2 {
                t.put("tiered_subscription", &t.site(wall));
            }
        }
        let root = t.add("nico_campaign");
        let prize = t.add("offworld_office");
        t.add("flood_the_market");
        t.game.corp.credits = bank;
        t.game.corp.clicks = 1;
        let v = t.observe();
        let ai = crate::Seat::new(&v, &t.memory, t.context());
        assert_eq!(ai.prepare_protected_placement().is_some(), bank != 0);
        if bank != 0 {
            let expected = t.handle(root);
            assert_eq!(t.act().card, expected);
            t.next_turn();
            t.turn(3);
            assert!(t.scored(prize));
        }
    }
}

#[test]
fn reinvest_a_costlier_score_only_if_the_remaining_prizes_fit_before_exhaustion() {
    let mut t = Office::standard();
    t.game.goal = 7;
    t.live("palisade", "hq");
    let wall = t.live("palisade", "new");
    let cheap = t.add("project_atlas");
    let paying = t.add("offworld_office");
    t.add("global_food_initiative");
    t.game.corp.clicks = 5;
    t.game.corp.deck.truncate(4);

    // With a spare credit either order funds the remaining pair in
    // four turns. Keep the cheaper immediate score.
    t.game.corp.credits = 5;
    assert_eq!(t.pick().card, t.handle(cheap));
    t.game.corp.credits = 4;
    let last = t.game.corp.deck.pop().unwrap();
    // Three draws cannot fund two normal staging windows.
    assert_eq!(t.pick().card, t.handle(cheap));
    t.game.corp.deck.push(last);
    // Paying for a fresh defense consumes the extra margin.
    t.game.piece_mut(wall).unwrap().rezzed = false;
    assert_eq!(t.pick().card, t.handle(cheap));
    t.game.piece_mut(wall).unwrap().rezzed = true;
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    assert_eq!(s.fast_score().unwrap().target, t.handle(cheap).unwrap());
    assert_eq!(s.competing_scores()[0].0.target, t.handle(paying).unwrap());
    let selected = t.handle(paying);
    assert_eq!(t.act().card, selected);
    t.turn(4);
    assert!(t.scored(paying));
    assert_eq!(t.game.corp.credits, 7);
    t.ai_both_until(200, |o| o.game.winner.is_some());
    assert_eq!(t.game.corp.points, 7);
}
