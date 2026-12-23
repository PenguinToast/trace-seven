use super::*;
use crate::{Side::Corp, view::view};
use serde_json::json;

fn begin(g: &mut Game) {
    g.begin_turn(Runner).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
}

#[test]
fn runner_start_quotes_physical_copies_and_reviews_only_the_changed_payout() {
    let mut g = table();
    let first = install(&mut g, "daily_casts");
    let virus = install(&mut g, "fermenter");
    let second = install(&mut g, "daily_casts");
    let last = install(&mut g, "daily_casts");
    for (uid, credits) in [(first, 8), (second, 4), (last, 2)] {
        g.piece_mut(uid).unwrap().credits = credits;
    }
    begin(&mut g);
    let board = view(&g, Runner, &g.actions());
    let actions = &board["actions"];
    let copy = |n: u8| {
        json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"@card","args":{"0":"Daily Casts"}},"1":{"key":"#{0}","args":{"0":n}}
        }})
    };
    assert_eq!(actions[0]["labelMessage"], copy(1));
    assert_eq!(
        actions[1]["triggerMessage"]["key"],
        "Place 1 virus counter here."
    );
    assert_eq!(actions[2]["labelMessage"], copy(2));
    assert_eq!(actions[2]["trigger"], "turnStart");
    assert_eq!(actions[2]["triggerIncome"], 2);
    assert_eq!(
        actions[3]["triggerMessage"],
        json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"{0}₡","args":{"0":"+2"}},"1":{"key":"Trash this card"}
        }})
    );
    assert!(actions[3].get("triggerIncome").is_none());
    assert_eq!(
        view(&g, Corp, &g.actions())["reaction"],
        json!({"ordering":true})
    );
    g.apply(Action::Runner(Choice::Order(second))).unwrap();
    assert_eq!(g.piece(first).unwrap().credits, 8);
    assert_eq!(g.piece(second).unwrap().credits, 2);
    assert_eq!(
        view(&g, Runner, &g.actions())["actions"][2]["labelMessage"],
        copy(3)
    );

    g = restore(&g);
    g.apply(Action::Runner(Choice::Order(last))).unwrap();
    g.apply(Action::Runner(Choice::Order(virus))).unwrap();
    assert_eq!(g.piece(first).unwrap().credits, 6);
    assert!(g.runner.discard.iter().any(|p| p.uid == last));
    begin(&mut g);
    let next = view(&g, Runner, &g.actions());
    assert_eq!(
        next["reaction"]["order"],
        json!({"previous":true, "added":[], "missing":1, "changed":[g.uid(second)],
            "cards":[g.uid(second),g.uid(virus),g.uid(first)]})
    );
    assert_eq!(next["actions"][0]["card"], g.uid(first));
    assert_eq!(
        view(&g, Corp, &g.actions())["reaction"],
        json!({"ordering":true})
    );
}

#[test]
fn a_run_event_settles_a_targetless_charge_before_the_corp_orders_its_income() {
    let mut g = table();
    g.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
    let copies = ["remote1", "remote2"].map(|name| {
        let uid = install(&mut g, "tiered_subscription");
        let asset = g.take(uid).unwrap();
        g.servers.push(crate::Server {
            id: name.into(),
            root: vec![asset],
            ice: vec![],
        });
        uid
    });
    let casts = play(&mut g, "daily_casts");
    advance(&mut g);
    let bank = g.corp.credits;
    let hand = g.runner.hand.len();
    let event = play(&mut g, "joy_ride");
    assert_eq!(g.side, Corp);
    assert_eq!(g.actions(), copies.map(Action::Select));
    assert_eq!(g.corp.credits, bank);
    assert_eq!(g.piece(casts).unwrap().power, 0);
    assert_eq!(g.runner.hand.len(), hand - 1);
    assert_eq!(g.run.as_ref().unwrap().source, Some(event));
    for first in copies {
        let mut branch = restore(&g);
        branch.apply(Action::Select(first)).unwrap();
        assert_eq!(branch.corp.credits, bank + 2);
        assert_eq!(branch.phase_name(), "initiation");
        assert_eq!(branch.side, Runner);
        assert_eq!(branch.runner.hand.len(), hand - 1);
        pass_run(&mut branch);
        assert_eq!(branch.runner.hand.len(), hand + 4);
        assert_eq!(branch.corp.credits, bank + 2);
        assert!(branch.runner.discard.iter().any(|p| p.uid == event));
    }
}

#[test]
fn charge_without_a_target_is_a_manual_choice_only() {
    for manual in [true, false] {
        let mut g = table();
        g.manual_windows = [manual; 2];
        g.runner.identity.id = id("captain_padma_isbister_intrepid_explorer").unwrap();
        let uid = install(&mut g, "side_hustle");
        g.apply(Action::Run("rd".into())).unwrap();
        if manual {
            let board = view(&g, Runner, &g.actions());
            let charge = &board["actions"][0];
            assert_eq!(charge["trigger"], "runStart");
            assert_eq!(
                charge["triggerMessage"]["key"],
                "Can’t use this ability right now."
            );
            g.apply(Action::Runner(Choice::Order(uid))).unwrap();
        }
        assert_eq!(g.phase, Phase::Run);
        assert_eq!(g.piece(uid).unwrap().credits, 1);
    }
}

#[test]
fn a_runner_can_choose_interest_before_the_deposit_and_restore_both_prompts() {
    for first in [false, true] {
        let mut g = table();
        let source = install(&mut g, "algo_trading");
        g.piece_mut(source).unwrap().credits = 3;
        begin(&mut g);
        let menu = g.actions();
        let v = view(&g, Runner, &menu);
        assert_eq!(v["actions"][0]["trigger"], "fundDeposit");
        assert_eq!(v["actions"][1]["trigger"], "fundInterest");
        let mut g = restore(&g);
        g.apply(menu[usize::from(first)].clone()).unwrap();
        let mut g = restore(&g);
        let pool = g.runner.credits;
        g.apply(Action::Deposit(3)).unwrap();
        assert_eq!(g.runner.credits, pool - 3);
        assert_eq!(g.piece(source).unwrap().credits, if first { 6 } else { 8 });
    }
}

#[test]
fn smart_install_resolves_fixed_power_before_the_optional_reward() {
    for manual in [true, false] {
        let mut g = table();
        g.manual_windows = [manual; 2];
        play(&mut g, "in_the_groove");
        for _ in 0..2 {
            if g.phase == crate::Phase::Response {
                g.apply(Action::Continue).unwrap();
            }
        }
        let uid = play(&mut g, "poison_vial");
        let menu = view(&g, Runner, &g.actions());
        if manual {
            assert_eq!(menu["actions"][0]["pickPurpose"], "order");
            assert_eq!(g.piece(uid).unwrap().power, 0);
        } else {
            assert_eq!(g.piece(uid).unwrap().power, 3);
            let mut g = restore(&g);
            let before = g.runner.hand.len();
            let pick = menu["actions"]
                .as_array()
                .unwrap()
                .iter()
                .position(|a| a["mode"] == "draw-1-card")
                .unwrap();
            g.apply(g.actions()[pick].clone()).unwrap();
            assert_eq!(g.runner.hand.len(), before + 1);
        }
    }
}
