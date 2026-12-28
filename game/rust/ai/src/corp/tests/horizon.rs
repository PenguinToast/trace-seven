//! A forecast needs to carry both agenda costs and the first payout to the
//! following turn. Assessing a move must not commit the seat's memory.
use super::office::*;
use trace7_rules::{Action, Phase, Side::Runner};

#[test]
fn projected_event_carries_stored_debits_through_a_refresh() {
    use trace7_rules::{id, play::EventWindow};
    let mut t = Office::standard();
    let mercur = t.rig("net_mercur");
    t.game.piece_mut(mercur).unwrap().credits = 2;
    t.rig("public_terminal");
    t.add("inside_job");
    t.add("inside_job");
    let v = t.observe();
    let id = id("inside_job").unwrap();
    let paid = v.opening_event(id, None).unwrap();
    assert_eq!((paid.debit.pool, paid.debit.shared), (0, 1));
    for (refreshed, pool) in [(false, 1), (true, 0)] {
        let next = v
            .projected_event(id, None, EventWindow::AfterPlay { paid, refreshed })
            .unwrap();
        assert_eq!((next.debit.pool, next.debit.shared), (pool, 1));
    }
}

#[test]
fn projected_event_sets_aside_the_cards_consumed_before_the_run() {
    let mut t = Office::standard();
    t.add("finality");
    let id = trace7_rules::id("finality").unwrap();
    let v = t.observe();
    assert!(v.opening_event(id, None).is_none());
    let quote = v.event_quote(id, None, Default::default()).unwrap();
    assert_eq!(quote.cards, 2);
    t.add("sure_gamble");
    assert_eq!(t.observe().opening_event(id, None), Some(quote));
}

#[test]
fn extra_access_requires_the_taxed_event_and_eligible_opening_credits() {
    let event = "the_makers_eye";
    let mut t = Office::listed(&[(event, 2)]);
    t.live("student_loans", "new");
    t.add(event);
    t.game.runner.credits = 2;
    let extra = |t: &Office| {
        let v = t.observe();
        t.memory
            .knowledge
            .expected_extra_accesses(&v, Some(&t.opponent), "rd")
    };
    assert!(extra(&t) > 0.);
    let mut copy = t.copy(event);
    copy.faceup = true;
    t.game.runner.discard.push(copy);
    for cash in [2, 3, 4] {
        t.game.runner.credits = cash;
        assert_eq!(extra(&t) > 0., cash == 4);
    }
    t.game.runner.credits = 3;
    t.rig("urban_art_vernissage");
    assert_eq!(extra(&t), 0.);
    t.rig("public_terminal");
    assert!(extra(&t) > 0.);

    // The Corp can estimate the holding even if this deal contains a
    // different hidden card. The exact print in grip is never an input.
    let chance = extra(&t);
    t.game.runner.hand[0].id = trace7_rules::id("diesel").unwrap();
    assert_eq!(extra(&t), chance);
}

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

#[test]
fn reinvest_before_all_seven_points_are_visible() {
    let mut t = Office::standard();
    t.game.goal = 7;
    t.live("enigma", "hq");
    let wall = t.live("palisade", "new");
    let cheap = t.add("project_atlas");
    let paying = t.add("offworld_office");
    t.game.corp.clicks = 5;
    t.game.corp.credits = 4;
    // Only four points are known. Office can pay for the next
    // score a turn sooner, but only if the room can still hold it.
    t.rig("corroder");
    assert_eq!(t.pick().card, t.handle(cheap));
    t.live("enigma", &t.site(wall));
    assert_eq!(t.pick().card, t.handle(paying));
    t.turn(5);
    assert!(t.scored(paying));
    t.ai_both_until(130, |o| o.scored(cheap));
    assert_eq!(t.game.corp.points, 4);
}

#[test]
fn value_of_vacating_the_only_scoring_room_is_marginal() {
    let mut t = Office::standard();
    t.game.goal = 7;
    t.live("palisade", "hq");
    let wall = t.live("palisade", "new");
    let first = t.put("project_atlas", &t.site(wall));
    t.game.piece_mut(first).unwrap().advancement = 2;
    t.add("project_atlas");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 4;
    let value = |t: &Office| {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let scores = s.competing_scores();
        assert_eq!(scores.len(), 1);
        assert!(!scores[0].0.wins);
        scores[0].1.value()
    };
    let opens = value(&t);
    // An identical vacant room provides the same future option.
    t.live("palisade", "new");
    assert!(value(&t) < opens);
}

#[test]
fn the_next_mandatory_draw_can_use_the_room_but_cannot_see_deck_order() {
    let mut t = Office::standard();
    t.game.goal = 7;
    let wall = t.live("palisade", "new");
    let first = t.put("project_atlas", &t.site(wall));
    t.game.piece_mut(first).unwrap().advancement = 2;
    t.game.corp.clicks = 1;
    t.game.corp.credits = 4;
    t.game.corp.deck[0].id = trace7_rules::id("project_atlas").unwrap();
    let value = |t: &Office| {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let scores = s.competing_scores();
        assert_eq!(scores.len(), 1);
        scores[0].1.value()
    };
    let baseline = value(&t);
    t.own = pool(&[("palisade", 1), ("project_atlas", 2), ("hedge_fund", 7)]);
    let possible = value(&t);
    assert!(possible > baseline);
    t.game.corp.deck.reverse();
    assert_eq!(value(&t), possible);
    t.live("palisade", "new");
    t.own = pool(&[("palisade", 2), ("project_atlas", 2), ("hedge_fund", 7)]);
    assert_eq!(value(&t), baseline);
}

#[test]
fn build_for_the_answer_the_runner_can_draw_before_a_delayed_score() {
    let mut changed = false;
    for (answer, expected) in [("corroder", "enigma"), ("gordian_blade", "palisade")] {
        let mut t = Office::listed(&[(answer, 3), ("sure_gamble", 5)]);
        for card in t.game.runner.deck.iter_mut().take(3) {
            card.id = trace7_rules::id(answer).unwrap();
        }
        t.live("palisade", "hq");
        t.live("palisade", "rd");
        t.game.corp.clicks = 2;
        t.game.corp.credits = 10;
        t.add("offworld_office");
        t.add("enigma");
        t.add("palisade");
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        let initial = seat.development(&crate::Menu::default()).unwrap();
        assert_eq!(v.runner.hand_size, 0);
        let choice = t.pick();
        changed |= v.offers[initial].id != choice.id;
        assert_eq!(
            choice.server.as_deref(),
            Some("new"),
            "{answer} {:?} initial {:?}",
            choice.id,
            v.offers[initial].id
        );
        assert_eq!(
            choice.id,
            Some(trace7_rules::id(expected).unwrap()),
            "{answer} initial {:?}",
            v.offers[initial].id
        );
    }
    assert!(
        changed,
        "the funded reply can overturn the ordinary ice choice"
    );
}

#[test]
fn compare_scoring_walls_for_a_possible_draw_only_from_a_registered_pool() {
    let mut t = Office::listed(&[("corroder", 3), ("sure_gamble", 5)]);
    t.game.corp.credits = 10;
    t.add("palisade");
    t.add("enigma");
    t.game.corp.deck[0].id = trace7_rules::id("offworld_office").unwrap();
    let observe = |o: &Office| {
        let v = o.observe();
        let s = crate::Seat::new(&v, &o.memory, o.context());
        let first = v
            .offers
            .iter()
            .position(|a| {
                a.server.as_deref() == Some("new") && a.id == trace7_rules::id("palisade").ok()
            })
            .unwrap();
        s.compare_lane(&s.development_scores(), first)
            .and_then(|(i, _)| v.offers[i].id)
    };
    assert_eq!(observe(&t), None);
    t.own = pool(&[
        ("offworld_office", 1),
        ("hedge_fund", 7),
        ("palisade", 1),
        ("enigma", 1),
    ]);
    assert_eq!(observe(&t), trace7_rules::id("enigma").ok());
    t.game.corp.deck.reverse();
    assert_eq!(observe(&t), trace7_rules::id("enigma").ok());
}

#[test]
fn keep_the_finishing_accelerator_and_prize_in_hq_when_the_remote_can_be_answered() {
    let mut t = Office::listed(&[("atman", 1), ("sure_gamble", 7)]);
    t.game.goal = 7;
    t.game.corp.points = 2;
    t.game.runner.points = 5;
    t.game.corp.credits = 18;
    t.game.corp.clicks = 1;
    t.game.runner.deck[0].id = trace7_rules::id("atman").unwrap();
    t.live("ice_wall", "hq");
    t.live("ice_wall", "new");
    let target = t.add("project_atlas");
    t.add("biotic_labor");
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    let bank = v.offers.iter().position(|a| a.kind == "credit").unwrap();
    assert!(s.compare_lane(&s.development_scores(), bank).is_none());
    assert_ne!(t.pick().card, t.handle(target));
    t.next_turn();
    t.turn(3);
    assert!(t.scored(target));
}

#[test]
fn a_later_affordable_breaker_distinguishes_equal_opening_hq_stops() {
    let mut t = Office::listed(&[("corroder", 3), ("sure_gamble", 5)]);
    t.game.runner.credits = 0;
    for p in t.game.runner.deck.iter_mut().take(3) {
        p.id = trace7_rules::id("corroder").unwrap();
    }
    t.add("palisade");
    t.add("enigma");
    let compare = |o: &Office| {
        let v = o.observe();
        let s = crate::Seat::new(&v, &o.memory, o.context());
        let first = v
            .offers
            .iter()
            .position(|a| {
                a.id == trace7_rules::id("palisade").ok() && a.server.as_deref() == Some("hq")
            })
            .unwrap();
        s.compare_central_walls(&s.development_scores(), first)
            .and_then(|(i, _)| v.offers[i].id)
    };
    // No known HQ stake. Both walls remain available.
    assert_eq!(compare(&t), None);
    t.add("offworld_office");
    // Neither answer is affordable now. One can be drawn, installed
    // and paid after a turn earning credits.
    assert_eq!(compare(&t), trace7_rules::id("enigma").ok());
    t.game.corp.deck.clear();
    // No further Corp turn to benefit from that protection.
    assert_eq!(compare(&t), None);
}

#[test]
fn change_centrals_only_for_accessible_cards_and_a_fully_priced_hand() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.add("palisade");
    t.game.corp.deck[0].id = trace7_rules::id("offworld_office").unwrap();
    t.own = pool(&[("offworld_office", 1), ("hedge_fund", 7), ("palisade", 1)]);
    let change = |o: &Office, top: &[&str]| {
        let v = o.observe();
        let mut memory = crate::Memory::default();
        memory.knowledge.remember_public(top, &[]);
        let s = crate::Seat::new(&v, &memory, o.context());
        let first = v
            .offers
            .iter()
            .position(|a| {
                a.id == trace7_rules::id("palisade").ok() && a.server.as_deref() == Some("hq")
            })
            .unwrap();
        s.compare_central_walls(&s.development_scores(), first)
            .and_then(|(i, _)| v.offers[i].server.clone())
    };
    assert_eq!(change(&t, &["offworld_office"]).as_deref(), Some("rd"));
    t.game.corp.deck.swap(0, 1);
    assert_eq!(change(&t, &["hedge_fund", "offworld_office"]), None);
    t.game.corp.deck.swap(0, 1);
    t.add("obokata_protocol");
    t.own
        .insert(trace7_rules::id("obokata_protocol").unwrap(), 1);
    // Excluding a grip payment makes the estimated HQ stake incomplete.
    assert_eq!(change(&t, &["offworld_office"]), None);
}

mod joint;

#[test]
fn a_counter_charge_competes_with_income_before_two_encounters() {
    let mut t = Office::standard();
    let outer = t.live("wall_of_static", "new");
    let name = t.site(outer);
    t.live("wall_of_static", &name);
    t.rig("crypsis");
    let aim = t.add("project_atlas");
    t.opponent = pool(&[("crypsis", 1)]);
    for cash in [5, 6] {
        t.game.runner.credits = cash;
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        let target = v
            .hand
            .iter()
            .find(|p| Some(&p.uid) == t.handle(aim).as_ref())
            .unwrap();
        let risk = seat.contest_risk(
            seat.server(&name),
            super::super::defense::Layer::Current,
            0,
            target,
        );
        assert_eq!(risk, if cash == 6 { 1. } else { 0. });
    }
}

#[test]
fn a_funded_second_turn_reply_can_close_the_window_for_a_larger_score() {
    for (cash, wait) in [(0, true), (1, false)] {
        let mut t = Office::listed(&[("diesel", 3), ("corroder", 1)]);
        t.game.turn = 3;
        t.game.corp.credits = 4;
        t.game.corp.clicks = 1;
        t.game.runner.credits = cash;
        t.rig("corroder");
        for s in ["hq", "rd"] {
            t.live("enigma", s);
        }
        // Eight credits to break through. After a full turn of wages,
        // the next approach has three more clicks free to earn the fare.
        let wall = t.live("wall_of_static", "new");
        let room = t.site(wall);
        for name in ["wall_of_static", "bastion", "ice_wall"] {
            t.live(name, &room);
        }
        let short = t.add("superconducting_hub");
        t.add("send_a_message");
        let v = t.observe();
        t.memory.knowledge.observe(&v, 2, true);
        t.game.turn += 1;
        let handle = t.handle(short);
        let first = t.act();
        if wait {
            assert_eq!(first.kind, "credit");
        } else {
            assert_eq!(first.card, handle);
            t.next_turn();
            t.turn(3);
            assert!(t.scored(short));
        }
    }
}
