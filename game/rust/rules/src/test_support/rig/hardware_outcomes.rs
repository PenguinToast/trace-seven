//! tests/engine/outcomesRunnerHardware.test.ts. Install for free, preserving
//! the fixture's clicks, initial credits, and empty hands on both sides.
use super::{
    cost, run,
    runner_table::{Pick::*, Table},
};
use crate::{
    Action, Event, Phase,
    Side::{Corp, Runner},
    runner,
    view::view,
};

fn fixture(print: &'static str, grip: &[&str]) -> Table {
    let mut t = Table::new(print);
    t.b.game.runner.clicks = 4;
    for card in grip {
        t.add(card);
    }
    runner::install_free(&mut t.b.game, t.source).unwrap();
    t.b.game.settle().unwrap();
    assert!(t.in_rig(t.source));
    t.finish(&[]);
    t
}

#[test]
fn alarm_clock_marks_the_first_encounter_only_on_its_own_turn_start_run() {
    let mut t = fixture("alarm_clock", &[]);
    t.rez("palisade");
    t.rez("palisade");
    for alarm in [true, false] {
        if alarm {
            runner::start(&mut t.b.game).unwrap();
        } else {
            run::start(&mut t.b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
        }
        t.b.game.settle().unwrap();
        let mut stages = Vec::new();
        for _ in 0..60 {
            if t.b.game.run.is_none() && t.b.game.phase == Phase::Action {
                break;
            }
            let g = &t.b.game;
            let menu = g.actions();
            let board = view(g, Corp, &menu);
            let limit = &board["rig"][0]["runLimits"];
            if !alarm {
                assert!(limit.is_null(), "{limit:?}");
            } else if g.side == Runner
                && (g
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::Initiation)
                    || menu.contains(&Action::Encounter(run::Choice::JackOut)))
            {
                stages.push(limit[0]["used"].as_bool().unwrap());
            }
            let next = [
                Action::Continue,
                Action::Answer(true),
                Action::Runner(runner::Choice::Confirm(true)),
            ]
            .into_iter()
            .find(|a| menu.contains(a))
            .unwrap_or_else(|| panic!("unexpected choice {menu:?}"));
            t.b = t.b.reopen();
            t.b.game.apply(next).unwrap();
        }
        assert!(t.b.game.run.is_none());
        if alarm {
            assert_eq!(stages, [false, true]);
            assert_eq!(t.b.game.runner_state.encounter_count, 2);
            assert_eq!(t.b.game.runner.clicks, 2);
        }
        assert!(t.b.game.successful.is_empty());
    }
}

#[test]
fn borrowed_goods_only_tags_an_untagged_runner_and_amanuensis_rewards_one_removal_batch() {
    let mut t = fixture("amanuensis", &[]);
    t.rig("borrowed_goods");
    t.rig("borrowed_goods");
    assert_eq!(t.b.game.runner.tags, 1);
    runner::notify(&mut t.b.game, Event::DiscardEnded).unwrap();
    t.b.game.settle().unwrap();
    t.finish(&[]);
    assert_eq!(t.piece().power, 1);
    t.b.game.tag(2).unwrap();
    t.b.game.settle().unwrap();
    t.b.game.remove_tags_by(Corp, 1).unwrap();
    t.b.game.settle().unwrap();
    t.finish(&[]);
    assert_eq!(t.piece().power, 1);
    assert_eq!(t.b.game.runner.tags, 2);
    t.b.game.remove_tags_by(Runner, 2).unwrap();
    t.b.game.settle().unwrap();
    t.finish(&[Answer(true)]);
    assert_eq!(t.b.game.runner.tags, 0);
    assert_eq!(t.piece().power, 0);
    assert_eq!(t.b.game.runner.hand.len(), 2);
}

#[test]
fn demolisher_discounts_both_hq_trashes_but_only_the_first_pays_and_charges_the_badge() {
    let mut t = fixture("demolisher", &[]);
    let badge = t.rig("solidarity_badge");
    for _ in 0..2 {
        t.add("regolith_mining_license");
    }
    t.b.game.runner.credits = 3;
    for (balance, choices) in [
        (2, &[Access("trash"), Print("demolisher")][..]),
        (0, &[Access("trash")][..]),
    ] {
        t.run("hq", choices);
        assert_eq!(t.b.game.runner.credits, balance);
        assert_eq!(t.b.game.piece(badge).unwrap().power, 1);
    }
    assert!(t.b.game.corp.hand.is_empty());
    assert_eq!(t.b.game.corp.discard.len(), 2);
}

#[test]
fn detente_hosts_the_only_agenda_then_leaves_the_next_one_accessible() {
    let mut t = fixture("detente", &[]);
    let first = t.add("offworld_office");
    t.run("hq", &[Answer(true)]);
    let p = t.b.game.piece(first).unwrap();
    assert_eq!(p.host, Some(t.source));
    assert!(p.faceup);
    assert_eq!(t.b.game.runner.points, 0);
    let second = t.add("offworld_office");
    t.run("hq", &[]);
    assert_eq!(t.b.game.runner.points, 2);
    assert_eq!(t.b.game.runner.scored[0].uid, second);
    assert_eq!(t.b.game.hosted.len(), 1);
    assert_eq!(t.b.game.hosted[0].uid, first);
    assert_eq!(t.b.game.hosted[0].host, Some(t.source));
}

#[test]
fn endurance_charges_on_the_remote_while_zenit_waits_for_the_first_central_success() {
    let mut t = fixture("zenit_chip_jz_2mj", &["sure_gamble"]);
    let ship = t.rig("endurance");
    t.put("regolith_mining_license", "new", false);
    assert_eq!(t.b.game.runner.core, 1);
    t.run("remote1", &[Access("leave")]);
    assert_eq!(t.b.game.piece(ship).unwrap().power, 4);
    assert!(t.b.game.runner.hand.is_empty());
    for site in ["hq", "archives"] {
        t.run(site, &[]);
        assert_eq!(t.b.game.piece(ship).unwrap().power, 4);
        assert_eq!(t.b.game.runner.hand.len(), 1);
    }
}

#[test]
fn madani_holds_inactive_programs_then_installs_only_one_at_full_price() {
    let mut t = fixture("madani", &[]);
    let first = t.add("cleaver");
    let second = t.add("rezeki");
    t.finish(&[Use(t.print), Card(first), Card(second)]);
    assert_eq!(t.b.game.runner.clicks, 3);
    assert_eq!(t.b.game.hosted.len(), 2);
    assert_eq!(runner::memory(&t.b.game), 0);
    t.finish(&[Use(t.print), Card(first)]);
    assert!(t.in_rig(first));
    assert_eq!(t.b.game.piece(second).unwrap().host, Some(t.source));
    assert_eq!(t.b.game.runner.credits, 30 - cost("cleaver"));
    assert!(!t.known_ability());
}

#[test]
fn pan_weave_uses_the_first_hq_success_even_if_the_corp_has_no_credit() {
    for start in [0, 1] {
        let mut t = fixture("pan_weave", &["sure_gamble"]);
        t.b.game.corp.credits = start;
        t.run("hq", &[]);
        assert_eq!(t.b.game.corp.credits, 0);
        t.b.game.corp.credits = 2;
        t.run("hq", &[]);
        assert_eq!(t.b.game.corp.credits, 2);
        assert_eq!(t.b.game.runner.credits, 30 + start);
    }
}

#[test]
fn rotary_trades_a_tag_for_a_second_agenda_and_only_the_corp_can_pay_to_trash_it() {
    let mut t = fixture("rotary", &[]);
    let mut untagged = t.b.reopen();
    untagged.game.begin_turn(Corp).unwrap();
    untagged.game.settle().unwrap();
    untagged.until_action();
    assert!(
        !untagged
            .game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Ability { uid, .. } if *uid == t.source))
    );
    for _ in 0..2 {
        t.add("offworld_office");
    }
    t.run("hq", &[Answer(true)]);
    assert_eq!(t.b.game.runner.tags, 1);
    assert_eq!(t.b.game.runner.points, 4);
    assert!(!t.known_ability());
    t.end_turn();
    t.finish(&[Use(t.print)]);
    assert_eq!(t.b.game.corp.clicks, 2);
    assert_eq!(t.b.game.corp.credits, 28);
    assert!(t.discarded(t.source));
}

#[test]
fn the_tungsten_tailor_rewards_only_the_first_endurance_break_across_two_runs() {
    let mut t = fixture("the_tungsten_tailor", &[]);
    let ice = t.rez("tithe");
    let ship = t.rig("endurance");
    assert!(run::strength(&t.b.game, ice).unwrap() <= 0);
    for remaining in [2, 0] {
        t.b.run("hq");
        t.finish_with(&[Use("endurance"), Sub(0)], &[Sub(1)]);
        assert_eq!(t.b.game.corp.credits, 30);
        assert_eq!(t.b.game.piece(ship).unwrap().power, remaining);
        assert_eq!(t.b.game.runner.credits, 31);
    }
}

#[test]
fn touchstone_stores_a_single_event_credit_and_makes_it_available_only_during_the_run() {
    let mut t = fixture("touchstone", &[]);
    for _ in 0..2 {
        let event = t.add("sure_gamble");
        t.play_card(event, &[]);
        assert_eq!(t.piece().credits, 1);
    }
    t.b.game.runner.credits = 2;
    assert_eq!(crate::pay::ordinary(&t.b.game), 2);
    let target = t.add("regolith_mining_license");
    t.run("hq", &[Access("trash")]);
    assert!(t.b.game.corp.discard.iter().any(|p| p.uid == target));
    assert_eq!(t.piece().credits, 0);
}
