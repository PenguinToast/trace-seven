//! First-choice commitments, paid windows and second-turn funding in
//! tests/ai/tagPlanning.test.ts. The Corp receives only its own observation.
use super::office::Office;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    Uid,
};

fn nbn() -> Office {
    let mut t = Office::standard();
    t.identity("nbn_making_news");
    t
}

fn grip(t: &mut Office, n: usize) {
    for _ in 0..n {
        t.add("sure_gamble");
    }
}

fn scored(t: &mut Office, name: &str, points: i16) -> Uid {
    let mut card = t.copy(name);
    let uid = card.uid;
    card.faceup = true;
    t.game.corp.scored.push(card);
    t.game.corp.points += points;
    uid
}

#[test]
fn staged_grid_and_saved_counter_cover_the_four_advance_follow_up() {
    let mut t = nbn();
    t.game.corp.credits = 5;
    t.add("hedge_fund");
    let grid = t.add("sansan_city_grid");
    let astro = t.add("astroscript_pilot_program");
    let next = t.add("private_security_force");
    t.turn(3);
    assert!(t.game.installed().any(|p| p.uid == grid));
    assert!(t.in_hq(astro));
    t.next_turn();
    t.turn(3);
    assert!(t.piece(grid).rezzed);
    assert!(t.scored(astro));
    assert_eq!(t.piece(astro).agenda, 1);
    assert!(t.in_hq(next));
    t.next_turn();
    t.turn(3);
    assert!(t.scored(next));
    assert_eq!(t.piece(astro).agenda, 0);
}

#[test]
fn use_an_exact_debit_only_when_the_ordinary_pool_can_pay_it() {
    for money in [3, 4] {
        let mut t = nbn();
        t.add("economic_warfare");
        t.game.last_runner.successful.ensure_total(1);
        t.game.runner.credits = money;
        t.game.corp.credits = 2;
        let a = t.step();
        assert_eq!(
            a.id == trace7_rules::id("economic_warfare").ok(),
            money == 4
        );
        assert_eq!(t.game.runner.credits, if money == 4 { 0 } else { money });
    }
}

#[test]
fn the_grid_leaves_a_click_for_closed_accounts_before_temporary_tags_expire() {
    let mut t = nbn();
    t.put("sansan_city_grid", "new");
    let agenda = t.add("breaking_news");
    t.add("closed_accounts");
    t.game.corp.credits = 8;
    t.turn(3);
    assert!(t.scored(agenda));
    assert_eq!(t.game.runner.credits, 0);
}

#[test]
fn one_existing_tag_saves_one_stored_counter_on_the_two_click_score() {
    let mut t = nbn();
    let raven = t.live("data_raven", "hq");
    t.game.piece_mut(raven).unwrap().power = 3;
    t.game.runner.tags = 1;
    t.game.corp.credits = 3;
    let agenda = t.add("astroscript_pilot_program");
    t.add("psychographics");
    t.turn(2);
    assert!(t.scored(agenda));
    assert_eq!(t.piece(raven).power, 1);
}

#[test]
fn psychographics_uses_a_hosted_tag_but_paparazzi_requires_all_three_stored_counters() {
    for hosted in [true, false] {
        let mut t = nbn();
        if hosted {
            t.informant();
        } else {
            t.rig("paparazzi");
        }
        let raven = t.live("data_raven", "hq");
        t.game.piece_mut(raven).unwrap().power = 3;
        t.game.corp.credits = 3;
        let agenda = t.add("astroscript_pilot_program");
        t.add("psychographics");
        t.turn(2);
        assert!(t.scored(agenda), "hosted={hosted}");
        assert_eq!(t.piece(raven).power, i16::from(hosted));
        assert_eq!(t.game.runner.tags, 3 - u16::from(hosted));
        assert_eq!(t.game.corp.credits, 0);
    }
}

#[test]
fn a_hosted_tag_saves_one_trace_credit_for_the_last_beale_counter() {
    let mut t = Office::new();
    t.identity("new_angeles_sol_your_news");
    t.game.last_runner.stole = true;
    t.game.corp.credits = 18;
    t.game.runner.credits = 6;
    t.informant();
    let agenda = t.add("project_beale");
    t.add("psychographics");
    t.add("midseason_replacements");
    t.game.corp.clicks = 3;
    t.ai_both_until(48, |t| t.scored(agenda) && t.game.phase != Phase::Choice);
    assert_eq!(t.piece(agenda).agenda, 2);
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn a_post_damage_score_needs_the_printed_requirement_minus_the_live_discount() {
    let mut t = Office::standard();
    t.identity("new_angeles_sol_your_news");
    t.game.corp.points = t.game.goal - 1;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 20;
    grip(&mut t, 5);
    let agenda = t.put("freedom_of_information", "new");
    t.game.runner.tags = 1;
    t.informant();
    t.add("end_of_the_line");
    for can_finish in [false, true] {
        // End of the Line spends the last counter, leaving only the
        // hosted discount. A two-click score then needs one advancement.
        t.game.piece_mut(agenda).unwrap().advancement = i16::from(can_finish);
        let view = t.observe();
        let seat = super::seat(&view, &t.memory);
        let play = view.offers.iter().find(|o| o.kind == "play").unwrap();
        assert_eq!(seat.score_after_hit(play, 4, -1), can_finish);
    }
}

#[test]
fn trace_and_stored_tag_lines_recalculate_a_discounted_scoring_requirement() {
    let mut t = nbn();
    t.add("freedom_of_information");
    t.add("psychographics");
    let view = t.observe();
    let seat = super::seat(&view, &t.memory);
    // Two tags and two placements reduce a printed four to zero remaining.
    assert_eq!(seat.trace_scoring_bid(4, 2, 0, 0, 4), Some(2));
    assert_eq!(seat.trace_scoring_bid(3, 2, 0, 0, 3), None);

    let mut t = nbn();
    let raven = t.live("data_raven", "hq");
    t.game.piece_mut(raven).unwrap().power = 2;
    t.game.corp.credits = 2;
    let agenda = t.add("freedom_of_information");
    t.turn(3);
    assert!(t.scored(agenda));
    assert_eq!(t.piece(raven).power, 0);
    assert_eq!(t.game.runner.tags, 2);
}

#[test]
fn save_power_through_the_runners_window_and_spend_only_two_for_boom() {
    let mut t = Office::standard();
    let raven = t.live("data_raven", "rd");
    t.game.piece_mut(raven).unwrap().power = 3;
    t.add("boom");
    grip(&mut t, 5);
    t.game.active = Runner;
    t.game.phase = Phase::Response;
    t.game.side = Corp;
    assert_eq!(t.step().kind, "continue");
    assert_eq!(t.game.runner.tags, 0);
    assert_eq!(t.piece(raven).power, 3);
    t.game.active = Corp;
    t.game.side = Corp;
    t.game.combine().unwrap();
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.piece(raven).power, 1);
}

#[test]
fn the_trace_budget_leaves_exactly_enough_for_two_extra_beale_points() {
    let mut t = Office::new();
    t.identity("new_angeles_sol_your_news");
    t.game.last_runner.stole = true;
    t.game.corp.credits = 19;
    t.game.runner.credits = 6;
    let agenda = t.add("project_beale");
    t.add("psychographics");
    t.add("midseason_replacements");
    t.game.corp.clicks = 3;
    // Complete the score triggers, including any simultaneous identity effect.
    t.ai_both_until(48, |t| t.scored(agenda) && t.game.phase != Phase::Choice);
    assert_eq!(
        t.piece(agenda).agenda,
        2,
        "credits={} counters={} tags={}",
        t.game.corp.credits,
        t.piece(agenda).advancement,
        t.game.runner.tags
    );
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn hold_the_only_two_agendas_until_replay_and_the_double_can_finish_together() {
    let mut t = Office::standard();
    t.identity("sync_everything_everywhere");
    for name in ["project_beale", "breaking_news"] {
        let uid = t.put(name, "new");
        t.game.piece_mut(uid).unwrap().advancement = 3;
        t.apply(Action::Score(uid));
        t.settle();
        assert!(t.scored(uid));
    }
    t.game.runner.tags = 0;
    grip(&mut t, 5);
    t.game.corp.credits = 2;
    t.add("closed_accounts");
    t.add("boom");
    let cycle = t.add("24_7_news_cycle");
    t.turn(2);
    assert!(t.in_hq(cycle));
    assert_eq!(t.game.corp.credits, 4);
    t.next_turn();
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(
        t.game
            .corp
            .scored
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>(),
        ["breaking_news"]
    );
}

#[test]
fn mine_first_to_fund_a_central_stop_and_next_turn_score() {
    let mut t = nbn();
    let mine = t.put("melange_mining_corp", "new");
    let grid = t.put("sansan_city_grid", "new");
    t.put("tollbooth", "rd");
    let astro = t.add("astroscript_pilot_program");
    t.game.corp.credits = 7;
    t.turn(3);
    assert!(t.piece(mine).rezzed);
    assert_eq!(t.game.corp.credits, 13);
    t.next_turn();
    t.turn(3);
    assert!(t.piece(grid).rezzed);
    assert!(t.scored(astro));
}

#[test]
fn adding_a_payable_stop_on_flooded_hq_takes_priority_over_a_tag_only_layer() {
    for (trace, wall, price) in [
        ("matrix_analyzer", "tollbooth", 8),
        ("gutenberg", "wall_of_static", 3),
    ] {
        let mut t = nbn();
        let inner = t.put(trace, "hq");
        let stop = t.add(wall);
        for _ in 0..3 {
            t.add("priority_requisition");
        }
        t.game.corp.credits = price - 1;
        t.turn(3);
        assert_eq!(t.site(stop), t.site(inner));
        assert!(t.game.corp.credits >= price);
    }
}

fn attack(t: &mut Office, server: &str) {
    t.game.side = Runner;
    t.game.active = Runner;
    t.apply(Action::Run(server.into()));
    for _ in 0..96 {
        if t.game.run.is_none() && matches!(t.game.phase, Phase::Response | Phase::Action) {
            t.settle();
            return;
        }
        if t.game.side == Corp {
            t.step();
        } else {
            let legal = t.game.actions();
            let a = legal
                .iter()
                .find(|a| **a == Action::Continue)
                .unwrap_or(&legal[0]);
            t.apply(a.clone());
        }
    }
    panic!("unresolved run: {:?}", t.game.actions());
}

#[test]
fn an_rd_diversion_leaves_the_only_affordable_stop_on_the_scoring_remote() {
    for (outer, wall, cost) in [
        ("hunter", "tollbooth", 8),
        ("gutenberg", "enigma", 3),
        ("neural_katana", "tollbooth", 8),
        ("ice_wall", "enigma", 3),
    ] {
        let mut t = nbn();
        let stop = t.put(wall, "new");
        let remote = t.site(stop);
        t.put("project_beale", &remote);
        let expensive = t.put("janus_1_0", &remote);
        let soft = t.put(outer, "rd");
        grip(&mut t, 5);
        t.rig("corroder");
        t.game.corp.credits = cost;
        attack(&mut t, "rd");
        assert!(!t.piece(soft).rezzed, "{outer}");
        attack(&mut t, &remote);
        assert!(t.piece(stop).rezzed);
        assert!(!t.piece(expensive).rezzed);
        assert!(t.game.runner.scored.is_empty());
    }
}

#[test]
fn two_clicks_fund_and_install_the_real_stop_on_hq_with_either_transaction() {
    for income in ["hedge_fund", "sweeps_week"] {
        let mut t = Office::standard();
        t.put("hunter", "hq");
        grip(&mut t, 5);
        for _ in 0..3 {
            t.add("priority_requisition");
        }
        t.add(income);
        let ice = t.add("tollbooth");
        t.game.corp.credits = 5;
        t.turn(2);
        assert_eq!(t.site(ice), "hq");
        assert_eq!(t.game.corp.credits, 8);
    }
}

#[test]
fn a_one_tag_score_replay_pays_for_two_separate_lethal_hits() {
    let mut t = nbn();
    let headline = scored(&mut t, "tomorrows_headline", 1);
    scored(&mut t, "project_beale", 2);
    t.game.corp.credits = 6;
    grip(&mut t, 5);
    t.add("24_7_news_cycle");
    t.add("scorched_earth");
    t.add("scorched_earth");
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.game.corp.scored.len(), 1);
    assert!(t.scored(headline));
}

#[test]
fn a_facedown_grid_combines_with_stored_tags_or_a_counter_for_an_immediate_score() {
    for power in [false, true] {
        let mut t = nbn();
        let grid = t.put("sansan_city_grid", "new");
        let agenda = t.add("corporate_sales_team");
        if power {
            let raven = t.live("data_raven", "rd");
            t.game.piece_mut(raven).unwrap().power = 2;
            t.add("psychographics");
        } else {
            let astro = scored(&mut t, "astroscript_pilot_program", 2);
            t.game.piece_mut(astro).unwrap().agenda = 1;
        }
        t.game.corp.credits = if power { 9 } else { 8 };
        t.turn(3);
        assert!(t.scored(agenda));
        assert!(t.piece(grid).rezzed);
    }
}

#[test]
fn an_operation_supplies_the_missing_two_tags_for_a_three_click_score() {
    let mut t = nbn();
    let beale = t.add("project_beale");
    let tags = t.add("big_brother");
    t.add("psychographics");
    t.game.corp.credits = 3;
    t.game.runner.tags = 1;
    t.turn(3);
    assert!(t.scored(beale));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == tags));
    assert_eq!(t.game.corp.credits, 0);
}

#[test]
fn a_forfeited_agenda_cannot_be_spent_again_for_the_lethal_point() {
    let mut t = nbn();
    scored(&mut t, "private_security_force", 2);
    scored(&mut t, "tomorrows_headline", 1);
    grip(&mut t, 4);
    let cycle = t.add("24_7_news_cycle");
    t.add("scorched_earth");
    t.turn(3);
    assert!(t.in_hq(cycle));
    assert_eq!(t.game.corp.scored.len(), 2);
}

#[test]
fn a_tag_trace_funds_a_winning_swap_above_the_routine_bid_limit() {
    let mut t = nbn();
    scored(&mut t, "offworld_office", 2);
    scored(&mut t, "offworld_office", 2);
    let give = scored(&mut t, "breaking_news", 1);
    let mut take = None;
    for name in ["breaking_news", "degree_mill"] {
        let mut p = t.copy(name);
        p.faceup = true;
        take = Some(p.uid);
        t.game.runner.scored.push(p);
    }
    t.game.runner.points = 4;
    t.game.runner.credits = 16;
    t.game.corp.credits = 22;
    t.game.last_runner.successful.ensure_total(1);
    t.add("sea_source");
    t.add("exchange_of_information");
    t.turn(2);
    assert_eq!(t.game.winner, Some(Corp));
    assert!(t.scored(take.unwrap()));
    assert!(t.game.runner.scored.iter().any(|p| p.uid == give));
}

#[test]
fn only_spend_the_last_click_on_a_funded_terminal_tag_trace() {
    let mut t = nbn();
    t.game.last_runner.attempted = true;
    t.game.runner.credits = 3;
    t.game.corp.credits = 12;
    let news = t.add("hard_hitting_news");
    t.add("boom");
    t.game.corp.clicks = 3;
    t.act();
    assert!(t.in_hq(news));
    t.act();
    assert!(t.in_hq(news));
    t.game.runner.credits = 25;
    assert_ne!(t.pick().id, trace7_rules::id("hard_hitting_news").ok());
    t.game.runner.credits = 3;
    t.act();
    assert_eq!(t.game.runner.tags, 4);
}

#[test]
fn a_funded_tag_trace_must_win_the_bid_for_a_held_reboot_attack() {
    let mut t = nbn();
    t.game.runner.credits = 16;
    t.game.corp.credits = 22;
    t.game.last_runner.successful.ensure_total(1);
    grip(&mut t, 2);
    t.add("sea_source");
    t.add("reboot_scorched_earth");
    t.turn(2);
    assert_eq!(t.game.winner, Some(Corp));
    // The fixture Runner bids zero. The pilot still has to price a
    // contested trace from the public Runner bank before seeing that.
    assert!(t.game.corp.credits < 10);
}

#[test]
fn a_stored_counter_can_enable_a_swap_with_just_one_click() {
    let mut t = nbn();
    let raven = t.live("data_raven", "hq");
    t.game.piece_mut(raven).unwrap().power = 1;
    scored(&mut t, "breaking_news", 1);
    let mut stolen = t.copy("degree_mill");
    stolen.faceup = true;
    t.game.runner.scored.push(stolen);
    t.game.runner.points = 3;
    t.add("exchange_of_information");
    t.turn(1);
    assert_eq!((t.game.corp.points, t.game.runner.points), (3, 1));
}

#[test]
fn preserve_a_single_attack_until_the_pair_can_flatline_this_turn() {
    let mut t = nbn();
    grip(&mut t, 5);
    t.game.runner.tags = 3;
    t.game.corp.credits = 8;
    let first = t.add("reboot_scorched_earth");
    t.own = super::office::pool(&[("reboot_scorched_earth", 2)]);
    t.turn(1);
    assert!(t.in_hq(first));
    t.next_turn();
    t.add("reboot_scorched_earth");
    t.turn(2);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn a_saved_counter_and_held_grid_complete_a_four_advance_score() {
    let mut t = nbn();
    t.game.corp.credits = 10;
    t.game.corp.clicks = 1;
    let source = scored(&mut t, "astroscript_pilot_program", 2);
    t.game.piece_mut(source).unwrap().agenda = 1;
    let gate = t.live("ice_wall", "new");
    let room = t.site(gate);
    let grid = t.add("sansan_city_grid");
    let next = t.add("private_security_force");
    let v = t.observe();
    let action = crate::Seat::new(&v, &t.memory, t.context())
        .stage_grid()
        .unwrap();
    assert_eq!(v.offers[action].card, t.handle(grid));
    assert_eq!(v.offers[action].server.as_deref(), Some(room.as_str()));
    t.turn(1);
    assert!(t.in_hq(next));
    t.next_turn();
    t.turn(3);
    assert!(t.scored(next));
}
