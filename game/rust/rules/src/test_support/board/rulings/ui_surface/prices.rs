use super::*;

#[test]
fn the_selected_concealed_slot_opens_its_own_trap_prompt() {
    let mut b = board(Runner);
    let void = install(&mut b, "anoetic_void", "new");
    let server = site(&b, void);
    let snare = install(&mut b, "snare", &server);
    act(&mut b, Runner);
    b.run(&server);
    roots::through(&mut b, |b| {
        b.game.side == Runner && !offers(b, snare).is_empty()
    });
    for uid in [void, snare] {
        let choices = offers(&b, uid);
        assert_eq!(choices.len(), 1);
        assert!(choices[0].get("id").is_none(), "{choices:?}");
        assert!(face(&b, Runner, uid).get("id").is_none());
    }
    select(&mut b, snare);
    roots::question(&mut b, snare);
    assert_eq!(b.game.side, Corp);
}

#[test]
fn reveal_and_trash_pick_the_same_title_in_different_zones() {
    let mut b = table();
    let root = live(&mut b, "cohort_guidance_program", "new");
    let held = hand(&mut b, "petty_cash");
    let archived = roots::archived(&mut b, "petty_cash");
    b.kind("keep");
    b.kind("keep");
    roots::question(&mut b, root);
    let trash = offers(&b, held);
    let reveal = offers(&b, archived);
    assert_eq!(trash[0]["pickPurpose"], "trash");
    assert_eq!(reveal[0]["pickVerbMessage"]["key"], "Turn faceup");
    assert_eq!(trash[0]["pickVerbMessage"]["key"], "Trash");
    assert!(face(&b, Corp, archived)["facedown"] == true);
    select(&mut b, archived);
    finish(&mut b);
    assert!(piece(&b, archived).faceup);
    assert!(has(&b.game.corp.hand, held));
    assert_eq!(piece(&b, root).advancement, 1);
}

#[test]
fn score_and_advance_remain_available_with_either_kind_of_agenda() {
    for (name, extra) in [
        ("luminal_transubstantiation", false),
        ("project_atlas", true),
    ] {
        let mut b = board(Corp);
        let project = agenda(&mut b, name, "new");
        act(&mut b, Corp);
        let menu = offers(&b, project);
        for kind in ["score", "advance"] {
            assert!(menu.iter().any(|a| a["kind"] == kind), "{name} {menu:?}");
        }
        if extra {
            exact(&mut b, Action::Advance(project));
            assert_eq!(piece(&b, project).advancement, 4);
            assert!(installed(&b, project));
        } else {
            exact(&mut b, Action::Score(project));
            assert!(has(&b.game.corp.scored, project));
        }
    }
}

#[test]
fn paying_an_agenda_counter_never_forfeits_another_card() {
    let mut b = board(Corp);
    let other = scored(&mut b, Corp, "false_lead");
    let edition = scored(&mut b, Corp, "remastered_edition");
    edit(&mut b, edition).agenda = 1;
    install(&mut b, "urtica_cipher", "new");
    act(&mut b, Corp);
    let forfeit = offers(&b, other);
    assert!(!forfeit.is_empty());
    let menu = offers(&b, edition);
    assert_eq!(menu.len(), 1);
    ability(&mut b, edition, 0);
    assert_eq!(piece(&b, edition).agenda, 0);
    assert_eq!(b.game.corp.scored.len(), 2);
}

#[test]
fn basic_economy_uses_one_click_and_distinguishes_loading_from_gaining() {
    for (name, balance) in [
        ("capital_investors", 0),
        ("marked_accounts", 3),
        ("reboot_marked_accounts", 4),
    ] {
        let mut b = board(Corp);
        let source = live(&mut b, name, "new");
        act(&mut b, Corp);
        let menu = offers(&b, source);
        assert_eq!(menu.len(), 1);
        assert_eq!(menu[0]["singleClick"], true, "{menu:?}");
        let pool = b.game.corp.credits;
        let clicks = b.game.corp.clicks;
        ability(&mut b, source, 0);
        assert_eq!(b.game.corp.clicks, clicks - 1);
        assert_eq!(b.game.corp.credits, pool + if balance == 0 { 2 } else { 0 });
        assert_eq!(piece(&b, source).credits, balance);
    }
}

#[test]
fn runner_shortcut_prices_include_trash_discard_pool_and_virus_costs() {
    for (name, price, simple) in [
        ("magnum_opus", Value::Null, true),
        ("zona_sul_shipping", Value::Null, true),
        ("technical_writer", json!({"clicks":1,"trash":true}), false),
        ("gorman_drip_v1", json!({"clicks":1,"trash":true}), false),
        (
            "hemorrhage",
            json!({"clicks":1,"counter":{"type":"virus","count":2}}),
            false,
        ),
        (
            "self_modifying_code",
            json!({"credits":2,"trash":true}),
            false,
        ),
        ("reclaim", json!({"clicks":1,"trash":true,"grip":1}), false),
        ("kati_jones", Value::Null, false),
        ("zer0", Value::Null, false),
    ] {
        let mut b = board(Runner);
        hand(&mut b, "cleaver");
        hand(&mut b, "hedge_fund");
        let source = place(&mut b, name, "");
        match name {
            "technical_writer" | "zona_sul_shipping" | "kati_jones" => {
                edit(&mut b, source).credits = 3
            }
            "gorman_drip_v1" | "hemorrhage" => edit(&mut b, source).virus = 3,
            _ => {}
        }
        let quotes = offers(&b, source);
        assert_eq!(
            quotes.len(),
            if name == "kati_jones" { 2 } else { 1 },
            "{name} {quotes:?}"
        );
        assert_eq!(
            quotes.iter().any(|q| q["singleClick"] == true),
            simple,
            "{name} {quotes:?}"
        );
        if !price.is_null() {
            assert_eq!(quotes[0]["terms"]["boardPrice"], price, "{name} {quotes:?}");
        }
        if name == "technical_writer" {
            let clicks = b.game.runner.clicks;
            let credits = b.game.runner.credits;
            let mut cold = b.reopen();
            assert_eq!(offers(&cold, source), quotes);
            ability(&mut cold, source, 0);
            assert_eq!(cold.game.runner.clicks, clicks - 1);
            assert_eq!(cold.game.runner.credits, credits + 3);
            assert!(has(&cold.game.runner.discard, source));
        }
    }
}

#[test]
fn a_credit_counter_exchange_reopens_with_the_same_price_and_updates_both_balances() {
    for (print, kind, delta) in [
        ("cache", "virus", 1i16),
        ("coalescence", "power", 2),
        ("study_guide", "power", -2),
        ("reboot_study_guide", "power", -2),
        ("hyperbaric", "power", -2),
    ] {
        let mut b = board(Runner);
        let source = install(&mut b, print, "");
        act(&mut b, Runner);
        let count = |b: &Board| {
            let p = piece(b, source);
            if kind == "virus" { p.virus } else { p.power }
        };
        let prior = count(&b);
        let credits = b.game.runner.credits;
        let menu = offers(&b, source);
        let action = menu
            .iter()
            .find(|q| q["quickAbility"].is_object())
            .unwrap_or_else(|| panic!("{print} {menu:?}"));
        if delta > 0 {
            assert_eq!(
                action["terms"]["boardPrice"]["counter"],
                json!({"type":kind,"count":1})
            );
            assert_eq!(
                action["terms"]["effect"],
                json!({"key":"Gain {0}₡","args":{"0":delta}}),
                "{print}"
            );
        } else {
            assert_eq!(action["creditCost"], -delta);
            assert_eq!(
                action["terms"]["cost"],
                json!({"key":"{0}₡","args":{"0":-delta}}),
                "{print}"
            );
        }
        assert_eq!(offers(&b.reopen(), source), menu);
        assert!(
            !frame(&b, Corp)["actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["card"] == b.game.uid(source))
        );
        b.choose(|a| a == action);
        assert_eq!(b.game.runner.credits, credits + delta);
        assert_eq!(count(&b), prior - delta.signum());
    }
}

#[test]
fn a_shared_virus_prevents_implicit_spending_even_with_enough_local_counters() {
    for (name, own) in [("cache", 0), ("cache", 2), ("hemorrhage", 2)] {
        let mut b = board(Runner);
        hand(&mut b, "hedge_fund");
        let card = place(&mut b, name, "");
        let shared = place(&mut b, "hivemind", "");
        edit(&mut b, card).virus = own;
        edit(&mut b, shared).virus = 1;
        let menu = offers(&b, card);
        let action = &menu[0];
        assert!(action["quickAbility"].is_null(), "{action}");
        if name == "hemorrhage" {
            assert!(action["terms"]["boardPrice"].is_object());
            continue;
        }
        let credits = b.game.runner.credits;
        b.choose(|a| a == action);
        if own != 0 {
            assert_eq!(
                b.offers()
                    .iter()
                    .map(|a| a["card"].clone())
                    .collect::<Vec<_>>(),
                [card, shared].map(|u| json!(b.game.uid(u)))
            );
            select(&mut b, shared);
        }
        assert_eq!(piece(&b, shared).virus, 0);
        assert_eq!(piece(&b, card).virus, own);
        assert_eq!(b.game.runner.credits, credits + 1);
        if own != 0 {
            assert!(offers(&b, card)[0]["quickAbility"].is_object());
        }
    }
}
