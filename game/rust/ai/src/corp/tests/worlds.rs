//! tests/ai/worldsCorp.test.ts. The opening seed and publicly
//! registered decks are fixed. All decisions use the acting seat.
use super::office::Office;
use trace7_rules::{Action, Phase, Side::Runner, Uid};

fn deal() -> Office {
    Office::deal("rules", "starter-corp", "starter-runner")
}

fn start(t: &mut Office) {
    t.apply(Action::Keep);
    t.apply(Action::Keep);
    t.until_action();
}

#[test]
fn reclaim_and_score_the_one_point_agenda_while_retaining_the_second_tag() {
    let mut t = deal();
    let first = t.copy("oracle_thinktank");
    let second = t.copy("offworld_office");
    let target = first.uid;
    t.game.runner.scored.extend([first, second]);
    t.game.runner.points = 3;
    t.add("ip_enforcement");
    t.game.runner.tags = 2;
    start(&mut t);
    t.ai_both_until(25, |g| g.scored(target));
    assert_eq!(t.game.runner.tags, 1);
    assert_eq!(t.game.runner.points, 2);
    assert_eq!(t.game.corp.points, 1);
    assert_eq!(t.game.turn, 1);
}

#[test]
fn enforcement_checks_tagged_status_after_spending_the_only_removable_tag() {
    for source in ["mca", "paparazzi", "neither"] {
        let mut t = Office::standard();
        t.game.corp.credits = 3;
        if source == "mca" {
            t.informant();
        } else if source == "paparazzi" {
            t.rig("paparazzi");
        }
        let mut first = t.copy("oracle_thinktank");
        let target = first.uid;
        first.faceup = true;
        t.game.runner.scored.push(first);
        t.game.runner.points = 1;
        t.add("ip_enforcement");
        let view = t.observe();
        assert!(super::seat(&view, &t.memory).recover_agenda().is_none());
        t.game.runner.tags = 1;
        let view = t.observe();
        let plan = super::seat(&view, &t.memory).recover_agenda();
        assert_eq!(plan.is_some(), source != "neither", "{source}");
        if plan.is_some() {
            t.ai_both_until(24, |t| t.scored(target));
            assert_eq!(t.game.runner.tags, 0);
            assert_eq!(t.game.runner.points, 0);
            assert_eq!(t.game.turn, 1);
        }
    }
}

fn flood(t: &mut Office, remotes: u8) -> Uid {
    for i in 1..=remotes {
        let gate = t.put("drafter", "new");
        if i < remotes {
            t.put("tiered_subscription", &t.site(gate));
        }
    }
    let target = t.add("send_a_message");
    if remotes == 4 {
        t.add("nanomanagement");
    }
    t.add("flood_the_market");
    t.game.corp.credits = 8;
    start(t);
    target
}

#[test]
fn the_extra_click_supplies_the_final_advance_after_a_four_server_flood() {
    let mut t = deal();
    let target = flood(&mut t, 4);
    t.ai_both_until(25, |g| g.scored(target));
    assert_eq!(t.game.turn, 1);
    assert_eq!(t.game.corp.credits, 0);
    assert_eq!(t.game.corp.points, 3);
}

#[test]
fn the_apprentice_can_finish_a_five_server_flood_without_the_extra_click() {
    let mut t = deal();
    let target = flood(&mut t, 5);
    t.level = 0;
    t.ai_both_until(25, |g| g.scored(target));
    assert_eq!(t.game.turn, 1);
    assert_eq!(t.game.corp.points, 3);
}

fn runner_turn(t: &mut Office) {
    start(t);
    for _ in 0..3 {
        t.apply(Action::Credit);
        t.until_action();
    }
    t.apply(Action::EndTurn);
    t.ai_both_until(25, |g| {
        g.game.side == Runner && g.game.phase == Phase::Action
    });
}

fn attack(t: &mut Office, site: &str) {
    t.until_action();
    t.apply(Action::Run(site.to_owned()));
    t.ai_both_until(25, |g| g.game.run.is_none());
}

#[test]
fn reserve_the_last_tag_for_the_rd_breach_instead_of_empty_archives() {
    let mut t = deal();
    t.live("b_1001", "new");
    runner_turn(&mut t);
    t.game.runner.tags = 1;
    attack(&mut t, "archives");
    assert_eq!(t.game.runner.tags, 1);
    attack(&mut t, "rd");
    assert_eq!(t.game.runner.tags, 0);
    assert_eq!(t.game.this_turn.successful.servers(), ["archives"]);
}

#[test]
fn collect_the_break_fee_before_sacrificing_ice_to_save_a_remote_agenda() {
    let mut t = deal();
    let target = t.put("project_ingatan", "new");
    let site = t.site(target);
    let gate = t.live("event_horizon", &site);
    t.rig("carmen");
    runner_turn(&mut t);
    let before = t.game.runner.credits;
    attack(&mut t, &site);
    assert!(t.game.runner.credits < before);
    assert_eq!(t.site(target), site);
    assert!(t.game.corp.discard.iter().any(|p| p.uid == gate));
}

#[test]
fn spend_a_removable_tag_to_deny_a_point_without_an_enforcement_operation() {
    let mut t = Office::standard();
    let mut source = t.copy("oracle_thinktank");
    source.faceup = true;
    t.game.runner.scored.push(source);
    t.game.runner.points = 1;
    t.game.runner.tags = 1;
    t.game.corp.credits = 0;
    t.game.corp.clicks = 1;
    let before = t.game.corp.deck.len();
    assert_eq!(t.act().kind, "ability");
    assert_eq!(t.game.runner.tags, 0);
    assert_eq!(t.game.runner.points, 0);
    assert_eq!(t.game.corp.deck.len(), before + 1);
}

#[test]
fn removing_an_opponents_point_competes_with_a_lethal_tag_payment() {
    for grip in [3, 4] {
        let mut t = Office::standard();
        t.game.corp.credits = 6;
        t.game.runner.tags = 2;
        for _ in 0..grip {
            t.add("sure_gamble");
        }
        let mut stolen = t.copy("oracle_thinktank");
        let target = stolen.uid;
        stolen.faceup = true;
        t.game.runner.scored.push(stolen);
        t.game.runner.points = 1;
        let take = t.add("ip_enforcement");
        let strike = t.add("scorched_earth");
        let v = t.observe();
        let corp = crate::Seat::new(&v, &t.memory, t.context());
        assert!(corp.recover_agenda().is_some());
        assert_eq!(
            t.pick().card,
            t.handle(if grip == 3 { strike } else { take })
        );
        if grip == 3 {
            t.ai_both_until(25, |t| t.game.winner.is_some());
            assert_eq!(t.game.winner, Some(trace7_rules::Side::Corp));
        } else {
            t.ai_both_until(25, |t| t.scored(target));
            assert_eq!(t.game.runner.points, 0);
        }
    }
}

#[test]
fn choose_the_score_that_can_still_defend_the_winning_prize_in_hq() {
    for (credits, match_point, income_first) in
        [(5, false, true), (8, false, false), (5, true, false)]
    {
        let mut t = Office::standard();
        let income = t.add("hostile_takeover");
        let points = t.add("project_beale");
        t.put("lotus_field", "hq");
        t.game.runner.points = t.game.goal - 1;
        if match_point {
            t.game.corp.points = t.game.goal - 2;
        }
        t.game.corp.credits = credits;
        t.own = super::office::pool(&[
            ("hedge_fund", 8),
            ("lotus_field", 1),
            ("hostile_takeover", 1),
            ("project_beale", 1),
        ]);
        t.turn(4);
        // One score pays for the ice; the other takes two points
        // and leaves an undefended game point when the bank is small.
        assert!(t.scored(if income_first { income } else { points }));
        assert_eq!(t.game.winner.is_some(), match_point);
        if !match_point {
            assert!(t.game.corp.credits >= 5);
        }
    }
}
