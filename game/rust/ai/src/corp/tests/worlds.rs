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
    assert_eq!(t.game.successful.servers(), ["archives"]);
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
