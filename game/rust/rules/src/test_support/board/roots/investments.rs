//! Reserves, cash-outs and timing from rootsInvestments.test.ts.
use super::super::agenda::hold_agendas;
use super::*;

#[test]
fn spending_counters_resolves_the_printed_reward_or_penalty() {
    for (print, n, gain) in [
        ("grndl_refinery", 3, 12),
        ("ngo_front", 1, 5),
        ("ngo_front", 2, 8),
        ("thomas_haas", 3, 6),
        ("charlotte_cacador", 1, 3),
        ("reversed_accounts", 2, 0),
        ("cybersand_harvester", 2, 2),
        ("chief_slee", 5, 0),
        ("prana_condenser", 2, 0),
        ("drago_ivanov", 2, 0),
        ("false_flag", 7, 0),
        ("gene_splicer", 3, 0),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        b.game.runner.credits = 10;
        let card = edit(&mut b, root);
        match print {
            "cybersand_harvester" => card.credits = n,
            "chief_slee" | "prana_condenser" => card.power = n,
            _ => card.advancement = n,
        }
        begin(&mut b);
        if print == "charlotte_cacador" {
            decline(&mut b, root);
        }
        finish(&mut b);
        if print == "ngo_front" {
            ability(&mut b, root, usize::from(n == 2));
        } else {
            activate(&mut b, root);
        }
        finish(&mut b);
        assert_eq!(b.game.corp.credits, 5 + gain, "{print} {n}");
        let r = &b.game.runner;
        match print {
            "chief_slee" => assert_eq!((piece(&b, root).power, r.hand.len()), (0, 0)),
            "drago_ivanov" => assert_eq!((piece(&b, root).advancement, r.tags), (0, 1)),
            "false_flag" | "gene_splicer" => {
                assert_eq!(
                    b.game.corp.points,
                    if print == "false_flag" { 3 } else { 1 }
                );
                assert!(has(&b.game.corp.scored, root));
            }
            _ => assert!(has(&b.game.corp.discard, root), "{print}"),
        }
        if print == "prana_condenser" {
            assert_eq!(r.hand.len(), 3);
        }
        if print == "reversed_accounts" {
            assert_eq!(r.credits, 2);
        }
    }
}

#[test]
fn mca_can_trade_its_third_counter_for_clicks_immediately() {
    let mut b = table();
    let root = live(&mut b, "mca_austerity_policy", "new");
    edit(&mut b, root).power = 2;
    start(&mut b);
    activate(&mut b, root);
    assert_eq!((b.game.corp.clicks, piece(&b, root).power), (2, 3));
    activate(&mut b, root);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, root));
    assert_eq!(b.game.corp.clicks, 5);
}

#[test]
fn marked_accounts_pays_one_credit_before_the_corp_loads_three() {
    let mut b = table();
    let root = live(&mut b, "marked_accounts", "new");
    edit(&mut b, root).credits = 2;
    start(&mut b);
    assert_eq!((piece(&b, root).credits, b.game.corp.credits), (1, 6));
    activate(&mut b, root);
    finish(&mut b);
    assert_eq!(
        (
            piece(&b, root).credits,
            b.game.corp.credits,
            b.game.corp.clicks
        ),
        (4, 6, 2)
    );
}

#[test]
fn either_shell_corporation_action_spends_the_shared_once_per_turn_use() {
    for take in [true, false] {
        let mut b = table();
        let root = live(&mut b, "shell_corporation", "new");
        edit(&mut b, root).credits = 3;
        start(&mut b);
        ability(&mut b, root, usize::from(take));
        finish(&mut b);
        assert_eq!(
            (piece(&b, root).credits, b.game.corp.credits),
            if take { (0, 8) } else { (6, 5) }
        );
        let handle = b.game.uid(root);
        assert!(
            !b.offers()
                .iter()
                .any(|a| a["kind"] == "ability" && a["card"] == handle)
        );
    }
}

#[test]
fn sealed_vault_can_trash_itself_for_only_part_of_the_reserve() {
    let mut b = table();
    let root = live(&mut b, "sealed_vault", "new");
    edit(&mut b, root).credits = 7;
    start(&mut b);
    ability(&mut b, root, 2);
    amount(&mut b, root, 2);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, root));
    assert_eq!((b.game.corp.credits, b.game.corp.clicks), (7, 3));
}

#[test]
fn depositing_into_ci_fund_first_can_meet_the_interest_threshold() {
    let mut b = table();
    let root = live(&mut b, "c_i_fund", "new");
    edit(&mut b, root).credits = 3;
    begin(&mut b);
    through(&mut b, |b| !b.game.corp_instructions().is_empty());
    let offers = b.offers();
    let mut triggers = offers
        .iter()
        .map(|a| {
            a["trigger"]
                .as_str()
                .unwrap_or_else(|| panic!("expected a trigger on {a:?}"))
        })
        .collect::<Vec<_>>();
    triggers.sort_unstable();
    assert_eq!(triggers, ["fundDeposit", "fundInterest"]);
    let handle = b.game.uid(root);
    b.choose(|a| a["card"] == handle && a["trigger"] == "fundDeposit");
    amount(&mut b, root, 3);
    finish(&mut b);
    assert_eq!((b.game.corp.credits, piece(&b, root).credits), (2, 8));
}

#[test]
fn threat_three_enables_expending_angelique_from_hq() {
    let mut b = table();
    let root = hand(&mut b, "angelique_garza_correa");
    hold_agendas(&mut b, "priority_requisition", 1, 0);
    start(&mut b);
    let handle = b.game.uid(root);
    b.choose(|a| a["kind"] == "expend" && a["card"] == handle);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, root));
    assert_eq!(
        (
            b.game.corp.credits,
            b.game.corp.clicks,
            b.game.runner.hand.len()
        ),
        (4, 2, 4)
    );
}

#[test]
fn contract_killer_can_damage_the_runner_instead_of_trashing_the_connection() {
    let mut b = table();
    let root = live(&mut b, "contract_killer", "new");
    let friend = install(&mut b, "kati_jones", "");
    edit(&mut b, root).advancement = 2;
    start(&mut b);
    activate(&mut b, root);
    answer(&mut b, root, true);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, root));
    assert!(installed(&b, friend));
    assert_eq!(b.game.runner.hand.len(), 3);
}

#[test]
fn wage_workers_refunds_the_third_credit_action_but_not_the_fourth() {
    let mut b = with_corp_card("wage_workers");
    live(&mut b, "wage_workers", "new");
    start(&mut b);
    for remaining in [2, 1, 1, 0] {
        b.kind("credit");
        assert_eq!(b.game.corp.clicks, remaining);
    }
    assert_eq!(b.game.corp.credits, 9);
}

#[test]
fn resuming_v10_uses_current_work_crew_timing_and_preserves_the_next_credit_action() {
    // Timing metadata no longer suppresses legal responses. On either
    // recording the next click closes that opportunity at the same price.
    for timing in [10, crate::CURRENT_TIMING] {
        let position: crate::puzzle::Position = serde_json::from_value(serde_json::json!({
            "id":"crew","side":"corp","solutionVersion":timing,
            "clicks":3,"turns":2,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "hand":["hedge_fund"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
            "servers":[{"id":"remote1","root":[{"id":"bioroid_work_crew","rezzed":true}]}]
        }))
        .unwrap();
        let mut b = Board::start(position.open_recording().unwrap(), "puzzle/crew".into());
        finish(&mut b);
        let root = b.game.server("remote1").unwrap().root[0].uid;
        let handle = b.game.uid(root);
        b.choose(|a| a["kind"] == "play" && a["id"] == "hedge_fund");
        let mut b = b.reopen();
        assert!(b.offers().iter().any(|a| a["card"] == handle));
        b.kind("credit");
        assert_eq!((b.game.corp.clicks, b.game.corp.credits), (1, 10));
        assert!(!b.offers().iter().any(|a| a["card"] == handle));
    }
}
