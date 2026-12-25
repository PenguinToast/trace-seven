//! tests/ai/economySearch.test.ts
use super::*;

const BLANKS: [&str; 8] = [
    "mimic",
    "mimic",
    "mimic",
    "diesel",
    "diesel",
    "diesel",
    "clone_chip",
    "clone_chip",
];

fn bank(stack: &[&str], credits: i16) -> Pilot {
    let held = ["sure_gamble", "femme_fatale", "inti"];
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"hand":held,"credits":credits,"deck":stack}
    }));
    p.game.runner.deck.truncate(stack.len());
    for &name in held.iter().chain(stack.iter()) {
        *p.own.entry(id(name).unwrap()).or_default() += 1;
    }
    p.opponent = List::from([(id("ice_wall").unwrap(), 3)]);
    p
}

#[test]
fn withdraw_before_banking_when_each_cashout_also_pays_the_wage() {
    for (account, stock, opus, better) in [
        ("pennyshaver", 1, false, true),
        ("pennyshaver", 0, false, false),
        ("pennyshaver", 1, true, false),
        ("zona_sul_shipping", 2, false, false),
    ] {
        let mut rig = vec![json!({"id":account,"counters":{"credit":stock}})];
        if opus {
            rig.push(json!("magnum_opus"));
        }
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":3,"hand":["sure_gamble","inti","inti","inti"]},
            "rig": rig
        }));
        p.opponent.insert(id("hedge_fund").unwrap(), 3);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let bank = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        assert_eq!(s.withdraw_instead(bank).is_some(), better);
        if better {
            assert_eq!(p.step().id, id(account).ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 5);
            assert_eq!(p.step().id, id("sure_gamble").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 9);
        }
    }
}

#[test]
fn either_shortcut_funds_the_held_payout_regardless_of_the_unseen_order() {
    let mut stack = vec!["easy_mark", "strike_fund"];
    stack.extend(BLANKS);
    for _ in 0..2 {
        let p = bank(&stack, 2);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let ranked = p.pick();
        let search = seat
            .economy_search()
            .expect("opportunity to draw for income");
        assert_eq!(ranked.kind, v.offers[search].kind);
        assert_eq!(ranked.kind, "draw");
        let candidates = seat.remaining_stack().unwrap();
        // Resolve both actual observations with both starting orders.
        // Only a drawn card enters the bot's hand and changes its plan.
        for name in ["easy_mark", "strike_fund"] {
            let candidate = id(name).unwrap();
            assert_eq!(
                f64::from(candidates[&candidate]) / v.runner.deck as f64,
                0.1
            );
            let mut p = bank(&stack, 2);
            let slot = p
                .game
                .runner
                .deck
                .iter()
                .position(|p| p.id == candidate)
                .unwrap();
            p.game.runner.deck.swap(slot, 0);
            assert_eq!(p.step().kind, "draw");
            settle(&mut p);
            assert_eq!(p.step().id, Some(candidate), "{name}");
            settle(&mut p);
            assert_eq!(p.pick().id, id("sure_gamble").ok());
        }
        stack.reverse();
    }
}

#[test]
fn known_credit_clicks_beat_an_unlikely_or_unnecessary_shortcut() {
    for (cash, events) in [
        (2, vec!["easy_mark"]),
        (3, vec!["easy_mark", "strike_fund"]),
    ] {
        let mut stack = events;
        stack.extend(BLANKS);
        let p = bank(&stack, cash);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let fallback = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        assert_eq!(seat.economy_search().unwrap_or(fallback), fallback);
    }
}

#[test]
fn an_upcoming_purchase_and_steal_share_the_bank_used_to_price_denial() {
    for (prize, hold) in [("priority_requisition", 5), ("napd_contract", 9)] {
        let mut p = access_position(json!({
            "clicks":2,"runner":{"credits":9,"hand":["inti"],"deck":vec!["sure_gamble";8]}
        }));
        p.game.runner.deck.truncate(8);
        p.own = List::from([(id("inti").unwrap(), 1), (id("sure_gamble").unwrap(), 8)]);
        p.opponent = List::from([(id(prize).unwrap(), 9), (id("hedge_fund").unwrap(), 41)]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.cash_reserve(), hold);
        // Paying three now can keep either option open alone.
        // Only the cheaper theft also keeps a funded purchase open.
        assert_eq!(s.trash_score(100, 3, 9) > 75, hold == 5);
        assert_eq!(s.cash_price(14, 2) < 2., hold == 5);
    }
}

#[test]
fn a_held_income_event_can_pay_for_the_theft_after_its_upfront_fee() {
    for (purchase, reserve) in [("sure_gamble", 5), ("magnum_opus", 9)] {
        let mut p = access_position(json!({
            "clicks":2,"runner":{"credits":9,"hand":[purchase],"deck":vec!["inti";8]}
        }));
        p.game.runner.deck.truncate(8);
        p.own = List::from([(id(purchase).unwrap(), 1), (id("inti").unwrap(), 8)]);
        p.opponent = List::from([
            (id("napd_contract").unwrap(), 9),
            (id("hedge_fund").unwrap(), 41),
        ]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        // Both cards cost 5. Only the event pays back before the
        // second click, when the 4-credit theft comes due.
        assert_eq!(s.cash_reserve(), reserve);
        assert_eq!(s.trash_score(100, 3, 9) > 75, reserve == 5);
    }
}

#[test]
fn replacing_the_grip_spent_on_a_theft_rules_out_later_wages() {
    for (prize, time_to_earn) in [("priority_requisition", true), ("obokata_protocol", false)] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":9, "hand":vec!["inti";5], "deck":vec!["magnum_opus";8]}
        }));
        p.game.runner.deck.truncate(8);
        p.own = List::from([(id("inti").unwrap(), 5), (id("magnum_opus").unwrap(), 8)]);
        p.opponent = List::from([(id(prize).unwrap(), 9), (id("hedge_fund").unwrap(), 41)]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.cash_reserve(), 5);
        assert_eq!(s.cash_price(9, 1) < 1., time_to_earn);
    }
}

#[test]
fn economic_options_count_the_best_funded_hit_and_subtract_the_best_held_payout() {
    let mut stack = vec!["sure_gamble", "sure_gamble"];
    stack.extend(BLANKS);
    for known in [false, true] {
        let held = if known { "sure_gamble" } else { "inti" };
        let mut p = access_position(json!({
            "clicks":3, "runner":{"hand":[held,"inti"],"deck":stack,"credits":5},
            "rig":["verbal_plasticity"]
        }));
        p.game.runner.deck.truncate(stack.len());
        p.opponent.insert(id("ice_wall").unwrap(), 3);
        for name in stack
            .iter()
            .copied()
            .chain([held, "inti", "verbal_plasticity"])
        {
            *p.own.entry(id(name).unwrap()).or_default() += 1;
        }
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        let mut after = seat.balances();
        after.grip += 2;
        after.clicks -= 1;
        let gain = seat.draw_value(&seat, after, 2, None);
        // A single funded Gamble earns four, replacing a credit
        // action and consuming half a draw. Only 17 of 45 hands hit.
        // The incremental return costs two actions to realize.
        let expected = if known {
            0.
        } else {
            17. / 45. * 2.5 * 3.5 / 2.
        };
        assert!((gain - expected).abs() < 1e-6);
        after.cash = 0;
        assert_eq!(seat.draw_value(&seat, after, 2, None), 0.);
    }
}

#[test]
fn a_new_account_needs_cash_and_two_paydays_to_improve_on_available_wages() {
    let mut stack = vec!["telework_contract"; 2];
    stack.extend(BLANKS);
    for opus in [false, true] {
        let rig = if opus { vec!["magnum_opus"] } else { vec![] };
        let mut p = access_position(json!({
            "clicks":3, "runner":{"hand":["inti","inti"],"deck":stack,"credits":1},
            "rig":rig
        }));
        p.game.runner.deck.truncate(stack.len());
        p.opponent.insert(id("ice_wall").unwrap(), 3);
        for name in stack.iter().copied().chain(["inti", "inti"]).chain(rig) {
            *p.own.entry(id(name).unwrap()).or_default() += 1;
        }
        let view = p.observe();
        let seat = Seat::new(&view, &p.memory, p.context());
        let mut after = seat.balances();
        after.grip += 1;
        after.clicks -= 1;
        // Pay one to install and collect three now. After the
        // refresh collect three and take one wage. With Opus,
        // four ordinary payouts already earn eight.
        let value = seat.draw_value(&seat, after, 1, None);
        assert_eq!(value > 0., !opus);
        after.clicks = 1;
        assert_eq!(seat.draw_value(&seat, after, 1, None), 0.);
        after.clicks = 2;
        after.cash = 0;
        assert_eq!(seat.draw_value(&seat, after, 1, None), 0.);
    }
}

#[test]
fn sell_the_last_installment_at_run_start_but_keep_the_only_disposable_break() {
    for balance in [2, 4] {
        let mut p = access_position(json!({
            "runner":{"hand":["knickknack_obrian"],"credits":8},
            "rig":["revolver",{"id":"daily_casts","counters":{"credit":balance}}],
            "corp":{"hand":["project_atlas"]},
            "servers":[{"id":"hq","ice":[{"id":"guard","rezzed":true}]}]
        }));
        let outlet = id("knickknack_obrian").unwrap();
        let casts = p.game.rig[1].uid;
        let sell = balance == 2;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let install = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == Some(outlet))
            .unwrap();
        assert_eq!(s.rank(install) > 0, sell);

        // Offer the trade even when the installation would be premature.
        p.choose(|a| a.kind == "play" && a.id == Some(outlet));
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 6);
        let stack = p.game.runner.deck.len();
        p.apply(Action::Run("hq".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.discard.iter().any(|q| q.uid == casts), sell);
        assert_eq!(p.game.runner.deck.len(), stack - usize::from(sell));
    }
}
