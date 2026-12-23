//! Non-audit Evidence is about cards collected by the Runner, not the
//! number of breach reports or how the Corp discarded a card.
use super::super::super::roots::install;
use super::super::systems::{controlled, end_turn};
use super::*;
use trace7_heist::setup::Central;

fn evidence(known: bool) -> Board {
    let mut h = at(4, "swift", 2, Job::Evidence, None);
    assert!(!h.route.current().unwrap().audit);
    if known {
        h.scouts.insert(Central::Hq, Some(id("karuna").unwrap()));
        h.scouts.insert(Central::Rd, None);
    }
    controlled(h)
}

fn runner_trash(b: &mut Board) {
    let uid = b.game.corp.hand[0].uid;
    b.game.trash_unpreventable(Runner, uid).unwrap();
    b.game.settle().unwrap();
    finish(b);
    assert_eq!(raid(b)["progress"], 1);
}

#[test]
fn old_reports_and_personal_discards_do_not_advance_evidence_but_runner_trash_and_steal_do() {
    let mut b = evidence(true);
    assert_eq!(raid(&b)["scouted"], json!([]));
    for seat in [Corp, Runner] {
        let uid = b.game.player(seat).hand[0].uid;
        b.game.trash_unpreventable(seat, uid).unwrap();
        b.game.settle().unwrap();
        finish(&mut b);
    }
    assert_eq!(raid(&b)["progress"], 0);
    let uid = install(&mut b, "urtica_cipher", "new");
    b.game.trash_unpreventable(Runner, uid).unwrap();
    b.game.settle().unwrap();
    finish(&mut b);
    assert_eq!(raid(&b)["progress"], 1);
    top(&mut b, "offworld_office");
    breach(&mut b, "rd");
    assert_eq!(raid(&b)["progress"], 2);
    assert_eq!(raid(&b)["scouted"], json!(["rd"]));
    assert_eq!(b.game.reason.as_deref(), Some("jobComplete"));
    assert_eq!(raid(&b)["bonus"], false);
}

#[test]
fn two_reports_do_not_substitute_for_a_physical_prize_and_winning_steals_do_not_reopen_the_job() {
    for (points, take) in [(0, false), (0, true), (5, false), (5, true)] {
        let mut b = evidence(false);
        breach(&mut b, "hq");
        if take {
            breach(&mut b, "remote1");
        } else {
            runner_trash(&mut b);
        }
        assert_eq!(raid(&b)["progress"], 1);
        top(&mut b, "offworld_office");
        b.game.runner.points = points;
        breach(&mut b, "rd");
        assert_eq!(
            b.game.reason.as_deref(),
            Some(if points > 0 {
                "points"
            } else if take {
                "bonusSecured"
            } else {
                "jobComplete"
            })
        );
        assert_eq!(raid(&b)["bonus"], take);
        if points == 0 {
            assert_eq!(raid(&b)["scouted"], json!(["hq", "rd"]));
            assert_eq!(
                raid(&b)["scouts"]["rd"],
                json!(
                    deal(&at(4, "swift", 2, Job::Evidence, None), "systems")
                        .setup
                        .heist_intel
                        .unwrap()
                        .guards
                        .rd
                )
            );
        }
        assert!(b.game.actions().is_empty());
    }
}

#[test]
fn a_third_turn_last_click_steal_completes_evidence_but_taking_more_time_is_legal() {
    let mut b = evidence(false);
    for _ in 1..3 {
        end_turn(&mut b);
        end_turn(&mut b);
    }
    assert_eq!(b.game.turn, 3);
    runner_trash(&mut b);
    while b.game.runner.clicks > 1 {
        b.kind("credit");
        finish(&mut b);
    }
    let mut wait = b.reopen();
    end_turn(&mut wait);
    assert!(wait.game.winner.is_none());
    assert_eq!(raid(&wait)["bonus"], false);
    top(&mut b, "offworld_office");
    breach(&mut b, "rd");
    assert_eq!(b.game.reason.as_deref(), Some("jobComplete"));
    assert_eq!(raid(&b)["bonus"], false);
}

#[test]
fn a_central_points_win_and_a_prize_points_win_differ_even_when_both_interrupt_access() {
    for prize in [false, true] {
        let mut b = controlled(first(1, STARTER, 1));
        breach(&mut b, "hq");
        breach(&mut b, "archives");
        if prize {
            b.game.runner.points = 6;
            breach(&mut b, "remote1");
        } else {
            b.game.runner.points = 5;
            top(&mut b, "offworld_office");
            breach(&mut b, "rd");
        }
        assert_eq!(b.game.reason.as_deref(), Some("points"));
        assert_eq!(raid(&b)["bonus"], prize);
        assert_eq!(raid(&b)["scouted"], json!(["hq"]));
    }
}

#[test]
fn even_a_stolen_prize_is_lost_if_the_runner_flatlines_before_extraction() {
    for lethal in [false, true] {
        let mut b = controlled(first(1, STARTER, 1));
        breach(&mut b, "archives");
        breach(&mut b, "remote1");
        assert!(b.game.heist.as_ref().unwrap().attempt().bonus);
        let trap = install(&mut b, "urtica_cipher", "new");
        if lethal {
            edit(&mut b, trap).advancement = 4;
        }
        finish(&mut b);
        let trap_server = super::super::super::roots::site(&b, trap);
        breach(&mut b, &trap_server);
        if !lethal {
            breach(&mut b, "hq");
        }
        assert_eq!(
            b.game.reason.as_deref(),
            Some(if lethal { "flatline" } else { "bonusSecured" })
        );
        assert_eq!(raid(&b)["bonus"], !lethal);
    }
}
