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

#[test]
fn hades_can_recover_and_stage_a_contested_score_after_a_prolonged_stalemate() {
    let mut t = Office::standard();
    t.game.turn = 31;
    t.game.corp.credits = 40;
    let mut p = t.copy("hades_fragment");
    p.faceup = true;
    t.game.corp.points += p.id.card().points.unwrap();
    t.game.corp.scored.push(p);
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
        t.game.ran_last_turn = successful;
        t.game.successful_last_turn = successful;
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
