//! Current rules apply to all live routes. A prize must be taken before
//! the last objective. Only Relay puts a timer on the Runner's turns.
use super::super::super::identity::copy;
use super::super::super::roots::install;
use super::super::systems::{controlled, end_turn};
use super::*;
use trace7_heist::setup::Central;

fn score_one(b: &mut Board) {
    let p = copy(b, "hostile_takeover");
    b.game.add_to_score_area(p, Corp, false).unwrap();
    assert_eq!(b.game.corp.points, 4);
}
fn warehouse() -> Board {
    controlled(first(1, STARTER, 1))
}
fn round(b: &mut Board) {
    assert_eq!(b.game.active, Runner);
    end_turn(b);
    end_turn(b);
}
fn last_click(b: &mut Board) {
    while b.game.runner.clicks > 1 {
        b.kind("credit");
        finish(b);
    }
    assert_eq!(b.game.runner.clicks, 1);
}
fn reason(b: &Board, side: Side, expected: &str) {
    assert_eq!(b.game.winner, Some(side));
    assert_eq!(b.game.reason.as_deref(), Some(expected));
}

#[test]
fn warehouse_closes_after_archives_then_hq_and_does_not_grant_an_unstolen_prize() {
    let mut b = warehouse();
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["progress"], 0);
    breach(&mut b, "archives");
    assert_eq!(raid(&b)["targets"], json!(["hq"]));
    breach(&mut b, "hq");
    assert!(b.game.run.is_none());
    assert_eq!(raid(&b)["progress"], 2);
    reason(&b, Runner, "jobComplete");
    assert_eq!(raid(&b)["bonus"], false);
}

#[test]
fn repeated_and_out_of_order_scouts_reveal_each_guard_only_once() {
    for security in [1, 2, 3] {
        let mut b = controlled(first(1, STARTER, security));
        assert_eq!(raid(&b)["scouted"], json!([]));
        for lane in ["rd", "hq", "hq"] {
            breach(&mut b, lane);
        }
        assert_eq!(raid(&b)["scouted"], json!(["rd", "hq"]));
        assert_eq!(raid(&b)["progress"], 0);
        assert_eq!(raid(&b.reopen()), raid(&b));
    }
}

#[test]
fn an_alarm_clock_success_can_close_the_raid_before_the_first_click() {
    let mut b = warehouse();
    breach(&mut b, "archives");
    install(&mut b, "alarm_clock", "");
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(b.game.runner.clicks, 4);
    reason(&b, Runner, "jobComplete");
}

#[test]
fn a_repeat_rd_breach_only_counts_on_a_new_lab_turn_and_seen_ice_is_private() {
    let mut b = controlled(at(1, STARTER, 1, Job::Lab, None));
    for _ in 0..2 {
        breach(&mut b, "rd");
    }
    assert_eq!(raid(&b)["progress"], 1);
    assert_eq!(raid(&b)["targets"], json!([]));
    assert_eq!(raid(&b)["intel"], json!(["palisade"]));
    assert_eq!(frame(&b, Corp)["heist"]["intel"], json!([]));
    round(&mut b);
    breach(&mut b, "rd");
    reason(&b, Runner, "jobComplete");
}

#[test]
fn relay_resets_only_its_partial_pair_and_expires_after_the_third_runner_turn() {
    let mut b = controlled(at(2, "swift", 2, Job::Relay, None));
    assert_eq!(raid(&b)["targets"], json!(["hq", "rd"]));
    for _ in 0..2 {
        breach(&mut b, "hq");
    }
    assert_eq!(raid(&b)["targets"], json!(["rd"]));
    assert_eq!(raid(&b)["progress"], 1);
    round(&mut b);
    assert_eq!(raid(&b)["progress"], 0);
    assert_eq!(raid(&b)["scouted"], json!(["hq"]));
    breach(&mut b, "rd");
    assert_eq!(raid(&b)["targets"], json!(["hq"]));
    let mut safe = b.reopen();
    breach(&mut safe, "hq");
    reason(&safe, Runner, "jobComplete");
    end_turn(&mut b);
    assert!(b.game.winner.is_none());
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(b.game.turn, 3);
    reason(&b, Corp, "lockdown");
}

#[test]
fn a_prior_plan_never_reaches_corp_and_requires_an_actual_report() {
    let mut h = hq(first(2, STARTER, 2));
    let status = |h: Attempt| {
        let b = controlled(h);
        assert!(frame(&b, Corp)["heist"]["plan"].is_null());
        raid(&b)["plan"].clone()
    };
    assert_eq!(status(h.clone()), Value::Null);
    h.dossier.plan = Some(trace7_heist::opponent::Plan::Damage);
    assert_eq!(status(h), json!("damage"));
}

#[test]
fn a_report_persists_across_restart_but_rebuilding_the_opening_only_shows_previously_earned_intel()
{
    let h = first(1, STARTER, 1);
    let info = deal(&h, "systems").setup.heist_intel.unwrap();
    let mut b = controlled(h.clone());
    assert!(raid(&b)["scouts"].is_null());
    breach(&mut b, "rd");
    let mut b = b.reopen();
    let initial = raid(&b);
    assert_eq!(initial["ice"], json!(info.profile.ice));
    assert_eq!(initial["plan"], Value::Null);
    assert_eq!(initial["scouts"], json!({"rd":info.guards.rd}));
    breach(&mut b, "archives");
    breach(&mut b, "hq");
    reason(&b, Runner, "jobComplete");
    let finished = raid(&b);
    assert_eq!(finished["plan"], json!(info.profile.plan));
    for field in ["plan", "scouts"] {
        assert!(frame(&b, Corp)["heist"][field].is_null());
    }
    let mut prior = h;
    assert!(raid(&controlled(prior.clone()))["plan"].is_null());
    prior.scouts.insert(Central::Hq, info.guards.hq);
    prior.scouts.insert(Central::Rd, info.guards.rd);
    prior.dossier.plan = Some(info.profile.plan);
    prior.dossier.ice = Some(info.profile.ice);
    let b = controlled(next(prior, Off, None));
    assert_eq!(raid(&b)["scouts"], finished["scouts"]);
}

#[test]
fn headquarters_is_untimed_and_final_click_steals_count_both_on_and_after_turn_nine() {
    let mut b = controlled(hq(first(1, STARTER, 1)));
    assert_eq!(frame(&b, Runner)["corp"]["goal"], 7);
    end_turn(&mut b);
    for _ in 1..9 {
        round(&mut b);
    }
    for turn in [9, 10] {
        assert_eq!(b.game.turn, turn);
        last_click(&mut b);
        let mut winning = b.reopen();
        winning.game.runner.points = 5;
        top(&mut winning, "offworld_office");
        breach(&mut winning, "rd");
        reason(&winning, Runner, "points");
        round(&mut b);
        assert!(b.game.winner.is_none());
    }
}

#[test]
fn taking_a_prize_does_not_create_a_deadline_and_a_last_click_job_is_safe() {
    for take in [false, true] {
        let mut b = warehouse();
        breach(&mut b, "archives");
        if take {
            breach(&mut b, "remote1");
        }
        for _ in 1..4 {
            round(&mut b);
        }
        assert!(b.game.winner.is_none());
        assert_eq!(raid(&b)["targets"], json!(["hq"]));
        last_click(&mut b);
        breach(&mut b, "hq");
        reason(
            &b,
            Runner,
            if take { "bonusSecured" } else { "jobComplete" },
        );
    }
}

#[test]
fn the_runner_may_wait_to_secure_a_lab_prize_but_the_corp_can_win_the_race() {
    let mut b = controlled(at(4, "swift", 2, Job::Lab, None));
    for _ in 1..4 {
        round(&mut b);
    }
    breach(&mut b, "rd");
    round(&mut b);
    assert_eq!(b.game.turn, 5);
    for side in [Runner, Corp] {
        assert!(frame(&b, side)["heist"].get("pushDeadline").is_none());
    }
    last_click(&mut b);
    let mut exit = b.reopen();
    breach(&mut exit, "rd");
    assert_eq!(exit.game.runner.clicks, 0);
    reason(&exit, Runner, "jobComplete");
    let mut wait = b.reopen();
    round(&mut wait);
    assert_eq!(wait.game.turn, 6);
    last_click(&mut wait);
    round(&mut wait);
    assert!(wait.game.winner.is_none());
    let mut score = b.reopen();
    end_turn(&mut score);
    score.game.corp.points = 3;
    score_one(&mut score);
    reason(&score, Corp, "points");
    breach(&mut b, "remote1");
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(b.game.turn, 6);
    last_click(&mut b);
    breach(&mut b, "rd");
    reason(&b, Runner, "bonusSecured");
    assert_eq!(raid(&b)["bonus"], true);
}

#[test]
fn a_reopened_ordinary_job_still_races_to_four_while_relay_needs_seven() {
    for job in PREP {
        let original = controlled(at(2, "swift", 2, job, None));
        let restored = original.reopen();
        for mut b in [original, restored] {
            let goal = if job == Job::Relay { 7 } else { 4 };
            for seat in [Corp, Runner] {
                let v = frame(&b, seat);
                assert_eq!(v["corp"]["goal"], goal);
                assert_eq!(v["runner"]["goal"], 7);
            }
            b.game.corp.points = 3;
            b.kind("credit");
            assert!(b.game.winner.is_none());
            score_one(&mut b);
            if goal == 4 {
                reason(&b, Corp, "points");
            } else {
                assert!(b.game.winner.is_none());
            }
        }
    }
}

#[test]
fn an_opening_warehouse_cash_or_cache_depends_on_taking_the_printed_prize() {
    let h = first(1, STARTER, 1);
    let mut b = controlled(h.clone());
    breach(&mut b, "archives");
    for take in [true, false] {
        let mut b = b.reopen();
        assert!(b.game.winner.is_none());
        if take {
            breach(&mut b, "remote1");
        }
        breach(&mut b, "hq");
        assert_eq!(b.game.winner, Some(Runner));
        assert_eq!(raid(&b)["bonus"], take);
        let mut end = b.game.heist.as_ref().unwrap().attempt().clone();
        let reward = end.route.current().unwrap().loot;
        let dest = end.route.next()[0].job;
        end = end.advance(true, Some(dest), Some(reward)).unwrap();
        assert_eq!(
            end.route.sites[0].result,
            Some(if take { Stolen } else { Off })
        );
        assert_eq!(end.caches, u8::from(take));
    }
}
