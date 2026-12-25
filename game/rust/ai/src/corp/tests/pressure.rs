use super::office::*;

#[test]
fn the_last_listed_copy_of_hq_multiaccess_closes_a_staging_window() {
    let mut t = Office::listed(&[("sure_gamble", 11)]);
    t.game.corp.credits = 12;
    t.game.runner.credits = 3;
    let ice = t.put("bran_1_0", "new");
    let room = t.site(ice);
    let agenda = t.add("send_a_message");
    t.add("offworld_office");
    for _ in 0..3 {
        t.add("hedge_fund");
        t.add("sure_gamble");
    }
    let commits = |t: &Office| {
        let play = t.pick();
        play.card == t.handle(agenda) && play.server.as_deref() == Some(room.as_str())
    };
    assert!(!commits(&t));
    t.opponent = pool(&[("sure_gamble", 8), ("tailgate", 3)]);
    assert!(commits(&t));
    t.game.runner.deck.drain(..3);
    for _ in 0..3 {
        let mut copy = t.copy("tailgate");
        copy.faceup = true;
        t.game.runner.discard.push(copy);
    }
    assert!(!commits(&t));
}

#[test]
fn protect_the_live_prize_by_turning_on_a_conditional_stop() {
    let mut t = Office::standard();
    t.game.corp.credits = 8;
    t.game.corp.clicks = 1;
    t.game.runner.credits = 6;
    t.game.runner.points = t.game.goal - 2;
    t.add("project_beale");
    let source = t.add("reboot_lag_time");
    // No tax and no installed defense to strengthen.
    assert_ne!(t.pick().card, t.handle(source));
    t.live("reboot_news_hound", "hq");
    let stops = |t: &Office| {
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        x.guard(x.server("hq"), x.credits).stop
    };
    assert!(!stops(&t));
    assert_eq!(t.pick().card, t.handle(source));
    t.act();
    assert!(stops(&t));
}

#[test]
fn decline_to_pay_for_a_second_copy_of_an_active_current_after_scoring() {
    let mut t = Office::standard();
    t.identity("new_angeles_sol_your_news");
    let first = t.add("enhanced_login_protocol");
    t.choose(|a| a.kind == "play" && a.id == trace7_rules::id("enhanced_login_protocol").ok());
    t.settle();
    let duplicate = t.add("enhanced_login_protocol");
    let target = t.put("hostile_takeover", "new");
    t.game.piece_mut(target).unwrap().advancement = 2;
    t.apply(trace7_rules::Action::Score(target));
    t.settle();
    assert!(t.in_hq(duplicate));
    assert_eq!(t.game.current(trace7_rules::Side::Corp).unwrap().uid, first);
}

#[test]
fn a_global_steal_tax_can_burden_an_approachable_room() {
    let mut t = Office::standard();
    t.game.corp.credits = 8;
    t.game.corp.clicks = 1;
    t.game.runner.credits = 0;
    t.game.runner.points = t.game.goal - 2;
    t.add("project_beale");
    let source = t.add("reboot_predictive_algorithm");
    assert_eq!(t.pick().card, t.handle(source));
    t.act();
    let v = t.observe();
    let x = crate::Seat::new(&v, &t.memory, t.context());
    assert_eq!(x.steal_taxes(x.server("hq")).pool, 3);
}

#[test]
fn reserve_the_last_earning_clicks_for_defense_and_next_turns_advancement() {
    let mut t = Office::standard();
    t.game.corp.credits = 9;
    t.game.corp.clicks = 2;
    t.game.runner.credits = 6;
    let wall = t.put("tollbooth", "new");
    t.put("reboot_astroscript_pilot_program", &t.site(wall));
    t.add("project_beale");
    t.live("reboot_news_hound", "hq");
    let current = t.add("reboot_predictive_algorithm");
    // Nine plus both remaining clicks pays eight for the wall and
    // three for advancement. The current helps a different lane.
    assert_eq!(t.pick().kind, "credit");
    t.game.runner.points = t.game.goal - 2;
    // That same undefended HQ can now lose the game immediately.
    assert_eq!(t.pick().card, t.handle(current));
}

#[test]
fn take_shared_income_unless_it_unlocks_a_winning_theft() {
    for (operation, grant) in [
        ("medical_research_fundraiser", 3),
        ("reboot_medical_research_fundraiser", 2),
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = 3;
        t.game.corp.clicks = 1;
        t.game.runner.credits = 0;
        t.game.runner.points = t.game.goal - 2;
        t.add("napd_contract");
        let op = t.add(operation);
        // The Runner can earn only three credits and still run HQ.
        assert_ne!(t.pick().card, t.handle(op));
        t.game.runner.points = 0;
        assert_eq!(t.pick().card, t.handle(op));
        t.act();
        assert_eq!(t.game.corp.credits, 8);
        assert_eq!(t.game.runner.credits, grant);
    }
}
