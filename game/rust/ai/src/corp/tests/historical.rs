//! Scoring plans for earlier printed sets using the same seat observations.
use super::office::*;
use trace7_rules::{Phase, Side::Corp, Uid};

fn discard(t: &mut Office, print: &str) -> Uid {
    let p = t.copy(print);
    let uid = p.uid;
    t.game.corp.discard.push(p);
    uid
}

fn turn(t: &mut Office, clicks: u8) {
    // The reference constructs a fresh pilot for each separate turn.
    t.memory = Default::default();
    t.turn(clicks)
}

#[test]
fn vanity_can_stay_concealed_until_two_full_scoring_turns_are_affordable() {
    let mut t = Office::standard();
    let field = t.put("lotus_field", "new");
    let doc = t.add("vanity_project");
    t.game.corp.credits = 6;
    turn(&mut t, 1);
    assert!(t.in_hq(doc));
    t.game.corp.credits = 12;
    turn(&mut t, 1);
    assert_eq!(t.site(doc), t.site(field));
    assert_eq!(t.piece(doc).advancement, 0);
    t.next_turn();
    turn(&mut t, 3);
    assert_eq!(t.piece(doc).advancement, 3);
    t.next_turn();
    turn(&mut t, 3);
    assert!(t.scored(doc));
}

#[test]
fn break_a_marilyn_stalemate_with_lethal_philotic_in_another_remote() {
    let mut t = Office::standard();
    t.identity("jinteki_potential_unleashed");
    t.game.turn = 35;
    t.game.corp.credits = 40;
    t.game.corp.deck.truncate(2);
    for name in ["house_of_knives", "nisei_mk_ii", "nisei_mk_ii"] {
        let mut p = t.copy(name);
        p.faceup = true;
        t.game.runner.points += p.id.card().points.unwrap();
        t.game.runner.scored.push(p);
    }
    t.add("diesel");
    let campaign = t.live("marilyn_campaign", "new");
    t.add("paper_trail");
    let prize = t.add("philotic_entanglement");
    t.add("marilyn_campaign");
    turn(&mut t, 3);
    assert_ne!(t.site(prize), t.site(campaign));
    assert_eq!(t.piece(prize).advancement, 0);
    t.next_turn();
    turn(&mut t, 3);
    assert_eq!(t.game.winner, Some(Corp));
    assert!(t.scored(prize));
}

#[test]
fn biotic_then_astros_own_counter_fund_consecutive_scores() {
    let mut t = Office::standard();
    t.game.corp.credits = 9;
    t.add("biotic_labor");
    let astro = t.add("astroscript_pilot_program");
    turn(&mut t, 3);
    assert!(t.scored(astro));
    assert_eq!(t.piece(astro).agenda, 1);
    let next = t.add("project_beale");
    turn(&mut t, 3);
    assert!(t.scored(next));
    assert_eq!(t.piece(astro).agenda, 0);
}

#[test]
fn sansan_applies_once_at_its_actual_server_and_only_needs_one_rez() {
    for active in [false, true] {
        let mut t = Office::standard();
        let grid = if active {
            t.live("sansan_city_grid", "new")
        } else {
            t.put("sansan_city_grid", "new")
        };
        t.game.corp.credits = if active { 2 } else { 8 };
        let agenda = t.add("project_atlas");
        turn(&mut t, 3);
        assert!(t.piece(grid).rezzed);
        assert!(t.scored(agenda));
        assert_eq!(t.game.corp.credits, 0);
    }
}

#[test]
fn paid_placement_keeps_the_score_target_and_the_quoted_bank() {
    for swap in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 7;
        t.game.runner.tags = 7;
        if swap {
            t.put("government_takeover", "new");
        }
        let target = t.put("offworld_office", "new");
        if !swap {
            t.put("government_takeover", "new");
        }
        t.add("psychographics");
        turn(&mut t, 1);
        assert!(t.scored(target));
        assert_eq!(t.game.corp.credits, 7 - 4 + 7);
    }
}
#[test]
fn a_distributed_shipment_keeps_enough_counters_on_the_agenda_to_score() {
    for swap in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 7;
        t.game.runner.tags = 2;
        if swap {
            t.put("government_takeover", "new");
        }
        let target = t.put("offworld_office", "new");
        if !swap {
            t.put("government_takeover", "new");
        }
        t.add("shipment_from_vladisibirsk");
        turn(&mut t, 1);
        assert!(t.scored(target));
    }
}
#[test]
fn unrestricted_and_expend_placements_do_not_miss_a_winning_target() {
    for tool in ["shipment_from_tennin", "slash_and_burn_agriculture"] {
        for swap in [false, true] {
            let mut t = Office::standard();
            t.game.turn = 4;
            t.game.corp.points = t.game.goal - 2;
            if swap {
                t.put("government_takeover", "new");
            }
            let target = t.put("offworld_office", "new");
            t.game.piece_mut(target).unwrap().advancement = 2;
            if !swap {
                t.put("government_takeover", "new");
            }
            t.add(tool);
            turn(&mut t, 1);
            assert!(t.scored(target), "{tool}, {swap}");
        }
    }
}
#[test]
fn overadvancing_for_points_checks_the_actual_counter_value() {
    // Both agendas earn a counter per pair of extra advancements.
    // Only one gets a point for it. The sixth token buys no point.
    for (name, wins, bank) in [("braintrust", false, 3), ("project_beale", true, 1)] {
        let mut t = Office::standard();
        t.game.corp.credits = 6;
        t.game.runner.tags = 6;
        t.game.corp.clicks = 1;
        t.game.corp.points = t.game.goal - 3;
        let target = t.put(name, "new");
        t.add("psychographics");
        let v = t.observe();
        let ai = crate::Seat::new(&v, &t.memory, t.context());
        let line = ai.fast_score().unwrap();
        assert_eq!(line.wins, wins);
        turn(&mut t, 1);
        assert!(t.scored(target));
        assert_eq!(t.game.corp.credits, bank);
    }
}

#[test]
fn transfer_prefers_ice_that_already_used_its_rez_discount() {
    let mut t = Office::standard();
    let hidden = t.put("asteroid_belt", "hq");
    let live = t.live("asteroid_belt", "rd");
    for uid in [hidden, live] {
        t.game.piece_mut(uid).unwrap().advancement = 3;
    }
    t.add("trick_of_light");
    let agenda = t.add("firmware_updates");
    turn(&mut t, 3);
    assert!(t.scored(agenda));
    assert_eq!(t.piece(hidden).advancement, 3);
    assert_eq!(t.piece(live).advancement, 1);
}

#[test]
fn two_operations_cannot_transfer_the_same_counters_to_score_from_hq() {
    let mut t = Office::standard();
    t.game.corp.clicks = 3;
    let donor = t.put("ice_wall", "rd");
    t.game.piece_mut(donor).unwrap().advancement = 2;
    t.add("trick_of_light");
    t.add("trick_of_light");
    t.add("offworld_office");
    let v = t.observe();
    assert!(
        crate::Seat::new(&v, &t.memory, t.context())
            .fast_score()
            .is_none()
    );
}

#[test]
fn a_transfer_can_spend_an_unfinished_agenda_to_score_now() {
    for from_ice in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 3;
        let donor = t.put("government_takeover", "new");
        t.game.piece_mut(donor).unwrap().advancement = 2;
        if from_ice {
            let wall = t.put("ice_wall", "rd");
            t.game.piece_mut(wall).unwrap().advancement = 2;
        }
        t.add("trick_of_light");
        let recipient = t.add("firmware_updates");
        turn(&mut t, 3);
        assert!(t.scored(recipient));
        assert_eq!(t.piece(donor).advancement, if from_ice { 2 } else { 0 });
    }
}

#[test]
fn trick_of_light_moves_saved_advances_and_psychographics_overadvances_beale() {
    let mut t = Office::standard();
    let wall = t.put("ice_wall", "rd");
    t.game.piece_mut(wall).unwrap().advancement = 2;
    t.add("trick_of_light");
    let atlas = t.add("project_atlas");
    turn(&mut t, 3);
    assert!(t.scored(atlas));
    assert_eq!(t.piece(wall).advancement, 0);
    let mut t = Office::standard();
    t.game.runner.tags = 5;
    t.add("psychographics");
    let beale = t.add("project_beale");
    turn(&mut t, 2);
    assert!(t.scored(beale));
    assert_eq!(t.piece(beale).agenda, 1);
}

#[test]
fn jackson_recovers_the_agenda_from_archives_instead_of_emptying_rd() {
    let mut t = Office::standard();
    let jackson = t.put("jackson_howard", "new");
    for _ in 0..3 {
        discard(&mut t, "hedge_fund");
    }
    let agenda = discard(&mut t, "priority_requisition");
    t.game.corp.deck.truncate(2);
    t.game.corp.clicks = 0;
    for _ in 0..8 {
        if t.game.actions().len() <= 1 || t.pick().kind == "end-turn" {
            break;
        }
        t.act();
    }
    assert!(t.game.corp.deck.iter().any(|p| p.uid == agenda));
    assert!(
        !t.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == jackson))
    );
}

#[test]
fn cyberdex_purges_clot_before_the_fast_score() {
    let mut t = Office::standard();
    let clot = t.rig("clot");
    t.put("cyberdex_virus_suite", "archives");
    t.add("biotic_labor");
    let doc = t.add("project_vitruvius");
    turn(&mut t, 3);
    assert!(t.game.runner.discard.iter().any(|p| p.uid == clot));
    assert!(t.scored(doc));
}

#[test]
fn mushin_sets_up_the_ambush_but_keeps_the_future_perfect_in_hq() {
    for bait in [true, false] {
        let mut t = Office::standard();
        let agenda = t.add("the_future_perfect");
        let mushin = t.add("mushin_no_shin");
        let trap = bait.then(|| t.add("project_junebug"));
        turn(&mut t, 2);
        assert!(t.in_hq(agenda));
        if let Some(trap) = trap {
            assert_eq!(t.piece(trap).advancement, 3);
        } else {
            assert!(t.in_hq(mushin));
        }
    }
}

#[test]
fn melange_stays_hidden_until_three_clicks_can_buy_the_payout() {
    let mut t = Office::standard();
    let mine = t.put("melange_mining_corp", "new");
    t.game.corp.credits = 2;
    turn(&mut t, 2);
    assert!(!t.piece(mine).rezzed);
    let bank = t.game.corp.credits;
    turn(&mut t, 3);
    assert!(t.piece(mine).rezzed);
    assert_eq!(t.game.corp.credits, bank + 6);
}

#[test]
fn reboot_astro_cannot_spend_its_counter_on_a_fresh_install() {
    let mut t = Office::standard();
    t.game.corp.credits = 14;
    t.add("reboot_biotic_labor");
    let astro = t.add("reboot_astroscript_pilot_program");
    turn(&mut t, 3);
    assert!(t.scored(astro));
    let next = t.add("project_beale");
    turn(&mut t, 3);
    assert!(!t.scored(next));
    assert_eq!(t.piece(astro).agenda, 1);
}

#[test]
fn tennin_advances_the_agenda_even_with_a_hidden_runner_target() {
    let mut t = Office::listed(&[("faust", 1)]);
    t.identity("tennin_institute_the_secrets_within");
    t.game.runner.identity.id = trace7_rules::id("apex_invasive_predator").unwrap();
    let hidden = t.rig("faust");
    t.game.piece_mut(hidden).unwrap().faceup = false;
    let agenda = t.put("nisei_mk_ii", "new");
    t.game.phase = Phase::Start;
    t.settle();
    assert_eq!(t.piece(agenda).advancement, 1);
    assert_eq!(t.piece(hidden).advancement, 0);
}

fn score_print(t: &mut Office, print: &str) {
    let mut p = t.copy(print);
    p.faceup = true;
    t.game.corp.points += p.id.card().points.unwrap();
    t.game.corp.scored.push(p);
}

#[test]
fn cover_the_mandatory_draw_before_finishing_a_score() {
    for print in ["hades_fragment", "reboot_hades_fragment"] {
        let mut t = Office::standard();
        t.game.turn = 12;
        t.game.corp.credits = 8;
        score_print(&mut t, print);
        score_print(&mut t, "project_atlas");
        let target = t.put("project_vitruvius", "new");
        t.game.corp.deck.clear();
        discard(&mut t, "hedge_fund");
        discard(&mut t, "ice_wall");
        t.game.phase = Phase::Start;
        t.settle();
        assert_eq!(t.game.winner, None, "{print}");
        assert_eq!(t.game.corp.discard.len(), 1);
        turn(&mut t, 3);
        assert!(t.scored(target), "{print}");
        assert_eq!(t.game.winner, Some(Corp));
    }
}

#[test]
fn recover_a_scoring_target_without_leaving_another_for_the_runner() {
    let mut t = Office::standard();
    score_print(&mut t, "reboot_hades_fragment");
    t.game.corp.deck.clear();
    discard(&mut t, "hedge_fund");
    discard(&mut t, "hostile_takeover");
    let target = discard(&mut t, "project_atlas");
    t.game.phase = Phase::Start;
    t.settle();
    assert!(t.in_hq(target));
    assert!(t.game.corp.deck.is_empty());
}

#[test]
fn exhausted_scoring_options_do_not_start_a_perpetual_income_cycle() {
    let mut t = Office::standard();
    t.game.turn = 101;
    score_print(&mut t, "reboot_hades_fragment");
    t.game.corp.deck.clear();
    discard(&mut t, "hedge_fund");
    t.game.phase = Phase::Start;
    t.settle();
    assert_eq!(t.game.reason.as_deref(), Some("exhaustion"));
}

#[test]
fn hades_can_recover_and_stage_a_contested_score_after_a_prolonged_stalemate() {
    for print in ["hades_fragment", "reboot_hades_fragment"] {
        let mut t = Office::standard();
        t.game.turn = 31;
        t.game.corp.credits = 40;
        score_print(&mut t, print);
        discard(&mut t, "hedge_fund");
        let target = discard(&mut t, "mandatory_upgrades");
        t.game.phase = Phase::Start;
        t.settle();
        assert_eq!(t.game.corp.deck.last().unwrap().uid, target);
        let prize = t.game.corp.deck.pop().unwrap();
        t.game.corp.hand.push(prize);
        for _ in 0..3 {
            t.add("punitive_counterstrike");
        }
        turn(&mut t, 1);
        assert!(!t.site(target).is_empty());
        t.next_turn();
        turn(&mut t, 3);
        t.next_turn();
        turn(&mut t, 3);
        assert!(t.scored(target));
    }
}

#[test]
fn spend_a_scored_damage_counter_while_the_run_is_live() {
    use trace7_rules::{Action, Side::Runner};
    for grip in [0, 2] {
        let mut t = Office::new();
        let mut source = t.copy("house_of_knives");
        source.faceup = true;
        source.agenda = 3;
        let uid = source.uid;
        t.game.corp.scored.push(source);
        for _ in 0..grip {
            t.add("sure_gamble");
        }
        t.game.active = Runner;
        t.game.side = Runner;
        t.apply(Action::Run("hq".into()));
        t.apply(Action::Continue);
        assert_eq!(t.step().card, t.handle(uid));
        assert_eq!(t.game.winner, (grip == 0).then_some(Corp));
        assert_eq!(t.piece(uid).agenda, 2);
        if grip > 0 {
            assert_eq!(t.game.runner.hand.len(), grip - 1);
        }
    }
}

#[test]
fn use_the_last_counter_window_before_damage_and_end_the_run() {
    use trace7_rules::{
        Action,
        Side::Runner,
        priority::{Decision, Mode, policy},
    };
    let mut t = Office::new();
    let mut source = t.copy("house_of_knives");
    source.faceup = true;
    source.agenda = 1;
    let uid = source.uid;
    t.game.corp.scored.push(source);
    t.live("wall_of_thorns", "hq");
    t.add("sure_gamble");
    t.add("sure_gamble");
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run("hq".into()));
    for _ in 0..12 {
        if t.game.window() == Some("encounter-ice") && t.game.side == Corp {
            break;
        }
        t.pass();
    }
    assert_eq!(t.game.window(), Some("encounter-ice"));
    assert_eq!(
        policy(&t.game, &t.game.actions(), Mode::Smart, true),
        Decision::Stop
    );
    assert_eq!(t.step().card, t.handle(uid));
    t.settle();
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn price_both_operation_fees_before_delaying_a_funded_score() {
    for reverse in [false, true] {
        let mut t = Office::standard();
        t.add("consulting_visit");
        t.add("offworld_office");
        t.put("lotus_field", "new");
        t.top("restructure");
        t.own = pool(&[
            ("consulting_visit", 1),
            ("offworld_office", 1),
            ("lotus_field", 1),
            ("hedge_fund", 8),
            ("restructure", 1),
        ]);
        if reverse {
            t.game.corp.deck.reverse();
        }
        t.game.corp.clicks = 2;
        t.game.corp.credits = 11;
        // Only Hedge Fund is affordable after the search, and the net
        // two credits cost both clicks needed to set up Offworld Office.
        assert_eq!(t.pick().id, trace7_rules::id("offworld_office").ok());
        t.game.corp.credits = 12;
        assert_eq!(t.pick().id, trace7_rules::id("consulting_visit").ok());
        t.turn(2);
        assert_eq!(t.game.corp.credits, 15);
    }
}

#[test]
fn carry_the_planned_payoff_into_the_operation_search_menu() {
    for grip in [0, 4] {
        let mut t = Office::standard();
        t.game.corp.credits = 12;
        t.game.corp.clicks = 2;
        t.game.last_runner.attempted = true;
        t.game.last_runner.successful.ensure_total(1);
        for _ in 0..grip {
            t.add("sure_gamble");
        }
        t.add("consulting_visit");
        t.top("neural_emp");
        t.top("restructure");
        t.own = pool(&[
            ("hedge_fund", 8),
            ("consulting_visit", 1),
            ("neural_emp", 1),
            ("restructure", 1),
        ]);
        assert_eq!(t.pick().id, trace7_rules::id("consulting_visit").ok());
        t.turn(2);
        if grip == 0 {
            assert_eq!(t.game.winner, Some(Corp));
        } else {
            assert_eq!(t.game.corp.credits, 15);
            assert_eq!(t.game.runner.hand.len(), grip);
        }
    }
}

#[test]
fn search_for_a_lethal_operation_only_when_its_condition_and_extra_click_are_met() {
    for (attack, successful, clicks, payable) in [
        ("neural_emp", false, 2, false),
        ("neural_emp", true, 2, true),
        ("boom", true, 2, false),
        ("boom", true, 3, true),
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = 9;
        t.game.corp.clicks = clicks;
        t.game.last_runner.attempted = successful;
        t.game
            .last_runner
            .successful
            .ensure_total(usize::from(successful));
        t.game.runner.tags = 2;
        t.add("consulting_visit");
        t.top(attack);
        t.own = pool(&[("hedge_fund", 8), ("consulting_visit", 1), (attack, 1)]);
        let view = t.observe();
        let seat = crate::Seat::new(&view, &t.memory, t.context());
        assert_eq!(seat.operation_search().is_some(), payable);
        if payable {
            t.turn(clicks);
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

#[test]
fn an_access_forfeiting_breaker_alone_cannot_steal_through_a_wall() {
    for other in [false, true] {
        let mut t = Office::listed(&[("eater", 2), ("sure_gamble", 10)]);
        t.identity("jinteki_personal_evolution");
        t.game.turn = 14;
        t.game.corp.credits = 33;
        t.game.corp.clicks = 2;
        t.game.runner.points = 5;
        t.game.runner.credits = 4;
        t.rig("eater");
        if other {
            t.rig("corroder");
        }
        t.add("sure_gamble");
        t.live("wall_of_static", "hq");
        t.live("wall_of_thorns", "hq");
        t.live("neural_katana", "rd");
        let wall = t.live("wall_of_static", "new");
        for name in [
            "priority_requisition",
            "private_security_force",
            "private_security_force",
            "private_security_force",
            "nisei_mk_ii",
        ] {
            t.add(name);
        }
        let room = t.site(wall);
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        assert_eq!(seat.guard(seat.server(&room), 33).stop, !other);
        assert!(!seat.guard(seat.server("hq"), 33).stop);
        if !other {
            let play = t.act();
            assert_eq!(play.server.as_deref(), Some(room.as_str()), "{}", play.kind);
            assert_eq!(t.act().kind, "advance");
        }
    }
}

#[test]
fn search_for_removal_only_when_the_printed_target_test_passes() {
    for search in [false, true] {
        let mut t = Office::standard();
        t.game.corp.clicks = 2;
        t.game.corp.credits = 8;
        let target = t.rig("clot");
        let op = if search {
            t.top("best_defense");
            t.add("consulting_visit")
        } else {
            t.add("best_defense")
        };
        t.own = pool(&[
            ("hedge_fund", 8),
            ("best_defense", 1),
            ("consulting_visit", u16::from(search)),
        ]);
        t.game.runner.tags = 0;
        assert_ne!(t.pick().card, t.handle(op));
        t.game.runner.tags = 2;
        assert_eq!(t.pick().card, t.handle(op));
        t.act();
        assert!(t.game.runner.discard.iter().any(|p| p.uid == target));
    }
}

#[test]
fn a_delayed_install_needs_the_live_ambush_fee_in_both_printings() {
    for (op, asset) in [
        ("mushin_no_shin", "cerebral_overwriter"),
        ("reboot_mushin_no_shin", "reboot_cerebral_overwriter"),
    ] {
        for bank in [2, 3] {
            let mut t = Office::standard();
            let price = trace7_rules::id(op).unwrap().card().cost.unwrap();
            t.game.corp.credits = bank + i16::from(price);
            let card = t.add(op);
            let trap = t.add(asset);
            let doc = t.add("the_future_perfect");
            turn(&mut t, 2);
            assert!(t.in_hq(doc));
            if bank == 3 {
                assert_eq!(t.piece(trap).advancement, 3);
            } else {
                assert!(t.in_hq(card));
            }
        }
    }
}

#[test]
fn the_spare_click_funds_the_access_fee_after_paying_for_the_install() {
    let mut t = Office::standard();
    t.game.corp.credits = 5;
    t.add("reboot_mushin_no_shin");
    let trap = t.add("reboot_cerebral_overwriter");
    turn(&mut t, 3);
    assert_eq!(t.piece(trap).advancement, 3);
    assert!(t.game.corp.credits >= 3);
}

#[test]
fn a_locked_agenda_needs_the_ice_install_and_its_next_turn_score_funded() {
    let mut t = Office::standard();
    t.game.corp.credits = 12;
    t.add("reboot_mushin_no_shin");
    let doc = t.add("priority_requisition");
    let ice = t.add("lotus_field");
    turn(&mut t, 3);
    assert_eq!(t.site(doc), t.site(ice));
    assert_eq!(t.piece(doc).advancement, 3);
    // Resolve the actual mandatory draw to expire the score and rez lock.
    t.apply(trace7_rules::Action::EndTurn);
    t.settle();
    t.game.runner.clicks = 0;
    t.apply(trace7_rules::Action::EndTurn);
    t.settle();
    turn(&mut t, 3);
    assert!(t.scored(doc));
}

#[test]
fn store_and_transfer_the_counters_before_exposing_a_four_advance_agenda() {
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    let grid = t.add("vladisibirsk_city_grid");
    let doc = t.add("offworld_office");
    turn(&mut t, 3);
    assert!(t.in_hq(doc));
    assert_eq!(t.piece(grid).advancement, 2);
    t.next_turn();
    turn(&mut t, 3);
    assert!(t.scored(doc));
    assert_eq!(t.piece(grid).advancement, 0);
}

#[test]
fn the_price_of_stealing_can_open_a_window_even_with_both_centrals_safe() {
    let mut t = Office::listed(&[("daily_casts", 3)]);
    for site in ["hq", "rd"] {
        t.live("ice_wall", site);
    }
    let gate = t.live("n_pot", "new");
    t.add("bellona");
    t.game.corp.credits = 8;
    for (runner, ready) in [(3, true), (8, false)] {
        t.game.runner.credits = runner;
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let site = x.server(&t.site(gate));
        let id = trace7_rules::id("bellona").unwrap();
        // The known rig can pay the three-credit stop. The steal costs
        // another five, even with three clicks to earn before the run.
        assert_eq!(x.stage_agenda(Some(id), id.card(), site) >= 100, ready);
    }
}

#[test]
fn invest_in_armor_only_when_the_available_advances_raise_the_actual_break_price() {
    let mut t = Office::standard();
    t.live("ice_wall", "rd");
    t.rig("corroder");
    t.game.corp.credits = 10;
    for (clicks, worth_it) in [(1, false), (2, true)] {
        t.game.corp.clicks = clicks;
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let a = v.offers.iter().find(|a| a.kind == "advance").unwrap();
        assert_eq!(x.invest_in_ice(a).unwrap() > 0, worth_it);
    }
}

#[test]
fn a_public_requirement_reduction_lets_the_last_click_prepare_next_turns_score() {
    let mut t = Office::standard();
    let guard = t.live("lotus_field", "new");
    t.game.corp.credits = 10;
    t.game.corp.clicks = 1;
    t.add("ontological_dependence");
    let id = trace7_rules::id("ontological_dependence").unwrap();
    for (core, ready) in [(0, false), (1, true)] {
        t.game.runner.core = core;
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let site = x.server(&t.site(guard));
        assert_eq!(x.stage_agenda(Some(id), id.card(), site) >= 100, ready);
    }
}

#[test]
fn press_a_funded_second_agenda_unless_the_rig_can_recover_each_turn() {
    let mut t = Office::listed(&[("magnum_opus", 1)]);
    t.game.goal = 7;
    for site in ["hq", "rd"] {
        t.live("ice_wall", site);
    }
    let wall = t.live("n_pot", "new");
    t.game.corp.credits = 14;
    t.game.runner.points = 2;
    t.game.runner.credits = 14;
    t.add("offworld_office");
    let priority = |t: &Office| {
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let site = x.server(&t.site(wall));
        let id = trace7_rules::id("offworld_office").unwrap();
        x.stage_agenda(Some(id), id.card(), site)
    };
    assert_eq!(priority(&t), 0);
    t.add("project_vitruvius");
    // Six credits to pass. Ordinary income only replaces three.
    assert!(priority(&t) > 0);
    t.rig("magnum_opus");
    assert_eq!(priority(&t), 0);
}

#[test]
fn a_scored_search_rezzes_an_unaffordable_guard_without_scrapping_existing_ice() {
    let mut t = Office::standard();
    let inner = t.live("ice_wall", "new");
    let site = t.site(inner);
    let score = t.put("remote_enforcement", &site);
    t.game.piece_mut(score).unwrap().advancement = 5;
    let guard = t.top("tollbooth");
    t.game.corp.credits = 0;
    t.choose(|a| a.kind == "score");
    t.settle();
    assert!(t.scored(score));
    assert!(t.piece(guard).rezzed);
    assert!(t.piece(inner).rezzed);
    assert_ne!(t.site(guard), site);
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn preserve_the_mandatory_draw_even_after_a_free_search_grant() {
    let mut t = Office::standard();
    let score = t.put("remote_enforcement", "new");
    t.game.piece_mut(score).unwrap().advancement = 5;
    let guard = t.top("tollbooth");
    t.game.corp.deck.truncate(1);
    t.choose(|a| a.kind == "score");
    t.settle();
    assert!(t.scored(score));
    assert_eq!(t.game.corp.deck[0].uid, guard);
}

#[test]
fn searches_and_granted_installations_keep_the_target_that_wins_now() {
    for search in ["fast_track", "interns"] {
        let mut t = Office::standard();
        let grid = t.live("sansan_city_grid", "new");
        let cost = if search == "fast_track" { 1 } else { 2 };
        let operation = t.add(search);
        let win = if cost == 1 {
            let p = t.top("hostile_takeover");
            t.top("project_atlas");
            t.own = pool(&[
                ("hedge_fund", 8),
                ("project_atlas", 1),
                ("hostile_takeover", 1),
                ("sansan_city_grid", 1),
                (search, 1),
            ]);
            p
        } else {
            discard(&mut t, "project_atlas");
            discard(&mut t, "hostile_takeover")
        };
        t.game.corp.points = t.game.goal - 1;
        t.game.corp.credits = 5;
        t.game.corp.clicks = 3;
        assert_eq!(t.pick().card, t.handle(operation), "{search}");
        turn(&mut t, 3);
        assert!(t.scored(win), "{search} via {:?}", t.site(grid));
    }
}

#[test]
fn returning_income_to_hq_needs_another_click_and_the_upfront_fee() {
    let mut t = Office::standard();
    let operation = t.add("archived_memories");
    discard(&mut t, "restructure");
    let gain = discard(&mut t, "hedge_fund");
    for (clicks, cash) in [(1, 5), (2, 4)] {
        t.game.corp.clicks = clicks;
        t.game.corp.credits = cash;
        assert_ne!(t.pick().card, t.handle(operation));
    }
    t.game.corp.clicks = 2;
    t.game.corp.credits = 5;
    assert_eq!(t.act().card, t.handle(operation));
    assert!(t.in_hq(gain));
    assert_eq!(t.pick().card, t.handle(gain));
}

#[test]
fn load_an_active_guard_for_a_funded_transfer_next_turn() {
    let mut t = Office::standard();
    let donor = t.live("lotus_field", "rd");
    let score = t.add("project_atlas");
    let grant = t.add("dedication_ceremony");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 5;
    assert_ne!(t.pick().card, t.handle(grant));
    t.add("trick_of_light");
    assert_eq!(t.act().card, t.handle(grant));
    assert_eq!(t.piece(donor).advancement, 3);
    t.next_turn();
    turn(&mut t, 3);
    assert!(t.scored(score));
    assert_eq!(t.piece(donor).advancement, 1);
}

#[test]
fn a_searched_agenda_uses_the_same_transfer_and_discount_as_an_hq_agenda() {
    let mut t = Office::standard();
    t.live("sansan_city_grid", "new");
    let donor = t.live("ice_wall", "hq");
    let search = t.add("fast_track");
    t.add("trick_of_light");
    let win = t.top("project_atlas");
    t.top("hostile_takeover");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_atlas", 1),
        ("hostile_takeover", 1),
        ("sansan_city_grid", 1),
        ("ice_wall", 1),
        ("fast_track", 1),
        ("trick_of_light", 1),
    ]);
    t.game.piece_mut(donor).unwrap().advancement = 2;
    t.game.corp.points = t.game.goal - 2;
    t.game.corp.credits = 5;
    assert_eq!(t.pick().card, t.handle(search));
    turn(&mut t, 3);
    assert!(t.scored(win));
}

#[test]
fn retrieve_the_missing_transfer_when_cash_cannot_pay_both_advances() {
    let mut t = Office::standard();
    let donor = t.live("ice_wall", "hq");
    t.game.piece_mut(donor).unwrap().advancement = 2;
    let search = t.add("archived_memories");
    let win = t.add("hostile_takeover");
    discard(&mut t, "trick_of_light");
    discard(&mut t, "hedge_fund");
    t.game.corp.points = t.game.goal - 1;
    t.game.corp.credits = 1;
    assert_eq!(t.pick().card, t.handle(search));
    turn(&mut t, 3);
    assert!(t.scored(win));
}

#[test]
fn bank_a_last_click_search_at_defended_hq_for_a_score_next_turn() {
    let mut t = Office::standard();
    let search = t.add("fast_track");
    let win = t.top("hostile_takeover");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 5;
    t.game.corp.points = t.game.goal - 1;
    t.own = pool(&[
        ("hedge_fund", 8),
        ("hostile_takeover", 1),
        ("fast_track", 1),
    ]);
    assert_ne!(t.pick().card, t.handle(search));
    t.live("lotus_field", "hq");
    t.own.insert(trace7_rules::id("lotus_field").unwrap(), 1);
    assert_eq!(t.act().card, t.handle(search));
    assert!(t.in_hq(win));
    t.next_turn();
    turn(&mut t, 3);
    assert!(t.scored(win));
}

#[test]
fn a_scored_counter_buys_the_winning_advances_but_waits_with_cash_in_hand() {
    for (print, payout) in [
        ("geothermal_fracking", 7),
        ("reboot_geothermal_fracking", 9),
    ] {
        let mut t = Office::standard();
        let mut source = t.copy(print);
        source.faceup = true;
        source.agenda = 1;
        let uid = source.uid;
        t.game.corp.scored.push(source);
        t.game.corp.credits = payout;
        assert_ne!(t.pick().card, t.handle(uid));

        let win = t.put("project_atlas", "new");
        t.game.piece_mut(win).unwrap().advancement = 1;
        t.game.corp.points = t.game.goal - 2;
        t.game.corp.credits = 0;
        assert_eq!(t.act().card, t.handle(uid));
        assert_eq!(t.game.corp.credits, payout);
        assert_eq!(t.game.bad_pub, 1);
        assert_eq!(t.piece(uid).agenda, 0);
        turn(&mut t, 2);
        assert!(t.scored(win));
        assert_eq!(t.game.winner, Some(Corp));
    }
}

#[test]
fn a_counter_tutor_keeps_all_three_clicks_for_the_winning_score() {
    let mut t = Office::standard();
    let mut tutor = t.copy("project_atlas");
    tutor.faceup = true;
    tutor.agenda = 1;
    let card = tutor.uid;
    t.game.corp.scored.push(tutor);
    let win = t.top("hostile_takeover");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("hostile_takeover", 1),
        ("project_atlas", 1),
    ]);
    t.game.corp.points = t.game.goal - 1;
    t.game.corp.credits = 2;
    assert_eq!(t.pick().card, t.handle(card));
    turn(&mut t, 3);
    assert!(t.scored(win));
    assert_eq!(t.piece(card).agenda, 0);
}

#[test]
fn first_title_refund_unlocks_an_operation_but_a_second_copy_costs_an_action() {
    let mut t = Office::new();
    t.add("subliminal_messaging");
    t.add("subliminal_messaging");
    t.add("hedge_fund");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 4;
    assert_eq!(t.act().id.unwrap().name(), "subliminal_messaging");
    assert_eq!(t.game.corp.clicks, 1);
    assert_eq!(t.act().id.unwrap().name(), "hedge_fund");
    assert_eq!(t.game.corp.credits, 9);
}

#[test]
fn retrieve_a_second_transfer_only_if_it_completes_the_installed_prize() {
    let mut t = Office::standard();
    let guard = t.live("ice_wall", "hq");
    let prize = t.put("nisei_mk_ii", "new");
    t.add("trick_of_light");
    let recovery = t.add("archived_memories");
    discard(&mut t, "trick_of_light");
    t.game.corp.points = t.game.goal - 2;
    t.game.corp.credits = 2;
    t.game.piece_mut(guard).unwrap().advancement = 3;
    let v = t.observe();
    assert!(
        crate::Seat::new(&v, &t.memory, t.context())
            .retrieved_finish()
            .is_none()
    );
    t.game.piece_mut(guard).unwrap().advancement = 4;
    assert_eq!(t.act().card, t.handle(recovery));
    assert_eq!(t.game.corp.clicks, 2);
    t.turn(2);
    assert!(t.scored(prize));
    assert_eq!(t.piece(guard).advancement, 0);
}

#[test]
fn a_waived_install_can_rebuild_the_trashed_income_source() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.live("ice_wall", "rd");
    t.live("ice_wall", "hq");
    let other = discard(&mut t, "ash_2x3zb9cy");
    let cash = discard(&mut t, "adonis_campaign");
    let spell = t.add("interns");
    t.game.corp.credits = 5;
    t.game.corp.clicks = 2;
    let a = t.act();
    assert_eq!(a.card, t.handle(spell), "{a:?}");
    assert!(t.game.installed().any(|p| p.uid == cash));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == other));
}

#[test]
fn compare_whole_scores_before_committing_to_a_local_upgrade() {
    for bank in [2, 6] {
        let mut t = Office::standard();
        t.live("the_holo_man", "new");
        let grid = t.live("sansan_city_grid", "new");
        let prize = t.add("project_atlas");
        t.game.corp.credits = bank;
        t.game.corp.clicks = 3;
        assert_eq!(t.act().server, Some(t.site(grid)));
        t.turn(2);
        assert!(t.scored(prize));
        assert_eq!(t.game.corp.credits, bank - 2);
    }
}

#[test]
fn a_private_look_combines_the_room_discount_with_a_held_click_operation() {
    let mut t = Office::standard();
    t.identity("epiphany_analytica_nations_undivided");
    let room = t.live("sansan_city_grid", "new");
    let prize = t.top("offworld_office");
    t.top("send_a_message");
    t.add("biotic_labor");
    t.game.corp.identity.power = 1;
    t.game.corp.credits = 7;
    t.game.corp.clicks = 3;
    t.choose(|a| {
        a.kind == "ability" && a.id == trace7_rules::id("epiphany_analytica_nations_undivided").ok()
    });
    t.settle();
    assert_eq!(t.site(prize), t.site(room));
    t.turn(2);
    assert!(t.scored(prize));
}

#[test]
fn acceleration_uses_the_number_of_stolen_cards_instead_of_their_point_total() {
    for stolen in [1, 2] {
        let mut t = Office::standard();
        for _ in 0..stolen {
            let mut p = t.copy("project_atlas");
            p.faceup = true;
            t.game.runner.points += 2;
            t.game.runner.scored.push(p);
        }
        let prize = t.add("project_atlas");
        let boost = t.add("game_changer");
        t.game.corp.credits = 12;
        t.turn(3);
        assert_eq!(t.scored(prize), stolen == 2);
        assert_eq!(t.in_hq(boost), stolen == 1);
    }
}

#[test]
fn count_a_first_install_payout_only_when_it_still_funds_the_last_advance() {
    for used in [false, true] {
        let mut t = Office::standard();
        t.identity("haas_bioroid_engineering_the_future");
        // Even an ice install from outside HQ consumes the trigger.
        t.game.this_turn.installed_ice = used;
        let prize = t.add("project_atlas");
        t.add("biotic_labor");
        t.game.corp.credits = 6;
        t.turn(3);
        assert_eq!(t.scored(prize), !used);
        if !used {
            assert_eq!(t.game.corp.credits, 0);
        }
    }
}
