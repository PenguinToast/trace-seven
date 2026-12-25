//! Spending across a central attack and a funded scoring attempt.
use super::*;

#[test]
fn an_optional_central_rez_can_delay_the_held_score() {
    for (credits, can_refill, alternate, rez) in [
        (4, false, false, false),
        (7, false, false, true),
        (5, false, false, false),
        (5, true, false, true),
        (4, false, true, false),
        (5, false, true, true),
    ] {
        let mut t = Office::standard();
        let gate = t.put("wall_of_static", "rd");
        t.put("ice_wall", "new");
        t.add("offworld_office");
        t.game.corp.deck[7].id = trace7_rules::id("hostile_takeover").unwrap();
        t.own = pool(&[
            ("hedge_fund", 7),
            ("hostile_takeover", 1),
            ("offworld_office", 1),
            ("ice_wall", 1),
            ("wall_of_static", 1),
        ]);
        if alternate {
            t.add("project_atlas");
            t.own.insert(trace7_rules::id("project_atlas").unwrap(), 1);
        }
        if can_refill {
            t.add("beanstalk_royalties");
            t.own
                .insert(trace7_rules::id("beanstalk_royalties").unwrap(), 1);
        }
        t.game.corp.credits = credits;
        t.game.runner.clicks = 1;
        t.game.active = Runner;
        t.game.side = Runner;
        t.apply(Action::Run("rd".into()));
        t.ai_both_until(12, |o| {
            o.game.side == trace7_rules::Side::Corp
                && o.observe()
                    .offers
                    .iter()
                    .any(|a| a.kind == "rez" && a.card == o.handle(gate))
        });
        // The next turn has room for one credit, an install and an
        // advance. Keep four for the remote rez and three advances.
        // A shorter agenda replaces the early advance with a wage.
        assert_eq!(t.step().kind == "rez", rez, "{credits} / {alternate}");
    }
}

#[test]
fn reserve_the_unanswered_wall_for_the_larger_prize() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("corroder", 1)]);
    t.add("enigma");
    t.add("palisade");
    t.add("offworld_office");
    t.rig("corroder");
    t.game.corp.deck[7].id = trace7_rules::id("hostile_takeover").unwrap();
    t.own = pool(&[
        ("hedge_fund", 7),
        ("hostile_takeover", 1),
        ("offworld_office", 1),
        ("enigma", 1),
        ("palisade", 1),
    ]);
    t.game.corp.credits = 8;
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    let gate = trace7_rules::id("enigma").ok();
    let first = v
        .offers
        .iter()
        .position(|a| a.server.as_deref() == Some("rd") && a.id == gate)
        .unwrap();
    let (i, delta) = s.compare_joint(&s.development_scores(), first).unwrap();
    assert!(delta > 0.);
    assert_eq!(
        (v.offers[i].id, v.offers[i].server.as_deref()),
        (gate, Some("new"))
    );
}

#[test]
fn move_a_lone_prize_from_hq_for_a_two_turn_score_only_behind_persistent_cover() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("corroder", 1)]);
    let prize = t.add("offworld_office");
    let gate = t.live("enigma", "new");
    let room = t.site(gate);
    t.live("palisade", &room);
    t.rig("corroder");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("offworld_office", 1),
        ("enigma", 1),
        ("palisade", 1),
    ]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 4;
    let transfer = |t: &Office| {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let i = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        s.compare_joint(&s.development_scores(), i)
            .is_some_and(|(j, _)| v.offers[j].card == t.handle(prize))
    };
    assert!(transfer(&t));
    t.rig("gordian_blade");
    t.opponent
        .insert(trace7_rules::id("gordian_blade").unwrap(), 1);
    assert!(!transfer(&t));
    t.opponent
        .remove(&trace7_rules::id("gordian_blade").unwrap());
    t.game
        .rig
        .retain(|p| p.id != trace7_rules::id("gordian_blade").unwrap());
    // The inactive outside layer is expensive but optional.
    t.put("tollbooth", &room);
    t.own.insert(trace7_rules::id("tollbooth").unwrap(), 1);
    assert!(transfer(&t));
    // The campaign pays before the next score, but installing
    // it in a fresh room would leave this prize alone in HQ.
    let campaign = t.add("nico_campaign");
    t.own.insert(trace7_rules::id("nico_campaign").unwrap(), 1);
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    let i = v
        .offers
        .iter()
        .position(|a| a.card == t.handle(campaign) && a.server.as_deref() == Some("new"))
        .unwrap();
    let (chosen, _) = s.compare_joint(&s.development_scores(), i).unwrap();
    assert_eq!(v.offers[chosen].card, t.handle(prize));
    let id = t.handle(prize);
    let offered = t.act();
    assert_eq!(offered.card, id, "{offered:?}");
    t.ai_both_until(130, |o| o.scored(prize));
}

#[test]
fn two_working_rooms_differ_when_only_one_can_pay_for_reuse() {
    let mut t = Office::standard();
    t.live("palisade", "hq");
    t.add("project_atlas");
    t.add("project_atlas");
    t.add("enigma");
    t.add("ice_wall");
    t.game.corp.clicks = 2;
    t.own = pool(&[
        ("hedge_fund", 8),
        ("project_atlas", 2),
        ("ice_wall", 1),
        ("palisade", 1),
        ("enigma", 1),
    ]);
    // Both barriers to entry stop this rig. With six credits the
    // expensive rez leaves nothing after scoring. Two spare actions
    // next install turn fall one credit short of the second score.
    for (bank, want) in [(6, "ice_wall"), (7, "enigma")] {
        t.game.corp.credits = bank;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let first = v
            .offers
            .iter()
            .position(|a| {
                a.id == trace7_rules::id("enigma").ok() && a.server.as_deref() == Some("new")
            })
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), first).unwrap();
        assert_eq!(v.offers[i].id, trace7_rules::id(want).ok());
    }
}

#[test]
fn transact_before_layering_when_the_fee_blocks_the_payout_and_the_next_score() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("corroder", 1)]);
    t.live("enigma", "hq");
    let guard = t.live("palisade", "new");
    let room = t.site(guard);
    t.rig("corroder");
    t.add("project_atlas");
    let income = t.add("hedge_fund");
    let ice = t.add("enigma");
    t.own = pool(&[
        ("palisade", 1),
        ("hedge_fund", 9),
        ("project_atlas", 1),
        ("enigma", 2),
    ]);
    let compare = |t: &Office| {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let first = v
            .offers
            .iter()
            .position(|a| a.card == t.handle(ice) && a.server.as_ref() == Some(&room))
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), first).unwrap();
        v.offers[i].card.clone()
    };
    t.game.corp.credits = 5;
    assert_eq!(compare(&t), t.handle(income));
    t.game.corp.credits = 6;
    assert_eq!(compare(&t), t.handle(ice));
}

#[test]
fn remove_the_only_hq_prize_instead_of_buying_another_central_layer() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("gordian_blade", 1)]);
    t.rig("gordian_blade");
    t.live("enigma", "hq");
    t.put("enigma", "hq");
    t.live("palisade", "new");
    let wall = t.add("ice_wall");
    let goal = t.add("project_atlas");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("enigma", 2),
        ("ice_wall", 1),
        ("palisade", 1),
        ("project_atlas", 1),
    ]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 4;
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    let layer = v
        .offers
        .iter()
        .position(|a| a.card == t.handle(wall) && a.server.as_deref() == Some("hq"))
        .unwrap();
    let (first, _) = s.compare_joint(&s.development_scores(), layer).unwrap();
    assert_eq!(v.offers[first].card, t.handle(goal));
}

#[test]
fn earn_the_central_rez_before_a_last_click_draw_engine_unless_archives_need_it() {
    let mut t = Office::standard();
    t.put("enigma", "hq");
    t.add("project_atlas");
    t.add("project_atlas");
    let bank = t.add("jackson_howard");
    t.own = pool(&[
        ("project_atlas", 2),
        ("jackson_howard", 1),
        ("hedge_fund", 8),
        ("enigma", 1),
    ]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 2;
    let policy = |o: &Office| {
        let v = o.observe();
        let next = crate::decide(&v, &o.memory, o.context()).unwrap();
        v.offers[next.index].kind
    };
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    assert!(s.funding_threshold(2, 1) > 0.);
    assert_eq!(s.funding_threshold(3, 1), 0.);
    assert_eq!(policy(&t), "credit");
    t.add("project_atlas");
    let c = &mut t.game.corp;
    c.discard.push(c.hand.pop().unwrap());
    t.own.insert(trace7_rules::id("project_atlas").unwrap(), 3);
    let source = t.handle(bank);
    assert_eq!(t.act().card, source);
}

#[test]
fn reserve_the_advance_rebate_for_a_protected_next_turn_score() {
    let mut t = Office::standard();
    t.live("enigma", "new");
    let award = t.add("oaktown_renovation");
    t.own = pool(&[("oaktown_renovation", 1), ("hedge_fund", 8), ("enigma", 1)]);
    t.game.corp.clicks = 2;
    t.game.corp.credits = 1;
    // The first paid counter funds its successors. A credit before
    // installing leaves four counters to buy in three actions.
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    let target = s
        .hand
        .iter()
        .find(|p| p.id == trace7_rules::id("oaktown_renovation").ok())
        .unwrap();
    let (bank, w) = s.bank().window(target, 0, 0, 1).unwrap();
    assert_eq!(w.score, 1);
    assert_eq!(bank.credits, 5);
    let id = t.handle(award);
    assert_eq!(t.act().card, id);
    t.ai_both_until(95, |o| o.scored(award));
    assert_eq!(t.game.corp.credits, 5);
}

#[test]
fn protect_the_second_hq_prize_from_repeated_runs_instead_of_staging_the_first() {
    let mut t = Office::standard();
    let gate = t.live("palisade", "new");
    let room = t.site(gate);
    t.add("project_atlas");
    t.add("project_atlas");
    let wall = t.add("enigma");
    t.add("hedge_fund");
    t.game.corp.clicks = 1;
    t.game.corp.credits = 6;
    t.own = pool(&[
        ("project_atlas", 2),
        ("hedge_fund", 9),
        ("enigma", 1),
        ("palisade", 1),
    ]);
    let next = |t: &Office| {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let stage = v
            .offers
            .iter()
            .position(|a| {
                a.server.as_deref() == Some(&room) && a.id == trace7_rules::id("project_atlas").ok()
            })
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), stage).unwrap();
        (v.offers[i].card.clone(), v.offers[i].server.clone())
    };
    let expected = (t.handle(wall), Some("hq".to_owned()));
    assert_eq!(next(&t), expected);
    let v = t.observe();
    let picked = crate::decide(&v, &t.memory, t.context()).unwrap();
    assert_eq!(v.offers[picked.index].card, expected.0);
    // A free, reusable break leaves just as many repeat visits
    // available after rezzing. Transfer a prize instead.
    t.rig("yog_0");
    t.opponent.insert(trace7_rules::id("yog_0").unwrap(), 1);
    assert_eq!(next(&t).1.as_ref(), Some(&room));
    assert_eq!(t.act().server, Some(room));
}

#[test]
fn move_the_last_hq_prize_instead_of_defending_it_unless_the_remote_is_open() {
    for open in [true, false] {
        let mut t = Office::standard();
        t.live("palisade", "new");
        let goal = t.add("project_atlas");
        let wall = t.add("enigma");
        t.game.runner.points = t.game.goal - 2;
        t.game.corp.credits = 6;
        t.game.corp.clicks = 1;
        t.own = pool(&[
            ("project_atlas", 1),
            ("hedge_fund", 8),
            ("enigma", 1),
            ("palisade", 1),
        ]);
        if open {
            t.rig("corroder");
            t.opponent.insert(trace7_rules::id("corroder").unwrap(), 1);
        }
        let expected = t.handle(if open { wall } else { goal });
        let played = t.act();
        assert_eq!(played.card, expected, "open={open}: {played:?}");
    }
}

#[test]
fn retire_a_dormant_campaign_if_the_score_no_longer_requires_its_income() {
    let mut t = Office::standard();
    let wall = t.live("enigma", "new");
    let room = t.site(wall);
    t.put("nico_campaign", &room);
    let goal = t.add("project_atlas");
    t.game.corp.clicks = 1;
    let choice = |o: &Office| {
        let v = o.observe();
        let i = crate::decide(&v, &o.memory, o.context()).unwrap().index;
        v.offers[i].card == o.handle(goal)
    };
    t.game.corp.credits = 2;
    assert!(!choice(&t));
    t.game.corp.credits = 3;
    assert!(choice(&t));
}

#[test]
fn replace_the_paid_account_for_game_point_only_when_advances_no_longer_need_it() {
    let mut t = Office::standard();
    let wall = t.live("enigma", "new");
    let room = t.site(wall);
    let bank = t.live("regolith_mining_license", &room);
    t.game.piece_mut(bank).unwrap().credits = 9;
    let last = t.add("project_atlas");
    t.game.corp.points = t.game.goal - 2;
    t.game.corp.clicks = 1;
    t.game.corp.credits = 2;
    assert_eq!(t.pick().card, t.handle(bank));
    t.game.corp.credits = 3;
    let expected = t.handle(last);
    let choice = t.act();
    assert_eq!(choice.card, expected);
    assert_eq!(choice.server, Some(room));
}

#[test]
fn buy_the_campaign_if_the_remote_and_score_still_fit() {
    let mut t = Office::standard();
    let c = t.add("nico_campaign");
    t.add("project_atlas");
    let wall = t.add("ice_wall");
    t.game.corp.credits = 7;
    t.own = pool(&[
        ("nico_campaign", 1),
        ("hedge_fund", 8),
        ("project_atlas", 1),
        ("ice_wall", 1),
    ]);
    for (clicks, pick) in [(2, wall), (3, c)] {
        t.game.corp.clicks = clicks;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let first = v
            .offers
            .iter()
            .position(|a| a.server.as_deref() == Some("new") && a.card == t.handle(c))
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), first).unwrap();
        assert_eq!(v.offers[i].card, t.handle(pick), "{clicks}");
    }
}

#[test]
fn collect_from_the_protected_account_while_no_score_is_available() {
    for (cash, clicks, profit) in [(5, 2, 1), (10, 3, 4)] {
        let mut t = Office::standard();
        let guard = t.live("enigma", "new");
        let room = t.site(guard);
        let bank = t.add("regolith_mining_license");
        t.game.corp.credits = cash;
        t.game.corp.clicks = clicks;
        let id = t.handle(bank);
        let a = t.act();
        assert_eq!(a.card, id, "{a:?}");
        assert_eq!(a.server.as_ref(), Some(&room));
        t.ai_both_until(20, |o| o.game.corp.clicks == 0);
        assert!(t.game.corp.credits >= cash + profit);
    }
}

#[test]
fn cash_out_before_a_defensive_deadline_only_if_both_withdrawals_fit() {
    let mut t = Office::standard();
    t.live("enigma", "new");
    t.put("tollbooth", "hq");
    for _ in 0..3 {
        t.add("project_atlas");
    }
    let bank = t.add("regolith_mining_license");
    t.game.corp.credits = 4;
    t.own = pool(&[
        ("enigma", 1),
        ("tollbooth", 1),
        ("project_atlas", 3),
        ("regolith_mining_license", 1),
        ("hedge_fund", 8),
    ]);
    for clicks in [2, 3] {
        t.game.corp.clicks = clicks;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let first = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), first).unwrap();
        assert_eq!(
            v.offers[i].card == t.handle(bank),
            clicks == 3,
            "{clicks} / {:?}",
            v.offers[i]
        );
    }
}

#[test]
fn funding_a_second_layer_requires_the_second_real_withdrawal() {
    let mut t = Office::standard();
    let enigma = t.live("enigma", "new");
    let room = t.site(enigma);
    t.put("tollbooth", "hq");
    for _ in 0..3 {
        t.add("project_atlas");
    }
    let bank = t.live("regolith_mining_license", "new");
    t.game.corp.credits = 2;
    t.game.corp.clicks = 2;
    t.own = pool(&[
        ("enigma", 1),
        ("tollbooth", 1),
        ("project_atlas", 3),
        ("regolith_mining_license", 1),
        ("hedge_fund", 8),
    ]);
    for stock in [3, 6] {
        t.game.piece_mut(bank).unwrap().credits = stock;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let stage = v
            .offers
            .iter()
            .position(|a| {
                a.server.as_ref() == Some(&room) && a.id == trace7_rules::id("project_atlas").ok()
            })
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), stage).unwrap();
        assert_eq!(
            v.offers[i].card == t.handle(bank),
            stock == 6,
            "{stock} / {:?}",
            v.offers[i]
        );
    }
}

#[test]
fn two_scoring_orders_leave_different_runner_prizes_in_hq() {
    let mut t = Office::standard();
    let enigma = t.live("enigma", "new");
    let room = t.site(enigma);
    let first = t.add("global_food_initiative");
    let second = t.add("send_a_message");
    t.own = pool(&[
        ("enigma", 1),
        ("global_food_initiative", 1),
        ("send_a_message", 1),
        ("hedge_fund", 8),
    ]);
    t.game.corp.credits = 7;
    let compare = |t: &Office| {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let offered = v
            .offers
            .iter()
            .position(|a| a.card == t.handle(first) && a.server.as_ref() == Some(&room))
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), offered).unwrap();
        v.offers[i].card.clone()
    };
    assert_eq!(compare(&t), t.handle(second));
    // Both orders return three points now. Once HQ is safe,
    // switching the selected agenda denies no further capture.
    t.live("enigma", "hq");
    t.own.insert(trace7_rules::id("enigma").unwrap(), 2);
    assert_eq!(compare(&t), t.handle(first));
}

#[test]
fn the_first_income_score_can_pay_for_the_second_agenda() {
    let mut t = Office::standard();
    let enigma = t.live("enigma", "new");
    let room = t.site(enigma);
    t.live("enigma", "hq");
    let first = t.add("project_atlas");
    let second = t.add("offworld_office");
    t.game.corp.clicks = 2;
    t.own = pool(&[
        ("enigma", 2),
        ("project_atlas", 1),
        ("offworld_office", 1),
        ("hedge_fund", 8),
    ]);
    for (cash, want) in [(4, second), (5, first)] {
        t.game.corp.credits = cash;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let offered = v
            .offers
            .iter()
            .position(|a| a.card == t.handle(first) && a.server.as_ref() == Some(&room))
            .unwrap();
        let (i, _) = s.compare_joint(&s.development_scores(), offered).unwrap();
        assert_eq!(v.offers[i].card, t.handle(want), "cash={cash}");
    }
}

#[test]
fn two_central_probes_cannot_pay_both_stops_with_the_same_credits() {
    let mut t = Office::standard();
    let remote = t.live("enigma", "new");
    let room = t.site(remote);
    t.put("wall_of_static", "hq");
    t.put("wall_of_static", "rd");
    let goal = t.add("project_atlas");
    t.add("project_atlas");
    t.game.corp.deck[0].id = trace7_rules::id("project_atlas").unwrap();
    t.memory.knowledge.remember_public(&["project_atlas"], &[]);
    t.own = pool(&[
        ("wall_of_static", 2),
        ("enigma", 1),
        ("project_atlas", 3),
        ("hedge_fund", 7),
    ]);
    t.game.corp.clicks = 1;
    t.game.runner.points = t.game.goal - 2;
    for cash in [5, 9] {
        t.game.corp.credits = cash;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let stage = v
            .offers
            .iter()
            .position(|a| a.server.as_ref() == Some(&room) && a.card == t.handle(goal))
            .unwrap();
        let (choice, _) = s.compare_joint(&s.development_scores(), stage).unwrap();
        if cash == 5 {
            assert_eq!(v.offers[choice].kind, "credit");
        } else {
            // Both rezzes and all three scoring advances fit.
            assert_eq!(choice, stage);
        }
    }
}

#[test]
fn stage_a_long_agenda_concealed_if_three_funded_turns_can_shelter_it() {
    for decoder in [false, true] {
        let mut t = Office::listed(&[("sure_gamble", 8), ("corroder", 1)]);
        let prize = t.add("offworld_office");
        let gate = t.live("enigma", "new");
        let room = t.site(gate);
        t.live("palisade", &room);
        t.rig("corroder");
        if decoder {
            t.rig("gordian_blade");
            t.opponent
                .insert(trace7_rules::id("gordian_blade").unwrap(), 1);
        }
        t.own = pool(&[
            ("hedge_fund", 8),
            ("offworld_office", 1),
            ("enigma", 1),
            ("palisade", 1),
        ]);
        t.game.corp.clicks = 1;
        t.game.corp.credits = 1;
        // From one credit, four advances and three wages require
        // seven more clicks. An open HQ loses the only held prize.
        let card = t.handle(prize);
        let offer = t.act();
        assert_eq!(offer.card == card, !decoder, "{offer:?}");
        if !decoder {
            t.ai_both_until(210, |o| o.scored(prize));
        }
    }
}

#[test]
fn defer_the_only_score_when_a_wage_secures_the_last_hq_prize_and_pays_for_the_finish() {
    for (cash, breaker, corp_points, delays) in [
        (3, None, 1, true),
        (3, Some("corroder"), 1, false),
        (3, Some("gordian_blade"), 1, false),
        (4, None, 1, false),
        (3, None, 5, false),
    ] {
        let mut t = Office::standard();
        t.game.goal = 7;
        t.game.corp.points = corp_points;
        t.game.runner.points = 5;
        t.game.corp.credits = cash;
        t.game.corp.clicks = 1;
        let hq = t.put("wall_of_static", "hq");
        t.add("offworld_office");
        let wall = t.live("enigma", "new");
        let prize = t.put("global_food_initiative", &t.site(wall));
        t.game.piece_mut(prize).unwrap().advancement = 4;
        t.own = pool(&[
            ("hedge_fund", 8),
            ("wall_of_static", 1),
            ("enigma", 1),
            ("offworld_office", 1),
            ("global_food_initiative", 1),
        ]);
        if let Some(p) = breaker {
            t.rig(p);
        }
        let runner_turn = |o: &Office| o.game.side == Runner && o.observe().phase == "action";
        if delays {
            // Play out the competing continuation on the same position.
            let state = t.game.clone();
            let memory = t.memory.clone();
            t.apply(Action::Advance(prize));
            t.ai_both_until(14, runner_turn);
            assert!(t.scored(prize));
            t.apply(Action::Run("hq".into()));
            t.ai_both_until(36, |o| o.game.winner.is_some());
            assert_eq!(t.game.winner, Some(Runner));
            t.game = state;
            t.memory = memory;
        }
        let step = t.act();
        if !delays {
            assert_eq!(step.kind, "advance", "{cash} {breaker:?} {corp_points}");
            assert_eq!(t.step().kind, "score");
            continue;
        }
        assert_eq!(step.kind, "credit");
        t.ai_both_until(12, runner_turn);
        t.apply(Action::Run("hq".into()));
        t.ai_both_until(24, |o| {
            o.game.side == trace7_rules::Side::Corp
                && o.observe()
                    .offers
                    .iter()
                    .any(|a| a.kind == "rez" && a.card == o.handle(hq))
        });
        assert_eq!(t.step().kind, "rez");
        t.ai_both_until(95, |o| o.scored(prize));
        assert!(t.scored(prize));
        assert_eq!(t.game.runner.points, 5);
    }
}

#[test]
fn protect_hq_from_repeat_visits_even_when_no_remote_score_survives() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("corroder", 1)]);
    t.live("ice_wall", "new");
    t.rig("corroder");
    let wall = t.add("wall_of_static");
    let campaign = t.add("nico_campaign");
    t.add("project_atlas");
    t.add("hedge_fund");
    t.own = pool(&[
        ("hedge_fund", 9),
        ("ice_wall", 1),
        ("wall_of_static", 1),
        ("nico_campaign", 1),
        ("project_atlas", 1),
    ]);
    t.game.corp.clicks = 2;
    t.game.corp.credits = 2;
    for cash in [0, 8] {
        t.game.runner.credits = cash;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let first = v
            .offers
            .iter()
            .position(|a| a.card == t.handle(campaign) && a.server.as_deref() == Some("new"))
            .unwrap();
        // Either install leaves one prize in three cards. A wage
        // after installing the ice funds its rez. At zero the Runner
        // can earn two and break once. At eight all four visits fit.
        let defense = s.compare_joint(&s.development_scores(), first);
        if cash == 0 {
            let (i, gain) = defense.unwrap();
            assert!(gain > 0.);
            assert_eq!(v.offers[i].card, t.handle(wall));
            assert_eq!(v.offers[i].server.as_deref(), Some("hq"));
        } else {
            assert!(defense.is_none());
        }
    }
}

#[test]
fn retaining_the_same_paid_wall_is_not_a_reason_to_delay_the_campaign() {
    let mut t = Office::listed(&[("sure_gamble", 8), ("corroder", 1)]);
    t.live("ice_wall", "new");
    t.rig("corroder");
    t.put("wall_of_static", "hq");
    let campaign = t.add("nico_campaign");
    t.add("project_atlas");
    t.add("hedge_fund");
    t.add("hedge_fund");
    t.own = pool(&[
        ("hedge_fund", 10),
        ("ice_wall", 1),
        ("wall_of_static", 1),
        ("nico_campaign", 1),
        ("project_atlas", 1),
    ]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 3;
    t.game.runner.credits = 0;
    let v = t.observe();
    let s = crate::Seat::new(&v, &t.memory, t.context());
    let first = v
        .offers
        .iter()
        .position(|a| a.card == t.handle(campaign) && a.server.as_deref() == Some("new"))
        .unwrap();
    // An extra wage dilutes HQ but changes neither the defense
    // available nor the number of funded visits. Rezzing the
    // campaign itself can wait until after the Runner's turn.
    assert!(s.compare_joint(&s.development_scores(), first).is_none());
}
