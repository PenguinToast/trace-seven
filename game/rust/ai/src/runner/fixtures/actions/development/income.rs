//! tests/ai/efficientIncome.test.ts
use super::*;

#[test]
fn installed_payout_unlocks_a_held_income_event_with_two_clicks() {
    for name in [
        "armitage_codebusting",
        "reboot_armitage_codebusting",
        "magnum_opus",
    ] {
        let rig = if name == "magnum_opus" {
            json!([name])
        } else {
            json!([{"id":name,"counters":{"credit":12}}])
        };
        let mut p = access_position(
            json!({"clicks":2,"rig":rig,"runner":{"credits":3,"hand":["sure_gamble","mimic","mimic","mimic"]}}),
        );
        let uid = p.game.runner.hand[0].uid;
        let first = step(&mut p);
        let last = step(&mut p);
        assert_eq!(p.game.runner.credits, 9, "{name} {first:?} {last:?}");
        assert!(p.game.runner.discard.iter().any(|c| c.uid == uid));
    }
}

#[test]
fn use_the_discount_for_the_held_resource_without_paying_full_price() {
    let mut p = access_position(json!({
        "clicks":3, "runner":{"credits":9,"hand":["career_fair","earthrise_hotel","mimic","mimic"]}
    }));
    p.opponent = list(json!({"hedge_fund":8}));
    let action = step(&mut p);
    assert_eq!(action.id, Some(print("career_fair")));
    assert!(p.game.rig.iter().any(|p| p.id == print("earthrise_hotel")));
    assert_eq!(p.game.runner.credits, 8);
}

#[test]
fn protection_draw_also_earns_income() {
    let mut p =
        access_position(json!({"clicks":1,"rig":["professional_contacts"],"runner":{"credits":5}}));
    p.opponent = list(json!({"blood_in_the_water":3}));
    let choice = step(&mut p);
    assert_eq!(p.game.runner.hand.len(), 1, "{choice:?}");
    assert_eq!(p.game.runner.credits, 6, "{choice:?}");
}
#[test]
fn a_full_grip_can_bank_with_a_draw_until_the_stack_is_short() {
    for size in [8, 5] {
        let mut p = access_position(
            json!({"clicks":1,"rig":["professional_contacts"],"runner":{"credits":4,"hand":["sure_gamble","femme_fatale","femme_fatale","femme_fatale","sure_gamble"]}}),
        );
        p.game.runner.deck.truncate(size);
        let choice = step(&mut p);
        assert_eq!(p.game.runner.credits, 5, "{size} {choice:?}");
        assert_eq!(
            p.game.runner.hand.len(),
            if size == 8 { 6 } else { 5 },
            "{size} {choice:?}"
        );
    }
}

#[test]
fn a_free_draw_competes_with_access_only_while_refilling() {
    for (size, credits, value) in [(4, 14, 70), (5, 13, 36), (5, 14, 0)] {
        let p = access_position(json!({
            "clicks": 3,
            "rig": ["professional_contacts"],
            "runner": {"credits": credits, "hand": vec!["professional_contacts"; size]}
        }));
        let quote = inspect(&p, |s| {
            let ability = s
                .view
                .offers
                .iter()
                .find(|a| a.kind == "ability" && a.id == Some(print("professional_contacts")))
                .unwrap();
            s.runner_click(ability)
        });
        assert_eq!(quote, value);
        let a = p.pick();
        if size < 5 {
            assert_eq!(a.id, Some(print("professional_contacts")));
            assert_eq!(a.kind, "ability");
        } else {
            assert_eq!(a.kind, "run");
            assert_eq!(a.server.as_deref(), Some("rd"));
        }
    }
}

#[test]
fn separate_installments_make_a_second_income_source_worth_playing() {
    let mut p = access_position(json!({
        "clicks": 3,
        "rig": ["professional_contacts", {"id":"daily_casts","counters":{"credit":4}}],
        "runner": {"credits": 8, "hand":["daily_casts","femme_fatale","femme_fatale"]}
    }));
    let choice = step(&mut p);
    let source = print("daily_casts");
    assert_eq!(choice.kind, "play");
    assert_eq!(choice.id, Some(source));
    let mut balances = p
        .game
        .rig
        .iter()
        .filter(|p| p.id == source)
        .map(|p| p.credits)
        .collect::<Vec<_>>();
    balances.sort_unstable();
    assert_eq!(balances, [4, 8]);
}

#[test]
fn install_a_draw_engine_before_taking_a_basic_draw() {
    let mut p = access_position(
        json!({"clicks":2,"runner":{"credits":5,"hand":["professional_contacts","femme_fatale","femme_fatale"]},
        "servers":[{"id":"rd","ice":["ice_wall"]},{"id":"hq","ice":["ice_wall"]}]}),
    );
    p.opponent = list(json!({"ice_wall":3}));
    for kind in ["play", "ability"] {
        let a = step(&mut p);
        assert_eq!(a.kind, kind, "{a:?}");
    }
    assert_eq!(p.game.runner.credits, 1);
    assert_eq!(p.game.runner.hand.len(), 3);
}

#[test]
fn extra_breaches_only_spend_the_surplus_above_a_priced_steal() {
    for required in [false, true] {
        let mut p = access_position(json!({"clicks":1,
            "rig":if required{json!(["always_be_running"])}else{json!([])},
            "runner":{"credits":4,"hand":["r_d_interface","femme_fatale","femme_fatale","femme_fatale"]}}));
        p.opponent = list(json!({"napd_contract":3}));
        p.game.this_turn.acted = required;
        if required {
            p.game.runner.credits = 7;
            assert_ne!(p.pick().id, Some(print("r_d_interface")));
        } else {
            assert_eq!(p.pick().server.as_deref(), Some("rd"));
        }
        p.game.runner.credits = 14;
        assert_eq!(p.pick().id, Some(print("r_d_interface")), "{required}");
    }
}

#[test]
fn retain_the_income_program_and_release_a_search_instead() {
    let mut p = access_position(
        json!({"rig":["magnum_opus","self_modifying_code"],"runner":{"credits":11,"hand":["gordian_blade"]}}),
    );
    p.opponent = list(json!({"enigma":3}));
    let [engine, search, decoder] = [
        p.game.rig[0].uid,
        p.game.rig[1].uid,
        p.game.runner.hand[0].uid,
    ];
    p.choose(|a| a.kind == "play" && a.id == Some(print("gordian_blade")));
    settle(&mut p);
    for uid in [engine, decoder] {
        assert!(p.game.rig.iter().any(|c| c.uid == uid));
    }
    assert!(p.game.runner.discard.iter().any(|c| c.uid == search));
}

#[test]
fn only_revisit_a_known_campaign_when_the_trash_is_worth_paying() {
    let mut p = access_position(json!({"runner":{"hand":vec!["femme_fatale";3]},
        "servers":[{"id":"remote1","root":[{"id":"adonis_campaign","rezzed":true,"counters":{"credit":12}}]}]}));
    p.opponent = list(json!({"adonis_campaign":3}));
    let uid = p.game.server("remote1").unwrap().root[0].uid;
    for cash in [3, 14] {
        p.game.runner.credits = cash;
        let quote = inspect(&p, |s| s.run("remote1", 0));
        assert_eq!(quote > 0, cash == 14, "{cash} {quote}");
        super::super::allocation::attack(&mut p, "remote1");
        assert_eq!(p.game.corp.discard.iter().any(|c| c.uid == uid), cash == 14);
    }
}

#[test]
fn the_grid_threat_is_weighted_by_points_that_can_be_scored_from_hq() {
    let mut p =
        access_position(json!({"servers":[{"id":"remote1","root":["reboot_sansan_city_grid"]}]}));
    let mut score = |n: i32| {
        p.opponent =
            list(json!({"reboot_sansan_city_grid":2,"project_beale":n,"reboot_napd_contract":3-n}));
        inspect(&p, |s| s.score_denial(s.server("remote1"), 9))
    };
    assert_eq!(score(0), 0.);
    assert!(score(1) > 0.);
    assert!(score(1) < score(3));
}

#[test]
fn a_repeatable_double_payout_still_funds_the_rig_above_the_opening_reserve() {
    let mut p = access_position(json!({
        "clicks": 1,
        "rig": ["magnum_opus"],
        "runner":{"credits": 6, "hand":vec!["magnum_opus";5]},
        "corp":{"deck":["hedge_fund","offworld_office"]},
        "servers":[{"id":"rd","ice":["ice_wall"]}]
    }));
    p.opponent = list(json!({"hedge_fund":9,"offworld_office":1,"ice_wall":1}));
    let offer = step(&mut p);
    assert_eq!(
        (offer.kind.key(), offer.id),
        ("ability", Some(print("magnum_opus")))
    );
    assert_eq!(p.game.runner.credits, 8);
}

#[test]
fn a_repeatable_payout_funds_a_grid_trash_with_a_click_to_spare() {
    let mut p = access_position(json!({
        "clicks":3, "rig":["magnum_opus"], "runner":{"credits":2,"hand":vec!["diesel";4]},
        "servers":[{"id":"remote1","root":[{"id":"reboot_sansan_city_grid","rezzed":true}]}]
    }));
    p.opponent = list(json!({"reboot_sansan_city_grid":3,"project_beale":3}));
    let income = step(&mut p);
    assert_eq!(income.id, Some(print("magnum_opus")));
    assert_eq!(p.game.runner.credits, 4);
    let run = step(&mut p);
    assert_eq!(run.server.as_deref(), Some("remote1"));
    assert_eq!(p.game.runner.clicks, 1);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == print("reboot_sansan_city_grid"))
    );
}

#[test]
fn a_planned_refill_earns_cash_without_giving_up_a_basic_draw_bonus() {
    for (rig, action, cards, cash) in [
        (json!(["professional_contacts"]), "ability", 3, 9),
        (
            json!(["professional_contacts", "verbal_plasticity"]),
            "draw",
            4,
            8,
        ),
        (
            json!(["professional_contacts", "symmetrical_visage"]),
            "draw",
            3,
            9,
        ),
    ] {
        let mut p = access_position(json!({
            "clicks":4, "rig":rig, "runner":{"credits":8,"hand":["sure_gamble","femme_fatale"]}
        }));
        p.opponent = list(
            json!({"ice_wall":3,"fetal_ai":3,"napd_contract":3,"obokata_protocol":3,"priority_requisition":3}),
        );
        assert_eq!(step(&mut p).kind, action);
        assert_eq!(p.game.runner.credits, cash);
        assert_eq!(p.game.runner.hand.len(), cards);
    }
}

#[test]
fn a_sponsored_purchase_prices_and_resolves_its_damage_after_installing() {
    for size in [1, 5] {
        let mut hand = vec!["earthrise_hotel"];
        hand.resize(size, "mimic");
        let mut p = access_position(json!({"clicks":3, "runner":{"credits":7,"hand":hand}}));
        p.game.runner.identity.id = print("topan_ormas_leader");
        p.opponent = list(json!({"hedge_fund":8}));
        let action = step(&mut p);
        assert_eq!(
            action.id == Some(print("topan_ormas_leader")),
            size > 1,
            "{action:?}"
        );
        if size > 1 {
            assert!(p.game.rig.iter().any(|p| p.id == print("earthrise_hotel")));
            assert_eq!(p.game.runner.credits, 5);
            assert_eq!(p.game.runner.hand.len(), 3);
        }
    }
}

#[test]
fn both_seats_count_partial_withdrawals_against_the_best_remaining_income() {
    let mut p = access_position(json!({
        "clicks":3, "runner":{"credits":0},
        "rig":["magnum_opus",{"id":"liberated_account","counters":{"credit":5}}]
    }));
    for side in [trace7_rules::Side::Runner, trace7_rules::Side::Corp] {
        crate::runner::fixtures::actions::allocation::inspect(&mut p, side, |s| {
            assert_eq!(s.contest_bank(2), 6);
            assert_eq!(s.rebuild_cash(3, 3, 1), 11);
        });
    }
    // Withdraw four. The final credit on the account is worth
    // less than the alternative two-credit activation.
    for name in ["liberated_account", "magnum_opus", "magnum_opus"] {
        p.choose(|a| a.kind == "ability" && a.id == Some(print(name)));
        settle(&mut p);
    }
    assert_eq!(p.game.runner.credits, 8);
}

#[test]
fn planned_credit_can_withdraw_without_removing_the_account() {
    for (stored, expected) in [(5, Some(print("liberated_account"))), (1, None)] {
        let p = access_position(json!({
            "clicks": 1,
            "rig": [{"id":"liberated_account","counters":{"credit":stored}}],
            "runner": {"credits": 3, "hand": ["femme_fatale"]}
        }));
        inspect(&p, |s| {
            let offers = &s.view.offers;
            let basic = offers.iter().position(|a| a.kind == "credit").unwrap();
            let chosen = s.withdraw_instead(basic).and_then(|i| offers[i].id);
            assert_eq!(chosen, expected);
        });
    }
}

#[test]
fn keep_a_second_campaign_while_it_can_still_repay_the_investment() {
    // Three points short of winning, with the only three-point
    // agenda either still available or already stolen.
    for (left, stolen, invest) in [(5, false, false), (5, true, true), (1, true, false)] {
        let prize = vec!["priority_requisition"; usize::from(stolen)];
        let mut p = access_position(json!({
            "clicks":1,
            "rig":[{"id":"daily_casts","counters":{"credit":4}}],
            "runner":{"credits":8,"scored":prize,"hand":["daily_casts","femme_fatale","femme_fatale"]},
            "corp":{"scored":["offworld_office","offworld_office"],
                "hand":if stolen {vec!["offworld_office"]} else {vec!["offworld_office","priority_requisition"]}}
        }));
        p.game.goal = 7;
        p.game.corp.deck.truncate(left);
        p.opponent = list(json!({"hedge_fund":left,"offworld_office":3,"priority_requisition":1}));
        inspect(&p, |s| {
            assert_eq!(s.view.corp.goal - s.view.corp.points, 3);
            let card = s
                .view
                .offers
                .iter()
                .find(|o| o.kind == "play" && o.id == Some(print("daily_casts")))
                .unwrap();
            assert_eq!(s.play(card) > 0, invest);
            assert_eq!(s.discard_from_grip(card) < 200, invest);
        });
    }
}
