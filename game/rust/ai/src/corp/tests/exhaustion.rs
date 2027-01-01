//! No operation may spend the mandatory draws reserved for future
//! scoring turns. Winning an agenda ends the game before its draw text.
use super::office::*;
use trace7_rules::{Action, Phase, Side::Corp};

fn late(draws: usize) -> Office {
    let mut t = Office::standard();
    t.game.corp.deck.truncate(draws);
    t
}

#[test]
fn a_larger_cash_payout_beats_refilling_an_already_full_hq() {
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    t.game.corp.clicks = 1;
    let funds = t.add("restructure");
    t.add("reboot_green_level_clearance");
    for _ in 0..4 {
        t.add("closed_accounts");
    }
    assert_eq!(t.pick().card, t.handle(funds));
}

#[test]
fn a_recycler_refills_a_short_hand_but_leaves_a_full_hand_room_for_income() {
    let mut t = Office::standard();
    t.game.corp.credits = 13;
    t.game.corp.clicks = 1;
    let spin = t.add("spin_doctor");
    let cash = t.add("hedge_fund");
    t.add("closed_accounts");
    assert_eq!(t.pick().card, t.handle(spin));
    t.add("closed_accounts");
    t.add("closed_accounts");
    assert_eq!(t.pick().card, t.handle(cash));
}

#[test]
fn a_double_draw_needs_a_click_to_spend_the_excess_and_must_leave_cover_on_rd() {
    let mut t = Office::standard();
    t.game.runner.points = 5;
    let spin = t.put("spin_doctor", "new");
    for _ in 0..4 {
        t.add("closed_accounts");
    }
    t.game.corp.clicks = 1;
    assert_ne!(t.pick().card, t.handle(spin));
    t.game.corp.clicks = 2;
    assert_eq!(t.pick().card, t.handle(spin));
    t.memory
        .knowledge
        .remember_public(&["hedge_fund", "hedge_fund", "offworld_office"], &[]);
    let view = t.observe();
    let seat = crate::Seat::new(&view, &t.memory, t.context());
    assert!(seat.exposes_top(2));
    assert!(!seat.exposes_top(1));
    assert_eq!(
        seat.rez(
            view.offers
                .iter()
                .find(|a| a.card == t.handle(spin))
                .unwrap()
        ),
        0
    );
}

#[test]
fn a_threatened_recycler_waits_for_the_runner_to_approach_the_server() {
    let mut t = Office::standard();
    let spin = t.live("spin_doctor", "new");
    let location = t.site(spin);
    let card = t.copy("closed_accounts");
    t.game.corp.discard.push(card);
    let mut activation = None;
    super::secure::run_with(&mut t, &location, |t| {
        let run = t.observe().run;
        if t.step().card == t.handle(spin) {
            activation = run.map(|r| r.phase);
        }
    });
    assert_eq!(activation, Some("approach-server"));
    assert!(t.game.corp.discard.is_empty());
}

#[test]
fn a_sparse_ice_list_covers_rd_before_taking_income_from_hq() {
    let mut t = Office::standard();
    t.own = pool(&[("diviner", 10), ("pad_campaign", 15), ("petty_cash", 25)]);
    t.game.corp.credits = 5;
    t.game.corp.clicks = 1;
    let ice = t.add("diviner");
    t.add("petty_cash");
    let pick = t.pick();
    assert_eq!(pick.card, t.handle(ice));
    assert_eq!(pick.server.as_deref(), Some("rd"));
}

#[test]
fn a_return_to_rd_can_cover_the_next_turn_but_not_the_initial_draw() {
    for (name, peak, net) in [("sprint", 3, 1), ("mindscaping", 2, 1)] {
        for left in [peak - 1, peak] {
            let mut t = late(left);
            t.add(name);
            let view = t.observe();
            let seat = crate::Seat::new(&view, &t.memory, t.context());
            let offer = view.offers.iter().find(|a| a.kind == "play").unwrap();
            let safe = seat.operation_draw(offer).unwrap() > 0;
            assert_eq!(safe, left == peak, "{name}, R&D has {left}");
            if safe {
                t.choose(|a| a.kind == "play");
                t.settle();
                assert_eq!(t.game.corp.deck.len(), left - net, "{name}");
                assert!(!t.game.is_finished());
            }
        }
    }
}

#[test]
fn variable_income_matches_the_played_operation_after_costs_and_losses() {
    for (name, net) in [
        ("sweeps_week", 5),
        ("reboot_microtransactions", 1),
        ("reboot_retrospective", 5),
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = 4;
        for agenda in ["hostile_takeover", "hostile_takeover", "project_atlas"] {
            super::forfeit::scored(&mut t, agenda);
        }
        for _ in 0..6 {
            t.add("sure_gamble");
        }
        t.add(name);
        let view = t.observe();
        let seat = crate::Seat::new(&view, &t.memory, t.context());
        let offer = view.offers.iter().find(|a| a.kind == "play").unwrap();
        let forecast = seat.cash_gain(offer);
        assert_eq!(forecast, net, "{name}");
        t.choose(|a| a.kind == "play");
        t.settle();
        assert_eq!(i64::from(t.game.corp.credits), 4 + forecast, "{name}");
    }
}

#[test]
fn a_three_card_refill_needs_room_and_a_future_mandatory_draw() {
    let mut table = late(6);
    table.game.corp.clicks = 1;
    table.game.corp.credits = 5;
    table.add("anonymous_tip");
    table.add("priority_requisition");
    let tip = trace7_rules::id("anonymous_tip").ok();
    assert_eq!(table.pick().id, tip);
    table.game.corp.deck.truncate(3);
    assert_ne!(table.pick().id, tip);
    for _ in 0..3 {
        table.top("hedge_fund");
    }
    for _ in 0..4 {
        table.add("closed_accounts");
    }
    assert_ne!(table.pick().id, tip);
}

#[test]
fn an_optional_score_draw_preserves_the_last_two_turns_of_a_known_list() {
    for (left, accept) in [(4, false), (5, true)] {
        let mut t = late(left);
        t.own = pool(&[("hedge_fund", left as u16), ("superconducting_hub", 1)]);
        t.game.goal = 7;
        let hub = t.put("superconducting_hub", "new");
        t.game.piece_mut(hub).unwrap().advancement = 3;
        t.choose(|a| a.kind == "score");
        assert_eq!(t.step().answer, Some(accept));
        assert_eq!(t.game.corp.deck.len(), left - if accept { 2 } else { 0 });
    }
}

#[test]
fn a_free_operation_is_still_unsafe_if_its_draws_exhaust_rd() {
    let mut t = late(3);
    let install = t.add("top_down_solutions");
    assert_eq!(t.pick().card, t.handle(install));
    t.add("sudden_commandment");
    t.choose(|a| a.id.is_some_and(|id| id.name() == "sudden_commandment"));
    t.settle();
    assert!(t.in_hq(install));
    assert_eq!(t.game.corp.deck.len(), 1);
    assert_ne!(t.pick().card, t.handle(install));
}

#[test]
fn winning_midnight_scores_before_the_compulsory_draw() {
    let mut t = late(2);
    let arc = t.put("midnight_3_arcology", "new");
    t.game.piece_mut(arc).unwrap().advancement = 4;
    assert_ne!(t.pick().kind, "score");
    for _ in 0..2 {
        let mut p = t.copy("offworld_office");
        p.faceup = true;
        t.game.corp.points += p.id.card().points.unwrap();
        t.game.corp.scored.push(p);
    }
    assert_eq!(t.pick().kind, "score");
    let blocker = t.rig("the_black_file");
    assert_ne!(t.pick().kind, "score");
    t.game.rig.retain(|p| p.uid != blocker);
    assert_eq!(t.pick().kind, "score");
    t.apply(Action::Score(arc));
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn score_the_small_agenda_first_to_make_midnight_safe() {
    for pair in [false, true] {
        let mut t = late(2);
        t.identity("haas_bioroid_precision_design");
        let mid = t.put("midnight_3_arcology", "new");
        if pair {
            t.game.piece_mut(mid).unwrap().advancement = 4;
        }
        t.put("bran_1_0", "remote1");
        let small = t.add("elivagar_bifurcation");
        t.game.corp.credits = 2;
        t.game.corp.points = t.game.goal - if pair { 3 } else { 1 };
        t.game.phase = Phase::Start;
        t.settle();
        for _ in 0..10 {
            if t.game.winner.is_some() {
                break;
            }
            assert_eq!(t.game.side, Corp);
            t.step();
            if t.game.phase == Phase::Response && t.game.can_combine() {
                t.game.combine().unwrap();
            }
        }
        assert_eq!(t.game.winner, Some(Corp));
        assert!(t.scored(small));
        assert_eq!(t.scored(mid), pair);
    }
}

#[test]
fn humanoid_resources_reserves_enough_draws_for_the_points_in_hq() {
    let mut t = late(4);
    let asset = t.live("humanoid_resources", "new");
    t.add("send_a_message");
    t.add("send_a_message");
    assert_ne!(t.pick().card, t.handle(asset));
    for _ in 0..4 {
        t.top("hedge_fund");
    }
    assert_eq!(t.pick().card, t.handle(asset));
}

#[test]
fn mindscaping_keeps_the_damage_mode_when_the_draw_would_lose() {
    let mut t = late(1);
    let card = t.add("mindscaping");
    assert_ne!(t.pick().card, t.handle(card));
    t.game.runner.tags = 1;
    t.add("sure_gamble");
    t.add("sure_gamble");
    assert_eq!(t.pick().card, t.handle(card));
    t.act();
    assert_eq!(t.game.runner.hand.len(), 1);
    assert_eq!(t.game.corp.deck.len(), 1);
}

#[test]
fn start_two_three_point_scores_only_when_time_and_funding_require_it() {
    let mut t = Office::listed(&[("marjanah", 1), ("sure_gamble", 8)]);
    t.game.turn = 17;
    t.game.corp.points = t.game.goal - 6;
    t.game.runner.points = t.game.goal - 1;
    let wall = t.live("palisade", "new");
    t.rig("marjanah");
    t.add("superconducting_hub");
    t.add("melies_city_luxury_line");
    t.add("melies_city_luxury_line");
    let choose = |t: &Office, draws: i64, credits: i64| {
        let mut view = t.observe();
        view.corp.deck = draws;
        view.corp.credits = credits;
        let next = crate::decide(&view, &Default::default(), t.context()).unwrap();
        view.offers.swap_remove(next.index)
    };
    let site = Some(t.site(wall));
    assert_ne!(choose(&t, 5, 15).server, site);
    assert_ne!(choose(&t, 4, 4).server, site);
    let imminent = choose(&t, 4, 15);
    assert_eq!(imminent.id.unwrap().name(), "melies_city_luxury_line");
    assert_eq!(imminent.server, site);
    t.game.corp.points = t.game.goal - 3;
    assert_ne!(choose(&t, 4, 15).server, site);
}

#[test]
fn cashing_out_uses_the_entire_balance_bound_before_self_trash() {
    let mut t = Office::standard();
    let source = t.live("cybersand_harvester", "new");
    t.game.piece_mut(source).unwrap().credits = 300;
    let before = t.game.corp.credits;
    let handle = t.handle(source);
    let pick = |a: &crate::Offer| a.kind == "ability" && a.card == handle;
    let view = t.observe();
    let seat = crate::Seat::new(&view, &t.memory, t.context());
    let quote = seat.cash_gain(view.offers.iter().find(|a| pick(a)).unwrap());
    assert_eq!(quote, 300);
    t.choose(pick);
    t.settle();
    assert_eq!(i64::from(t.game.corp.credits - before), quote);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == source));
}

#[test]
fn turn_the_last_humanoid_resources_grant_into_immediate_income() {
    let mut t = Office::standard();
    let item = t.live("humanoid_resources", "new");
    t.game.corp.credits = 5;
    for _ in 0..8 {
        t.top("hedge_fund");
    }
    assert_eq!(t.pick().card, t.handle(item));
    t.act();
    assert_eq!(t.game.corp.credits, 13);
}

#[test]
fn compare_granted_operations_after_paying_their_actual_play_costs() {
    let mut t = Office::standard();
    let source = t.live("humanoid_resources", "new");
    t.game.corp.credits = 5;
    let digital = t.add("your_digital_life");
    for _ in 0..4 {
        t.add("hedge_fund");
    }
    let handle = t.handle(source);
    t.choose(|a| a.kind == "ability" && a.card == handle);
    t.settle();
    // The grant follows a draw of three. Digital Life pays seven for
    // two, beating Hedge Fund's nine for five.
    assert!(!t.in_hq(digital));
    assert_eq!(t.game.corp.credits, 14);
}

#[test]
fn cash_in_a_full_hq_and_count_only_the_cards_remaining_after_play() {
    let mut t = Office::standard();
    t.game.corp.credits = 2;
    let payout = t.add("your_digital_life");
    for _ in 0..5 {
        t.add("hedge_fund");
    }
    let v = t.observe();
    let seat = crate::Seat::new(&v, &t.memory, t.context());
    let offer = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.card == t.handle(payout))
        .unwrap();
    assert_eq!(seat.cash_gain(offer), 3);
    let target = t.handle(payout);
    assert_eq!(t.act().card, target);
    assert_eq!(t.game.corp.credits, 5);
}

#[test]
fn a_granted_operation_prices_repeatable_cash_from_the_completed_rooms() {
    let mut t = Office::standard();
    let source = t.live("humanoid_resources", "new");
    for _ in 0..2 {
        let guard = t.live("palisade", "new");
        t.put("nico_campaign", &t.site(guard));
    }
    t.game.corp.credits = 5;
    let income = t.add("fully_operational");
    let fixed = t.add("hedge_fund");
    for _ in 0..3 {
        t.top("hedge_fund");
    }
    let handle = t.handle(source);
    t.choose(|a| a.kind == "ability" && a.card == handle);
    t.settle();
    // Three two-credit choices for one credit beat four credits net.
    assert!(!t.in_hq(income));
    assert!(t.in_hq(fixed));
}

#[test]
fn collect_the_largest_placed_balance_without_selling_the_ice() {
    let mut t = Office::standard();
    let small = t.put("ice_wall", "hq");
    let large = t.put("ice_wall", "rd");
    let root = t.put("project_atlas", "new");
    t.game.corp.credits = 0;
    let play = t.add("commercialization");
    t.game.piece_mut(root).unwrap().advancement = 2;
    let bid = |t: &Office| {
        let v = t.observe();
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.card == t.handle(play))
            .unwrap();
        crate::Seat::new(&v, &t.memory, t.context()).cash_gain(a)
    };
    assert_eq!(bid(&t), 0);
    t.game.piece_mut(small).unwrap().advancement = 1;
    t.game.piece_mut(large).unwrap().advancement = 4;
    assert_eq!(bid(&t), 4);
    t.game.piece_mut(root).unwrap().advancement = 1;
    let target = t.handle(play);
    assert_eq!(t.step().card, target);
    let target = t.handle(large);
    assert_eq!(t.step().card, target);
    assert_eq!(t.game.corp.credits, 4);
    assert_eq!(t.game.piece(large).unwrap().advancement, 4);
}

#[test]
fn mass_income_counts_physical_advanced_cards_even_when_unrezzed() {
    let mut t = Office::standard();
    let guard = t.put("ice_wall", "hq");
    t.put("ice_wall", "rd");
    let host = t.live("full_immersion_recstudio", "new");
    let root = t.put("project_atlas", &t.site(host));
    t.game.piece_mut(root).unwrap().host = Some(host);
    t.game.corp.credits = 3;
    let payout = t.add("mass_commercialization");
    t.game.piece_mut(guard).unwrap().advancement = 3;
    t.game.piece_mut(root).unwrap().advancement = 1;
    let v = t.observe();
    let a = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.card == t.handle(payout))
        .unwrap();
    let seat = crate::Seat::new(&v, &t.memory, t.context());
    assert_eq!(seat.cash_gain(a), 4 - crate::cost(a));
    let target = v
        .installed_cards()
        .find(|p| Some(&p.uid) == t.handle(guard).as_ref())
        .unwrap();
    let (donor, count) = crate::corp::transfer_donor(&v, target, 1).unwrap();
    assert_eq!(Some(donor.uid.clone()), t.handle(root));
    assert_eq!(count, 1);
}

#[test]
fn count_only_occupied_remote_roots_or_only_rezzed_ice_for_the_offered_return() {
    let mut t = Office::standard();
    t.live("ice_wall", "new");
    t.live("ice_wall", "hq");
    t.put("ice_wall", "rd");
    t.put("hokusai_grid", "hq");
    for _ in 0..3 {
        t.put("nico_campaign", "new");
    }
    t.game.corp.credits = 4;
    let center = t.live("awakening_center", "rd");
    let child = t.live("eli_1_0", "rd");
    let rd = t.game.server_mut("rd").unwrap();
    let mut hosted = rd.ice.pop().unwrap();
    assert_eq!(hosted.uid, child);
    hosted.host = Some(center);
    rd.root.push(hosted);
    let rooms = t.add("diversified_portfolio");
    let ice = t.add("peak_efficiency");
    let v = t.observe();
    let seat = crate::Seat::new(&v, &t.memory, t.context());
    for (uid, gain) in [(rooms, 3), (ice, 3)] {
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.card == t.handle(uid))
            .unwrap();
        assert_eq!(seat.cash_gain(a), gain - crate::cost(a));
    }
}
