//! Full Corp turns use the same starter fixture and pass choices as
//! tests/ai/rebootScoring.test.ts. Unknown draw slots stay anonymous.
use super::{forfeit::scored, office::Office, *};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
};

mod defense;
mod investments;

fn setup() -> Office {
    Office::standard()
}

// rebootScoring:25
#[test]
fn a_free_rez_can_count_a_known_draw_but_never_an_unknown_filler() {
    let mut t = setup();
    t.add("reboot_license_acquisition");
    let mut v = t.observe();
    v.hand.push(Seen {
        uid: "?fill/1".into(),
        ..Default::default()
    });
    let reward =
        |v: &Observation| Seat::new(v, &t.memory, t.context()).score_opportunity(&v.hand[0]);
    assert_eq!(reward(&v), 0);
    v.hand.push(card("pad_campaign", "?draw/0"));
    assert_eq!(reward(&v), 2);
}

// rebootScoring:35
#[test]
fn blocked_basic_advances_do_not_block_placing_counters() {
    let mut t = setup();
    let agenda = t.add("reboot_project_camb");
    let v = t.observe();
    assert!(Seat::new(&v, &t.memory, t.context()).fast_score().is_none());
    t.add("psychographics");
    t.game.runner.tags = 3;
    t.turn(2);
    assert!(t.scored(agenda));
}

// rebootScoring:47
#[test]
fn convert_only_two_rezzed_layers_for_an_immediate_score() {
    let mut t = setup();
    let central = t.live("next_silver", "rd");
    let outer = t.live("next_bronze", "archives");
    let inner = t.live("next_bronze", "archives");
    let agenda = t.add("hostile_takeover");
    t.add("reboot_next_level_clearance");
    t.turn(2);
    assert!(t.scored(agenda));
    assert_eq!(t.site(central), "rd");
    for uid in [outer, inner] {
        assert!(t.game.corp.discard.iter().any(|p| p.uid == uid));
    }
}

// rebootScoring:60
#[test]
fn reserve_a_replay_target_and_all_three_forfeits_before_committing() {
    for count in [2, 3] {
        let mut t = setup();
        let target = scored(&mut t, "reboot_fly_on_the_wall");
        for _ in 0..count {
            scored(&mut t, "hostile_takeover");
        }
        t.add("sure_gamble");
        t.add("reboot_24_7_news_cycle");
        t.add("reboot_scorched_earth");
        t.turn(2);
        if count == 3 {
            assert_eq!(t.game.winner, Some(Corp));
            assert_eq!(t.game.corp.scored.len(), 1);
            assert!(t.scored(target));
        } else {
            assert_eq!(t.game.corp.scored.len(), 3);
        }
    }
}

// rebootScoring:79
#[test]
fn earn_the_score_threshold_using_hand_size_and_distinct_scored_titles() {
    let mut t = setup();
    for _ in 0..2 {
        scored(&mut t, "hostile_takeover");
    }
    t.add("reboot_retrospective");
    t.add("reboot_microtransactions");
    for _ in 0..6 {
        t.add("sure_gamble");
    }
    t.game.corp.credits = 4;
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    for (name, n) in [("reboot_retrospective", 4), ("reboot_microtransactions", 1)] {
        let a = v
            .offers
            .iter()
            .find(|a| a.id == id(name).ok() && a.kind == "play")
            .unwrap();
        assert_eq!(x.cash_gain(a), n, "{name}");
    }
    let agenda = t.put("reboot_corporate_war", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 4;
    t.turn(1);
    assert!(t.scored(agenda));
    assert_eq!(t.game.corp.credits, 15);
}

// rebootScoring:98
#[test]
fn search_gray_operations_for_lethal_damage_before_a_credit_drain() {
    let mut t = setup();
    t.game.runner.tags = 1;
    t.game.last_runner.attempted = true;
    t.game.corp.credits = 8;
    t.add("reboot_due_diligence");
    t.top("closed_accounts");
    t.top("reboot_carrington_flare");
    t.add("sure_gamble");
    t.turn(1);
    assert_eq!(t.game.winner, Some(Corp));
}

// rebootScoring:110
#[test]
fn the_scored_meat_bonus_and_coverup_hit_through_four_cards() {
    let mut t = setup();
    scored(&mut t, "reboot_the_cleaners");
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    t.add("reboot_biotic_labor");
    t.add("reboot_vulcan_coverup");
    t.add("project_vitruvius");
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
}

// rebootScoring:120
#[test]
fn a_forfeit_substitute_and_steal_taxes_use_the_active_print() {
    let mut t = setup();
    t.put("archer", "hq");
    t.live("reboot_bowstring", "rd");
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let ice = &v.servers.iter().find(|s| s.id == "hq").unwrap().ice[0];
    assert!(x.payable_layer(ice, 0));
    assert!(!x.payable_layer(ice, 1));
    scored(&mut t, "reboot_utopia_fragment");
    let current = t.add("reboot_predictive_algorithm");
    t.choose(|a| a.kind == "play" && a.id == id("reboot_predictive_algorithm").ok());
    t.settle();
    assert_eq!(t.game.current(Corp).unwrap().uid, current);
    let v = t.observe();
    let tax = Seat::new(&v, &t.memory, t.context()).steal_taxes(&Server::default());
    assert_eq!(tax.pool + 2 * tax.advancement, 9);
}

// rebootScoring:132
#[test]
fn win_the_trace_before_scoring_a_tagged_bonus() {
    let mut t = setup();
    scored(&mut t, "reboot_restructured_datapool");
    let agenda = t.put("reboot_market_research", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 4;
    t.game.runner.credits = 8;
    t.game.corp.credits = 6;
    t.turn(1);
    assert_eq!(t.game.winner, Some(Corp));
    assert_eq!(t.game.runner.tags, 1);
}

// rebootScoring:143
#[test]
fn compare_equal_point_rewards_at_the_current_tag_and_grip_size() {
    for tags in [0, 1] {
        let mut t = setup();
        t.game.runner.tags = tags;
        for _ in 0..3 {
            t.add("sure_gamble");
        }
        let limit = t.add("reboot_communalink_rollout");
        let drain = t.add("reboot_smear_campaign");
        t.turn(4);
        assert!(
            t.scored(if tags > 0 { limit } else { drain }),
            "{tags} tags"
        );
    }
}

// rebootScoring:155
#[test]
fn overadvance_only_when_the_last_click_funds_an_entire_ice_discount() {
    for name in ["braintrust", "reboot_braintrust"] {
        let mut t = setup();
        t.put("tollbooth", "hq");
        t.put("tollbooth", "rd");
        let agenda = t.put(name, "new");
        t.game.piece_mut(agenda).unwrap().advancement = 3;
        t.turn(1);
        assert!(t.scored(agenda));
        assert_eq!(
            t.piece(agenda).agenda,
            i16::from(name == "reboot_braintrust")
        );
    }
}

// rebootScoring:168
#[test]
fn basic_advance_income_funds_the_rest_of_a_score_without_a_credit_click() {
    let mut t = setup();
    let target = t.put("oaktown_renovation", "new");
    assert!(t.game.piece(target).unwrap().faceup);
    t.game.piece_mut(target).unwrap().advancement = 1;
    t.game.corp.credits = 1;
    t.turn(3);
    assert!(t.scored(target));
    assert_eq!(t.game.corp.credits, 4);
}

#[test]
fn advancement_forecast_matches_the_payout_as_the_printed_threshold_is_crossed() {
    let mut t = setup();
    let target = t.put("oaktown_renovation", "new");
    t.game.piece_mut(target).unwrap().advancement = 3;
    t.game.corp.credits = 1;
    for (next, expected) in [(4, 2), (5, 3)] {
        let before = t.game.corp.credits;
        let handle = t.handle(target);
        let action = t.choose(|a| a.kind == "advance" && a.card == handle);
        let amount = rules(&action)
            .and_then(Definition::advancement_income)
            .unwrap();
        assert_eq!(amount(next), expected);
        t.settle();
        assert_eq!(t.piece(target).advancement, next as i16);
        assert_eq!(t.game.corp.credits, before - 1 + expected);
    }
}

// rebootScoring:178
#[test]
fn foundry_leaves_the_last_mandatory_draw_in_rd() {
    for last in [false, true] {
        let mut t = setup();
        t.identity("the_foundry_refining_the_process");
        if last {
            t.game.corp.deck.clear();
        }
        let copy = t.top("tollbooth");
        let ice = t.put("tollbooth", "rd");
        t.game.active = Runner;
        t.game.side = Runner;
        t.game.phase = Phase::Action;
        t.apply(Action::Run("rd".to_owned()));
        for _ in 0..8 {
            if let Some(rez) = t
                .game
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
            {
                t.apply(rez);
                break;
            }
            t.pass();
        }
        assert!(t.piece(ice).rezzed);
        for _ in 0..5 {
            if t.game.side != Corp || t.game.phase != Phase::Choice {
                break;
            }
            t.step();
        }
        assert_eq!(t.in_hq(copy), !last);
        assert_eq!(t.game.corp.deck.iter().any(|p| p.uid == copy), last);
    }
}

// rebootScoring:188
#[test]
fn sol_recovers_a_live_click_tax_over_an_ice_buff_on_an_empty_table() {
    let mut t = setup();
    t.identity("new_angeles_sol_your_news");
    let held = t.add("reboot_lag_time");
    let mut current = t.copy("enhanced_login_protocol");
    current.faceup = true;
    let uid = current.uid;
    t.game.corp.discard.push(current);
    let target = t.put("hostile_takeover", "new");
    t.game.piece_mut(target).unwrap().advancement = 2;
    t.apply(Action::Score(target));
    t.settle();
    assert!(t.in_hq(held));
    assert_eq!(t.game.current(Corp).unwrap().uid, uid);
}

#[test]
fn recover_a_stolen_point_for_a_click_even_with_no_tag() {
    let mut t = setup();
    let mut taken = t.copy("15_minutes");
    taken.faceup = true;
    let uid = taken.uid;
    t.game.runner.scored.push(taken);
    t.game.runner.points = 1;
    t.game.corp.clicks = 1;
    assert_eq!(t.pick().card, t.handle(uid));
    t.act();
    assert_eq!(t.game.runner.points, 0);
    assert!(t.game.corp.deck.iter().any(|p| p.uid == uid));
}
