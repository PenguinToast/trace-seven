//! tests/ai/runnerEngines.test.ts. Use the seat's actual installation state
//! and spent once-per-turn flags in place of reconstructing them in AI memory.
use super::super::allocation::{attack, inspect as as_seat};
use super::*;
use trace7_rules::Side::Corp;

fn piece(p: &Pilot, name: &str) -> bool {
    p.game.rig.iter().any(|r| r.id == print(name))
}

#[test]
fn preserve_the_only_reset_when_the_heap_can_replenish_a_depleted_stack() {
    for depleted in [false, true] {
        let mut p = access_position(json!({
            "clicks":0, "runner":{"credits":6,
                "hand":["levy_ar_lab_access","sure_gamble","sure_gamble","sure_gamble","sure_gamble","sure_gamble"],
                "discard":["dirty_laundry","medium"]}
        }));
        if depleted {
            p.game.runner.deck.truncate(2);
        }
        p.apply(trace7_rules::Action::EndTurn);
        settle(&mut p);
        let retained = p
            .game
            .runner
            .hand
            .iter()
            .any(|p| p.id == print("levy_ar_lab_access"));
        assert_eq!(retained, depleted);
    }
}

#[test]
fn spare_memory_funds_each_active_copy_on_the_next_turn() {
    for (extra, expected) in [(false, 2), (true, 0)] {
        let mut rig = vec!["magnum_opus", "data_folding", "data_folding"];
        if extra {
            rig.push("corroder");
        }
        let p = access_position(json!({
          "rig":rig,
          "runner":{"identity":"kate_mac_mccaffrey_digital_tinker","credits":12,"hand":["data_folding"]}
        }));
        inspect(&p, |s| {
            assert_eq!(s.rebuild_cash(0, 0, 1), expected);
            let t = print("data_folding");
            assert_eq!(s.stacks_engine(t, definition(t).unwrap()), !extra);
        });
    }
}

#[test]
fn pay_for_a_large_draw_only_when_new_purchases_stay_funded() {
    for cash in [6, 8] {
        let mut p = access_position(json!({
            "clicks":3, "runner":{"credits":cash,
                "hand":["quality_time","cerberus_lady_h1","stimhack","scavenge"]},
            "rig":["magnum_opus"]
        }));
        p.own = list(json!({"quality_time":1,"cerberus_lady_h1":1,"stimhack":1,
            "scavenge":1,"magnum_opus":1,"sure_gamble":8}));
        let first = step(&mut p);
        if cash == 8 {
            assert_eq!(first.id, Some(print("quality_time")), "{first:?}");
            assert_eq!(step(&mut p).id, Some(print("sure_gamble")));
            assert_eq!(p.game.runner.credits, 9);
        } else {
            assert_ne!(first.id, Some(print("quality_time")));
        }
    }
}

#[test]
fn enable_link_income_before_buying_independent_copies() {
    let mut p = access_position(json!({
        "runner":{"identity":"kate_mac_mccaffrey_digital_tinker","hand":["underworld_contact","dyson_mem_chip","underworld_contact","dyson_mem_chip","dyson_mem_chip"]},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    for name in ["dyson_mem_chip", "underworld_contact", "underworld_contact"] {
        let next = p.step();
        assert_eq!(next.id, Some(print(name)), "{next:?}");
        settle(&mut p);
    }
    assert_eq!(as_seat(&mut p, Runner, |s| s.rebuild_cash(0, 0, 1)), 2);
}

#[test]
fn refund_a_recurrent_click_loss_after_installing_the_draw_engine() {
    let mut p = access_position(json!({
        "runner":{"hand":["adjusted_chronotype","wyldside","wyldside","wyldside","adjusted_chronotype"]},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    for name in ["wyldside", "adjusted_chronotype"] {
        let next = p.step();
        assert_eq!(next.id, Some(print(name)), "{next:?}");
        settle(&mut p);
    }
}

#[test]
fn take_a_fresh_discounted_access_engine_from_the_first_program_revealed() {
    for installed in [false, true] {
        let rig = if installed { vec!["conduit"] } else { vec![] };
        let mut p = access_position(json!({
            "runner":{"credits":8,"hand":["spark_of_inspiration"],"deck":["diesel","conduit"]},
            "rig":rig
        }));
        p.choose(|a| a.kind == "play" && a.id == Some(print("spark_of_inspiration")));
        settle(&mut p);
        assert!(piece(&p, "conduit"));
        assert_eq!(p.game.rig.len(), 1);
    }
}

#[test]
fn buy_an_access_engine_when_the_host_offers_its_stored_copy() {
    let mut p = access_position(json!({
        "runner":{"credits":9,"hand":["r_d_interface"]},
        "rig":["the_supplier"]
    }));
    p.choose(|a| a.kind == "ability" && a.id == Some(print("the_supplier")));
    settle(&mut p);
    assert!(!piece(&p, "r_d_interface"));
    p.game.manual_windows = [true; 2];
    p.game.serial += 2;
    p.game.phase = Phase::Start;
    settle(&mut p);
    assert!(piece(&p, "r_d_interface"));
    assert_eq!(p.game.runner.credits, 7);
}

#[test]
fn a_run_install_reserves_the_break_before_buying_another_access() {
    for cash in [5, 6] {
        let mut p = access_position(json!({
            "runner":{"credits":cash,"hand":["r_d_interface","sure_gamble"]},
            "rig":["masterwork_v37","corroder"],
            "servers":[{"id":"rd","ice":["ice_wall"]}]
        }));
        attack(&mut p, "rd");
        assert_eq!(piece(&p, "r_d_interface"), cash == 6);
        assert!(!p.game.this_turn.successful.is_empty());
    }
}

#[test]
fn passing_the_first_ice_buys_the_breaker_for_the_inner_ice() {
    let mut p = access_position(json!({
        "runner":{"identity":"khan_savvy_skiptracer","credits":8,
                  "hand":["corroder","gordian_blade","sure_gamble"]},
        "rig":["corroder"],
        "servers":[{"id":"rd","ice":["enigma","ice_wall"]}]
    }));
    attack(&mut p, "rd");
    assert!(piece(&p, "gordian_blade"));
    assert!(!p.game.this_turn.successful.is_empty());
}

fn hold_top(p: &mut Pilot) {
    let mut held = p.game.runner.deck.remove(0);
    held.host = Some(p.game.rig[0].uid);
    held.faceup = true;
    p.game.hosted.push(held);
}

#[test]
fn bling_supplies_a_free_card_only_when_there_is_time_to_use_it() {
    for (clicks, deck, take) in [(1, 2, false), (2, 1, false), (2, 2, true)] {
        let mut p = access_position(json!({
            "clicks":clicks, "runner":{"hand":["bookmark"],"deck":["sure_gamble"]},
            "rig":["bling"]
        }));
        p.game.runner.deck.truncate(deck);
        p.choose(|a| a.kind == "play" && a.id == Some(print("bookmark")));
        settle(&mut p);
        assert_eq!(p.game.hosted.len(), usize::from(take));
        assert!(p.game.runner.hand.is_empty());
        if take {
            p.choose(|a| a.kind == "play" && a.id == Some(print("sure_gamble")));
            settle(&mut p);
            assert!(p.game.hosted.is_empty());
        }
    }
}

#[test]
fn bling_supplies_the_breaker_after_the_first_ice_without_a_grip_card() {
    // One to pass Ice Wall, three for the discounted decoder and one
    // per remaining row. Enigma's click loss still matters on this run.
    for (inner, cash, buy) in [
        ("quandary", 4, false),
        ("quandary", 5, true),
        ("enigma", 5, false),
        ("enigma", 6, true),
    ] {
        let mut p = access_position(json!({
            "runner":{"identity":"khan_savvy_skiptracer","credits":cash,
                      "hand":[],"deck":["gordian_blade"]},
            "rig":["bling","corroder"],
            "servers":[{"id":"rd","ice":[inner,"ice_wall"]}]
        }));
        hold_top(&mut p);
        inspect(&p, |s| {
            let rows = s.breaks_needed(&s.server("rd").ice[0]);
            assert_eq!(rows, if inner == "enigma" { 2 } else { 1 });
        });
        attack(&mut p, "rd");
        assert_eq!(piece(&p, "gordian_blade"), buy, "{inner} at {cash}");
        assert_eq!(
            !p.game.this_turn.successful.is_empty(),
            buy,
            "{inner} at {cash}"
        );
        assert!(p.game.runner.hand.is_empty());
    }
}

#[test]
fn bling_supplies_a_first_tag_connection_without_spending_the_last_cover_card() {
    for size in [3, 4] {
        let mut hand = vec!["sure_gamble"; size - 1];
        hand.push("eru_ayase_pessoa");
        let mut p = access_position(json!({
            "clicks":1, "corp":{"credits":8,"hand":["end_of_the_line"]},
            "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer",
                     "credits":3,"hand":hand,"deck":["eru_ayase_pessoa"]},
            "rig":["bling","friend_of_a_friend"]
        }));
        hold_top(&mut p);
        let held = p.game.hosted[0].uid;
        p.opponent = list(json!({"end_of_the_line":1}));
        let safe = size == 4;
        let bid = inspect(&p, |s| s.first_tag_install_bid(3, 0, size as i64));
        assert_eq!(bid > 0, safe);
        p.choose(|a| a.ability_mode == Some("take-tag"));
        settle(&mut p);
        assert_eq!(p.game.rig.iter().any(|p| p.uid == held), safe);
        assert_eq!(p.game.runner.hand.len(), size);
    }
}

#[test]
fn bling_supplies_a_connection_but_ordinary_storage_does_not() {
    for host in ["bling", "the_supplier"] {
        let mut p = access_position(json!({
            "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer",
                      "credits":3,"hand":[],"deck":["eru_ayase_pessoa"]},
            "rig":[host,"friend_of_a_friend"]
        }));
        hold_top(&mut p);
        p.opponent = list(json!({"hedge_fund":8}));
        let bid = inspect(&p, |s| s.first_tag_install_bid(3, 1, 0));
        assert_eq!(bid > 0, host == "bling");
        p.choose(|a| a.ability_mode == Some("take-tag"));
        settle(&mut p);
        assert_eq!(piece(&p, "eru_ayase_pessoa"), host == "bling");
        assert!(p.game.runner.hand.is_empty());
    }
}

#[test]
fn bling_supplies_a_run_reward_but_cannot_absorb_install_damage() {
    for (name, safe) in [("carmen", true), ("wake_implant_v2a_jrj", false)] {
        let mut p = access_position(json!({
            "runner":{"hand":["bahia_bands"],"deck":[name]},
            "rig":["bling"]
        }));
        hold_top(&mut p);
        p.game.runner.deck.clear();
        p.game.runner.tags = 1;
        p.choose(|a| a.kind == "play" && a.id == Some(print("bahia_bands")));
        p.choose(|a| a.mode.as_deref() == Some("archives"));
        settle(&mut p);
        assert_eq!(p.game.runner.tags, 0);
        assert!(p.game.winner.is_none());
        assert_eq!(piece(&p, name), safe);
    }
}

#[test]
fn bling_supplies_the_mid_run_trojan_even_with_an_empty_grip() {
    let mut p = access_position(json!({
        "runner":{"identity":"arissana_rocha_nahu_street_artist","credits":2,"hand":[],"deck":["botulus"]},
        "corp":{"credits":0,"deck":["project_atlas"]},
        "rig":["bling"],
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    hold_top(&mut p);
    p.opponent = list(json!({"project_atlas":1,"hedge_fund":8,"ice_wall":1}));
    attack(&mut p, "rd");
    assert!(piece(&p, "botulus"));
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn bling_supplies_an_emergency_breaker_only_with_enough_for_the_activation_and_break() {
    for cash in [4, 5] {
        let mut p = access_position(json!({
            "clicks":1, "runner":{"credits":cash,"hand":[],"deck":["corroder"]},
            "rig":["bling","savoir_faire"],
            "servers":[{"id":"rd","ice":["ice_wall"]}]
        }));
        hold_top(&mut p);
        attack(&mut p, "rd");
        assert_eq!(piece(&p, "corroder"), cash == 5);
        assert_eq!(!p.game.this_turn.successful.is_empty(), cash == 5);
    }
}

#[test]
fn bling_supplies_an_install_without_borrowing_a_different_hosts_discount() {
    let mut p = access_position(json!({
        "clicks":1, "runner":{"credits":6,"hand":["corroder"],"deck":["snowball"]},
        "rig":["bling","savoir_faire",{"id":"street_peddler","hosted":["snowball","sure_gamble","sure_gamble"]}],
        "servers":[{"id":"rd","ice":["ice_wall"]}]
    }));
    for stored in &mut p.game.hosted {
        stored.faceup = false;
    }
    hold_top(&mut p);
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("rd"));
    for _ in 0..20 {
        if p.game.side == Runner && p.observe().phase == "encounter-ice" {
            break;
        }
        p.pass();
    }
    p.choose(|a| a.kind == "ability" && a.id == Some(print("savoir_faire")));
    let view = p.observe();
    // Savoir-faire can buy Snowball on Bling, but not also pay for
    // its break. Only the copy still on Street Peddler costs three.
    assert!(view.offers.iter().any(|a| a.id == Some(print("snowball"))));
    assert!(
        view.rig
            .iter()
            .any(|p| p.stored.contains(&(print("snowball"), 3)))
    );
    assert_eq!(p.step().id, Some(print("corroder")));
    settle(&mut p);
    assert!(!p.game.this_turn.successful.is_empty());
}

#[test]
fn bling_supplies_either_half_of_a_discounted_purchase() {
    for (hand, held) in [
        ("career_fair", "earthrise_hotel"),
        ("earthrise_hotel", "career_fair"),
    ] {
        let mut p = access_position(json!({
            "clicks":3, "runner":{"credits":9,"hand":[hand],"deck":[held]},
            "rig":["bling"]
        }));
        hold_top(&mut p);
        p.opponent = list(json!({"hedge_fund":8}));
        inspect(&p, |s| {
            let event = s
                .view
                .offers
                .iter()
                .find(|a| a.id == Some(print("career_fair")))
                .unwrap();
            let (i, _) = s.via_discount(rules(event).unwrap(), Some(event)).unwrap();
            assert_eq!(s.view.offers[i].id, Some(print("earthrise_hotel")));
        });
        p.choose(|a| a.id == Some(print("career_fair")));
        settle(&mut p);
        assert!(piece(&p, "earthrise_hotel"));
        assert!(p.game.runner.hand.is_empty());
        assert_eq!(p.game.runner.credits, 8);
    }
}

#[test]
fn collect_new_own_turn_income_after_discard_before_passing() {
    let mut p = access_position(json!({
        "runner":{"credits":7},
        "rig":[{"id":"coalescence","counters":{"power":2}}]
    }));
    p.game.runner.clicks = 0;
    p.game.phase = trace7_rules::Phase::End;
    p.game.rig[0].installed = p.game.serial;
    for expected in [9, 11] {
        assert_eq!(p.step().kind, "ability");
        assert_eq!(p.game.runner.credits, expected);
    }
    assert_eq!(p.pick().kind, "continue");
}

#[test]
fn cash_out_local_viruses_before_passing_priority_even_with_a_full_bank() {
    let mut p = access_position(json!({"runner":{"hand":["cache"]}}));
    p.game.manual_windows = [true; 2];
    p.choose(|a| a.kind == "play" && a.id == Some(print("cache")));
    let credits = p.game.runner.credits;
    let clicks = p.game.runner.clicks;
    for n in 1..=3 {
        assert_eq!(p.game.phase, Phase::Response);
        let gain = p.step();
        assert_eq!(
            (gain.kind.key(), gain.id),
            ("ability", Some(print("cache")))
        );
        assert_eq!(p.game.rig[0].virus, 3 - n);
        assert_eq!(p.game.runner.credits, credits + n);
        assert_eq!(p.game.runner.clicks, clicks);
    }
    assert_eq!(p.step().kind, "continue");
    assert_eq!(p.game.side, Corp);
}

#[test]
fn enable_fresh_counters_before_a_cash_program_can_refill_the_bank() {
    let mut p = access_position(json!({
        "runner":{"credits":7,"hand":["cache","grimoire","cache","surfer","surfer"]}
    }));
    p.game.manual_windows = [true; 2];
    let next = p.step();
    assert_eq!(next.id, Some(print("grimoire")), "{next:?}");
    settle(&mut p);
    let bank = p.game.runner.credits;
    let next = p.step();
    assert_eq!(next.id, Some(print("cache")), "{next:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.credits, bank + 3);

    // A virus subtype alone does not turn extra counters into income.
    let p = access_position(json!({
        "runner":{"credits":7,"hand":["lamprey","grimoire","lamprey","surfer","surfer"]}
    }));
    inspect(&p, |s| {
        let id = print("grimoire");
        assert_eq!(s.virus_support(id, definition(id).unwrap(), 3), None);
    });
}

#[test]
fn a_second_cash_program_earns_its_own_installation_balance() {
    let mut p = access_position(json!({
        "runner":{"credits":3,"hand":["cache","surfer","surfer","surfer","surfer"]},
        "rig":["cache"]
    }));
    p.game.manual_windows = [true; 2];
    let spent = p.game.rig[0].uid;
    let buy = p.step();
    assert_eq!(buy.id, Some(print("cache")));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 5);
    assert!(p.game.rig.iter().any(|tool| tool.uid == spent));
    assert_eq!(
        p.game.rig.iter().filter(|q| q.id == print("cache")).count(),
        2
    );
}

#[test]
fn spend_the_local_counter_and_preserve_the_shared_pool() {
    let mut p = access_position(json!({
        "rig":[{"id":"hivemind","counters":{"virus":2}},{"id":"cache","counters":{"virus":1}}]
    }));
    p.game.phase = Phase::Response;
    let credits = p.game.runner.credits;
    assert_eq!(p.step().id, Some(print("cache")));
    let mut payment = p.observe();
    assert_eq!(payment.offers.len(), 2);
    payment.offers.reverse();
    let chosen = crate::decide(&payment, &p.memory, p.context()).unwrap();
    assert_eq!(payment.offers[chosen.index].id, Some(print("cache")));
    assert_eq!(p.step().id, Some(print("cache")));
    assert_eq!(p.game.runner.credits, credits + 1);
    assert_eq!(p.game.rig[1].virus, 0);
    assert!(
        p.observe()
            .offers
            .iter()
            .any(|a| a.kind == "ability" && a.id == Some(print("cache")))
    );
    assert_eq!(p.step().kind, "continue");
    assert_eq!(p.game.rig[0].virus, 2);
}

#[test]
fn sell_only_the_depleted_copy_then_reinstall_and_cash_it_out_without_a_click() {
    for (outlet, chip) in [
        ("aesops_pawnshop", "clone_chip"),
        ("reboot_aesops_pawnshop", "reboot_clone_chip"),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":1},
            "rig":[outlet,chip,{"id":"imp","counters":{"virus":1}},"cache"]
        }));
        p.game.manual_windows = [true; 2];
        let spent = p.game.rig[3].uid;
        let clicks = p.game.runner.clicks;
        p.game.phase = Phase::Start;
        p.pass();
        p.pass();
        assert_eq!(p.step().id, Some(print("cache")));
        assert!(p.game.runner.discard.iter().any(|q| q.uid == spent));
        assert_eq!(p.game.runner.credits, 4);
        assert_eq!(p.step().id, Some(print(chip)));
        settle(&mut p);
        assert!(p.game.rig.iter().any(|q| q.uid == spent && q.virus == 0));
        assert!(piece(&p, "imp"));
        assert!(piece(&p, outlet));
        assert!(!piece(&p, chip));
        assert_eq!(p.game.runner.credits, 6);
        assert_eq!(p.game.runner.clicks, clicks);
    }
}

#[test]
fn preserve_live_counters_and_decline_an_unfunded_recovery() {
    let mut p = access_position(json!({
        "runner":{"credits":0,"discard":["cache"]},
        "rig":["aesops_pawnshop","clone_chip",{"id":"imp","counters":{"virus":1}}]
    }));
    p.game.manual_windows = [true; 2];
    p.game.phase = Phase::Start;
    p.pass();
    p.pass();
    assert_eq!(p.step().mode.as_deref(), Some("decline"));
    settle(&mut p);
    assert!(piece(&p, "imp"));
    assert!(piece(&p, "clone_chip"));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn a_paid_event_with_two_legal_branches_earns_credits_even_when_options_rotate() {
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":5,"hand":["escher","infiltration"]},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
                   {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
                   {"id":"remote1","root":["pad_campaign"],"ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.opponent = list(json!({"ice_wall":3,"pad_campaign":3}));
    assert_eq!(p.step().id, Some(print("infiltration")));
    let mut prompt = p.observe();
    assert_eq!(prompt.offers.len(), 2);
    assert!(
        prompt
            .offers
            .iter()
            .any(|o| o.mode.as_deref() == Some("expose"))
    );
    prompt.offers.reverse();
    let pick = crate::decide(&prompt, &p.memory, p.context()).unwrap();
    assert_eq!(prompt.offers[pick.index].mode.as_deref(), Some("gain"));
    assert_eq!(p.step().mode.as_deref(), Some("gain"));
    assert_eq!(p.game.runner.credits, 7);
}

#[test]
fn an_extra_install_prefers_a_funded_break_over_relying_on_a_partial_rig() {
    for hand in [
        ["reboot_sage", "reboot_d4v1d", "self_modifying_code"],
        ["reboot_d4v1d", "reboot_sage", "self_modifying_code"],
    ] {
        let mut p = access_position(json!({
            "runner":{"identity":"hayley_kaplan_universal_scholar","hand":hand,"credits":12},
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
                       {"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.game.serial += 2;
        p.opponent = list(json!({"ice_wall":2,"enigma":3}));
        p.choose(|o| o.id == Some(print("self_modifying_code")));
        settle(&mut p);
        assert!(piece(&p, "self_modifying_code"));
        // Reboot Sage costs one MU. After installing it alongside
        // Self-modifying Code, the last unused MU matches Ice Wall.
        // D4v1d cannot break a strength-one guard.
        assert!(piece(&p, "reboot_sage"));
        assert!(!piece(&p, "reboot_d4v1d"));
        let before = p.game.runner.credits;
        attack(&mut p, "rd");
        assert_eq!(p.game.this_turn.successful.servers(), ["rd"]);
        assert_eq!(p.game.runner.credits, before - 2);
    }
}

#[test]
fn encounter_search_pays_for_exact_strength_and_the_break() {
    // Two for the search, three for the program, three counters and
    // one credit for the subroutine.
    for (cash, enough) in [(9, true), (8, false)] {
        let mut p = access_position(json!({
            "runner":{"credits":cash,"identity":"hayley_kaplan_universal_scholar",
                "deck":["atman"],"hand":["sure_gamble"]},
            "rig":["self_modifying_code"],
            "servers":[{"id":"remote1","ice":[{"id":"wall_of_static","rezzed":true}],
                "root":[{"id":"offworld_office","counters":{"advancement":1}}]}]
        }));
        p.own = list(json!({"self_modifying_code":1,"sure_gamble":9,"atman":1}));
        inspect(&p, |s| {
            let plan = s.reactive_route(None, None).unwrap();
            let (quote, _) = plan
                .quote(
                    s,
                    &s.server("remote1").ice[0],
                    "remote1",
                    &Default::default(),
                    &Default::default(),
                )
                .unwrap();
            assert_eq!(quote.total(), 9);
        });
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(piece(&p, "atman"), enough);
        assert_eq!(!p.game.runner.scored.is_empty(), enough);
    }
}

#[test]
fn budget_the_same_exact_strength_when_installing_and_buying_power() {
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":12,"hand":["reboot_atman","self_modifying_code"]},
        "servers":[{"id":"hq","ice":[{"id":"reboot_rototurret","rezzed":true}]}]
    }));
    p.opponent = list(json!({"reboot_rototurret":3,"hedge_fund":9}));
    let expected = print("reboot_atman");
    let rank = |p: &Pilot| {
        inspect(p, |s| {
            let a = s
                .view
                .offers
                .iter()
                .find(|a| a.id == Some(expected))
                .unwrap();
            s.rank(a)
        })
    };
    let funded = rank(&p);
    p.game.runner.credits = 4;
    assert!(rank(&p) < funded);
    p.game.runner.credits = 12;
    assert_eq!(step(&mut p).id, Some(expected));
    let tool = p.game.rig.iter().find(|p| p.id == expected).unwrap();
    assert_eq!(tool.power, 1);
    assert_eq!(p.game.runner.credits, 7);
}

#[test]
fn a_full_rig_can_replace_an_idle_break_tool_but_keeps_the_only_live_answer() {
    for (ice, replace) in [("reboot_rototurret", true), ("wall_of_thorns", false)] {
        let engine = if replace {
            "self_modifying_code"
        } else {
            "magnum_opus"
        };
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"hand":["cache"]},
            "rig":[{"id":"reboot_d4v1d","counters":{"power":3}},"mimic",engine],
            "servers":[{"id":"hq","ice":[{"id":ice,"rezzed":true}]}]
        }));
        p.opponent = list(json!({(ice):1,"hedge_fund":7}));
        let rank = inspect(&p, |s| {
            let a = s
                .view
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == Some(print("cache")))
                .unwrap();
            s.rank(a)
        });
        assert_eq!(rank > 0, replace, "{ice} {rank}");
        if replace {
            // Exercise the second decision even when Smart would accept
            // the first legal installation on the Runner's behalf.
            p.game.runner_state.always_review_programs = true;
            p.choose(|o| o.id == Some(print("cache")) && o.kind == "play");
            assert_eq!(p.step().id, Some(print("reboot_d4v1d")));
            assert!(
                p.observe()
                    .offers
                    .iter()
                    .any(|a| a.id == Some(print(engine)))
            );
            assert_eq!(p.step().mode.as_deref(), Some("decline"));
            settle(&mut p);
            for name in [engine, "mimic", "cache"] {
                assert!(piece(&p, name));
            }
            assert!(!piece(&p, "reboot_d4v1d"));
        }
    }
}

#[test]
fn a_funded_multiaccess_install_can_wait_for_a_draw_and_a_wider_run() {
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"credits":14,"hand":["escher","r_d_interface"],"deck":["the_makers_eye"]}
    }));
    p.opponent = list(json!({"reboot_napd_contract":2, "hedge_fund":6, "ice_wall":2}));
    assert_eq!(step(&mut p).kind, "draw");
    assert_eq!(p.pick().id, Some(print("the_makers_eye")));
    assert_eq!(p.game.runner.credits, 14);
    assert!(!piece(&p, "r_d_interface"));
}

#[test]
fn draw_and_income_belong_to_the_beneficiary_not_the_charging_trigger() {
    let value = |name| crate::runner::draw_priority::engine_value(definition(print(name)).unwrap());
    assert!(value("chop_bot_3000") > value("unregistered_s_w_35"));
    assert!(value("zer0") > value("chop_bot_3000"));
    assert_eq!(value("gorman_drip_v1"), value("ixodidae"));
    assert!(value("gorman_drip_v1") > value("unregistered_s_w_35"));
}

#[test]
fn deploy_and_use_a_repeatable_mill_before_the_corp_is_close_to_empty() {
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"credits":5,"tags":1,"hand":["data_leak_reversal","mimic","mimic","mimic"]},
        "rig":["paparazzi","wireless_net_pavilion"]
    }));
    p.game.this_turn.successful.push("hq".into());
    p.own = list(json!({"data_leak_reversal":3,"paparazzi":3,"wireless_net_pavilion":3}));
    p.opponent = list(json!({"hedge_fund":8}));
    let left = p.game.corp.deck.len();
    assert!(left > 3);
    let deploy = step(&mut p);
    assert!(piece(&p, "data_leak_reversal"), "{deploy:?}");
    let use_it = step(&mut p);
    assert_eq!(p.game.corp.deck.len(), left - 1, "{use_it:?}");
}

#[test]
fn defend_a_tagged_mill_or_exhaust_the_corp_first() {
    let mut p = access_position(
        json!({"runner":{"hand":["wireless_net_pavilion"]},"rig":["data_leak_reversal","paparazzi"]}),
    );
    p.game.this_turn.successful.push("hq".into());
    p.own = list(json!({"data_leak_reversal":3,"paparazzi":3,"wireless_net_pavilion":3}));
    p.opponent = list(json!({"hedge_fund":8}));
    assert_eq!(p.pick().id, Some(print("wireless_net_pavilion")));
    p.game.corp.deck.truncate(usize::from(p.game.runner.clicks));
    assert_eq!(p.pick().id, Some(print("data_leak_reversal")));
}

#[test]
fn retrieve_both_viruses_even_with_a_duplicate_and_an_income_event_available() {
    let mut p = access_position(
        json!({"runner":{"identity":"noise_hacker_extraordinaire","hand":["deja_vu"],"discard":["cache","imp","sure_gamble"]},"rig":["aesops_pawnshop",{"id":"cache","counters":{"virus":3}}]}),
    );
    p.own = list(json!({"aesops_pawnshop":3,"cache":3,"imp":3,"deja_vu":3}));
    let cards: Vec<_> = p
        .game
        .runner
        .discard
        .iter()
        .filter(|q| q.id.card().has_subtype("virus"))
        .map(|q| q.uid)
        .collect();
    assert_eq!(cards.len(), 2);
    p.choose(|a| a.id == Some(print("deja_vu")));
    settle(&mut p);
    for uid in cards {
        assert!(p.game.runner.hand.iter().any(|q| q.uid == uid))
    }
}

#[test]
fn both_seats_price_the_first_code_gate_and_its_expiry() {
    let mut p = access_position(
        json!({"runner":{"identity":"rielle_kit_peddler_transhuman","hand":["lockpick"]},"rig":[{"id":"lockpick","counters":{"credit":1}},"refractor"],"servers":[{"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]}]}),
    );
    p.opponent = list(json!({"refractor":2}));
    assert!(!as_seat(&mut p, Corp, |s| s.defense_at("rd", 0).1));
    p.opponent = list(json!({"wall_of_static":1}));
    assert_ne!(inspect(&p, |s| s.run("rd", 0)), 0);
    attack(&mut p, "rd");
    assert!(p.observe().runner.encountered);
    p.choose(|a| a.id == Some(print("lockpick")));
    settle(&mut p);
    assert_eq!(inspect(&p, |s| s.run("rd", 0)), 0);
}

#[test]
fn a_full_grip_cannot_cover_an_ambush_and_a_discard_breaker() {
    for rezzed in [false, true] {
        let mut p = access_position(
            json!({"corp":{"identity":"jinteki_personal_evolution","scored":[{"id":"house_of_knives","counters":{"agenda":1}}]},"runner":{"hand":vec!["sure_gamble";5]},"rig":["faust"],"servers":[{"id":"rd","ice":[{"id":"komainu","rezzed":rezzed}]}]}),
        );
        p.opponent = list(json!({"komainu":2,"house_of_knives":1,"hedge_fund":8}));
        let score = inspect(&p, |s| s.run("rd", 0));
        assert!(score < 0, "rezzed={rezzed} score={score}");
    }
}

#[test]
fn a_stealth_pump_needs_compatible_funding() {
    for silencer in [false, true] {
        let mut p = access_position(
            json!({"rig":if silencer{json!(["dagger",{"id":"lockpick","counters":{"credit":1}},{"id":"silencer","counters":{"credit":1}}])}else{json!(["dagger",{"id":"lockpick","counters":{"credit":1}}])},"servers":[{"id":"rd","ice":[{"id":"guard","rezzed":true}]}]}),
        );
        p.opponent = list(json!({"dagger":1}));
        assert_eq!(
            as_seat(&mut p, Corp, |s| s.defense_at("rd", 0).1),
            !silencer
        );
    }
}

fn keep_temporary(heap: bool) {
    let mut p = access_position(
        json!({"runner":{"identity":if heap{"exile_streethawk"}else{"chaos_theory_wunderkind"},"credits":3,"hand":["test_run","scavenge"],"deck":["magnum_opus","datasucker"],"discard":if heap{vec!["magnum_opus"]}else{vec![]}},"rig":["corroder"]}),
    );
    p.own = list(
        json!({"sure_gamble":8,"test_run":1,"scavenge":1,"magnum_opus":if heap{2}else{1},"corroder":1,"datasucker":1}),
    );
    // The last card added starts on top, before either heap installation.
    p.game.runner.deck.swap(0, 1);
    let uid = if heap {
        &p.game.runner.discard
    } else {
        &p.game.runner.deck
    }
    .iter()
    .find(|q| q.id == print("magnum_opus"))
    .unwrap()
    .uid;
    let original = |p: &Pilot| p.game.rig.iter().any(|q| q.uid == uid);
    assert_eq!(step(&mut p).id, Some(print("test_run")));
    assert!(original(&p));
    assert!(
        p.game
            .runner_state
            .return_programs
            .iter()
            .any(|&(_, u)| u == uid)
    );
    assert_eq!(step(&mut p).id, Some(print("scavenge")));
    assert!(
        !p.game
            .runner_state
            .return_programs
            .iter()
            .any(|&(_, u)| u == uid)
    );
    let serial = p.game.serial;
    for _ in 0..30 {
        if p.game.serial != serial {
            break;
        }
        if p.game.runner.clicks > 0 && p.game.phase == Phase::Action {
            p.choose(|a| a.kind == "credit");
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass()
        } else {
            p.step();
        }
    }
    assert!(p.game.serial > serial);
    assert!(original(&p) && piece(&p, "corroder"));
}
#[test]
fn keep_the_same_stack_program_through_turn_end() {
    keep_temporary(false)
}
#[test]
fn keep_the_same_heap_program_through_turn_end() {
    keep_temporary(true)
}

#[test]
fn a_discounted_identity_search_can_keep_a_program_even_with_an_empty_rig() {
    let identity = "kabonesa_wu_netspace_thrillseeker";
    for (cash, clicks) in [(3, 2), (3, 4), (4, 1), (4, 4)] {
        let mut p = access_position(json!({"clicks":clicks,"runner":{"identity":identity,
            "credits":cash,"hand":["scavenge"],"deck":["magnum_opus","datasucker"]}}));
        p.own = list(json!({"sure_gamble":8,"scavenge":1,"magnum_opus":1,"datasucker":1}));
        if clicks < 2 + i64::from(cash < 4) {
            assert_ne!(p.pick().id, Some(print(identity)));
            continue;
        }
        if cash < 4 {
            assert_eq!(step(&mut p).kind, "credit");
        }
        assert_eq!(step(&mut p).id, Some(print(identity)));
        assert!(piece(&p, "magnum_opus"));
        assert_eq!(p.game.runner.credits, 0);
        assert!(p.observe().rig[0].expires_after_discard);
        assert_eq!(step(&mut p).id, Some(print("scavenge")));
        assert!(piece(&p, "magnum_opus"));
        assert!(!p.observe().rig[0].expires_after_discard);
    }
}

#[test]
fn do_not_tutor_a_self_reinstall_when_a_copy_is_held_or_can_be_exiled() {
    let identity = "kabonesa_wu_netspace_thrillseeker";
    for in_grip in [false, true] {
        let mut hand = vec!["scavenge"];
        if in_grip {
            hand.push("magnum_opus");
        }
        let corp = if in_grip {
            "the_syndicate_profit_over_principle"
        } else {
            "skorpios_defense_systems_persuasive_power"
        };
        let mut p = access_position(
            json!({"clicks":3,"corp":{"identity":corp},"runner":{"identity":identity,"credits":5,"hand":hand,"deck":["magnum_opus"]}}),
        );
        p.own = list(json!({"sure_gamble":8,"scavenge":1,"magnum_opus":1+u16::from(in_grip)}));
        let chosen = p.pick();
        assert_ne!(chosen.id, Some(print(identity)));
        if in_grip {
            assert_eq!(chosen.id, Some(print("magnum_opus")));
        }
    }
}

#[test]
fn temporary_income_waits_for_a_long_enough_turn() {
    for clicks in [1, 4] {
        let mut p = access_position(
            json!({"clicks":clicks,"runner":{"identity":"chaos_theory_wunderkind","credits":3,"hand":["test_run"],"deck":["magnum_opus","scavenge"]}}),
        );
        p.own = list(json!({"sure_gamble":8,"magnum_opus":1,"test_run":1,"scavenge":1}));
        assert_eq!(p.pick().id == Some(print("test_run")), clicks == 4);
    }
}

#[test]
fn spend_on_workshop_before_the_rez_reset_only_once() {
    let mut p = access_position(
        json!({"runner":{"identity":"nasir_meidan_cyber_explorer"},"rig":[{"id":"personal_workshop","hosted":["the_toolbox"]}],"servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]}]}),
    );
    p.game.hosted[0].power = 9;
    p.opponent = list(json!({"ice_wall":1}));
    for expected in [1, 4] {
        p.game.runner.credits = 4;
        p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("hq"));
        for _ in 0..50 {
            if p.game.phase == Phase::Action {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.phase, Phase::Action);
        assert_eq!(p.game.hosted[0].power, 5);
        assert_eq!(p.game.runner.credits, expected);
    }
}

#[test]
fn stretch_one_power_over_two_subroutines_then_reinstall_the_depleted_program() {
    let mut p = access_position(
        json!({"runner":{"identity":"chaos_theory_wunderkind","credits":6,"hand":["scavenge"]},"rig":[{"id":"overmind","counters":{"power":1}},"e3_feedback_implants"],"servers":[{"id":"hq","ice":[{"id":"wall_of_thorns","rezzed":true}]}]}),
    );
    p.own = list(json!({"overmind":1,"sure_gamble":8,"e3_feedback_implants":1,"scavenge":1}));
    let quote = inspect(&p, |s| {
        let layers = &s.server("hq").ice;
        let q = s
            .allocation(layers.iter(), 0, None)
            .unwrap()
            .layer(&layers[0])
            .unwrap()
            .unwrap();
        (q.price.credits, q.power)
    });
    assert_eq!(quote, (6, 1));
    let uid = p
        .game
        .rig
        .iter()
        .find(|r| r.id == print("overmind"))
        .unwrap()
        .uid;
    let power = |p: &Pilot| p.game.rig.iter().find(|r| r.uid == uid).unwrap().power;
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("hq"));
    let mut fully_broken = false;
    for _ in 0..40 {
        if p.game.phase == Phase::Action || p.game.winner.is_some() {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else if p.game.actions().contains(&Action::Continue) {
            p.pass()
        } else {
            p.apply(p.game.actions().remove(0))
        }
        fully_broken |= p.game.run.as_ref().is_some_and(|run| {
            run.subs.len() == 2 && run.subs.iter().all(|row| row.broken && !row.fired)
        });
    }
    assert!(fully_broken);
    assert!(p.game.run.is_none());
    assert!(p.game.winner.is_none());
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(power(&p), 0);
    assert_eq!(step(&mut p).id, Some(print("scavenge")));
    assert_eq!(power(&p), 4);
}

#[test]
fn tutor_for_repeatable_income_then_use_the_last_click() {
    for window in [Phase::Action, Phase::Response] {
        let mut p = access_position(
            json!({"clicks":1,"runner":{"credits":7,"deck":["magnum_opus","corroder","reboot_nerve_agent"]},"rig":["self_modifying_code"]}),
        );
        p.own = list(
            json!({"self_modifying_code":1,"magnum_opus":1,"corroder":1,"reboot_nerve_agent":1,"sure_gamble":8}),
        );
        let uid = p
            .game
            .runner
            .deck
            .iter()
            .find(|q| q.id == print("magnum_opus"))
            .unwrap()
            .uid;
        p.game.phase = Phase::Response;
        if window == Phase::Action {
            p.game.combine().unwrap();
        }
        for _ in 0..5 {
            if p.game.runner.clicks == 0 {
                break;
            }
            step(&mut p);
        }
        assert!(p.game.rig.iter().any(|q| q.uid == uid));
        assert_eq!(p.game.runner.credits, 2);
    }
}

#[test]
fn turn_a_stack_discount_into_a_way_through_the_wall() {
    let mut p = access_position(json!({
        "runner":{"credits":5,"hand":["the_price","surfer","surfer","surfer"],
            "deck":["surfer","surfer","unity","corroder"]},
        "corp":{"hand":["offworld_office"]},
        "servers":[
           {"id":"hq","ice":["wall_of_static"]},
           {"id":"rd","ice":["wall_of_static"]}
        ]
    }));
    p.opponent = List::from([
        (print("wall_of_static"), 3),
        (print("offworld_office"), 2),
        (print("hedge_fund"), 8),
    ]);
    for card in p.game.runner.hand.iter().chain(&p.game.runner.deck) {
        *p.own.entry(card.id).or_default() += 1;
    }
    // The decision to play uses counts, before seeing the top cards.
    p.game.runner.deck.reverse();
    assert_eq!(p.pick().id, Some(print("the_price")));
    p.game.runner.deck.reverse();
    let event = step(&mut p);
    assert_eq!(event.id, Some(print("the_price")), "{event:?}");
    assert!(piece(&p, "corroder"));
}

#[test]
fn only_take_a_second_install_if_both_working_programs_fit() {
    for room in [false, true] {
        let mut p = access_position(
            json!({"runner":{"identity":"hayley_kaplan_universal_scholar","hand":["reboot_hyperdriver","cache"]},"rig":if room{vec!["corroder","akamatsu_mem_chip"]}else{vec!["corroder"]}}),
        );
        p.game.serial += 2;
        p.opponent = list(json!({"ice_wall":3}));
        p.choose(|a| a.id == Some(print("cache")));
        settle(&mut p);
        assert!(piece(&p, "cache") && piece(&p, "corroder"));
        assert_eq!(piece(&p, "reboot_hyperdriver"), room);
    }
}

#[test]
fn grow_access_before_a_blind_breach_but_take_a_visible_win_first() {
    for winning in [false, true] {
        let setup = if winning {
            json!({
                "runner": {
                    "credits": 12, "hand": ["medium", "medium", "medium"],
                    "scored": ["offworld_office", "offworld_office"]
                },
                "corp": { "discard": ["offworld_office"] }
            })
        } else {
            json!({
                "runner": { "credits": 12, "hand": ["medium", "medium", "medium"] },
                "corp": { "deck": ["hedge_fund", "offworld_office"] }
            })
        };
        let mut p = access_position(setup);
        p.opponent = list(json!({"hedge_fund": 9, "offworld_office": 3}));
        let offer = step(&mut p);
        if winning {
            assert_eq!(offer.server.as_deref(), Some("archives"), "{offer:?}");
            assert!(p.game.winner.is_some());
        } else {
            assert_eq!(offer.id, Some(print("medium")), "{offer:?}");
            assert!(piece(&p, "medium"));
            let next = step(&mut p);
            assert_ne!(next.id, Some(print("medium")), "{next:?}");
        }
    }
}

#[test]
fn install_the_success_reward_while_there_is_time_to_collect_it() {
    let mut p = access_position(json!({
        "clicks": 2,
        "runner": { "credits": 12, "hand": vec!["desperado"; 5] },
        "corp": { "deck": ["hedge_fund", "offworld_office"] }
    }));
    p.opponent = list(json!({"hedge_fund": 9, "offworld_office": 1}));
    assert_eq!(step(&mut p).id, Some(print("desperado")));
    let cash = p.game.runner.credits;
    let run = step(&mut p);
    assert_eq!(run.server.as_deref(), Some("rd"), "{run:?}");
    assert_eq!(p.game.runner.credits, cash + 1);
}

#[test]
fn buy_an_alternative_route_when_hq_is_closed() {
    let mut p = access_position(json!({
        "clicks": 2,
        "runner": { "credits": 12, "hand": vec!["sneakdoor_beta"; 4] },
        "corp": { "hand": ["offworld_office"] },
        "servers": [
            {"id": "hq", "ice": ["vanilla"]},
            {"id": "rd", "ice": ["vanilla"]}
        ]
    }));
    p.opponent = list(json!({"hedge_fund": 8, "offworld_office": 1, "vanilla": 2}));
    assert_eq!(step(&mut p).id, Some(print("sneakdoor_beta")));
    let attack = step(&mut p);
    assert_eq!(
        (attack.kind.key(), attack.id),
        ("ability", Some(print("sneakdoor_beta"))),
        "{attack:?}"
    );
    assert_eq!(p.game.runner.scored[0].id, print("offworld_office"));
}

#[test]
fn buy_a_breach_payout_only_with_a_profitable_assignment() {
    let make = |ice: &[&str], draw: &str| {
        let mut p = access_position(json!({
            "runner":{"credits":5,"hand":["security_testing","security_testing","security_testing"],
                      "deck":[draw,draw,draw]},
            "corp":{"credits":5,"hand":["hedge_fund"],"deck":["offworld_office","hedge_fund"]},
            "servers":[
                {"id":"rd","ice":["vanilla"]},
                {"id":"hq","ice":["vanilla"]},
                {"id":"archives","ice":ice}
            ]
        }));
        p.opponent = list(json!({"hedge_fund":8, "offworld_office":3, "vanilla":3}));
        p
    };
    // The first assignment is next turn. Inspect the extra card first,
    // but keep the profitable installation before this turn ends.
    for can_collect in [true, false] {
        let mut p = make(if can_collect { &[] } else { &["vanilla"] }, "femme_fatale");
        if can_collect {
            assert_eq!(step(&mut p).kind, "draw");
        } else {
            assert_ne!(p.pick().id, Some(print("security_testing")));
            p.choose(|a| a.kind == "draw");
            settle(&mut p);
        }
        for _ in 0..3 {
            step(&mut p);
        }
        assert_eq!(piece(&p, "security_testing"), can_collect);
    }
    // Immediate income on both refills beats a delayed payout.
    let mut p = make(&[], "sure_gamble");
    for _ in 0..2 {
        assert_eq!(step(&mut p).kind, "draw");
        assert_eq!(step(&mut p).id, Some(print("sure_gamble")));
    }
    assert_eq!(p.game.runner.credits, 13);
}

#[test]
fn a_guarded_single_access_gains_urgency_if_the_rez_is_out_of_reach() {
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":5,"hand":vec!["disrupter";3]},
        "corp":{"credits":5,"hand":["hedge_fund"],"deck":["offworld_office","hedge_fund"]},
        "servers":[{"id":"rd","ice":[{"id":"bastion","rezzed":false}]}]
    }));
    p.opponent = list(json!({"offworld_office":3,"hedge_fund":8,"bastion":3}));
    let urgency = |p: &Pilot, width| {
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        s.opportune_breach(s.server("rd"), width)
    };
    assert!(!urgency(&p, 1));
    assert!(urgency(&p, 2));
    p.game.corp.credits = 1;
    assert!(urgency(&p, 1));
}

#[test]
fn replace_surplus_income_with_a_heap_breaker_to_use_installed_multiaccess() {
    let mut p = access_position(json!({
        "runner":{"identity":"reboot_exile_streethawk","credits":24,
            "hand":["scavenge","reboot_overmind","sure_gamble","sure_gamble"],
            "discard":["reboot_ninja","corroder"]},
        "rig":["magnum_opus","reboot_zu_13_key_master","r_d_interface"],
        "servers":[{"id":"rd","ice":[{"id":"yagura","rezzed":true},{"id":"reboot_neural_katana","rezzed":true},{"id":"reboot_tsurugi","rezzed":true}]}]
    }));
    assert_eq!(step(&mut p).id, Some(print("scavenge")));
    assert!(p.game.rig.iter().any(|c| c.id == print("reboot_ninja")));
    assert!(
        p.game
            .rig
            .iter()
            .any(|c| c.id == print("reboot_zu_13_key_master"))
    );
}

#[test]
fn keep_a_temporary_breaker_that_opens_a_central_after_income_is_online() {
    for by_identity in [false, true] {
        let identity = if by_identity {
            "kabonesa_wu_netspace_thrillseeker"
        } else {
            "chaos_theory_wunderkind"
        };
        let mut hand = vec!["scavenge"];
        if !by_identity {
            hand.insert(0, "test_run");
        }
        let mut p = access_position(json!({
            "runner":{"identity":identity,"credits":8,
                "hand":hand,"deck":["magnum_opus","gordian_blade"]},
            "rig":["magnum_opus"],
            "servers":[{"id":"rd","ice":["enigma"]}]
        }));
        p.own = list(json!({"scavenge":1,"magnum_opus":2,"gordian_blade":1,"sure_gamble":8}));
        if !by_identity {
            p.own.insert(print("test_run"), 1);
        }
        assert_eq!(
            step(&mut p).id,
            Some(print(if by_identity { identity } else { "test_run" }))
        );
        assert!(piece(&p, "gordian_blade"), "{identity} {:#?}", p.game.rig);
        assert_eq!(step(&mut p).id, Some(print("scavenge")));
        assert!(piece(&p, "gordian_blade") && piece(&p, "magnum_opus"));
        assert!(
            !p.observe()
                .rig
                .iter()
                .any(|tool| tool.returns_to_stack || tool.expires_after_discard)
        );
    }
}

#[test]
fn build_a_second_deposit_unless_the_pool_needs_an_early_withdrawal() {
    for (credits, stored, expected) in [(4, 3, "load"), (1, 3, "take"), (4, 6, "take")] {
        let p = access_position(json!({
            "runner":{"credits":credits},
            "rig":[{"id":"kati_jones","counters":{"credit":stored}}]
        }));
        inspect(&p, |s| {
            let best = s
                .view
                .offers
                .iter()
                .filter(|a| a.kind == "ability" && a.id == Some(print("kati_jones")))
                .max_by_key(|a| s.rank(a))
                .unwrap();
            assert_eq!(best.ability_mode, Some(expected));
        });
    }
}

#[test]
fn stage_an_unaffordable_install_instead_of_another_copy_of_a_working_tool() {
    let mut p = access_position(json!({
        "runner":{"identity":"nasir_meidan_cyber_explorer","credits":3,
                  "hand":["corroder","the_toolbox"]},
        "rig":["personal_workshop","corroder"]
    }));
    p.opponent = list(json!({"ice_wall":1}));
    inspect(&p, |s| {
        let offers = &s.view.offers;
        let host = offers
            .iter()
            .find(|a| a.ability_mode == Some("host"))
            .unwrap();
        assert!(s.rank(host) > s.rank(offers.iter().find(|a| a.kind == "credit").unwrap()));
    });
    p.choose(|a| a.ability_mode == Some("host"));
    settle(&mut p);
    assert!(
        p.game
            .hosted
            .iter()
            .any(|p| p.id == print("the_toolbox") && p.power > 0)
    );
}

#[test]
fn price_finite_coverage_from_memory_after_installation() {
    let estimate = |rig: Value| {
        let p = access_position(json!({
            "runner":{"identity":"kate_mac_mccaffrey_digital_tinker","credits":9,"hand":["overmind"]},
            "rig":rig,
            "servers":[{"id":"rd","ice":["wall_of_static"]}]
        }));
        inspect(&p, |s| {
            let a = s
                .view
                .offers
                .iter()
                .find(|o| o.id == Some(print("overmind")) && o.kind == "play")
                .unwrap();
            let site = s.server("rd");
            let tool = s.grip_install(print("overmind")).program(site);
            (s.rank(a), s.breaker_price(&tool, &site.ice[0]).is_some())
        })
    };
    let ready = estimate(json!(["magnum_opus"]));
    let empty = estimate(json!(["magnum_opus", "mimic"]));
    assert!(ready.0 > empty.0 && ready.1 && !empty.1);
}

#[test]
fn fund_a_missing_repeatable_income_program_before_spending_on_accessories() {
    let mut p = access_position(json!({
        "runner":{"identity":"chaos_theory_wunderkind","credits":4,
                  "hand":["magnum_opus","sahasrara","clone_chip","sahasrara"]},
        "servers":[{"id":"rd","ice":["enigma"]},{"id":"hq","ice":["ice_wall"]}]
    }));
    p.opponent = list(json!({"enigma":1,"ice_wall":1}));
    assert_eq!(step(&mut p).kind, "credit");
    assert_eq!(step(&mut p).id, Some(print("magnum_opus")));
    inspect(&p, |s| assert!(s.income_purchase().is_none()));
}

#[test]
fn price_a_stealth_killer_before_installation_using_compatible_unspent_credits() {
    let price = |source: &str, balance: i64| {
        let mut p = access_position(json!({
            "runner":{"credits":14,"hand":["switchblade"]},
            "rig":[{"id":"cloak","counters":{"credit":1}},
                   {"id":source,"counters":{"credit":balance}}],
            "servers":[{"id":"rd","ice":["guard"]}]
        }));
        p.opponent = list(json!({"guard":1}));
        inspect(&p, |s| {
            let a = s
                .view
                .offers
                .iter()
                .find(|o| o.id == Some(print("switchblade")) && o.kind == "play")
                .unwrap();
            let site = s.server("rd");
            let tool = s.grip_install(print("switchblade")).program(site);
            (s.rank(a), s.breaker_price(&tool, &site.ice[0]).is_some())
        })
    };
    let funded = price("silencer", 1);
    assert!(funded.1);
    for short in [price("lockpick", 1), price("silencer", 0)] {
        assert!(!short.1 && short.0 < funded.0);
    }
    let p = access_position(json!({
        "rig":["switchblade",{"id":"ghost_runner","counters":{"credit":2}}],
        "servers":[{"id":"rd","ice":["guard"]}]
    }));
    inspect(&p, |s| {
        assert!(s.row_price(&s.server("rd").ice[0]).is_some())
    });
}

#[test]
fn saving_the_steal_fee_cannot_override_a_known_miss_with_a_plain_repeat() {
    let mut p = access_position(json!({
        "clicks":4,
        "runner":{"credits":5,"hand":["r_d_interface","dirty_laundry","self_modifying_code","gauss"]},
        "corp":{"deck":["eli_1_0","napd_contract"]}}));
    p.opponent = list(json!({"napd_contract":3,"eli_1_0":3}));
    attack(&mut p, "rd");
    let next = p.pick();
    assert!(next.kind != "run" || next.server.as_deref() != Some("rd"));
}

#[test]
fn a_free_chance_to_finish_competes_with_a_long_income_setup() {
    let lane = |p: &Pilot| {
        inspect(p, |s| {
            let choice = s
                .view
                .offers
                .iter()
                .position(|a| a.kind == "play" && a.id == Some(print("magnum_opus")))
                .unwrap();
            s.contest_before_income(choice)
                .and_then(|i| s.view.offers[i].server.clone())
        })
    };
    for (prize, expected) in [("project_beale", Some("hq")), ("obokata_protocol", None)] {
        let mut p = access_position(json!({
            "clicks":3,
            "runner":{"credits":5,"hand":["magnum_opus","sure_gamble"],"deck":["diesel"]},
            "corp":{"hand":[prize],"deck":[prize,prize,"hedge_fund","hedge_fund","hedge_fund"]},
            "servers":[{"id":"rd","ice":["ice_wall"]}]
        }));
        p.game.goal = 7;
        p.game.runner.points = 6;
        p.game.corp.deck.truncate(5);
        p.opponent = list(json!({(prize):3,"ice_wall":1,"hedge_fund":3}));
        assert_eq!(lane(&p).as_deref(), expected);
    }
}

#[test]
fn a_hosted_sample_can_supply_a_discounted_install_but_not_an_event() {
    for hit in ["medium", "beth_kilrain_chang", "diesel"] {
        let credits = i64::from(print(hit).card().cost.unwrap()) - 1;
        let mut p = access_position(json!({
            "corp":{"credits":15},
            "runner":{"credits":credits.max(0),"hand":["street_peddler"],"deck":[hit,"sure_gamble","sure_gamble"]}
        }));
        p.game.runner.deck.truncate(3);
        p.own = list(json!({"street_peddler":1,(hit):1,"sure_gamble":2}));
        let score = inspect(&p, |s| {
            let a = s
                .view
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == Some(print("street_peddler")))
                .unwrap();
            s.rank(a)
        });
        if hit == "diesel" {
            assert!(score <= 0);
            continue;
        }
        assert!(score >= 60, "{score}");
        p.choose(|a| a.kind == "play" && a.id == Some(print("street_peddler")));
        // The paid activation occurs before the next action phase.
        settle(&mut p);
        assert!(piece(&p, hit), "{hit}");
        assert_eq!(p.game.runner.credits, 0);
    }
}

#[test]
fn a_heap_replay_can_buy_three_fresh_accesses_but_must_pay_for_every_step() {
    let setup = |clicks: i64, cash: i64, copies: usize| {
        let mut p = access_position(json!({
            "clicks":clicks,
            "runner":{"credits":cash, "hand":["same_old_thing"],"discard":["diesel","legwork"]},
            "corp":{"hand":vec!["project_beale";copies]}
        }));
        p.game.runner.points = p.game.goal - 1;
        p.opponent = list(json!({"project_beale":copies,"hedge_fund":8}));
        p
    };
    let bid = |p: &Pilot| {
        inspect(p, |s| {
            let offer = s
                .view
                .offers
                .iter()
                .find(|a| a.id == Some(print("same_old_thing")))
                .unwrap();
            s.replay_bid(offer)
        })
    };
    for short in [setup(2, 4, 3), setup(3, 1, 3), setup(3, 4, 1)] {
        assert_eq!(bid(&short), None);
    }
    let mut p = setup(3, 4, 3);
    assert!(bid(&p).is_some_and(|n| n > 0));
    p.choose(|a| a.kind == "play" && a.id == Some(print("same_old_thing")));
    settle(&mut p);
    assert!(bid(&p).is_some_and(|n| n > 0));
    p.choose(|a| a.kind == "ability" && a.id == Some(print("same_old_thing")));
    settle(&mut p);
    assert!(p.game.winner.is_some());
    assert_eq!(p.game.runner.credits, 2);
}

#[test]
fn fund_a_wider_breach_past_a_miss_without_spending_the_steal_fee() {
    for fund in [false, true] {
        let mut hand = vec!["r_d_interface"];
        if fund {
            hand.push("sure_gamble");
        }
        let mut p = access_position(json!({
            "clicks":4,
            "runner":{"credits":5,"hand":hand},
            "corp":{"hand":[],"deck":["hedge_fund","napd_contract","napd_contract","napd_contract"]}
        }));
        p.game.runner.points = p.game.goal - 2;
        p.game.corp.deck.truncate(4);
        p.opponent = list(json!({"napd_contract":3,"hedge_fund":1}));
        attack(&mut p, "rd");
        let visit = inspect(&p, |s| {
            let run = s
                .view
                .offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
                .unwrap();
            s.visit_plan(run).map(|v| s.view.offers[v.index].id)
        });
        if !fund {
            assert_eq!(visit, None);
            continue;
        }
        assert_eq!(visit, Some(Some(print("sure_gamble"))));
        for name in ["sure_gamble", "r_d_interface"] {
            assert_eq!(p.pick().id, Some(print(name)));
            p.step();
            settle(&mut p);
        }
        assert_eq!(p.pick().server.as_deref(), Some("rd"));
        p.step();
        settle(&mut p);
        assert!(p.game.winner.is_some());
    }
}

#[test]
fn fund_a_replay_instead_of_repeating_a_known_miss_or_missing_the_steal_fee() {
    let fee = i64::from(print("deep_data_mining").card().cost.unwrap());
    let mut p = access_position(json!({
        "clicks":4,
        "rig":["same_old_thing"],
        "runner":{"credits":fee+3,"discard":["diesel","deep_data_mining"]},
        "corp":{"hand":[],"deck":["hedge_fund","napd_contract","napd_contract","napd_contract"]}
    }));
    p.game.runner.points = p.game.goal - 2;
    p.game.corp.deck.truncate(4);
    p.opponent = list(json!({"hedge_fund":1,"napd_contract":3}));
    attack(&mut p, "rd");
    assert_eq!(p.pick().kind, "credit");
    p.step();
    settle(&mut p);
    assert_eq!(p.pick().id, Some(print("same_old_thing")));
    p.step();
    settle(&mut p);
    assert!(p.game.winner.is_some());
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn passing_ice_grants_one_success_payout_before_the_steal() {
    let id = print("into_the_depths");
    assert_eq!(routes::success_income_at(Some(id), 0), 0);
    assert_eq!(routes::success_income_at(Some(id), 2), 4);
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":i64::from(id.card().cost.unwrap())+1,"hand":["into_the_depths"]},
        "rig":["corroder"],
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}],
        "corp":{"hand":["napd_contract"]}
    }));
    p.game.runner.points = p.game.goal - 2;
    p.opponent = list(json!({"napd_contract":1,"ice_wall":1,"hedge_fund":8}));
    assert_eq!(p.pick().id, Some(id));
    p.step();
    settle(&mut p);
    assert!(p.game.winner.is_some());
}

#[test]
fn buy_and_bind_a_program_search_to_expand_two_affordable_breaches() {
    let mut p = access_position(json!({
       "clicks":3,"runner":{"credits":12,"hand":["self_modifying_code","gauss","gauss","gauss"],"deck":["conduit","corroder"]},
       "corp":{"deck":["hedge_fund","napd_contract","hedge_fund","napd_contract","hedge_fund"]},
       "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.own =
        list(json!({"self_modifying_code":1,"conduit":1,"corroder":1,"sure_gamble":8,"gauss":3}));
    p.opponent = list(json!({"napd_contract":2,"hedge_fund":6,"ice_wall":1}));
    inspect(&p, |s| {
        let a = s
            .view
            .offers
            .iter()
            .find(|q| q.id == Some(print("self_modifying_code")))
            .unwrap();
        assert_eq!(s.pressure_tutor_target(a), Some(print("conduit")));
    });
    let buy = step(&mut p);
    assert_eq!(buy.id, Some(print("self_modifying_code")), "{buy:?}");
    if !piece(&p, "conduit") {
        step(&mut p);
    }
    assert!(piece(&p, "conduit"));
    for _ in 0..2 {
        step(&mut p);
    }
    assert!(!p.game.runner.scored.is_empty());
}

#[test]
fn replay_a_funded_run_for_its_success_payout_without_any_extra_access() {
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"credits":2,"hand":["same_old_thing"],"discard":["diesel","dirty_laundry"]},
        "corp":{"hand":["hedge_fund"],"deck":["hedge_fund"]}
    }));
    p.opponent = list(json!({"hedge_fund":2}));
    let bid = |p: &Pilot| {
        inspect(p, |s| {
            let offer = s
                .view
                .offers
                .iter()
                .find(|a| a.id == Some(print("same_old_thing")))
                .unwrap();
            s.replay_bid(offer)
        })
    };
    assert!(bid(&p).is_some_and(|n| n > 0));
    p.choose(|a| a.kind == "play" && a.id == Some(print("same_old_thing")));
    settle(&mut p);
    assert!(bid(&p).is_some_and(|n| n > 0));
    p.choose(|a| a.kind == "ability" && a.id == Some(print("same_old_thing")));
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 5);
}

#[test]
fn recover_a_funded_pair_over_replaying_a_single_run_for_cash() {
    let mut p = access_position(json!({
        "clicks":4,
        "runner":{"credits":6,"identity":"noise_hacker_extraordinaire",
            "hand":["deja_vu","surfer","surfer","surfer"],
            "discard":["cache","cache","dirty_laundry"]},
        "corp":{"hand":["hedge_fund"],"deck":["hedge_fund"]},
        "rig":["grimoire","aesops_pawnshop"]
    }));
    p.opponent = list(json!({"hedge_fund":10}));
    p.game.manual_windows = [true; 2];
    inspect(&p, |s| {
        let id = print("cache");
        assert!(s.recover_cash_pair(id, 2, true).is_some());
        assert!(s.recover_cash_pair(id, s.credits, true).is_none());
    });
    let before = p.game.corp.deck.len();
    for name in ["deja_vu", "cache", "cache"] {
        let a = step(&mut p);
        assert_eq!(a.id, Some(print(name)), "{a:?}");
    }
    assert_eq!(p.game.runner.credits, 10);
    assert_eq!(p.game.corp.deck.len(), before - 2);
}

#[test]
fn recover_both_funded_virus_payouts_over_a_program_with_no_host() {
    let mut p = access_position(json!({
        "runner":{"credits":6,"hand":["deja_vu"],"discard":["cache","parasite","cache"]}
    }));
    p.choose(|a| a.kind == "play" && a.id == Some(print("deja_vu")));
    settle(&mut p);
    assert_eq!(
        p.game
            .runner
            .hand
            .iter()
            .filter(|p| p.id == print("cache"))
            .count(),
        2
    );
}

#[test]
fn stage_the_mill_before_exposing_resources_and_empty_rd_before_retaliation() {
    let mut p = access_position(json!({
        "clicks":4, "runner":{"hand":["paparazzi","data_leak_reversal"]},
        "corp":{"credits":12,"hand":["scorched_earth"],"deck":["hedge_fund","hedge_fund"]}
    }));
    p.game.corp.deck.truncate(2);
    p.game.this_turn.successful.push("hq".into());
    p.own = list(json!({"data_leak_reversal":3,"paparazzi":3}));
    p.opponent = list(json!({"hedge_fund":2,"scorched_earth":2}));
    for card in [
        "data_leak_reversal",
        "paparazzi",
        "data_leak_reversal",
        "data_leak_reversal",
    ] {
        assert_eq!(step(&mut p).id, Some(print(card)));
    }
    assert!(p.game.corp.deck.is_empty());
    if p.game.winner.is_none() {
        p.apply(trace7_rules::Action::EndTurn);
        settle(&mut p);
    }
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}

#[test]
fn do_not_claim_a_deckout_through_a_visible_free_recycler() {
    let mut p = access_position(json!({
        "clicks":2,
        "corp":{"deck":["hedge_fund","hedge_fund"]},
        "runner":{"tags":1}, "rig":["data_leak_reversal"],
        "servers":[{"id":"remote1","root":[{"id":"jackson_howard","rezzed":true}]}]
    }));
    p.game.corp.deck.truncate(2);
    p.opponent = list(json!({"jackson_howard":1,"hedge_fund":2}));
    inspect(&p, |s| {
        assert!(s.mill_this_turn());
        assert!(s.exhaust_rd().is_none());
    });
}

#[test]
fn wait_for_the_last_draw_only_if_the_scored_return_has_no_target() {
    for name in ["hades_fragment", "reboot_hades_fragment"] {
        let mut p = access_position(json!({
            "clicks":1, "corp":{"scored":[name],"discard":["hedge_fund"]},
            "servers":[{"id":"remote1","root":["project_atlas"]}]
        }));
        p.game.corp.deck.clear();
        p.opponent = list(json!({(name):1,"project_atlas":1,"hedge_fund":1}));
        inspect(&p, |s| {
            assert!(!s.visible_recycler());
            assert!(s.protect_last_draw().is_none());
        });
        assert_eq!(p.pick().server.as_deref(), Some("remote1"));
        p.game.corp.discard.clear();
        assert_eq!(p.pick().kind, "credit");
    }
}

#[test]
fn milling_the_last_card_supplies_the_return_but_forcing_a_draw_wins_now() {
    let mut p = access_position(json!({
        "clicks":1, "corp":{"scored":["hades_fragment"],"deck":["hedge_fund"]},
        "runner":{"tags":1,"hand":["fisk_investment_seminar"]}, "rig":["data_leak_reversal"]
    }));
    p.game.corp.deck.truncate(1);
    p.game.corp.discard.clear();
    p.opponent = list(json!({"hades_fragment":1,"hedge_fund":1}));
    let seminar = p.game.runner.hand.pop().unwrap();
    inspect(&p, |s| {
        assert!(s.mill_this_turn());
        assert!(s.exhaust_rd().is_none());
    });
    p.game.runner.hand.push(seminar);
    assert_eq!(step(&mut p).id, Some(print("fisk_investment_seminar")));
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}

#[test]
fn protect_an_empty_rd_instead_of_offering_the_corp_an_access_trigger() {
    for practice in [true, false] {
        let mut p = access_position(json!({
            "clicks":4,
            "runner":{"hand":["surfer","surfer","surfer","gauss","gauss"]},
            "corp":{"hand":["hedge_fund"]},
            "servers":[{"id":"hq","root":[{"id":"disposable_hq","rezzed":true}]}]
        }));
        p.practice = practice;
        p.game.corp.deck.clear();
        p.opponent = list(json!({"disposable_hq":1,"hedge_fund":1}));
        assert!(
            p.observe()
                .offers
                .iter()
                .any(|a| a.kind == "run" && a.server.as_deref() == Some("hq"))
        );
        for _ in 0..4 {
            assert_eq!(step(&mut p).kind, "credit");
        }
        if p.game.winner.is_none() {
            p.apply(trace7_rules::Action::EndTurn);
            settle(&mut p);
        }
        assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
    }
}

#[test]
fn fund_the_access_refill_after_paying_for_ice() {
    for practice in [false, true] {
        let mut p = access_position(json!({
            "clicks":2,
            "runner":{"credits":5,"hand":[]},
            "corp":{"hand":["hedge_fund","hedge_fund"]},
            "rig":["corroder"],
            "servers":[
                {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}],
                 "root":[{"id":"disposable_hq","rezzed":true}]},
                {"id":"rd","ice":[{"id":"enigma","rezzed":true}]}
            ]
        }));
        p.practice = practice;
        p.game.corp.deck.truncate(2);
        p.game.runner.deck.clear();
        if practice {
            p.opponent = list(json!({"disposable_hq":1,"hedge_fund":4,"ice_wall":1,"enigma":1}));
        }
        // The pool covers either the break or the trash, but not both.
        assert_eq!(inspect(&p, |s| s.run("hq", 0)), 0, "practice={practice}");
        p.game.bad_pub = 1;
        assert!(inspect(&p, |s| s.run("hq", 0)) > 0);
        p.game.bad_pub = 0;
        assert_eq!(step(&mut p).kind, "credit");
        let next = step(&mut p);
        assert_eq!(next.server.as_deref(), Some("hq"), "{next:?}");
        assert!(p.game.server("hq").unwrap().root.is_empty());
        assert_eq!(p.game.runner.credits, 0);
    }
}

#[test]
fn a_large_hand_can_double_rd_only_with_a_known_refill() {
    for (deck, rezzed, defer) in [(4, true, true), (5, true, false), (4, false, false)] {
        let mut p = access_position(json!({
            "clicks":2, "corp":{"hand":vec!["hedge_fund";4]},
            "runner":{"credits":0,"hand":[]},
            "servers":[{"id":"hq","root":[{"id":"disposable_hq","rezzed":rezzed}]}]
        }));
        p.game.corp.deck.truncate(deck);
        inspect(&p, |s| {
            assert!(!s.refill_target(&s.server("hq").root[0]));
            assert_eq!(s.run("hq", 0) == 0, defer);
        });
    }
}

#[test]
fn a_known_steal_beats_saving_for_an_access_refill() {
    let mut p = access_position(json!({
        "clicks":1, "corp":{"hand":["project_atlas"]},
        "runner":{"credits":0,"scored":["offworld_office","offworld_office"],"hand":[]},
        "servers":[{"id":"hq","root":[{"id":"disposable_hq","rezzed":true}]}]
    }));
    p.game.corp.deck.truncate(2);
    p.opponent = list(json!({"disposable_hq":1,"project_atlas":1,"hedge_fund":2}));
    assert_eq!(p.game.runner.points, p.game.goal - 2);
    let mut shown = p.observe();
    shown
        .corp
        .visible_hand
        .push(trace7_rules::observation::Card {
            id: Some(print("project_atlas")),
            ..Default::default()
        });
    p.memory.knowledge.observe(&shown, p.level, true);
    assert!(inspect(&p, |s| s.run("hq", 0)) > 0);
    assert_eq!(step(&mut p).server.as_deref(), Some("hq"));
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}

#[test]
fn price_an_access_refill_after_the_corp_empties_hq_into_rd() {
    for practice in [false, true] {
        for (deck, rezzed, hostile, trash) in [
            (3, false, false, true),
            (3, true, false, true),
            (4, true, false, false),
            (3, true, true, false),
        ] {
            let mut servers =
                vec![json!({"id":"hq","root":[{"id":"disposable_hq","rezzed":rezzed}]})];
            if hostile {
                servers.push(
                    json!({"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]}),
                );
            }
            let mut p = access_position(json!({
                "clicks":1, "corp":{"hand":["hedge_fund","hedge_fund"]},
                "runner":{"credits":20,"hand":[]}, "servers":servers
            }));
            p.practice = practice;
            p.game.corp.deck.truncate(deck);
            if practice {
                p.opponent = list(json!({"disposable_hq":1,"hedge_fund":deck+2}));
                if hostile {
                    p.opponent.insert(print("hostile_infrastructure"), 1);
                }
            }
            // Access, unlike a paid or mandatory return, is avoidable.
            inspect(&p, |s| {
                assert!(!s.visible_recycler());
                assert_eq!(
                    s.refill_target(&s.server("hq").root[0]),
                    rezzed && deck == 3
                );
            });
            attack(&mut p, "hq");
            assert!(p.game.corp.hand.is_empty());
            assert_eq!(p.game.corp.deck.len(), deck + 2);
            assert_eq!(p.game.server("hq").unwrap().root.is_empty(), trash);
            assert_eq!(p.game.runner.credits, if trash { 15 } else { 20 });
            assert!(p.game.winner.is_none());
        }
    }
}

#[test]
fn waiting_for_exhaustion_requires_surviving_the_start_window() {
    let mut p = access_position(json!({
        "clicks":2, "runner":{"hand":[]},
        "servers":[{"id":"remote1","root":[{"id":"bio_ethics_association","rezzed":true}]}]
    }));
    p.game.corp.deck.clear();
    p.opponent = list(json!({"bio_ethics_association":1}));
    assert_eq!(step(&mut p).kind, "draw");
    assert_eq!(step(&mut p).kind, "credit");
    if p.game.winner.is_none() {
        p.apply(trace7_rules::Action::EndTurn);
        settle(&mut p);
    }
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}

#[test]
fn break_the_refill_cycle_only_with_a_survivable_trash() {
    for (deck, listed) in [(0, true), (1, true), (0, false), (1, false)] {
        for exact in [false, true] {
            let mut p = access_position(json!({
                "clicks":1,
                "runner":{"hand":[]},
                "rig":["feedback_filter"],
                "corp":{"discard":["hedge_fund"]},
                "servers":[
                    {"id":"remote1","root":[{"id":"museum_of_history","rezzed":true}]},
                    {"id":"remote2","root":[{"id":"hostile_infrastructure","rezzed":true}]},
                    {"id":"remote3","root":[{"id":"hostile_infrastructure","rezzed":true}]},
                    {"id":"remote4","root":[{"id":"bio_ethics_association","rezzed":true}]}
                ]
            }));
            p.game.runner.deck.clear();
            p.game.corp.deck.truncate(deck);
            p.opponent = list(json!({"museum_of_history":1, "hostile_infrastructure":2,
                "bio_ethics_association":1, "hedge_fund":2}));
            if !listed {
                p.opponent.clear();
                p.practice = false;
            }
            let price = print("museum_of_history").card().trash.unwrap();
            // Two trash reactions and one hit before the next draw.
            p.game.runner.credits = price + 8 + i16::from(exact);
            if !exact {
                assert!(inspect(&p, |s| s.protect_last_draw().is_none()));
                // A run can still happen for other reasons. Recheck at access.
                attack(&mut p, "remote1");
                assert_eq!(p.game.runner.credits, price + 8);
                assert!(p.game.server("remote1").is_some());
                continue;
            }
            let action = step(&mut p);
            assert_eq!(action.server.as_deref(), Some("remote1"));
            assert!(
                p.game
                    .corp
                    .discard
                    .iter()
                    .any(|c| c.id == print("museum_of_history"))
            );
            assert_eq!(p.game.runner.credits, 3);
            p.apply(trace7_rules::Action::EndTurn);
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 0);
            assert_eq!(p.game.winner, (deck == 0).then_some(Runner));
        }
    }
}

#[test]
fn do_not_wait_for_exhaustion_when_the_corp_can_intervene_first() {
    for (id, counters) in [
        ("jackson_howard", json!({})),
        ("public_support", json!({"power":1})),
        ("offworld_office", json!({"advancement":4})),
    ] {
        let mut p = access_position(json!({
            "clicks":1, "corp":{"discard":["hedge_fund"]},
            "servers":[{"id":"remote1","root":[{
                "id":id,"rezzed":id!="offworld_office","counters":counters
            }]}]
        }));
        p.game.corp.deck.clear();
        p.game.corp.points = p.game.goal - 1;
        p.opponent = list(json!({(id):1,"hedge_fund":1}));
        assert!(inspect(&p, |s| s.protect_last_draw().is_none()), "{id}");
    }
}

#[test]
fn force_a_draw_on_an_empty_open_central_before_the_corp_gets_a_turn() {
    let mut p = access_position(json!({
        "clicks":1, "runner":{"identity":"laramy_fisk_savvy_investor","hand":["sure_gamble"]},
        "servers":[{"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]}]
    }));
    p.game.corp.deck.clear();
    assert_eq!(step(&mut p).server.as_deref(), Some("archives"));
    assert_eq!(p.game.winner, Some(trace7_rules::Side::Runner));
}

#[test]
fn defer_an_exposed_last_click_mill_until_it_can_be_used() {
    let mut p = access_position(json!({
        "clicks":1,"runner":{"tags":1,"hand":["data_leak_reversal","sure_gamble"]}
    }));
    p.game.this_turn.successful.push("hq".into());
    p.opponent = list(json!({"hedge_fund":8}));
    assert_ne!(p.pick().id, Some(print("data_leak_reversal")));
}

#[test]
fn survive_damage_before_the_mandatory_draw_even_with_the_last_mill_available() {
    let mut p = access_position(json!({
        "clicks":1, "corp":{"deck":["hedge_fund"]},
        "runner":{"tags":1,"hand":["surfer"]}, "rig":["data_leak_reversal"],
        "servers":[
            {"id":"remote1","root":[{"id":"bio_ethics_association","rezzed":true}]},
            {"id":"remote2","root":[{"id":"bio_ethics_association","rezzed":true}]}
        ]
    }));
    p.game.corp.deck.truncate(1);
    p.opponent = list(json!({"bio_ethics_association":2,"hedge_fund":1}));
    inspect(&p, |s| {
        assert_eq!(s.start_damage(), 2);
        assert!(s.exhaust_rd().is_none());
    });
    assert_eq!(p.pick().kind, "draw");
    let mut ice = p.game.runner.deck.pop().unwrap();
    ice.id = print("ice_wall");
    p.game
        .servers
        .iter_mut()
        .find(|s| s.id == "remote1")
        .unwrap()
        .ice
        .push(ice);
    inspect(&p, |s| {
        assert_eq!(s.start_damage(), 1);
        assert!(s.exhaust_rd().is_some());
    });
}

#[test]
fn a_filtered_replacement_finds_the_missing_engine_at_full_grip() {
    let mut p = access_position(json!({
        "runner":{
            "credits":6,
            "hand":["express_delivery","paparazzi","surfer","surfer","surfer"],
            "deck":["surfer","data_leak_reversal","surfer","surfer"]
        }
    }));
    p.game.runner.deck.truncate(4);
    p.own = list(json!({"express_delivery":1,"paparazzi":1,"surfer":6,"data_leak_reversal":1}));
    let event = print("express_delivery");
    let grade = |p: &Pilot| inspect(p, |s| s.event_priority(definition(event).unwrap()).unwrap());
    assert!(grade(&p) > 0);
    p.choose(|a| a.id == Some(event) && a.kind == "play");
    settle(&mut p);
    assert!(
        p.game
            .runner
            .hand
            .iter()
            .any(|c| c.id == print("data_leak_reversal"))
    );
    assert_eq!(grade(&p), 0);
}

#[test]
fn spend_the_reserve_when_it_buys_a_wider_payable_central_sample() {
    for (tool, agenda, clicks, bad_pub, productive) in [
        ("conduit", "project_atlas", 3, 0, true),
        ("conduit", "project_atlas", 2, 0, false),
        ("r_d_interface", "project_atlas", 2, 0, true),
        ("r_d_interface", "napd_contract", 2, 0, false),
        ("r_d_interface", "napd_contract", 2, 1, false),
        ("r_d_interface", "napd_contract", 2, 2, true),
    ] {
        let mut p = access_position(json!({
            "clicks":clicks,
            "runner":{"credits":6,"hand":[tool,"unity","carmen","cleaver","cleaver"]},
            "corp":{"hand":["hedge_fund"],"deck":["hedge_fund",agenda,"hedge_fund"]}
        }));
        p.game.bad_pub = bad_pub;
        p.opponent = list(json!({(agenda):10,"hedge_fund":35}));
        inspect(&p, |s| {
            assert_eq!(
                s.productive_access(print(tool), 4),
                productive,
                "{tool} {agenda} {clicks} clicks {bad_pub} bad publicity"
            );
        });
    }
}

#[test]
fn value_tagged_access_with_a_safe_source_and_reject_a_punished_tag() {
    let tool = print("manuel_lattes_de_moura");
    for (tags, held, attack, active) in [
        (1, "unity", false, true),
        (0, "friend_of_a_friend", false, true),
        (0, "unity", false, false),
        (1, "friend_of_a_friend", true, false),
    ] {
        let mut p = access_position(json!({
            "clicks":3,
            "runner":{"credits":12,"tags":tags,"hand":["manuel_lattes_de_moura",held]},
            "corp":{"credits":8,"hand":["hedge_fund"],"deck":["hedge_fund","project_atlas","hedge_fund"]}
        }));
        p.opponent = list(json!({"project_atlas":10,"hedge_fund":35}));
        if attack {
            p.opponent = list(json!({"project_atlas":10,"hedge_fund":34,"end_of_the_line":1}));
        }
        let grade = inspect(&p, |s| s.engine_install(tool, definition(tool).unwrap(), 1));
        assert_eq!(grade >= 60, active, "{tags} {held} {attack} {grade}");
        if tags > 0 && active {
            p.choose(|a| a.id == Some(tool) && a.kind == "play");
            settle(&mut p);
            assert_eq!(inspect(&p, |s| s.access_width(true, Access::None, None)), 2);
        }
    }
}

#[test]
fn buy_a_host_only_when_it_can_install_the_needed_program_from_either_pile() {
    for heap in [false, true] {
        let mut p = access_position(json!({
            "runner":{"credits":12,"hand":["muse","surfer","surfer","surfer"],
                "discard":[if heap {"corroder"} else {"mimic"}],
                "deck":[if heap {"mimic"} else {"corroder"}]},
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
                       {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.own = list(json!({"muse":1,"surfer":3,"corroder":1,"mimic":1,"sure_gamble":8}));
        p.opponent = list(json!({"ice_wall":2,"offworld_office":3}));
        p.game.runner.credits = 2;
        inspect(&p, |s| {
            let host = s
                .view
                .offers
                .iter()
                .find(|a| a.id == Some(print("muse")))
                .unwrap();
            assert_eq!(s.hosted_stack_value(host, rules(host).unwrap()), Some(0));
        });
        p.game.runner.credits = 12;
        let buy = step(&mut p);
        assert_eq!(buy.id, Some(print("muse")), "{buy:?}");
        assert!(piece(&p, "corroder"));
        assert_eq!(p.game.runner.credits, 8);
    }
}

#[test]
fn muse_spends_the_first_rebate_and_sponsor_once_before_the_heap_discount() {
    for (credits, affordable) in [(0, false), (1, true)] {
        let mut p = access_position(json!({
            "runner":{"credits":credits,"hand":["muse","surfer","surfer","surfer"],
                "discard":["corroder"],"deck":["mimic"]},
            "rig":["dzmz_optimizer","reboot_chronicle",{"id":"reboot_sahasrara","counters":{"credit":1}}],
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
                       {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.own = list(json!({"muse":1,"surfer":3,"corroder":1,"mimic":1,"sure_gamble":8}));
        p.opponent = list(json!({"ice_wall":2,"offworld_office":3}));
        inspect(&p, |s| {
            let host = s
                .view
                .offers
                .iter()
                .find(|a| a.id == Some(print("muse")))
                .unwrap();
            assert_eq!(cost(host), 1);
            assert_eq!(
                s.hosted_stack_value(host, rules(host).unwrap()).unwrap() > 0,
                affordable
            );
        });
        if affordable {
            p.choose(|a| a.kind == "play" && a.id == Some(print("muse")));
            settle(&mut p);
            assert!(piece(&p, "corroder"));
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn spend_a_campaign_balance_on_an_eligible_install_before_the_next_payout() {
    let mut p = access_position(json!({
        "runner":{"credits":2,"hand":["open_market","the_class_act","cleaver","cleaver"]},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]},
                   {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.opponent = list(json!({"ice_wall":2}));
    p.game.corp.points = 5;
    let buy = step(&mut p);
    assert_eq!(buy.id, Some(print("open_market")), "{buy:?}");
    assert_eq!(p.game.runner.credits, 0);
    p.choose(|a| a.id == Some(print("the_class_act")) && a.kind == "play");
    settle(&mut p);
    assert!(piece(&p, "the_class_act"));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn refund_the_click_for_a_funded_remote_but_do_not_take_a_failure_tag_on_a_probe() {
    for revealed in [true, false] {
        let mut p = access_position(json!({
            "rig":["hannah_wheels_pilintra","corroder"],
            "runner":{"credits":5,"hand":["cleaver"]},
            "servers":[{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}],
                        "ice":[{"id":"ice_wall","rezzed":revealed}]},
                       {"id":"remote2","root":[{"id":"pad_campaign","rezzed":true}]}]
        }));
        p.opponent =
            list(json!({"ice_wall":1,"offworld_office":3,"pad_campaign":1,"hedge_fund":8}));
        p.game.corp.points = 4;
        inspect(&p, |s| {
            let attack = s
                .view
                .offers
                .iter()
                .position(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
                .unwrap();
            assert_eq!(s.refunded_run(attack).is_some(), revealed);
        });
        if revealed {
            let clicks = p.game.runner.clicks;
            let a = step(&mut p);
            assert_eq!(a.id, Some(print("hannah_wheels_pilintra")), "{a:?}");
            assert_eq!(p.game.runner.points, 2);
            assert_eq!(p.game.runner.clicks, clicks);
            assert!(piece(&p, "hannah_wheels_pilintra"));
        }
    }
}

#[test]
fn an_entry_tag_enables_the_same_second_access_before_and_after_payment() {
    let via = print("eru_ayase_pessoa");
    for tags in [0, 1] {
        let mut p = access_position(json!({
            "clicks":2, "rig":["eru_ayase_pessoa","manuel_lattes_de_moura"],
            "runner":{"credits":12,"tags":tags,"hand":["unity","corroder","mimic"]},
            "corp":{"credits":8,"hand":["hedge_fund"],"deck":["hedge_fund","project_atlas","hedge_fund"]},
            "servers":[{"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]}]
        }));
        p.opponent = list(json!({"project_atlas":10,"wall_of_static":1,"hedge_fund":34}));
        assert_eq!(
            inspect(&p, |s| {
                let route = s.alternate(via).unwrap();
                s.access_width(true, Access::Extra(route.bonus), Some(via))
            }),
            2
        );
        p.choose(|a| a.id == Some(via) && a.kind == "ability");
        settle(&mut p);
        assert!(
            p.game
                .runner
                .scored
                .iter()
                .any(|a| a.id == print("project_atlas"))
        );
    }
}

#[test]
fn a_first_tag_can_install_extra_access_for_the_run_that_grants_it() {
    let mut p = access_position(json!({
        "clicks":2, "rig":["eru_ayase_pessoa"],
        "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer",
                  "credits":8,"hand":["manuel_lattes_de_moura","unity","corroder","mimic"]},
        "corp":{"credits":8,"hand":["hedge_fund"],"deck":["hedge_fund","project_atlas","hedge_fund"]},
        "servers":[{"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]}]
    }));
    p.opponent = list(json!({"project_atlas":10,"wall_of_static":1,"hedge_fund":34}));
    assert!(inspect(&p, |s| s.first_tag_install_bid(0, 1, 4)) > 0);
    p.choose(|a| a.id == Some(print("eru_ayase_pessoa")) && a.kind == "ability");
    settle(&mut p);
    assert!(piece(&p, "manuel_lattes_de_moura"));
    assert_eq!(p.game.runner.points, 2);
}
