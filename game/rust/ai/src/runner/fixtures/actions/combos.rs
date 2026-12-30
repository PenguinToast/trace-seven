//! tests/ai/runnerCombos.test.ts. The three-run objective rewards
//! success even when it costs every access.
use super::*;

fn board(deck: Value, position: Value) -> Pilot {
    let mut p = access_position(position);
    p.own = serde_json::from_value(deck).unwrap();
    p.opponent = List::from([(id("ice_wall").unwrap(), 3)]);
    p
}
fn walls(rezzed: bool) -> Vec<Value> {
    ["hq", "rd", "archives"]
        .map(|name| json!({"id":name,"ice":[{"id":"ice_wall","rezzed":rezzed}]}))
        .into()
}
fn finish_turn(p: &mut Pilot) {
    for _ in 0..96 {
        if p.game.winner.is_some() || p.game.active != Runner || p.game.phase == Phase::End {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
}

#[test]
fn removing_the_denial_reserves_all_three_credits_for_the_payoff() {
    let mut p = board(
        json!({"apocalypse":3,"ddos":3}),
        json!({
            "runner":{"credits":3,"hand":["apocalypse","sure_gamble"]},"rig":["ddos"],
            "servers":walls(false)
        }),
    );
    p.game.phase = Phase::Response;
    let denial = p.game.rig[0].uid;
    let event = p.game.runner.hand[0].uid;
    assert_eq!(p.step().id, Some(id("ddos").unwrap()));
    settle(&mut p);
    assert!(p.observe().runner.passage.outer_ice_block);
    finish_turn(&mut p);
    assert!(p.game.runner.discard.iter().any(|card| card.uid == denial));
    assert!(p.game.runner.discard.iter().any(|card| card.uid == event));
    assert_eq!(p.game.corp.discard.len(), 3);
}

#[test]
fn host_the_click_reserve_without_replacing_either_breaker() {
    let mut p = board(
        json!({"hyperdriver":3,"leprechaun":2}),
        json!({
            "runner":{"hand":["hyperdriver"]},"clicks":1,"rig":["mimic","corroder","leprechaun"]
        }),
    );
    let burst = p.game.runner.hand[0].uid;
    let host = p.game.rig[2].uid;
    p.step();
    settle(&mut p);
    assert_eq!(p.game.piece(burst).unwrap().host, Some(host));
    assert_eq!(p.observe().runner.memory, 3);
    p.game.runner.clicks = 4;
    p.game.phase = Phase::Start;
    p.game.side = Runner;
    settle(&mut p);
    assert_eq!(p.game.runner.clicks, 7);
    assert!(p.game.runner.removed.iter().any(|card| card.uid == burst));
}

#[test]
fn success_without_access_still_completes_the_three_run_turn() {
    let mut p = board(
        json!({"apocalypse":3,"eater":2}),
        json!({
            "runner":{"hand":["apocalypse","sure_gamble"]},"rig":["eater"],"servers":walls(true)
        }),
    );
    let event = p.game.runner.hand[0].uid;
    let eater = p.game.rig[0].uid;
    finish_turn(&mut p);
    assert!(p.game.runner.discard.iter().any(|card| card.uid == event));
    assert_eq!(p.game.corp.discard.len(), 3);
    assert!(!p.game.piece(eater).unwrap().faceup);
}

#[test]
fn discard_the_recurring_breaker_instead_of_the_last_payoff() {
    let mut p = board(
        json!({"apocalypse":3,"paperclip":2}),
        json!({
            "runner":{"hand":["apocalypse","paperclip","sure_gamble","legwork","ddos","dirty_laundry"]}
        }),
    );
    let payoff = p.game.runner.hand[0].uid;
    let tool = p.game.runner.hand[1].uid;
    p.game.phase = Phase::Discard;
    p.step();
    assert!(p.game.runner.discard.iter().any(|card| card.uid == tool));
    assert!(p.game.runner.hand.iter().any(|card| card.uid == payoff));
}

#[test]
fn develop_a_run_replacement_and_keep_going_when_breaking_denies_normal_access() {
    let mut p = board(
        json!({"eater":3,"keyhole":3}),
        json!({
          "runner":{"hand":["keyhole","keyhole","eater","eater"],"credits":12},
          "rig":["eater"],
          "corp":{"hand":[],"deck":["hedge_fund","offworld_office","hedge_fund"]},
          "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true},{"id":"ice_wall","rezzed":true}]}]
        }),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    p.opponent.insert(id("hedge_fund").unwrap(), 3);
    assert_eq!(p.step().id, Some(id("keyhole").unwrap()));
    settle(&mut p);
    assert_eq!(p.step().id, Some(id("keyhole").unwrap()));
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("offworld_office").unwrap())
    );
    assert_eq!(p.game.runner.points, 0);
}

#[test]
fn duplicate_keyhole_targets_survive_reordering_without_disclosing_deck_slots() {
    let mut p = board(
        json!({"keyhole":2}),
        json!({"corp":{"deck":["offworld_office","hedge_fund","offworld_office","offworld_office"]},
          "rig":["keyhole"]}),
    );
    p.choose(|a| a.kind == "ability" && a.id == Some(id("keyhole").unwrap()));
    for _ in 0..40 {
        let v = p.observe();
        if v.offers
            .iter()
            .any(|a| a.pick_purpose == Some(PickPurpose::Trash))
        {
            assert_eq!(v.offers.len(), 3);
            assert!(
                v.offers
                    .iter()
                    .all(|a| a.deck_position.is_none() && a.card.is_none())
            );
            let mut menu = p.game.actions();
            let pick =
                |v: &crate::Observation| crate::decide(v, &p.memory, p.context()).unwrap().index;
            let chosen = pick(&v);
            assert_eq!(v.offers[chosen].id, Some(id("offworld_office").unwrap()));
            let expected = menu[chosen].clone();
            menu.reverse();
            let reversed = p.game.observe(Runner, &menu).unwrap();
            assert_eq!(menu[pick(&reversed)], expected);
            // Change the gaps and exchange physical copies with an
            // unoffered duplicate. The offered multiset is identical.
            p.game.corp.deck.swap(0, 3);
            p.game.corp.deck.swap(1, 2);
            assert_eq!(p.observe().offers, v.offers);
            return;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
    panic!("Missing Keyhole choice")
}

#[test]
fn a_known_agenda_requires_a_breaker_that_preserves_access() {
    let mut p = board(
        json!({"eater":3,"keyhole":3}),
        json!({
            "runner":{"credits":12,"hand":["sure_gamble"]},
            "corp":{"discard":[{"id":"offworld_office","faceup":true}]},
            "rig":["eater","keyhole"],
            "servers":[{"id":"archives","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
    );
    p.game.runner.points = p.game.goal - 2;
    let a = p.pick();
    assert!(a.kind != "run" || a.server.as_deref() != Some("archives"));
}

#[test]
fn pay_a_stop_to_preserve_the_winning_access() {
    let mut p = board(
        json!({"eater":3,"keyhole":3}),
        json!({
            "runner":{"hand":["sure_gamble"],"credits":6},
            "corp":{"deck":["offworld_office"]},
            "rig":["eater"],
            "servers":[{"id":"rd","ice":[{"id":"pop_up_window","rezzed":true}]}]
        }),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    p.opponent.insert(id("pop_up_window").unwrap(), 1);
    p.game.runner.points = p.game.goal - 2;
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn directly_steal_the_known_winner_with_a_replacement_installed() {
    let mut p = board(
        json!({"keyhole":2}),
        json!({"corp":{"deck":["offworld_office"]},"rig":["keyhole"]}),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    p.game.runner.points = p.game.goal - 2;
    p.memory = p.memory.observed(&p.observe());
    p.memory
        .knowledge
        .remember_public(&["offworld_office"], &[]);
    p.step();
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn remove_the_matched_ice_even_if_the_breaker_costs_the_first_access() {
    let mut p = board(
        json!({"eater":3,"knifed":2}),
        json!({
            "runner":{"hand":["knifed","eater","eater"],"credits":8},
            "corp":{"hand":[],"deck":["offworld_office"]},
            "rig":["eater"],
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
    );
    p.opponent.insert(id("offworld_office").unwrap(), 3);
    assert_eq!(p.step().id, Some(id("knifed").unwrap()));
    settle(&mut p);
    assert!(p.game.server("rd").unwrap().ice.is_empty());
    assert_eq!(p.game.runner.points, 0);
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn pay_or_absorb_nonlethal_damage_instead_of_losing_a_known_access() {
    for wall in ["pup", "yagura"] {
        let mut p = board(
            json!({"eater":3}),
            json!({
                "runner":{"credits":4,"hand":vec!["sure_gamble";5]},
                "corp":{"discard":[{"id":"offworld_office","faceup":true}]},
                "rig":["eater"],
                "servers":[{"id":"archives","ice":[{"id":wall,"rezzed":true}]}]
            }),
        );
        p.opponent.insert(id("offworld_office").unwrap(), 1);
        p.game.runner.points = p.game.goal - 2;
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("archives"));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn fund_a_contested_archive_prize_before_retrying() {
    let mut p = board(
        json!({"eater":3}),
        json!({
            "runner":{"credits":0,"hand":["sure_gamble"]},
            "corp":{"credits":6,"discard":[{"id":"the_future_perfect","faceup":true}]}
        }),
    );
    p.opponent.insert(id("the_future_perfect").unwrap(), 1);
    p.game.runner.points = p.game.goal - 3;
    let a = p.pick();
    assert!(a.kind != "run" || a.server.as_deref() != Some("archives"));
    p.game.corp.credits = 0;
    assert_eq!(p.pick().server.as_deref(), Some("archives"));
}

#[test]
fn a_known_psi_steal_can_miss_so_keep_the_draw_against_a_net_reply() {
    for (cash, clicks, safe) in [(6, 1, false), (6, 2, true), (0, 1, true)] {
        let mut p = board(
            json!({"corroder":1,"sure_gamble":3}),
            json!({
                "clicks":clicks, "rig":["corroder"],
                "runner":{"credits":14,"hand":["sure_gamble"],"deck":["sure_gamble","sure_gamble"]},
                "corp":{"credits":cash,"hand":["neural_emp"],"deck":["the_future_perfect","ice_wall"]},
                "servers":[{"id":"rd","ice":[{"id":"kakugo","rezzed":true}]}]
            }),
        );
        for name in ["kakugo", "neural_emp", "the_future_perfect"] {
            p.opponent.insert(id(name).unwrap(), 1);
        }
        p.game.runner.points = p.game.goal - 3;
        p.memory = p.memory.observed(&p.observe());
        p.memory
            .knowledge
            .remember_public(&["the_future_perfect"], &[]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.visible_win(s.server("rd")), cash == 0);
        assert_eq!(s.known_rd_finish().is_some(), cash == 0);
        let pick = p.pick();
        if safe {
            assert_eq!(pick.server.as_deref(), Some("rd"));
        } else {
            assert_eq!(pick.kind, "draw");
        }
    }
}

#[test]
fn remote_access_and_trash_cannot_spend_the_same_credit() {
    for (pool, temporary) in [(2, 0), (1, 1)] {
        let mut p = board(
            json!({"sure_gamble":3}),
            json!({
                "runner":{"credits":pool,"hand":vec!["sure_gamble";4]},
                "corp":{"identity":"gagarin_deep_space_expanding_the_horizon"},
                "servers":[{"id":"remote1","root":[{"id":"commercial_bankers_group","rezzed":true}]}]
            }),
        );
        p.game.bad_pub = temporary;
        p.opponent
            .insert(id("commercial_bankers_group").unwrap(), 1);
        let choice = p.pick();
        assert_ne!(choice.server.as_deref(), Some("remote1"));
    }
}

#[test]
fn recover_a_lost_breaker_for_a_funded_replacement_but_not_an_ordinary_access() {
    for (rig, bank, live) in [
        (json!(["keyhole"]), 25, true),
        (json!([]), 25, false),
        (json!(["keyhole"]), 6, false),
        (json!(["keyhole", "magnum_opus"]), 25, false),
    ] {
        let mut p = board(
            json!({"eater":1, "deja_vu":1, "keyhole":1}),
            json!({
                "clicks":4, "rig":rig,
                "runner":{"credits":bank, "hand":["deja_vu"], "discard":["eater"]},
                "corp":{"hand":[],"deck":["hedge_fund","offworld_office","hedge_fund"]},
                "servers":[{"id":"rd","ice":[{"id":"lotus_field","rezzed":true}]}]
            }),
        );
        p.game.runner.deck.clear();
        p.opponent.insert(id("offworld_office").unwrap(), 3);
        p.opponent.insert(id("lotus_field").unwrap(), 3);
        let v = p.observe();
        let quote = Seat::new(&v, &p.memory, p.context()).recover_heap_bid(2);
        assert_eq!(quote.is_some(), live, "{rig} {bank}");
        if live {
            for name in ["deja_vu", "eater", "keyhole"] {
                assert_eq!(p.step().id, Some(id(name).unwrap()));
                settle(&mut p);
            }
            assert!(
                p.game
                    .corp
                    .discard
                    .iter()
                    .any(|c| c.id == id("offworld_office").unwrap())
            );
        }
    }
}

#[test]
fn a_wide_retry_cannot_use_the_price_of_an_agenda_outside_the_known_prefix() {
    for second in ["the_future_perfect", "hedge_fund", "offworld_office"] {
        let mut p = board(
            json!({"corroder":1,"r_d_interface":1,"sure_gamble":3}),
            json!({
                "clicks":1, "rig":["corroder","r_d_interface"],
                "runner":{"credits":14,"hand":["sure_gamble"],"deck":["sure_gamble","sure_gamble"]},
                "corp":{"credits":6,"hand":["neural_emp"],"deck":["ice_wall",second,"offworld_office"]},
                "servers":[{"id":"rd","ice":[{"id":"kakugo","rezzed":true}]}]
            }),
        );
        for name in ["kakugo", "neural_emp", "offworld_office", second] {
            *p.opponent.entry(id(name).unwrap()).or_default() += 1;
        }
        p.game.runner.points = p.game.goal - 2;
        p.memory = p.memory.observed(&p.observe());
        p.memory
            .knowledge
            .remember_public(&["ice_wall", second], &[]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        if second == "offworld_office" {
            assert_eq!(p.pick().server.as_deref(), Some("rd"));
        } else {
            assert!(s.finish_hand().is_none());
        }
        if second == "the_future_perfect" {
            let run = v
                .offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
                .unwrap();
            let prepare = s.prepare_known_steal(run).unwrap();
            assert_eq!(v.offers[prepare].kind, "draw");
            assert_ne!(p.pick().server.as_deref(), Some("rd"));
        }
    }
}

fn drained_heap_recovery(credits: u8) -> Pilot {
    let mut p = board(
        json!({"scrounge":1,"cleaver":1,"unity":1,"cezve":1}),
        json!({
            "runner":{"credits":credits,"hand":["scrounge"],"discard":["cezve","cleaver","unity"]},
            "servers": (["hq","rd","archives"].map(|id| json!({"id":id,"ice":[
                {"id":"ice_wall","rezzed":true},{"id":"enigma","rezzed":true}]})))
        }),
    );
    p.game.runner.deck.clear();
    p
}

#[test]
fn recover_access_from_the_heap_and_queue_the_other_missing_breaker() {
    let mut p = drained_heap_recovery(20);
    assert_eq!(p.pick().id, Some(id("scrounge").unwrap()));
    p.step();
    let first = p.pick().id.unwrap();
    assert!([id("cleaver").unwrap(), id("unity").unwrap()].contains(&first));
    p.step();
    let next = p.pick().id.unwrap();
    assert!([id("cleaver").unwrap(), id("unity").unwrap()].contains(&next));
    assert_ne!(first, next);
    p.step();
    assert!(p.game.rig.iter().any(|p| p.id == first));
    assert_eq!(p.game.runner.deck[0].id, next);
}

#[test]
fn an_unpayable_heap_breaker_is_no_reason_to_burn_two_clicks() {
    let p = drained_heap_recovery(1);
    assert_ne!(p.pick().id, Some(id("scrounge").unwrap()));
}

#[test]
fn planning_a_sweep_with_a_limited_fracter_keeps_the_decoders_stealth_credit() {
    for credit in [0, 1] {
        let p = board(
            json!({"apocalypse":3}),
            json!({
                "runner":{"hand":["apocalypse","sure_gamble"],"credits":12},
                "rig":["refractor",{"id":"cloak","counters":{"credit":credit}},{"id":"cerberus_lady_h1","counters":{"power":2}}],
                "servers":[{"id":"rd","ice":[{"id":"tollbooth","rezzed":true}]}]
            }),
        );
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        // Cloak pays for the pump. Three to enter and one to break remain.
        assert_eq!(
            seat.sweep_balance(4, None, false, false),
            if credit > 0 { Some(0) } else { None }
        );
    }
}

#[test]
fn a_sweep_reserves_a_second_stealth_pump_across_ice_and_visits() {
    for split in [false, true] {
        for lady in [false, true] {
            for (cash, cloak, left) in
                [(8, 1, Some(0)), (9, 1, Some(1)), (7, 1, None), (9, 0, None)]
            {
                let mut rig = json!(["refractor",{"id":"cloak","counters":{"credit":cloak}}]);
                if lady {
                    rig.as_array_mut()
                        .unwrap()
                        .push(json!({"id":"cerberus_lady_h1","counters":{"power":2}}));
                }
                let ice = json!({"id":"tollbooth","rezzed":true});
                let mut p = board(
                    json!({"apocalypse":3}),
                    json!({
                        "runner":{"identity":"ele_smoke_scovak_cynosure_of_the_net","hand":["apocalypse","sure_gamble"],"credits":cash+3},
                        "rig":rig,
                        "servers":[
                            {"id":"rd","ice":vec![ice.clone();if split {1}else{2}]},
                            {"id":"hq","ice":vec![ice;usize::from(split)]},
                            {"id":"remote1","ice":["ice_wall","ice_wall","ice_wall"]}
                        ]
                    }),
                );
                p.game.runner.identity.credits = 1;
                let v = p.observe();
                let seat = Seat::new(&v, &p.memory, p.context());
                // Each gate needs three credits to enter, one to
                // break and one mandatory Stealth pump.
                assert_eq!(
                    seat.sweep_balance(cash, None, false, false),
                    left,
                    "split={split} lady={lady} cash={cash} cloak={cloak}"
                );
                assert_eq!(
                    seat.sweep().is_some(),
                    left.is_some(),
                    "split={split} lady={lady} cash={cash} cloak={cloak}"
                );
                if cash == 7 {
                    assert_eq!(
                        seat.sweep_balance(cash, Some((seat.server("rd"), 1)), false, false),
                        Some(0)
                    );
                    assert_eq!(
                        seat.sweep_balance(cash, Some((seat.server("archives"), 1)), false, false),
                        None
                    );
                } else if cash == 8 {
                    finish_turn(&mut p);
                    assert_eq!(p.game.runner.credits, 0);
                    assert_eq!(p.game.corp.discard.len(), 5);
                }
            }
        }
    }
}

#[test]
fn a_flexible_stealth_account_carries_only_the_balance_left_after_setup() {
    for credit in [2, 3, 4] {
        let p = board(
            json!({"apocalypse":3}),
            json!({
                "runner":{"hand":["apocalypse","sure_gamble"],"credits":11},
                "rig":["refractor",{"id":"net_mercur","counters":{"credit":credit}}],
                "servers":(["hq","rd"].map(|site|json!({"id":site,"ice":[{"id":"tollbooth","rezzed":true}]})))
            }),
        );
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        // The two pumps each require a separate Stealth payment.
        // A two-credit installation before the launch spends Net Mercur.
        assert_eq!(seat.sweep_balance(8, None, false, false), Some(0));
        let (due, paid) = seat.install_payment(id("corroder").unwrap(), 2, None);
        assert_eq!((due, paid.total()), (0, 2));
        seat.with_payment(&paid, |next| {
            let available = credit - 2;
            let site = next.server("hq");
            assert_eq!(next.runner_accounts(site).ordinary, available);
            assert_eq!(next.run_funds().available("hq"), available);
            assert_eq!(
                next.sweep_balance(8, None, false, false),
                (available == 2).then_some(0)
            );
        });
    }
}
