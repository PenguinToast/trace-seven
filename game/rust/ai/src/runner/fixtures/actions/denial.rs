use super::*;
use crate::tests::pilot::deck;

#[test]
fn a_campaign_must_empty_before_the_failed_draw_to_recycle_without_a_run() {
    for (remaining, balance, rezzed, leave) in [
        (0, 8, true, true),
        (1, 8, true, true),
        (2, 8, true, true),
        (3, 8, true, false),
        (1, 4, true, false),
        (1, 0, false, false),
    ] {
        let mut p = access_position(json!({
            "clicks": 4, "runner": {"credits": 20, "hand": []},
            "corp": {"hand": []},
            "servers": [{"id": "remote1", "root": [{
                "id": "marilyn_campaign", "rezzed": rezzed, "counters": {"credit": balance}
            }]}]
        }));
        p.game.runner.deck.clear();
        p.game.corp.deck.truncate(remaining);
        let state = (remaining, balance, rezzed);
        if leave {
            assert_ne!(p.pick().server.as_deref(), Some("remote1"), "{state:?}");
        }
        // An independent run reward can still bring the Runner to this access.
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"));
        settle(&mut p);
        assert_eq!(
            p.game.server("remote1").is_some_and(|s| !s.root.is_empty()),
            leave,
            "{state:?}"
        );
        assert_eq!(
            p.game.runner.credits,
            if leave { 20 } else { 17 },
            "{state:?}"
        );
    }
}

#[test]
fn a_free_trash_can_also_replace_the_last_draw_but_a_required_trash_still_resolves() {
    for forced in [false, true] {
        let rig = if forced {
            json!(["neutralize_all_threats"])
        } else {
            json!([{"id": "imp", "counters": {"virus": 1}}])
        };
        let mut p = access_position(json!({
            "runner": {"credits": 6}, "rig": rig,
            "servers": [{"id": "remote1", "root": [{
                "id": "marilyn_campaign", "rezzed": true, "counters": {"credit": 8}
            }]}]
        }));
        p.game.corp.deck.truncate(1);
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(
            p.game.server("remote1").is_some_and(|s| !s.root.is_empty()),
            !forced
        );
        assert_eq!(p.game.runner.credits, if forced { 3 } else { 6 });
    }
}

#[test]
fn a_single_withdrawal_can_fund_two_advances_unless_the_bank_is_removed() {
    for loaded in [1, 9] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":2,"runner":{"credits":14,"hand":["unity"]},
                "corp":{"credits":0,"hand":[]},
                "servers":[
                    {"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],
                     "root":[{"id":"project_atlas","counters":{"advancement":1}}]},
                    {"id":"remote2","root":[{"id":"regolith_mining_license","rezzed":true,
                        "counters":{"credit":loaded}}]}]
            }),
            &[
                ("project_atlas", 1),
                ("regolith_mining_license", 1),
                ("ice_wall", 1),
            ],
        );
        p.game.corp.points = 5;
        let v = p.observe();
        let site = v.servers.iter().find(|s| s.id == "remote1").unwrap();
        p.memory
            .knowledge
            .observed_roots()
            .insert(site.root[0].uid.clone(), id("project_atlas").unwrap());
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        let s = Seat::new(&v, &p.memory, p.context());
        let bank = &s.server("remote2").root[0];
        assert_eq!(s.scoring_denial(bank) > 0., loaded > 1);
        assert_eq!(p.pick().server.as_deref() == Some("remote2"), loaded > 1);
    }
}

// tests/ai/remoteDenial.test.ts
#[test]
fn probe_the_occupied_remote_unless_the_corp_can_recover_an_operation() {
    // With no rig, secure the six-credit payout on undefended R&D.
    // Once barriers and code gates are covered, isolate the risk of
    // Drafter returning an operation. Both hidden guards look identical.
    for (covered, spent, cash, killer, guard, target) in [
        (false, false, 3, false, "drafter", "rd"),
        (true, false, 3, false, "drafter", "remote1"),
        (true, true, 3, false, "drafter", "rd"),
        (true, true, 3, false, "scatter_field", "rd"),
        (true, true, 2, false, "drafter", "remote1"),
        (true, true, 3, true, "drafter", "remote1"),
    ] {
        let mut rig = vec![];
        if covered {
            rig.extend([json!({"id":"curupira"}), json!({"id":"shibboleth"})]);
        }
        if killer {
            rig.push(json!({"id":"revolver","counters":{"power":6}}));
        }
        let mut p = access_position(json!({
            "corp":{"identity":deck("nrdb99046").identity.name(),"credits":cash,
                "discard":if spent {vec!["fully_operational"]} else {vec![]}},
            "runner":{"identity":deck("nrdb99237").identity.name(),"credits":8,
                "hand":["sure_gamble","sure_gamble","sure_gamble","clean_getaway"]},
            "rig":rig,
            "servers":[{"id":"remote1","root":[{"id":"wage_workers","rezzed":false}],
                "ice":[{"id":guard,"rezzed":false}]}]
        }));
        if spent {
            p.game.corp.discard[0].faceup = true;
        }
        p.opponent = registered("nrdb99046");
        p.choose(|a| a.kind == "play" && a.id == id("clean_getaway").ok());
        let chosen = p.pick();
        assert_eq!(chosen.pick_purpose, Some(PickPurpose::Run));
        assert_eq!(
            chosen.mode.as_deref(),
            Some(target),
            "{covered} {spent} {cash} {killer} {guard}"
        );
    }
}

#[test]
fn pay_for_the_final_asset_if_it_denies_an_advancement_from_a_defended_server() {
    for (iced, spent, trash) in [
        (true, false, true),
        (false, false, false),
        (true, true, false),
    ] {
        let mut p = access_position(json!({
            "corp":{"identity":deck("nrdb99046").identity.name(),"credits":0,
                "discard":if spent {vec!["flood_the_market"]} else {vec![]}},
            "runner":{"identity":deck("nrdb99237").identity.name(),"credits":6},
            "servers":[{"id":"remote1","root":[{"id":"refuge_campaign","rezzed":false}],
                "ice":if iced{vec![json!({"id":"scatter_field","rezzed":false})]}else{vec![]}}]
        }));
        if spent {
            p.game.corp.discard[0].faceup = true;
        }
        p.opponent = List::from(
            ["refuge_campaign", "scatter_field", "flood_the_market"]
                .map(|name| (id(name).unwrap(), 1)),
        );
        let target = p.game.server("remote1").unwrap().root[0].uid;
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.uid == target),
            trash,
            "{iced} {spent}"
        );
    }
}

#[test]
fn a_last_installment_is_worth_denying_if_it_funds_the_winning_score() {
    // Three clicks next turn. A 3/2 needs all three. An unadvanced 4/2
    // can't finish, and a funded 3/2 doesn't depend on this last credit.
    for (agenda, cash, bank, trash) in [
        ("project_vitruvius", 2, 1, true),
        ("project_vitruvius", 3, 1, false),
        ("offworld_office", 2, 1, false),
        ("offworld_office", 2, 9, true),
    ] {
        let mut p = access_position(json!({
            "corp":{"credits":cash, "deck":vec!["hedge_fund";8]},
            "runner":{"credits":12},
            "servers":[{"id":"remote1","root":[{"id":"adonis_campaign","rezzed":true}]},
                       {"id":"remote2","root":[{"id":agenda,"rezzed":false}]}]
        }));
        let campaign = &mut p.game.server_mut("remote1").unwrap().root[0];
        campaign.credits = bank;
        let uid = campaign.uid;
        p.game.server_mut("remote2").unwrap().root[0].faceup = true;
        p.game.corp.points = p.game.goal - 2;
        p.opponent = List::from([
            (id(agenda).unwrap(), 1),
            (id("adonis_campaign").unwrap(), 1),
        ]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(seat.start_income(), i64::from(bank.min(3)));
        assert_eq!(seat.run("remote1", 0) > 0, trash, "{agenda} {cash} {bank}");
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.uid == uid),
            trash,
            "{agenda} {cash} {bank}"
        );
    }
}

#[test]
fn a_remembered_asset_quotes_the_live_fee_before_another_run() {
    let mut p = access_position(json!({
        "runner":{"credits":15,"hand":["imp","career_fair","indexing","hacktivist_meeting"]},
        "corp":{"credits":9},
        "servers":[{"id":"remote1","root":[{"id":"encryption_protocol","rezzed":true}]},
                   {"id":"remote2","root":[{"id":"pad_campaign","rezzed":false}]}]
    }));
    p.opponent = List::from(
        ["encryption_protocol", "pad_campaign", "project_vitruvius"]
            .map(|name| (id(name).unwrap(), 3)),
    );
    let fee = |p: &Pilot| {
        p.observe()
            .servers
            .iter()
            .find(|s| s.id == "remote2")
            .unwrap()
            .root[0]
            .trash_cost
    };
    // An unidentified install never leaks even whether it has a price.
    assert_eq!(fee(&p), None);
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert_eq!(fee(&p), Some(5));
    assert_ne!(p.pick().server.as_deref(), Some("remote2"));
    let quote = |p: &Pilot| {
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        seat.run("remote2", 0)
    };
    assert!(quote(&p) <= 0);
    // The same remembered copy is worth a second visit at the new price.
    p.game.server_mut("remote1").unwrap().root[0].rezzed = false;
    assert_eq!(fee(&p), Some(4));
    assert!(quote(&p) > 0);
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("pad_campaign").unwrap())
    );
}

#[test]
fn install_a_draw_tool_then_remove_a_central_miss_and_reveal_a_fresh_card() {
    let mut p = access_position(json!({
        "runner":{"credits":10,"hand":["gourmand","surfer","surfer","tread_lightly","tread_lightly"]},
        "corp":{"hand":["hedge_fund"],"deck":["ice_wall","project_atlas"]}
    }));
    p.opponent = List::from([
        (id("hedge_fund").unwrap(), 9),
        (id("ice_wall").unwrap(), 1),
        (id("project_atlas").unwrap(), 1),
    ]);
    assert_eq!(p.step().id, Some(id("gourmand").unwrap()));
    settle(&mut p);
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 5);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|p| p.id == id("ice_wall").unwrap())
    );
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn the_draw_tool_removes_a_score_discount_without_paying_money_or_discarding_grip() {
    let mut p = access_position(json!({
        "runner":{"credits":10,"hand":["surfer","tread_lightly","tread_lightly"]},
        "rig":["carnivore","gourmand"],
        "servers":[{"id":"remote1","root":[{"id":"sansan_city_grid","rezzed":true}]}]
    }));
    p.opponent.insert(id("sansan_city_grid").unwrap(), 1);
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 10);
    assert_eq!(p.game.runner.hand.len(), 4);
    assert_eq!(p.game.rig.len(), 1);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|p| p.id == id("sansan_city_grid").unwrap())
    );
}

#[test]
fn an_unspent_trash_tool_makes_a_taxed_asset_playable_again() {
    let mut p = access_position(json!({
        "runner":{"credits":15,"hand":["indexing","career_fair"]}, "rig":["imp"],
        "corp":{"credits":9},
        "servers":[{"id":"remote1","root":[{"id":"encryption_protocol","rezzed":true}]},
                   {"id":"remote2","root":[{"id":"pad_campaign","rezzed":true}]}]
    }));
    p.opponent = List::from([(id("pad_campaign").unwrap(), 3)]);
    let quote = |p: &Pilot| {
        let v = p.observe();
        Seat::new(&v, &p.memory, p.context()).run("remote2", 0)
    };
    p.game.rig[0].virus = 0;
    assert!(quote(&p) <= 0);
    p.game.rig[0].virus = 1;
    p.game.rig[0].used = Some(p.game.serial);
    assert!(quote(&p) <= 0);
    p.game.rig[0].used = None;
    assert!(quote(&p) > 0);
    p.apply(Action::Run("remote2".into()));
    settle(&mut p);
    assert_eq!(p.game.rig[0].virus, 0);
    assert_eq!(p.game.runner.credits, 15);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("pad_campaign").unwrap())
    );
}

#[test]
fn buy_two_trash_charges_to_remove_a_scoring_upgrade_we_cannot_pay_for() {
    let mut p = access_position(json!({
        "clicks":2,
        "runner":{"credits":3,"hand":["imp","sure_gamble","sure_gamble","sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"sansan_city_grid","rezzed":true}]}]
    }));
    p.opponent = List::from([
        (id("sansan_city_grid").unwrap(), 1),
        (id("project_vitruvius").unwrap(), 3),
    ]);
    let bought = p.step();
    assert_eq!(bought.id, id("imp").ok(), "{bought:?}");
    settle(&mut p);
    let lane = p.step();
    assert_eq!(lane.server.as_deref(), Some("remote1"), "{lane:?}");
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("sansan_city_grid").unwrap())
    );
    assert_eq!(p.game.rig[0].virus, 1);
    assert_eq!(p.game.runner.credits, 1);
}

#[test]
fn clear_a_miss_to_renew_rd_if_another_run_is_available() {
    for clicks in [1, 2] {
        let mut p = access_position(json!({
            "clicks":clicks, "rig":[{"id":"imp","counters":{"virus":2}}],
            "corp":{"deck":["ice_wall","project_vitruvius"]}
        }));
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.rig[0].virus, if clicks == 2 { 1 } else { 2 });
        if clicks == 2 {
            p.apply(Action::Run("rd".into()));
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
        }
    }
}

#[test]
fn removing_an_executive_can_win_with_a_tool_even_without_trash_money() {
    let mut p = access_position(json!({
        "runner":{"credits":0},"rig":[{"id":"imp","counters":{"virus":1}}],
        "servers":[{"id":"remote1","root":[{"id":"director_haas","rezzed":true}]}]
    }));
    p.opponent = List::from([(id("director_haas").unwrap(), 1)]);
    p.game.runner.points = p.game.goal - 2;
    assert!(Seat::new(&p.observe(), &p.memory, p.context()).run("remote1", 0) > 0);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}

#[test]
fn an_ignored_upgrade_is_no_reason_to_run_but_its_new_neighbor_is() {
    let mut p = access_position(json!({
        "runner":{"credits":14},
        "servers":[{"id":"remote1","root":[{"id":"crisium_grid","rezzed":true}]}]
    }));
    p.opponent = List::from([
        (id("crisium_grid").unwrap(), 1),
        (id("project_atlas").unwrap(), 3),
    ]);
    let score = |p: &Pilot| Seat::new(&p.observe(), &p.memory, p.context()).run("remote1", 0);
    assert!(score(&p) <= 0);
    let mut next = p.game.corp.deck.pop().unwrap();
    next.id = id("project_atlas").unwrap();
    next.faceup = false;
    next.runner_seen = true;
    p.game.server_mut("remote1").unwrap().root.push(next);
    assert!(score(&p) > 0);
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn a_click_loaded_bank_is_costlier_to_replace_when_already_funded() {
    for (loaded, trash) in [(0, false), (6, true)] {
        let mut p = access_position(json!({
            "corp":{"deck":vec!["hedge_fund";6]},
            "runner":{"credits":14},
            "servers":[{"id":"remote1","root":[{"id":"marked_accounts","rezzed":true}]}]
        }));
        let bank = &mut p.game.server_mut("remote1").unwrap().root[0];
        bank.credits = loaded;
        let uid = bank.uid;
        p.opponent = List::from([(id("marked_accounts").unwrap(), 1)]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        assert_eq!(seat.start_income(), i64::from(loaded.min(1)));
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(p.game.corp.discard.iter().any(|c| c.uid == uid), trash);
    }
}

#[test]
fn losing_a_point_is_better_than_a_core_hit_that_exposes_a_lethal_reply() {
    for (grip, clicks, listed_hit, endure) in [
        (0, 2, false, false),
        (1, 1, false, true),
        (1, 1, true, false),
        (1, 2, true, true),
    ] {
        let mut p = access_position(json!({
            "clicks":clicks, "corp":{"discard":["nightmare_archive"]},
            "runner":{"hand":vec!["sure_gamble";grip]}
        }));
        p.opponent = List::from([
            (id("nightmare_archive").unwrap(), 1),
            (
                id(if listed_hit {
                    "neural_emp"
                } else {
                    "hedge_fund"
                })
                .unwrap(),
                1,
            ),
        ]);
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        assert_eq!(p.game.winner, None);
        assert_eq!(
            p.game.runner.core,
            u8::from(endure),
            "{grip} {clicks} {listed_hit}"
        );
        assert_eq!(p.game.runner.points, if endure { 0 } else { -1 });
    }
}

#[test]
fn take_optional_success_income_and_spend_the_balance_when_liquid_credits_run_out() {
    let mut p = access_position(json!({
        "rig":["bankroll"],
        "runner":{"credits":8},
        "corp":{"deck":vec!["hedge_fund";6]}
    }));
    p.game.rig[0].credits = 2;
    p.apply(Action::Run("archives".into()));
    settle(&mut p);
    assert_eq!(p.game.rig[0].credits, 3);
    p.game.runner.credits = 0;
    p.game.phase = Phase::Response;
    p.game.combine().unwrap();
    assert_eq!(p.step().id, id("bankroll").ok());
    assert_eq!(p.game.runner.credits, 3);
}

#[test]
fn a_draw_tool_still_denies_an_expensive_remote_with_no_cards_left_to_draw() {
    let mut p = access_position(json!({
        "runner":{"credits":1,"hand":["gourmand","surfer","tread_lightly"]},
        "servers":[{"id":"remote1","root":[{"id":"sansan_city_grid","rezzed":true}]}]
    }));
    p.opponent.insert(id("sansan_city_grid").unwrap(), 1);
    p.game.runner.deck.clear();
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let tool = id("gourmand").unwrap();
    assert!(s.engine_install(tool, definition(tool).unwrap(), 0) > 0);
    assert_eq!(p.step().id, Some(tool));
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 1);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|card| card.id == id("sansan_city_grid").unwrap())
    );
}

#[test]
fn fund_removal_before_the_breach_only_if_the_account_accepts_this_target() {
    for (tool, paid) in [("azimat", true), ("paricia", false)] {
        let mut p = access_position(json!({
            "clicks":2,
            "rig":["dzmz_optimizer"], "runner":{"credits":3,"hand":[tool, "unity", "unity"]},
            "servers":[{"id":"remote1","root":[{"id":"sansan_city_grid","rezzed":true}]}]
        }));
        p.opponent = List::from([
            (id("sansan_city_grid").unwrap(), 1),
            (id("project_beale").unwrap(), 3),
            (id("hedge_fund").unwrap(), 6),
        ]);
        let installed = p.step().id == id(tool).ok();
        assert_eq!(installed, paid, "{tool}");
        if paid {
            settle(&mut p);
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert!(
                p.game
                    .corp
                    .discard
                    .iter()
                    .any(|p| p.id == id("sansan_city_grid").unwrap())
            );
        }
    }
}

#[test]
fn money_for_trashing_an_installation_does_not_pay_for_the_same_print_from_rd() {
    let mut p = access_position(json!({"rig":["miss_bones"]}));
    p.game.rig[0].credits = 3;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let target = id("sansan_city_grid").unwrap();
    assert_eq!(s.trash_credits(target, true), 3);
    assert_eq!(s.trash_credits(target, false), 0);
}

#[test]
fn fund_removal_when_a_successful_run_would_move_the_prize_before_access() {
    for (bank, match_point, guards) in [
        (3, false, 1),
        (5, false, 1),
        (5, true, 1),
        (7, false, 1),
        (3, false, 2),
        (5, true, 2),
        (7, false, 2),
    ] {
        let mut root = vec![json!({"id":"reboot_the_sisters","rezzed":true}); guards];
        root.insert(
            1,
            json!({"id":"reboot_fetal_ai","counters":{"advancement":2}}),
        );
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"credits":bank,"hand":["sharpshooter","sharpshooter","sharpshooter"]},
            "corp":{"credits":11,"hand":[],"deck":["hedge_fund","hedge_fund"]},
            "servers":[
                {"id":"rd","ice":[{"id":"reboot_monarch","rezzed":true}]},
                {"id":"remote1","ice":[{"id":"reboot_mastiff","rezzed":true}],"root":root}
            ]
        }));
        p.opponent = serde_json::from_value(json!({
          "reboot_monarch":1,"reboot_mastiff":1,"reboot_fetal_ai":1,
          "hedge_fund":2,"reboot_the_sisters":guards
        }))
        .unwrap();
        p.game.runner.deck.clear();
        p.game.runner.points = 4;
        p.game.corp.points = if match_point { 5 } else { 0 };
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let run = v
            .offers
            .iter()
            .find(|a| a.server.as_deref() == Some("remote1"))
            .unwrap();
        let mut visit = None;
        let bid = s.quote_offer(run, "remote1", 0, Launch::Now, Some(&mut visit));
        if bank < 7 && !match_point {
            assert!(bid <= 0);
            assert_eq!(p.step().kind, "credit");
            continue;
        }
        assert!(bid > 0);
        let visit = visit.unwrap();
        assert!(visit.access.is_none());
        assert_eq!(visit.displaces_score, match_point);
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        if match_point {
            continue;
        }
        for _ in 0..100 {
            if p.game
                .corp
                .discard
                .iter()
                .any(|c| Some(c.id) == id("reboot_the_sisters").ok())
            {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if p
                .observe()
                .offers
                .iter()
                .any(|a| a.kind == "select" && a.id == id("reboot_fetal_ai").ok())
            {
                p.choose(|a| a.kind == "select" && a.id == id("reboot_fetal_ai").ok());
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.runner.credits, 0);
        assert!(
            p.game
                .corp
                .discard
                .iter()
                .any(|c| Some(c.id) == id("reboot_the_sisters").ok())
        );
        assert_eq!(Some(p.game.corp.deck[0].id), id("reboot_fetal_ai").ok());
    }
}

#[test]
fn prepare_removal_of_a_visible_withdrawal_defense_without_a_decklist() {
    for (bank, clicks, uses) in [(3, 3, 2), (5, 2, 1), (7, 1, 0), (3, 1, 0)] {
        let mut p = access_position(json!({
            "clicks":clicks, "rig":["magnum_opus"],
            "runner":{"credits":bank,"hand":["inti","inti","inti"]},
            "corp":{"credits":8,"hand":[]},
            "servers":[
                {"id":"rd","ice":[{"id":"reboot_monarch","rezzed":true}]},
                {"id":"remote1","ice":[{"id":"reboot_mastiff","rezzed":true}],"root":[
                    {"id":"nisei_mk_ii","counters":{"advancement":1}},
                    {"id":"reboot_the_sisters","rezzed":true}
                ]}
            ]
        }));
        p.own = registered("spar-shaper");
        p.practice = false;
        p.game.runner.deck.clear();
        p.game.corp.points = 5;
        let state = (bank, clicks);
        for _ in 0..uses {
            let a = p.step();
            assert_eq!(
                (a.kind, a.id),
                (OfferKind::Ability, Some(id("magnum_opus").unwrap())),
                "{state:?} {:?} {:?}",
                a.kind,
                a.server
            );
            settle(&mut p);
        }
        let a = p.step();
        assert_eq!(
            a.server.as_deref(),
            Some("remote1"),
            "{state:?} {:?} {:?}",
            a.kind,
            a.id
        );
        for _ in 0..100 {
            if p.game.phase == Phase::Action {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if p
                .observe()
                .offers
                .iter()
                .any(|a| a.kind == "select" && a.id == id("nisei_mk_ii").ok())
            {
                p.choose(|a| a.kind == "select" && a.id == id("nisei_mk_ii").ok());
            } else {
                p.pass();
            }
        }
        assert_eq!(
            Some(p.game.corp.deck[0].id),
            id("nisei_mk_ii").ok(),
            "{state:?}"
        );
        assert_eq!(
            p.game
                .corp
                .discard
                .iter()
                .any(|p| Some(p.id) == id("reboot_the_sisters").ok()),
            bank + uses * 2 >= 7,
            "{state:?}"
        );
    }
}
