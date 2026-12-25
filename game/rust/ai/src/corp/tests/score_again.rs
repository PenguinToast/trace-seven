//! tests/ai/scoreAgain.test.ts. Test choices before and after the Runner's
//! intervening turn, including whether the promised score remains affordable.
use super::office::*;
use serde_json::Value;
use trace7_live::manual::ManualMatch;
use trace7_rules::{Phase, Side::Corp};

#[test]
fn offworld_pays_for_the_first_rez_and_leaves_an_install_click() {
    let mut t = Office::standard();
    let wall = t.put("palisade", "new");
    let next = t.add("project_ingatan");
    let pays = t.add("offworld_office");
    t.game.corp.credits = 7;
    assert_eq!(t.pick().card, t.handle(pays));
    t.act();
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.act().kind, "advance");
    t.probe(wall);
    assert_eq!(t.game.corp.credits, 2);
    t.next_turn();
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.act().kind, "score");
    assert_eq!(t.pick().card, t.handle(next));
    assert_eq!(t.act().server, Some(t.site(wall)));
}

#[test]
fn finance_a_score_from_faceup_archive_types_without_counting_hidden_agendas() {
    for faceup in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 2;
        // Two bonus clicks leave room for one payout and four advances.
        // Starting with an advance strands the operation. A basic credit
        // in its place would also leave this score out of reach.
        t.game.corp.clicks = 5;
        t.game.corp.points = t.game.goal - 2;
        let target = t.put("offworld_office", "new");
        for print in ["hedge_fund", "hedge_fund", "offworld_office"] {
            let mut p = t.copy(print);
            p.faceup = faceup || print == "hedge_fund";
            t.game.corp.discard.push(p);
        }
        let payout = t.add("armed_asset_protection");
        let op = t.handle(payout);
        let v = t.observe();
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.card == op)
            .unwrap();
        let gain = crate::Seat::new(&v, &t.memory, t.context()).cash_gain(a);
        assert_eq!(gain, if faceup { 5 } else { 2 });
        assert_eq!(t.act().card, op);
        assert_eq!(i64::from(t.game.corp.credits), 2 + gain);
        for _ in 0..4 {
            assert_eq!(t.act().kind, "advance");
        }
        if !t.scored(target) {
            t.act();
        }
        assert!(t.scored(target));
        assert_eq!(t.game.winner, Some(Corp));
    }
}

#[test]
fn grant_extra_runner_time_only_when_it_funds_an_agenda_stop() {
    for bank in [5, 7] {
        let mut t = Office::standard();
        t.put("tollbooth", "new");
        t.put("offworld_office", "remote1");
        t.game.corp.credits = bank;
        t.add("caveat_emptor");
        t.choose(|a| a.kind == "play" && a.id == trace7_rules::id("caveat_emptor").ok());
        t.settle();
        assert_eq!(t.game.corp.credits, if bank == 5 { 10 } else { 8 });
    }
}

#[test]
fn take_the_extra_points_after_scoring_an_older_agenda() {
    for wins in [true, false] {
        let mut t = Office::standard();
        t.game.goal = 7;
        t.game.corp.points = if wins { 3 } else { 0 };
        t.game.corp.credits = 10;
        t.game.corp.clicks = 2;
        let older = t.put("offworld_office", "new");
        t.game.serial += 2;
        t.game.piece_mut(older).unwrap().advancement = 3;
        let bonus = t.add("myoshu");
        t.add("hedge_fund");
        assert_eq!(t.act().kind, "advance");
        assert_eq!(t.act().kind, "score");
        assert_eq!(t.pick().card, t.handle(bonus));
        assert_eq!(t.act().kind, "play");
        assert_eq!(t.game.winner == Some(Corp), wins);
        assert_eq!(t.game.corp.points, if wins { 7 } else { 4 });
    }
}

#[test]
fn two_advances_leave_time_to_stage_a_four_counter_followup_after_one_launch() {
    // Boosted Hard Corp, compare-0, decisions 198–199. A single advance
    // would leave an install click but no click to advance the next card.
    use crate::{Seat, tests::pilot::registered};
    let mut t = Office::standard();
    t.own = registered("boosted-corp");
    t.opponent = registered("boosted-runner");
    t.game.goal = 7;
    t.game.corp.points = 2;
    t.game.corp.clicks = 2;
    t.game.corp.credits = 11;
    t.game.runner.points = 6;
    t.game.runner.credits = 2;
    for ice in ["palisade", "karuna", "tithe", "palisade"] {
        t.live(ice, "hq");
    }
    t.live("bran_1_0", "rd");
    t.live("bran_1_0", "new");
    t.live("funhouse", "remote1");
    t.live("karuna", "remote1");
    t.put("palisade", "remote1");
    let first = t.put("offworld_office", "remote1");
    for print in ["verbal_plasticity", "cleaver", "carmen", "docklands_pass"] {
        t.rig(print);
    }
    for print in [
        "tithe",
        "orbital_superiority",
        "seamless_launch",
        "retribution",
        "offworld_office",
    ] {
        t.add(print);
    }
    for now in [2, 1] {
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let site = seat.server("remote1");
        let plan = seat.next_score(site, &site.root[0], false).unwrap();
        assert_eq!((plan.now, plan.wins), (now, false));
        assert_eq!(t.act().kind, "advance");
    }
    assert_eq!(t.piece(first).advancement, 2);
    assert_eq!(t.game.corp.credits, 9);
    t.next_turn();
    assert_eq!(t.act().id.unwrap().name(), "seamless_launch");
    assert_eq!(t.act().kind, "score");
    assert!(t.scored(first));
    assert_eq!(t.game.corp.clicks, 2);
}

#[test]
fn one_older_target_operation_cannot_accelerate_both_agendas() {
    use crate::Seat;
    let mut t = Office::standard();
    t.live("palisade", "new");
    t.put("offworld_office", "remote1");
    t.add("orbital_superiority");
    t.add("seamless_launch");
    t.game.corp.clicks = 1;
    // One click now works only with two different copies in hand.
    for expected in [None, Some(1)] {
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let site = seat.server("remote1");
        assert_eq!(
            seat.next_score(site, &site.root[0], false)
                .map(|plan| plan.now),
            expected
        );
        t.add("seamless_launch");
    }
}

#[test]
fn a_single_three_point_score_is_better_than_two_smaller_scores() {
    let mut t = Office::standard();
    t.live("palisade", "new");
    t.game.corp.credits = 12;
    t.add("offworld_office");
    t.add("superconducting_hub");
    let big = t.add("send_a_message");
    assert_eq!(t.pick().card, t.handle(big));
}

fn last_click(t: &mut Office) {
    t.live("palisade", "new");
    t.put("project_ingatan", "remote1");
    t.add("project_ingatan");
    t.game.corp.clicks = 1;
}

#[test]
fn two_turn_win_depends_on_a_draw_install_and_run_being_unaffordable() {
    let mut t = Office::listed(&[("marjanah", 3), ("sure_gamble", 8)]);
    last_click(&mut t);
    t.game.runner.credits = 0;
    assert_ne!(t.pick().kind, "advance");
    t.game.corp.points = t.game.goal - 4;
    assert_eq!(t.pick().kind, "advance");
    t.game.runner.credits = 5;
    assert!(t.game.runner.hand.is_empty());
    assert_ne!(t.pick().kind, "advance");
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    assert_ne!(t.pick().kind, "advance");
}

#[test]
fn built_to_last_takes_the_advance_that_earns_a_credit() {
    let mut t = Office::standard();
    t.identity("weyland_consortium_built_to_last");
    last_click(&mut t);
    t.game.corp.credits = 10;
    assert_eq!(t.act().kind, "advance");
    assert_eq!(t.game.corp.credits, 11);
}

#[test]
fn a_rare_boomerang_is_worth_risking_until_the_steal_would_win() {
    let mut t = Office::listed(&[("boomerang", 1), ("sure_gamble", 15)]);
    last_click(&mut t);
    for _ in 0..7 {
        t.top("sure_gamble");
    }
    t.top("boomerang");
    t.game.corp.points = t.game.goal - 4;
    assert_eq!(t.pick().kind, "advance");
    t.game.runner.points = t.game.goal - 2;
    assert_ne!(t.pick().kind, "advance");
}

#[test]
fn hermes_can_undo_the_advance_only_while_hq_is_exposed() {
    let mut t = Office::listed(&[("hermes", 1), ("sure_gamble", 8)]);
    t.live("palisade", "rd");
    last_click(&mut t);
    t.game.corp.points = t.game.goal - 4;
    assert_eq!(t.pick().kind, "advance");
    t.rig("hermes");
    assert_ne!(t.pick().kind, "advance");
    // Faceup agendas are still unrezzed, but fail the return effect's filter.
    t.game.server_mut("remote1").unwrap().root[0].faceup = true;
    assert_eq!(t.pick().kind, "advance");
    t.game.server_mut("remote1").unwrap().root[0].faceup = false;
    t.live("palisade", "hq");
    assert_eq!(t.pick().kind, "advance");
}

#[test]
fn reserve_the_last_click_for_the_layer_and_advance_three_times_next_turn() {
    let mut t = Office::listed(&[("boomerang", 2), ("sure_gamble", 6)]);
    t.live("palisade", "hq");
    t.live("palisade", "rd");
    let wall = t.live("palisade", "new");
    let first = t.put("project_ingatan", "remote1");
    t.add("project_ingatan");
    let layer = t.add("palisade");
    t.game.corp.credits = 12;
    t.game.corp.clicks = 1;
    let defend = t.act();
    assert_eq!(defend.id, Some(t.piece(layer).id));
    assert_eq!(defend.server, Some(t.site(wall)));
    assert_eq!(t.piece(first).advancement, 0);
    t.next_turn();
    for _ in 0..3 {
        assert_eq!(t.act().kind, "advance");
    }
    assert_eq!(t.game.corp.clicks, 0);
    assert_eq!(t.act().kind, "score");
}

#[test]
fn nanomanagement_can_leave_the_first_counter_concealed() {
    let mut t = Office::standard();
    last_click(&mut t);
    t.game.corp.credits = 18;
    t.game.corp.points = t.game.goal - 4;
    assert_eq!(t.pick().kind, "advance");
    t.add("nanomanagement");
    assert_ne!(t.pick().kind, "advance");
}

#[test]
fn an_emptied_botulus_still_requires_an_extra_layer() {
    let mut t = Office::listed(&[("botulus", 1), ("sure_gamble", 3)]);
    let wall = t.live("palisade", "new");
    let tool = t.rig("botulus");
    t.game.piece_mut(tool).unwrap().host = Some(wall);
    assert_eq!(t.piece(tool).virus, 0);
    assert_eq!(t.piece(tool).host, Some(wall));
    let agenda = t.add("project_ingatan");
    assert_ne!(t.pick().card, t.handle(agenda));
    let spare = t.add("palisade");
    assert_eq!(t.pick().card, t.handle(spare));
    t.act();
    assert_eq!(t.pick().server, Some(t.site(spare)));
    assert_eq!(t.pick().card, t.handle(agenda));
}

#[test]
fn three_mining_clicks_fund_a_concealed_hub_and_nanomanagement() {
    let mut t = Office::standard();
    t.live("palisade", "hq");
    t.live("palisade", "new");
    let mine = t.live("regolith_mining_license", "new");
    t.game.piece_mut(mine).unwrap().credits = 15;
    let target = t.add("superconducting_hub");
    t.add("nanomanagement");
    t.game.corp.credits = 5;
    for _ in 0..3 {
        let old = t.handle(mine);
        assert_eq!(t.act().card, old);
    }
    t.next_turn();
    assert_eq!(t.act().id, Some(t.piece(target).id));
    assert_eq!(t.act().id.unwrap().name(), "nanomanagement");
    for _ in 0..3 {
        assert_eq!(t.act().kind, "advance");
    }
    assert_eq!(t.act().kind, "score");
}

#[test]
fn slash_and_burn_wins_from_a_guarded_hq_next_turn() {
    let mut t = Office::standard();
    t.live("palisade", "hq");
    t.live("palisade", "new");
    t.game.corp.points = t.game.goal - 2;
    let target = t.add("off_the_books");
    let tool = t.add("slash_and_burn_agriculture");
    t.game.corp.clicks = 1;
    assert_eq!(t.act().kind, "credit");
    t.next_turn();
    assert_eq!(t.pick().card, t.handle(target));
    t.act();
    assert_eq!(t.pick().card, t.handle(tool));
    assert_eq!(t.act().kind, "expend");
    assert_eq!(t.piece(target).advancement, 2);
    assert_eq!(t.act().kind, "advance");
    t.act();
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn reserve_the_credit_for_the_three_click_score_after_a_forced_rez() {
    for extra in ["none", "hedge_fund", "seamless_launch"] {
        let mut t = Office::standard();
        let wall = t.put("palisade", "new");
        t.put("project_ingatan", "remote1");
        t.add("manegarm_skunkworks");
        if extra != "none" {
            t.add(extra);
        }
        t.game.corp.credits = 5;
        t.game.corp.clicks = 1;
        let a = t.act();
        match extra {
            "none" => assert_eq!(a.kind, "credit"),
            "hedge_fund" => assert_eq!(a.id.unwrap().name(), extra),
            _ => assert_eq!(a.id.unwrap().name(), "manegarm_skunkworks"),
        }
        t.probe(wall);
        t.next_turn();
        for _ in 0..5 {
            if t.game.corp.points > 0 {
                break;
            }
            t.act();
        }
        assert_eq!(t.game.corp.points, 2);
    }
}

#[test]
fn restore_the_bank_instead_of_revealing_an_unfunded_agenda() {
    let mut t = Office::standard();
    t.live("palisade", "new");
    let agenda = t.put("project_ingatan", "remote1");
    t.put("manegarm_skunkworks", "remote1");
    t.next_turn();
    t.game.corp.credits = 2;
    for _ in 0..3 {
        assert_eq!(t.act().kind, "credit");
    }
    assert_eq!(t.piece(agenda).advancement, 0);
    t.next_turn();
    for _ in 0..4 {
        t.act();
    }
    assert_eq!(t.game.corp.points, 2);
}

#[test]
fn against_arissana_guard_hq_then_spend_nanomanagement() {
    let mut t = Office::new();
    let data: Value =
        serde_json::from_str(include_str!("../../../../../data/advancedSparring.json")).unwrap();
    let decks = ["adv-hb", "adv-shaper"].map(|key| {
        let mut deck = data[key].clone();
        for hint in ["opening", "watch", "counter"] {
            deck.as_object_mut().unwrap().remove(hint);
        }
        deck
    });
    let table = ManualMatch::from_decks(
        "protected or accelerated",
        &serde_json::to_vec(&decks).unwrap(),
    )
    .unwrap();
    t.game = table.trusted_game().clone();
    t.opponent = serde_json::from_value(decks[1]["cards"].clone()).unwrap();
    t.own = serde_json::from_value(decks[0]["cards"].clone()).unwrap();
    let p = &mut t.game.corp;
    p.deck.append(&mut p.hand);
    for name in [
        "spin_doctor",
        "palisade",
        "bran_1_0",
        "manegarm_skunkworks",
        "project_ingatan",
        "nanomanagement",
    ] {
        let i = p.deck.iter().position(|p| p.id.name() == name).unwrap();
        p.hand.push(p.deck.remove(i));
    }
    t.game.active = Corp;
    t.game.side = Corp;
    t.game.turn = 1;
    t.game.serial = 1;
    t.game.phase = Phase::Response;
    t.game.combine().unwrap();
    t.turn(3);
    assert_eq!(
        t.observe()
            .servers
            .iter()
            .find(|s| s.id == "hq")
            .unwrap()
            .ice[0]
            .id
            .unwrap()
            .name(),
        "palisade"
    );
    assert_eq!(t.game.corp.credits, 7);
    assert!(
        t.game
            .corp
            .hand
            .iter()
            .any(|c| c.id.name() == "project_ingatan")
    );
    t.next_turn();
    t.turn(3);
    assert_eq!(t.game.corp.points, 2);
    assert!(
        t.game
            .corp
            .discard
            .iter()
            .any(|c| c.id.name() == "nanomanagement")
    );
}
