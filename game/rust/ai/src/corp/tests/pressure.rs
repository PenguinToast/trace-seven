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

#[test]
fn price_a_return_after_trashing_an_upgrade_before_staging_an_open_room() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 9;
    let room = t.put("reboot_red_herrings", "new");
    let site = t.site(room);
    let target = t.add("project_beale");
    t.game.runner.credits = 4;
    // The Runner can pay to trash the tax and return, or gain a
    // credit and take the agenda directly.
    assert_ne!(t.pick().card, t.handle(target));
    t.game.runner.credits = 0;
    // Neither direct payment nor a second run is now funded.
    assert_eq!(t.pick().card, t.handle(target));
    t.act();
    assert_eq!(t.site(target), site);
}

#[test]
fn a_funded_region_makes_an_access_restriction_more_costly_to_remove() {
    let mut t = Office::standard();
    let ash = t.put("ash_2x3zb9cy", "new");
    let name = t.site(ash);
    t.put("reboot_oaktown_grid", &name);
    let v = t.observe();
    let seat = crate::Seat::new(&v, &t.memory, t.context());
    let room = seat.server(&name);
    let quote = |funds| seat.scoring_guard(room, Default::default(), funds);
    assert_eq!(quote(1).toll, 0);
    assert_eq!(quote(2).toll, 3);
    assert_eq!(quote(3).toll, 4);
}

#[test]
fn place_the_tax_where_it_opens_a_funded_score() {
    let mut t = Office::standard();
    t.game.corp.credits = 9;
    t.game.corp.clicks = 2;
    t.game.runner.credits = 0;
    let target = t.add("project_beale");
    let upgrade = t.add("reboot_red_herrings");
    let first = t.pick();
    assert_eq!(first.card, t.handle(upgrade));
    assert_eq!(first.server.as_deref(), Some("new"));
    t.act();
    let room = t.site(upgrade);
    assert_eq!(t.pick().card, t.handle(target));
    assert_eq!(t.pick().server.as_deref(), Some(room.as_str()));
}

#[test]
fn turn_on_the_held_guard_before_building_the_scoring_room() {
    let mut t = Office::standard();
    t.game.corp.credits = 9;
    t.add("project_beale");
    let source = t.add("reboot_lag_time");
    assert_ne!(t.pick().card, t.handle(source));
    let ice = t.add("reboot_news_hound");
    assert_eq!(t.pick().card, t.handle(source));
    t.act();
    assert_eq!(t.pick().card, t.handle(ice));
    t.act();
    assert_eq!(t.pick().server.as_deref(), Some(t.site(ice).as_str()));
}

#[test]
fn two_individually_payable_defenses_open_a_single_scoring_window() {
    let mut t = Office::standard();
    t.game.corp.credits = 9;
    t.game.runner.credits = 2;
    let prize = t.add("project_beale");
    let source = t.add("reboot_red_herrings");
    let ice = t.add("pop_up_window");
    assert_eq!(t.pick().card, t.handle(source));
    assert_eq!(t.pick().server.as_deref(), Some("new"));
    t.act();
    let name = t.site(source);
    assert_eq!(t.pick().card, t.handle(ice));
    assert_eq!(t.pick().server.as_deref(), Some(name.as_str()));
    t.act();
    assert_eq!(t.pick().card, t.handle(prize));
    assert_eq!(t.pick().server.as_deref(), Some(name.as_str()));
}

#[test]
fn protect_the_local_tax_at_final_approach_only_when_it_raises_the_cheaper_route() {
    for defended in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 12;
        t.game.runner.credits = 4;
        let source = t.put("reboot_oaktown_grid", "new");
        let room = t.site(source);
        t.put("project_beale", &room);
        if defended {
            t.put("reboot_red_herrings", &room);
        }
        super::rez_assets::window(&mut t, &room, "approach-server");
        assert_eq!(t.piece(source).rezzed, defended);
    }
}

#[test]
fn a_payment_lock_protects_a_priced_theft_only_until_a_decoder_arrives() {
    for tax in ["reboot_red_herrings", "ash_2x3zb9cy"] {
        let mut t = Office::standard();
        t.game.corp.credits = 14;
        t.game.runner.credits = 12;
        let ice = t.put("reboot_rsvp", "new");
        let name = t.site(ice);
        let stops = |t: &Office| {
            let v = t.observe();
            let seat = crate::Seat::new(&v, &t.memory, t.context());
            let site = seat.server(&name);
            seat.scoring_guard(site, seat.coverage_after(site, 14, None), 14)
                .stop
        };
        assert!(!stops(&t));
        let source = t.put(tax, &name);
        assert!(stops(&t));
        if tax == "ash_2x3zb9cy" {
            t.rig("gordian_blade");
            assert!(!stops(&t));
        } else {
            t.put("project_beale", &name);
            super::rez_assets::window(&mut t, &name, "approach-server");
            assert!(t.piece(ice).rezzed);
            assert!(t.piece(source).rezzed);
        }
    }
}

#[test]
fn build_both_layers_when_the_agenda_needs_another_turn_to_stage() {
    let mut t = Office::standard();
    t.game.corp.credits = 15;
    t.game.runner.credits = 8;
    let target = t.add("reboot_character_assassination");
    let upgrade = t.add("ash_2x3zb9cy");
    let layer = t.add("reboot_rsvp");
    let check = |t: &Office, uid| {
        let choice = t.pick();
        assert_eq!(
            choice.card,
            t.handle(uid),
            "{} {:?}",
            choice.kind,
            choice.server
        );
    };
    check(&t, upgrade);
    t.act();
    check(&t, layer);
    let room = t.site(upgrade);
    assert_eq!(t.pick().server.as_deref(), Some(room.as_str()));
    t.act();
    t.next_turn();
    check(&t, target);
    assert_eq!(t.pick().server.as_deref(), Some(room.as_str()));
}

#[test]
fn a_held_global_price_opens_a_payment_lock_room() {
    let mut t = Office::standard();
    t.game.corp.credits = 12;
    t.game.runner.credits = 12;
    t.live("ice_wall", "hq");
    t.live("ice_wall", "rd");
    let prize = t.add("project_beale");
    let source = t.add("reboot_predictive_algorithm");
    let layer = t.add("reboot_rsvp");
    assert_eq!(t.pick().card, t.handle(source));
    t.act();
    assert_eq!(t.pick().card, t.handle(layer));
    t.act();
    assert_eq!(t.pick().card, t.handle(prize));
    assert_eq!(t.pick().server.as_deref(), Some(t.site(layer).as_str()));
}

#[test]
fn combine_two_payable_layers_when_the_runner_cannot_pay_for_both() {
    let mut t = Office::standard();
    t.game.corp.clicks = 2;
    t.game.corp.credits = 7;
    t.rig("corroder");
    let inner = t.live("wall_of_static", "new");
    let room = t.site(inner);
    let layer = t.add("wall_of_static");
    let prize = t.add("project_beale");
    let funds_a_score = |t: &Office| {
        let v = t.observe();
        let x = crate::Seat::new(&v, &t.memory, t.context());
        let p = x
            .hand
            .iter()
            .find(|p| Some(&p.uid) == t.handle(layer).as_ref())
            .unwrap();
        x.secure_install(p, x.server(&room), x.credits, 1).is_some()
    };
    t.game.runner.credits = 1;
    assert!(!funds_a_score(&t)); // Three wages and a run pay four.
    t.game.runner.credits = 0;
    assert!(funds_a_score(&t)); // Each barrier costs two.
    assert_eq!(t.pick().card, t.handle(layer));
    assert_eq!(t.pick().server.as_deref(), Some(room.as_str()));
    t.act();
    assert_eq!(t.pick().card, t.handle(prize));
    assert_eq!(t.pick().server.as_deref(), Some(room.as_str()));
}

#[test]
fn a_runner_who_accepts_tags_can_reach_a_scoring_room() {
    let mut t = Office::standard();
    t.game.corp.credits = 11;
    t.game.runner.credits = 0;
    t.rig("curupira");
    let ice = t.put("unsmiling_tsarevna", "new");
    let room = t.site(ice);
    let layer = t.add("ping");
    t.add("kingmaking");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    // One wage breaks the only stop. The Runner can suffer both
    // tags and two net damage instead of paying more credits.
    let v = t.observe();
    let x = crate::Seat::new(&v, &t.memory, t.context());
    let p = x
        .hand
        .iter()
        .find(|p| Some(&p.uid) == t.handle(layer).as_ref())
        .unwrap();
    assert!(x.secure_install(p, x.server(&room), x.credits, 1).is_none());
}
