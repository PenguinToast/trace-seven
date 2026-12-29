use super::{Action, ManualMatch, Menu, Side::Corp, Step};
use serde_json::{Value, json};

fn reach_pick(position: Value) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&position).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..48 {
        let g = game.trusted_game();
        let side = g.side;
        let actions = game.menu(side);
        if side == Corp && actions.iter().any(|a| matches!(a, Action::Select(_))) {
            return game;
        }
        let index = actions
            .iter()
            .position(|a| {
                matches!(a, Action::Run(site) if site == "hq")
                    || matches!(a, Action::Rez { uid, .. } if g.piece(*uid).unwrap().id.name() == "archer")
                    || matches!(a, Action::Answer(true))
            })
            .or_else(|| actions.iter().position(|a| *a == Action::Continue))
            .or_else(|| actions.iter().position(|a| *a == Action::EndTurn))
            .unwrap_or_else(|| panic!("unexpected menu {actions:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("did not reach a pick")
}

fn index(m: &Menu<'_>, step: Value) -> Option<usize> {
    m.index(&serde_json::from_value::<Step>(step).unwrap())
}

#[test]
fn old_unlabelled_rez_picks_record_the_exact_payment_on_extension() {
    let game = reach_pick(json!({
        "id":"rez", "side":"runner", "active":"runner", "clicks":1, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "scored":["offworld_office"],"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble","diesel"]},
        "servers":[{"id":"hq","ice":[{"id":"archer","rezzed":false}]},
                   {"id":"rd","ice":[{"id":"reboot_bowstring","rezzed":true}]}]
    }));
    let m = Menu::new(&game, Corp).unwrap();
    for (id, correct, wrong) in [
        ("offworld_office", "forfeit", "trash"),
        ("reboot_bowstring", "trash", "forfeit"),
    ] {
        let mut step = json!({"actor":"corp","kind":"select","targets":[{"id":id}]});
        let i = index(&m, step.clone()).unwrap();
        let written = serde_json::to_value(m.record(i).unwrap()).unwrap();
        assert_eq!(written["purpose"], correct);
        assert_eq!(written["targets"][0]["id"], id);
        assert_eq!(index(&m, written), Some(i));
        step["purpose"] = json!(wrong);
        assert_eq!(index(&m, step), None);
    }
}

#[test]
fn old_archive_reveal_is_bound_to_the_selected_copy() {
    let game = reach_pick(json!({
        "id":"cohort", "side":"corp", "active":"runner", "clicks":0, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,
                "hand":["ice_wall"],"discard":[{"id":"ice_wall","faceup":false}],
                "deck":["petty_cash","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
        "servers":[{"id":"remote1","root":[{"id":"cohort_guidance_program","rezzed":true}]}]
    }));
    let m = Menu::new(&game, Corp).unwrap();
    let mut step = json!({"actor":"corp","kind":"select","purpose":"trash",
        "targets":[{"id":"ice_wall","uid":"archives.1"}]});
    let i = index(&m, step.clone()).unwrap();
    let written = serde_json::to_value(m.record(i).unwrap()).unwrap();
    assert!(written["purpose"].is_null());
    assert_eq!(written["targets"][0]["id"], "ice_wall");
    assert_eq!(index(&m, written), Some(i));
    step["targets"][0] = json!({"id":"ice_wall"});
    assert_eq!(index(&m, step.clone()), None);
    step["targets"][0]["uid"] = json!("hq.1");
    let hand = index(&m, step.clone()).unwrap();
    assert_ne!(hand, i);
    let written = serde_json::to_value(m.record(hand).unwrap()).unwrap();
    assert_eq!(written["purpose"], "trash");
    assert_eq!(index(&m, written), Some(hand));
    step["targets"][0]["uid"] = json!("archives.2");
    assert_eq!(index(&m, step.clone()), None);
    step["targets"][0]["uid"] = json!("archives.1");
    step["source"] = json!({"id":"hedge_fund"});
    assert_eq!(index(&m, step), None);
}

fn drawings(deck: [&str; 3]) -> ManualMatch {
    use super::Side::Runner;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"draw-subject","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["diesel"],"deck":deck},
        "rig":["find_the_truth"]
    }))
    .unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..24 {
        let g = game.trusted_game();
        let side = g.side;
        let a = game.menu(side);
        if side == Runner && a.iter().any(|x| g.ordered_draw_subject(x).is_some()) {
            assert_eq!(
                a.iter()
                    .filter(|x| g.ordered_draw_subject(x).is_some())
                    .count(),
                3
            );
            return game;
        }
        let index = a
            .iter()
            .position(|x| matches!(x, Action::Play { .. }))
            .or_else(|| a.iter().position(|x| *x == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected draw menu {a:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("no draw choice")
}

#[test]
fn private_draw_triggers_follow_the_authorized_print_through_a_deck_edit() {
    use super::Side::Runner;
    let game = drawings(["corroder", "sure_gamble", "sure_gamble"]);
    let moved = drawings(["sure_gamble", "sure_gamble", "corroder"]);
    let gone = drawings(["sure_gamble", "sure_gamble", "diesel"]);
    let a = Menu::new(&game, Runner).unwrap();
    let b = Menu::new(&moved, Runner).unwrap();
    let c = Menu::new(&gone, Runner).unwrap();
    let mut variants = std::collections::HashSet::new();
    for (i, action) in a.actions().iter().enumerate() {
        let g = game.trusted_game();
        let Some(subject) = g.ordered_draw_card(Runner, action) else {
            continue;
        };
        assert!(g.ordered_draw_card(Corp, action).is_none());
        let step = a.record(i).unwrap();
        let wire = json!(step);
        assert!(!wire.to_string().contains(subject.id.name()));
        assert!(variants.insert(step.variant.clone().unwrap()));
        let j = index(&b, wire).unwrap();
        let next = moved
            .trusted_game()
            .ordered_draw_card(Runner, &b.actions()[j])
            .unwrap();
        assert_eq!(next.id, subject.id);
        let mut reverse = a.actions().to_vec();
        reverse.reverse();
        assert_eq!(
            g.draw_subject(&reverse, action),
            g.draw_subject(a.actions(), action)
        );
        if subject.id.name() == "corroder" {
            assert!(c.index(&step).is_none());
            // Prove the old rank-only selector could follow the wrong print.
            let mut old = step;
            old.variant = a.offer_variant(&old, i);
            assert_eq!(a.index(&old), Some(i));
            let k = b.index(&old).unwrap();
            assert_ne!(
                moved.trusted_game().ordered_draw_subject(&b.actions()[k]),
                Some(subject.id)
            );
        } else {
            assert!(c.index(&step).is_some());
        }
    }
    assert_eq!(variants.len(), 3);

    let keys = a.offer_keys();
    let order = a
        .actions()
        .iter()
        .enumerate()
        .filter_map(|(i, action)| {
            let id = game.trusted_game().ordered_draw_subject(action)?;
            Some((i, id))
        })
        .rev()
        .collect::<Vec<_>>();
    let first = order[0].0;
    let plan = json!({"orderKeys":order.iter().map(|(i,_)| &keys[*i]).collect::<Vec<_>>()});
    let mut ordered = a.record(first).unwrap();
    ordered.bundle =
        Some(super::super::bundle::selected(&a, &keys[first], plan.as_object().unwrap()).unwrap());
    let encoded = json!(ordered);
    assert!(!encoded.to_string().contains("corroder"));
    let recovered: Step = serde_json::from_value(encoded).unwrap();
    let command = recovered.offered(&b).unwrap();
    let (actions, _) = command.group().unwrap();
    let subjects = actions
        .iter()
        .map(|action| moved.trusted_game().ordered_draw_subject(action).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        subjects,
        order.iter().map(|(_, id)| *id).collect::<Vec<_>>()
    );
    assert!(recovered.offered(&c).is_err());
}

#[test]
fn a_deposit_demo_uses_the_answered_amount_and_the_active_source() {
    use super::super::{board, played_move};
    use super::Side::Runner;
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"deposit","side":"runner","active":"corp","clicks":0,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"deck":["hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["diesel"]},
        "rig":[{"id":"algo_trading","counters":{"credit":3}}]
    })).unwrap();
    game.set_priority([true; 2], false, false);
    for _ in 0..32 {
        let g = game.trusted_game();
        let side = g.side;
        let menu = game.menu(side);
        if menu.contains(&Action::Deposit(0)) {
            let offers = Menu::new(&game, Runner).unwrap();
            let view = board::view(&game, Runner);
            for n in [0, 1, 2, 3] {
                let i = menu.iter().position(|a| *a == Action::Deposit(n)).unwrap();
                let mut wire = json!(offers.record(i).unwrap());
                assert_eq!(wire["kind"], "choice");
                assert_eq!(wire["amount"], n);
                assert_eq!(wire["source"]["id"], "algo_trading");
                let restored: Step = serde_json::from_value(wire.clone()).unwrap();
                let chosen = restored.offered(&offers).unwrap();
                let fact = played_move(&game, &view, &wire, &chosen).unwrap();
                assert_eq!(fact["source"], json!({"id":"algo_trading"}));
                assert_eq!(fact["amount"], n);
                assert_eq!(fact["instruction"]["args"]["1"]["args"]["0"], n);
                wire["source"]["id"] = json!("daily_casts");
                assert_eq!(index(&offers, wire), None);
            }
            return;
        }
        let i = menu
            .iter()
            .position(|a| {
                g.trigger_part(menu, a)
                    .is_some_and(|(e, _)| e == Some(trace7_rules::Event::FundDeposit))
            })
            .or_else(|| menu.iter().position(|a| *a == Action::EndTurn))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("no deposit choice");
}
