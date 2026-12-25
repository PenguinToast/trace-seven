//! Estimate what a full turn of attacks can reach. These positions contain
//! arbitrary hidden hands and decks, with the policy given only public facts.
use super::{
    breach::forecast::Exposure,
    office::{Office, pool},
};
use crate::{Context, Seat};
use trace7_rules::id;

#[test]
fn close_the_winning_bioroid_route_before_another_mine_payout() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.runner.points = t.game.goal - 2;
    t.live("ansel_1_0", "hq");
    let mine = t.live("regolith_mining_license", "new");
    t.game.piece_mut(mine).unwrap().credits = 15;
    for card in ["project_ingatan", "send_a_message", "palisade", "n_pot"] {
        t.add(card);
    }
    t.game.runner.credits = 9;
    t.game.corp.credits = 8;
    t.game.corp.clicks = 1;
    let pick = t.pick();
    assert_eq!(pick.server.as_deref(), Some("hq"));
    assert_eq!(pick.id, id("palisade").ok());
}

#[test]
fn draw_a_known_winning_card_only_if_hq_is_the_guarded_central() {
    for (guarded, expected) in [("hq", "draw"), ("rd", "credit")] {
        let mut t = Office::new();
        t.game.runner.points = t.game.goal - 2;
        t.live("maskirovka", guarded);
        t.top("offworld_office");
        t.game.corp.clicks = 1;
        t.own = pool(&[("hedge_fund", 8), ("maskirovka", 1), ("offworld_office", 1)]);
        let v = t.observe();
        let mut memory = t.memory.observed(&v);
        memory.knowledge.remember_public(&["offworld_office"], &[]);
        let x = Seat::new(
            &v,
            &memory,
            Context {
                opponent: Some(&t.opponent),
                ..t.context()
            },
        );
        assert_eq!(v.offers[x.preferred().unwrap()].kind, expected, "{guarded}");
    }
}

fn board() -> Office {
    let mut t = Office::new();
    t.game.runner.points = t.game.goal - 2;
    t.add("offworld_office");
    for _ in 0..3 {
        t.add("hedge_fund");
    }
    t.top("offworld_office");
    t.own = pool(&[("hedge_fund", 11), ("offworld_office", 2)]);
    t
}

fn forecast(
    t: &Office,
    pile: &str,
    top: &[&str],
    held: &[&str],
    removed: Option<&str>,
) -> Exposure {
    let mut v = t.observe();
    let mut memory = t.memory.observed(&v);
    memory.knowledge.remember_public(top, held);
    v.runner.visible_hand = held
        .iter()
        .enumerate()
        .map(|(i, name)| super::card(name, &format!("held-{i}")))
        .collect();
    let x = Seat::new(
        &v,
        &memory,
        Context {
            opponent: Some(&t.opponent),
            ..t.context()
        },
    );
    let p = removed.map(|name| v.hand.iter().find(|p| p.id == id(name).ok()).unwrap());
    let site = x.server(pile);
    x.central_turn_exposure(site, x.guard(site, x.credits), p)
        .unwrap()
}
fn hq(t: &Office, held: &[&str]) -> Exposure {
    forecast(t, "hq", &[], held, None)
}
fn rd(t: &Office, held: &[&str]) -> Exposure {
    forecast(t, "rd", &[], held, None)
}

#[test]
fn a_fetched_breaker_survives_the_temporary_install_and_the_search_is_paid_once() {
    let mut t = board();
    t.live("palisade", "hq");
    t.game.runner.identity.id = id("arissana_rocha_nahu_street_artist").unwrap();
    t.game.runner.credits = 8;
    t.add("self_modifying_code");
    t.opponent = pool(&[("self_modifying_code", 1), ("gauss", 1)]);
    assert_eq!(hq(&t, &["gauss"]).win, 1. - 0.75_f64.powi(3));
    assert_eq!(hq(&t, &["self_modifying_code"]).win, 1. - 0.75_f64.powi(4));
    let mut p = t.copy("gauss");
    p.faceup = true;
    t.game.runner.discard.push(p);
    assert_eq!(hq(&t, &["self_modifying_code"]).win, 0.);
}

#[test]
fn hq_breaches_resample_the_hand_but_only_the_first_uses_docklands() {
    let mut t = board();
    t.rig("docklands_pass");
    let x = hq(&t, &[]);
    let chance = 1. - 0.5 * 0.75_f64.powi(3);
    assert_eq!(x.distinct, 4. * chance);
    assert_eq!(x.hit, chance);
    assert_eq!(x.win, chance);
    assert_eq!(
        forecast(&t, "hq", &[], &[], Some("offworld_office")).hit,
        0.
    );
}

#[test]
fn temporary_credits_cannot_fund_a_repeat_run() {
    let mut t = board();
    t.live("maskirovka", "hq");
    t.live("maskirovka", "hq");
    t.rig("curupira");
    t.add("sure_gamble");
    t.game.runner.credits = 1;
    t.opponent = pool(&[("overclock", 1), ("sure_gamble", 8)]);
    assert_eq!(hq(&t, &["sure_gamble"]).win, 0.);
    assert_eq!(hq(&t, &["overclock"]).win, 0.25);
}

#[test]
fn the_crew_pays_for_ice_removal_once_across_all_hq_runs() {
    let mut t = board();
    t.live("maskirovka", "hq");
    t.rig("arruaceiras_crew");
    t.game.runner.credits = 2;
    assert_eq!(hq(&t, &[]).win, 0.);
    let uid = t.rig("leech");
    t.game.piece_mut(uid).unwrap().virus = 1;
    assert_eq!(hq(&t, &[]).win, 1. - 0.75_f64.powi(4));
}

#[test]
fn price_hq_events_once_and_weight_the_unknown_grip() {
    let mut t = board();
    t.add("sure_gamble");
    let ordinary = hq(&t, &[]);
    t.opponent = pool(&[("tailgate", 1), ("sure_gamble", 8)]);
    let wide = hq(&t, &["tailgate"]);
    assert_eq!(wide.hit, 1. - 0.25 * 0.75_f64.powi(3));
    assert_eq!(hq(&t, &["sure_gamble"]).hit, ordinary.hit);
    assert!((hq(&t, &[]).hit - (ordinary.hit * 8. + wide.hit) / 9.).abs() < 1e-10);
    t.game.runner.credits = 0;
    assert_eq!(hq(&t, &["tailgate"]).hit, 0.75);
}

#[test]
fn overlapping_rd_routes_do_not_grow_conduit_or_consult_deck_order() {
    let mut t = board();
    t.rig("eru_ayase_pessoa");
    t.rig("beatriz_friere_gonzalez");
    assert_eq!(rd(&t, &[]).distinct, 2.);
    let uid = t.rig("conduit");
    t.game.piece_mut(uid).unwrap().virus = 1;
    let direct = rd(&t, &[]);
    assert_eq!(direct.distinct, 5.);
    assert!((direct.win - 5. / 9.).abs() < 1e-10);
    t.game.corp.deck.reverse();
    assert_eq!(rd(&t, &[]), direct);
    // The extra public defender comes from outside the two sampled piles.
    t.live("maskirovka", "rd");
    t.own.insert(id("maskirovka").unwrap(), 1);
    assert_eq!(
        forecast(&t, "rd", &["hedge_fund", "offworld_office"], &[], None).win,
        1.
    );
    assert_eq!(rd(&t, &[]).distinct, 2.);
}

#[test]
fn a_gate_consumes_clicks_or_credits_after_the_breaker_setup() {
    let mut t = board();
    t.live("manegarm_skunkworks", "hq");
    t.game.runner.credits = 0;
    assert_eq!(hq(&t, &[]).distinct, 1.);
    t.live("maskirovka", "hq");
    t.add("sure_gamble");
    t.opponent = pool(&[("curupira", 1)]);
    assert_eq!(hq(&t, &[]).distinct, 0.);
    t.game.runner.credits = 30;
    let possible = hq(&t, &[]).distinct;
    assert!(possible > 0. && possible < 1., "{possible}");
}

#[test]
fn the_memory_sacrifice_cannot_also_fund_the_first_break() {
    let mut t = board();
    for name in ["cezve", "cezve", "conduit", "cupellation"] {
        t.rig(name);
    }
    t.live("maskirovka", "hq");
    t.add("sure_gamble");
    t.opponent = pool(&[("curupira", 1)]);
    t.game.runner.credits = 2;
    assert_eq!(hq(&t, &["curupira"]).hit, 0.);
    t.game.runner.credits = 3;
    assert_eq!(hq(&t, &["curupira"]).hit, 0.25);
}

#[test]
fn an_installed_source_charges_the_twinning_just_once() {
    let mut t = board();
    t.live("maskirovka", "hq");
    t.rig("curupira");
    t.rig("cezve");
    let uid = t.rig("the_twinning");
    t.game.piece_mut(uid).unwrap().power = 2;
    assert_eq!(hq(&t, &[]).hit, 1. - 0.25 * 0.5 * 0.75_f64.powi(2));
}

#[test]
fn cataloguer_needs_an_order_and_two_breach_counters_for_the_winning_pair() {
    let mut t = board();
    t.top("offworld_office");
    t.game.runner.points = t.game.goal - 4;
    t.own.insert(id("offworld_office").unwrap(), 3);
    let tool = t.rig("cataloguer");
    t.game.piece_mut(tool).unwrap().power = 1;
    assert_eq!(rd(&t, &[]).distinct, 1.);
    t.game.piece_mut(tool).unwrap().power = 2;
    assert_eq!(rd(&t, &[]).win, 0.);
    t.game.piece_mut(tool).unwrap().power = 3;
    assert!((rd(&t, &[]).win - 4. / 10. * 3. / 9.).abs() < 1e-10);
}

#[test]
fn interfaces_stack_with_events_and_medium_grows_on_basics() {
    let mut t = board();
    t.rig("r_d_interface");
    t.rig("r_d_interface");
    t.add("the_makers_eye");
    t.game.runner.credits = 3;
    t.opponent = pool(&[("the_makers_eye", 1), ("sure_gamble", 8)]);
    assert_eq!(rd(&t, &["sure_gamble"]).distinct, 3.);
    assert_eq!(rd(&t, &["the_makers_eye"]).distinct, 5.);
    t.rig("medium");
    assert_eq!(rd(&t, &["sure_gamble"]).distinct, 6.);
    assert_eq!(rd(&t, &["the_makers_eye"]).distinct, 8.);
}

#[test]
fn one_inside_job_cannot_bypass_guard_or_both_stops() {
    let mut t = board();
    let wall = t.live("maskirovka", "hq");
    t.add("inside_job");
    t.game.runner.credits = 3;
    t.opponent = pool(&[("inside_job", 1)]);
    assert_eq!(hq(&t, &["inside_job"]).win, 0.25);
    t.game.piece_mut(wall).unwrap().id = id("guard").unwrap();
    assert_eq!(hq(&t, &["inside_job"]).win, 0.);
    t.game.piece_mut(wall).unwrap().id = id("maskirovka").unwrap();
    t.live("maskirovka", "hq");
    assert_eq!(hq(&t, &["inside_job"]).win, 0.);
}

#[test]
fn nerve_agent_grows_via_sneakdoor_only_if_archives_can_be_passed() {
    let mut t = board();
    t.live("maskirovka", "hq");
    t.rig("sneakdoor_beta");
    t.rig("nerve_agent");
    assert_eq!(hq(&t, &[]).win, 1.);
    t.live("maskirovka", "archives");
    assert_eq!(hq(&t, &[]).win, 0.);
}

#[test]
fn a_search_to_grip_requires_a_second_setup_click() {
    let mut t = board();
    t.live("palisade", "hq");
    t.add("sure_gamble");
    t.game.runner.credits = 10;
    for (tool, runs) in [("special_order", 2), ("test_run", 3)] {
        t.opponent = pool(&[(tool, 1), ("gauss", 1), ("sure_gamble", 7)]);
        assert_eq!(hq(&t, &[tool]).win, 1. - 0.75_f64.powi(runs));
    }
}

#[test]
fn finance_the_installed_rd_stop_before_starting_another_agenda() {
    let mut t = Office::standard();
    t.game.corp.credits = 3;
    t.rig("medium");
    t.put("lotus_field", "rd");
    t.live("wall_of_thorns", "new");
    t.add("corporate_war");
    assert_eq!(t.act().kind, "credit");
    assert_eq!(t.act().kind, "credit");
    assert_eq!(t.game.corp.credits, 5);
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    assert!(seat.deny_repeated_access().is_none());
}

#[test]
fn repeated_rd_trash_needs_a_stop_even_when_ordinary_access_is_one() {
    let mut t = Office::standard();
    t.game.corp.credits = 4;
    t.rig("keyhole");
    t.live("pop_up_window", "rd");
    t.add("enigma");
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    assert_eq!(seat.installed_accesses("rd"), 1.);
    assert_eq!(t.pick().server.as_deref(), Some("rd"));
    t.rig("yog_0");
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    assert!(seat.deny_repeated_access().is_none());
}

#[test]
fn protecting_wide_hq_requires_an_actual_prize() {
    let mut t = Office::standard();
    t.rig("docklands_pass");
    t.game.corp.credits = 4;
    t.put("lotus_field", "hq");
    let v = t.observe();
    assert!(
        Seat::new(&v, &t.memory, t.context())
            .deny_repeated_access()
            .is_none()
    );
    t.add("send_a_message");
    assert_eq!(t.act().kind, "credit");
    assert_eq!(t.game.corp.credits, 5);
}

#[test]
fn take_the_payday_before_a_small_score_if_it_also_finances_a_stop() {
    let mut t = Office::standard();
    t.game.corp.credits = 5;
    let prize = t.add("post_truth_dividend");
    let payday = t.add("hedge_fund");
    let wall = t.put("lotus_field", "rd");
    assert_eq!(t.pick().card, t.handle(payday));
    t.game.corp.points = t.game.goal - 1;
    assert_eq!(t.pick().card, t.handle(prize));
    t.game.corp.points = 0;
    t.act();
    t.next_turn();
    t.ai_both_until(32, |t| t.scored(prize));
    assert!(t.scored(prize));
    assert!(t.game.corp.credits >= 5 || t.piece(wall).rezzed);
}

#[test]
fn a_card_due_to_be_discarded_does_not_dilute_the_next_hq_attack() {
    let mut t = board();
    t.add("hedge_fund");
    let full = hq(&t, &[]);
    assert!(full.win > 0.);
    assert!(forecast(&t, "hq", &[], &[], Some("hedge_fund")).win > full.win);
    t.add("hedge_fund");
    assert_eq!(hq(&t, &[]), full);
    assert_eq!(forecast(&t, "hq", &[], &[], Some("hedge_fund")), full);
}

#[test]
fn an_income_based_hq_limit_can_still_grow_before_discard() {
    let mut t = board();
    t.identity("cerebral_imaging_infinite_frontiers");
    t.game.corp.credits = 5;
    t.add("hedge_fund");
    t.add("hedge_fund");
    let held = hq(&t, &[]);
    assert!(forecast(&t, "hq", &[], &[], Some("hedge_fund")).win > held.win);
}

#[test]
fn risk_a_capped_hq_sample_instead_of_losing_to_the_known_top() {
    // One more prize among five cards can survive four ordinary HQ
    // samples. A full hand of agendas cannot discard only blanks.
    for held in [1, 5] {
        let mut t = Office::standard();
        for i in 0..6 {
            t.add(if i < held {
                "offworld_office"
            } else {
                "hedge_fund"
            });
        }
        t.top("offworld_office");
        t.game.runner.points = t.game.goal - 2;
        t.game.corp.credits = 2;
        t.game.corp.clicks = 1;
        t.own = pool(&[("hedge_fund", 14 - held), ("offworld_office", held + 1)]);
        let v = t.observe();
        let mut memory = t.memory.observed(&v);
        memory.knowledge.remember_public(&["offworld_office"], &[]);
        let x = Seat::new(&v, &memory, t.context());
        if held == 1 {
            assert_eq!(x.reply_hq_size(7), 5);
            assert_eq!(v.offers[x.preferred().unwrap()].kind, "draw");
        } else {
            assert_eq!(x.move_top_agenda(false), None);
        }
    }
}
